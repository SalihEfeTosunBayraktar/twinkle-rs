use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::config::AppConfig;
use crate::model::{
    AppError, BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus,
};
use crate::ports::DisplayBackend;

pub use super::test_mocks_ports::{MockAutostart, MockClock, MockSettingsRepo};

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
