use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::config::AppConfig;
use crate::model::{
    AppError, BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, UserSettings,
};
use crate::ports::{AutostartGateway, Clock, DisplayBackend, SettingsRepository};

const TEST_APP_TOML: &str = include_str!("../../config/app.toml");

pub fn test_config() -> AppConfig {
    AppConfig::from_toml_str(TEST_APP_TOML).unwrap()
}

pub fn monitor(id: &str, level: u8, status: MonitorStatus) -> MonitorInfo {
    monitor_with_contrast(id, level, None, status)
}

pub fn monitor_with_contrast(
    id: &str,
    level: u8,
    contrast: Option<u8>,
    status: MonitorStatus,
) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(),
        name: format!("Display {id}"),
        backend: MonitorBackend::DdcCi,
        status,
        brightness: BrightnessLevel::clamped(level, 0, 100),
        contrast: contrast.map(|c| BrightnessLevel::clamped(c, 0, 100)),
        is_internal: false,
    }
}

pub struct MockBackend {
    discovered: Mutex<Vec<MonitorInfo>>,
    writes: Mutex<Vec<(MonitorId, u8)>>,
    contrast_writes: Mutex<Vec<(MonitorId, u8)>>,
    failing_ids: Mutex<HashSet<MonitorId>>,
}

impl MockBackend {
    pub fn new(monitors: Vec<MonitorInfo>) -> Arc<Self> {
        Arc::new(Self {
            discovered: Mutex::new(monitors),
            writes: Mutex::new(Vec::new()),
            contrast_writes: Mutex::new(Vec::new()),
            failing_ids: Mutex::new(HashSet::new()),
        })
    }

    pub fn fail_on(&self, id: &str) {
        self.failing_ids
            .lock()
            .unwrap()
            .insert(MonitorId::new(id).unwrap());
    }

    pub fn clear_failure(&self, id: &str) {
        self.failing_ids
            .lock()
            .unwrap()
            .remove(&MonitorId::new(id).unwrap());
    }

    pub fn writes(&self) -> Vec<(MonitorId, u8)> {
        self.writes.lock().unwrap().clone()
    }

    pub fn contrast_writes(&self) -> Vec<(MonitorId, u8)> {
        self.contrast_writes.lock().unwrap().clone()
    }
}

impl DisplayBackend for MockBackend {
    fn discover_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
        Ok(self.discovered.lock().unwrap().clone())
    }

    fn get_brightness(&self, id: &MonitorId) -> Result<BrightnessLevel, AppError> {
        self.discovered
            .lock()
            .unwrap()
            .iter()
            .find(|m| &m.id == id)
            .map(|m| m.brightness)
            .ok_or_else(|| AppError::BrightnessRead {
                monitor: id.to_string(),
                reason: "not found".into(),
            })
    }

    fn set_brightness(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        if self.failing_ids.lock().unwrap().contains(id) {
            return Err(AppError::BrightnessWrite {
                monitor: id.to_string(),
                reason: "simulated DDC timeout".into(),
            });
        }
        self.writes.lock().unwrap().push((id.clone(), level.value()));
        Ok(())
    }

    fn get_contrast(&self, id: &MonitorId) -> Result<Option<BrightnessLevel>, AppError> {
        Ok(self
            .discovered
            .lock()
            .unwrap()
            .iter()
            .find(|m| &m.id == id)
            .and_then(|m| m.contrast))
    }

    fn set_contrast(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        if self.failing_ids.lock().unwrap().contains(id) {
            return Err(AppError::BrightnessWrite {
                monitor: id.to_string(),
                reason: "simulated DDC contrast timeout".into(),
            });
        }
        self.contrast_writes.lock().unwrap().push((id.clone(), level.value()));
        Ok(())
    }
}

pub struct MockSettingsRepo {
    stored: Mutex<UserSettings>,
    save_count: Mutex<usize>,
}

impl MockSettingsRepo {
    pub fn new(initial: UserSettings) -> Arc<Self> {
        Arc::new(Self {
            stored: Mutex::new(initial),
            save_count: Mutex::new(0),
        })
    }

    pub fn saved(&self) -> UserSettings {
        self.stored.lock().unwrap().clone()
    }

    pub fn saves(&self) -> usize {
        *self.save_count.lock().unwrap()
    }
}

impl SettingsRepository for MockSettingsRepo {
    fn load(&self) -> Result<UserSettings, AppError> {
        Ok(self.stored.lock().unwrap().clone())
    }

    fn save(&self, settings: &UserSettings) -> Result<(), AppError> {
        *self.stored.lock().unwrap() = settings.clone();
        *self.save_count.lock().unwrap() += 1;
        Ok(())
    }
}

pub struct MockAutostart {
    enabled: Mutex<bool>,
    fail_query: bool,
}

impl MockAutostart {
    pub fn new() -> Arc<Self> {
        Self::with_enabled(false)
    }

    pub fn with_enabled(enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            enabled: Mutex::new(enabled),
            fail_query: false,
        })
    }

    pub fn failing_query() -> Arc<Self> {
        Arc::new(Self {
            enabled: Mutex::new(false),
            fail_query: true,
        })
    }

    pub fn enabled(&self) -> bool {
        *self.enabled.lock().unwrap()
    }
}

impl AutostartGateway for MockAutostart {
    fn is_enabled(&self) -> Result<bool, AppError> {
        if self.fail_query {
            return Err(AppError::Registry("simulated registry error".into()));
        }
        Ok(*self.enabled.lock().unwrap())
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AppError> {
        *self.enabled.lock().unwrap() = enabled;
        Ok(())
    }
}

pub struct MockClock(Mutex<(u8, u8)>);

impl MockClock {
    pub fn new(hour: u8, minute: u8) -> Arc<Self> {
        Arc::new(Self(Mutex::new((hour, minute))))
    }
}

impl Clock for MockClock {
    fn now_hm(&self) -> (u8, u8) {
        *self.0.lock().unwrap()
    }
}
