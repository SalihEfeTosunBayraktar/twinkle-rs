use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::AppConfig;
use crate::model::{
    AppError, BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus,
    ScheduleEntry, ThemeMode, UserSettings,
};
use crate::ports::{AutostartGateway, Clock, DisplayBackend, SettingsRepository};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::UiCommand;
use crate::ui::worker::{UiNotifier, WorkerHandle};

const EMBEDDED_APP_TOML: &str = include_str!("../../config/app.toml");

struct MockBackend {
    monitors: Mutex<Vec<MonitorInfo>>,
    writes: Mutex<Vec<(MonitorId, u8)>>,
    write_delay: Duration,
}

impl MockBackend {
    fn new(monitors: Vec<MonitorInfo>, write_delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            monitors: Mutex::new(monitors),
            writes: Mutex::new(Vec::new()),
            write_delay,
        })
    }

    fn write_count(&self) -> usize {
        self.writes.lock().unwrap().len()
    }
}

impl DisplayBackend for MockBackend {
    fn discover_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
        Ok(self.monitors.lock().unwrap().clone())
    }

    fn get_brightness(&self, id: &MonitorId) -> Result<BrightnessLevel, AppError> {
        self.monitors
            .lock()
            .unwrap()
            .iter()
            .find(|m| &m.id == id)
            .map(|m| m.brightness)
            .ok_or_else(|| AppError::DisplayDiscovery("not found".into()))
    }

    fn set_brightness(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        if !self.write_delay.is_zero() {
            thread::sleep(self.write_delay);
        }
        self.writes.lock().unwrap().push((id.clone(), level.value()));
        if let Some(mon) = self.monitors.lock().unwrap().iter_mut().find(|m| &m.id == id) {
            mon.brightness = level;
        }
        Ok(())
    }

    fn set_contrast(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        if !self.write_delay.is_zero() {
            thread::sleep(self.write_delay);
        }
        self.writes.lock().unwrap().push((id.clone(), level.value()));
        if let Some(mon) = self.monitors.lock().unwrap().iter_mut().find(|m| &m.id == id) {
            mon.contrast = Some(level);
        }
        Ok(())
    }
}

struct MemorySettings(Mutex<UserSettings>);
impl SettingsRepository for MemorySettings {
    fn load(&self) -> Result<UserSettings, AppError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, settings: &UserSettings) -> Result<(), AppError> {
        *self.0.lock().unwrap() = settings.clone();
        Ok(())
    }
}

struct MemoryAutostart(Mutex<bool>);
impl AutostartGateway for MemoryAutostart {
    fn is_enabled(&self) -> Result<bool, AppError> {
        Ok(*self.0.lock().unwrap())
    }
    fn set_enabled(&self, enabled: bool) -> Result<(), AppError> {
        *self.0.lock().unwrap() = enabled;
        Ok(())
    }
}

struct FixedClock;
impl Clock for FixedClock {
    fn now_hm(&self) -> (u8, u8) {
        (12, 0)
    }
}

struct CountingNotifier(AtomicUsize);
impl UiNotifier for CountingNotifier {
    fn notify(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

pub(crate) fn wait_until<F: Fn() -> bool>(predicate: F) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if predicate() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("condition not satisfied before timeout");
}

fn monitor(id: &str, level: u8) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(),
        name: id.to_string(),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Online,
        brightness: BrightnessLevel::clamped(level, 0, 100),
        contrast: Some(BrightnessLevel::clamped(50, 0, 100)),
        is_internal: false,
    }
}

fn assert_contrast_commands_coalesce(worker: &WorkerHandle, backend: &MockBackend, id: &MonitorId) {
    // Kontrast komutları da en güncel değere birleşmeli / Contrast commands must also coalesce
    let before = backend.write_count();
    for val in (52..=80).step_by(2) {
        worker.send(UiCommand::SetContrast {
            id: id.clone(),
            level: BrightnessLevel::clamped(val, 0, 100),
        });
    }
    wait_until(|| worker.snapshot().monitors[0].contrast.map(BrightnessLevel::value) == Some(80));
    assert!(backend.write_count() - before < 15);
}

#[test]
fn worker_coalesces_rapid_brightness_commands_to_latest_value() {
    let cfg = AppConfig::from_toml_str(EMBEDDED_APP_TOML).unwrap();
    let id = MonitorId::new("H25T7").unwrap();
    let backend = MockBackend::new(vec![monitor("H25T7", 50)], Duration::from_millis(25));
    let repo = Arc::new(MemorySettings(Mutex::new(UserSettings::with_defaults(
        ThemeMode::System,
        Language::Tr,
    ))));
    let autostart = Arc::new(MemoryAutostart(Mutex::new(false)));
    let coordinator = BrightnessCoordinator::new(backend.clone(), repo, autostart, cfg).unwrap();
    let scheduler = TimeOfDayScheduler::new(Arc::new(FixedClock));
    let notifier = Arc::new(CountingNotifier(AtomicUsize::new(0)));

    let mut worker = WorkerHandle::spawn(coordinator, scheduler, None, notifier.clone()).unwrap();
    wait_until(|| !worker.snapshot().loading);

    // 20 hızlı sürükleme komutu gönder; hepsi 90'a birleşmeli
    // Flood 20 rapid drag commands; they must coalesce rather than execute 20 writes
    for val in (52..=90).step_by(2) {
        worker.send(UiCommand::SetBrightness {
            id: id.clone(),
            level: BrightnessLevel::clamped(val, 0, 100),
        });
    }

    wait_until(|| worker.snapshot().monitors[0].brightness.value() == 90);
    let writes = backend.write_count();
    assert!(writes < 20, "expected coalescing, got {writes} writes");
    assert!(notifier.0.load(Ordering::SeqCst) >= 2);
    assert_contrast_commands_coalesce(&worker, &backend, &id);
    worker.shutdown();
}

pub(crate) fn spawn_test_worker(id: &str, level: u8) -> WorkerHandle {
    let cfg = AppConfig::from_toml_str(EMBEDDED_APP_TOML).unwrap();
    let backend = MockBackend::new(vec![monitor(id, level)], Duration::ZERO);
    let repo = Arc::new(MemorySettings(Mutex::new(UserSettings::with_defaults(
        ThemeMode::System,
        Language::Tr,
    ))));
    let autostart = Arc::new(MemoryAutostart(Mutex::new(false)));
    let coordinator = BrightnessCoordinator::new(backend, repo, autostart, cfg).unwrap();
    let scheduler = TimeOfDayScheduler::new(Arc::new(FixedClock));
    let notifier = Arc::new(CountingNotifier(AtomicUsize::new(0)));
    let worker = WorkerHandle::spawn(coordinator, scheduler, None, notifier).unwrap();
    wait_until(|| !worker.snapshot().loading);
    worker
}

#[test]
fn worker_persists_settings_and_schedule_mutations() {
    let mut worker = spawn_test_worker("BOE0B9E", 60);
    worker.send(UiCommand::ToggleLinked(true));
    worker.send(UiCommand::SetTheme(ThemeMode::Dark));
    worker.send(UiCommand::SetLanguage(Language::En));
    worker.send(UiCommand::AddSchedule(ScheduleEntry {
        id: "night".into(),
        hour: 22,
        minute: 0,
        brightness: BrightnessLevel::clamped(25, 0, 100),
        enabled: true, trigger: Default::default(),
    }));
    wait_until(|| {
        let s = worker.snapshot().settings;
        s.linked && s.theme == ThemeMode::Dark && s.language == Language::En && s.schedules.len() == 1
    });
    worker.send(UiCommand::ToggleSchedule("night".into()));
    wait_until(|| !worker.snapshot().settings.schedules[0].enabled);
    worker.send(UiCommand::RemoveSchedule("night".into()));
    wait_until(|| worker.snapshot().settings.schedules.is_empty());
    worker.shutdown();
}
