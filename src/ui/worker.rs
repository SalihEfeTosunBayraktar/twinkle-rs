use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tracing::warn;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::backend::DisplayEvent;
use crate::model::AppError;
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::{UiCommand, UiSnapshot};
use crate::ui::worker_join::join_with_timeout;
use crate::ui::worker_loop::run_worker;

// İşçi durum güncellemesi için özel Win32 pencere iletisi
// Custom Win32 message posted when background worker publishes a new UI snapshot
pub const WM_APP_STATE_UPDATED: u32 = WM_APP + 2;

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

// İşçiye komut gönderen ve anlık görüntü okuyan kopyalanabilir istemci (ayarlar penceresi için)
// Cloneable client that sends commands and reads snapshots (used by the settings window)
#[derive(Clone)]
pub struct WorkerClient {
    tx: Sender<UiCommand>,
    snapshot: Arc<Mutex<UiSnapshot>>,
}

impl WorkerClient {
    pub fn send(&self, cmd: UiCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.snapshot
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
    }
}

// Arka plan donanım işçisinin yaşam döngüsü tutamacı / Lifecycle handle for background worker
pub struct WorkerHandle {
    client: WorkerClient,
    thread: Option<JoinHandle<()>>,
    // İşçi bitince kapanan kanal; zaman aşımlı birleştirme için / Closes when the worker ends, for the timed join
    done: Receiver<()>,
    join_timeout: Duration,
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
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let join_timeout = Duration::from_millis(coordinator.config().shell.worker_join_timeout_ms);

        let handle = thread::Builder::new()
            .name("rustytwinkles-hw-worker".to_string())
            .spawn(move || {
                let _done = done_tx;
                run_worker(coordinator, scheduler, rx, display_events, snapshot_ref, notifier);
            })
            .map_err(|err| AppError::Ui(format!("failed to spawn worker thread: {err}")))?;

        let client = WorkerClient { tx, snapshot };
        Ok(Self { client, thread: Some(handle), done: done_rx, join_timeout })
    }

    pub fn send(&self, cmd: UiCommand) {
        self.client.send(cmd);
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.client.snapshot()
    }

    pub fn client(&self) -> WorkerClient {
        self.client.clone()
    }

    pub fn shutdown(&mut self) {
        self.client.send(UiCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            if !join_with_timeout(handle, &self.done, self.join_timeout) {
                warn!("hardware worker did not stop in time; exiting without joining it");
            }
        }
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}
