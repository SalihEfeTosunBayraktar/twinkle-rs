use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tracing::warn;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::backend::DisplayEvent;
use crate::model::AppError;
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::{UiCommand, UiSnapshot};
use crate::ui::worker_commands::{drain_and_coalesce, execute_command};

// İşçi durum güncellemesi için özel Win32 pencere iletisi
// Custom Win32 message posted when background worker publishes a new UI snapshot
pub const WM_APP_STATE_UPDATED: u32 = WM_APP + 2;

const WORKER_POLL_SLICE: Duration = Duration::from_millis(50);

// Arka plan işçisinin arayüzü uyandırmak için kullandığı soyutlama
// Abstraction allowing worker to notify UI thread (HWND in prod, mock in tests)
pub trait UiNotifier: Send + Sync {
    fn notify(&self);
}

// Win32 HWND'ye WM_APP_STATE_UPDATED gönderen gerçek bildirici
// Production notifier posting WM_APP_STATE_UPDATED to the flyout HWND
pub struct HwndNotifier {
    hwnd_raw: isize,
}

impl HwndNotifier {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd_raw: hwnd.0 as isize }
    }
}

impl UiNotifier for HwndNotifier {
    fn notify(&self) {
        if self.hwnd_raw != 0 {
            let hwnd = HWND(self.hwnd_raw as *mut c_void);
            // SAFETY: Posts an application-defined message to our own UI window.
            let _ = unsafe { PostMessageW(hwnd, WM_APP_STATE_UPDATED, WPARAM(0), LPARAM(0)) };
        }
    }
}

// Arka plan donanım işçisinin yaşam döngüsü tutamacı / Lifecycle handle for background worker
pub struct WorkerHandle {
    tx: Sender<UiCommand>,
    snapshot: Arc<Mutex<UiSnapshot>>,
    thread: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn spawn(
        coordinator: BrightnessCoordinator,
        scheduler: TimeOfDayScheduler,
        display_events: Option<Receiver<DisplayEvent>>,
        notifier: Arc<dyn UiNotifier>,
    ) -> Result<Self, AppError> {
        let snapshot = Arc::new(Mutex::new(UiSnapshot::initial(coordinator.settings().clone())));
        let snapshot_ref = Arc::clone(&snapshot);
        let (tx, rx) = mpsc::channel();

        let handle = thread::Builder::new()
            .name("twinkle-hw-worker".to_string())
            .spawn(move || {
                run_worker(coordinator, scheduler, rx, display_events, snapshot_ref, notifier);
            })
            .map_err(|err| AppError::Ui(format!("failed to spawn worker thread: {err}")))?;

        Ok(Self { tx, snapshot, thread: Some(handle) })
    }

    pub fn send(&self, cmd: UiCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.snapshot
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(UiCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_worker(
    mut coordinator: BrightnessCoordinator,
    mut scheduler: TimeOfDayScheduler,
    rx: Receiver<UiCommand>,
    display_events: Option<Receiver<DisplayEvent>>,
    snapshot: Arc<Mutex<UiSnapshot>>,
    notifier: Arc<dyn UiNotifier>,
) {
    let poll_interval = Duration::from_secs(coordinator.config().timing.schedule_poll_secs.max(1));
    let mut last_schedule_check = Instant::now();

    let last_err = coordinator.refresh_monitors().err().map(|e| e.to_string());
    if last_err.is_none() {
        let _ = coordinator.apply_due_schedule(&mut scheduler);
    }
    publish(&snapshot, &coordinator, false, last_err, &notifier);

    loop {
        match rx.recv_timeout(WORKER_POLL_SLICE) {
            Ok(first) => {
                let batch = drain_and_coalesce(first, &rx);
                if process_batch(batch, &mut coordinator, &mut scheduler, &snapshot, &notifier) {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        poll_periodic_tasks(
            &mut coordinator,
            &mut scheduler,
            &display_events,
            &mut last_schedule_check,
            poll_interval,
            &snapshot,
            &notifier,
        );
    }
}

fn poll_periodic_tasks(
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
    display_events: &Option<Receiver<DisplayEvent>>,
    last_schedule_check: &mut Instant,
    poll_interval: Duration,
    snapshot: &Arc<Mutex<UiSnapshot>>,
    notifier: &Arc<dyn UiNotifier>,
) {
    if drain_display_events(display_events) {
        let err = coordinator.refresh_monitors().err().map(|e| e.to_string());
        publish(snapshot, coordinator, false, err, notifier);
    }
    if last_schedule_check.elapsed() >= poll_interval {
        *last_schedule_check = Instant::now();
        if let Ok(Some(_)) = coordinator.apply_due_schedule(scheduler) {
            publish(snapshot, coordinator, false, None, notifier);
        }
    }
}

fn process_batch(
    batch: Vec<UiCommand>,
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
    snapshot: &Arc<Mutex<UiSnapshot>>,
    notifier: &Arc<dyn UiNotifier>,
) -> bool {
    let mut dirty = false;
    let mut last_error: Option<String> = None;

    for cmd in batch {
        if matches!(cmd, UiCommand::Shutdown) {
            return true;
        }
        if matches!(cmd, UiCommand::Refresh) {
            publish(snapshot, coordinator, true, None, notifier);
        }
        if let Err(err) = execute_command(cmd, coordinator, scheduler) {
            warn!(error = %err, "worker command failed");
            last_error = Some(err.to_string());
        }
        dirty = true;
    }

    if dirty {
        publish(snapshot, coordinator, false, last_error, notifier);
    }
    false
}

fn drain_display_events(rx: &Option<Receiver<DisplayEvent>>) -> bool {
    let Some(receiver) = rx else {
        return false;
    };
    let mut changed = false;
    while receiver.try_recv().is_ok() {
        changed = true;
    }
    changed
}

fn publish(
    snapshot: &Arc<Mutex<UiSnapshot>>,
    coordinator: &BrightnessCoordinator,
    loading: bool,
    error: Option<String>,
    notifier: &Arc<dyn UiNotifier>,
) {
    if let Ok(mut guard) = snapshot.lock() {
        guard.monitors = coordinator.monitors().to_vec();
        guard.settings = coordinator.settings().clone();
        guard.loading = loading;
        guard.error = error;
    }
    notifier.notify();
}
