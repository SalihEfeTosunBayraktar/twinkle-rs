use std::sync::{Arc, Mutex};

use crate::model::{AppError, UserSettings};
use crate::ports::{AutostartGateway, Clock, SettingsRepository};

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
    repairs: Mutex<u32>,
}

impl MockAutostart {
    pub fn new() -> Arc<Self> {
        Self::with_enabled(false)
    }

    pub fn with_enabled(enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            enabled: Mutex::new(enabled),
            fail_query: false,
            repairs: Mutex::new(0),
        })
    }

    pub fn failing_query() -> Arc<Self> {
        Arc::new(Self {
            enabled: Mutex::new(false),
            fail_query: true,
            repairs: Mutex::new(0),
        })
    }

    pub fn enabled(&self) -> bool {
        *self.enabled.lock().unwrap()
    }

    pub fn repairs(&self) -> u32 {
        *self.repairs.lock().unwrap()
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

    fn repair(&self) -> Result<bool, AppError> {
        *self.repairs.lock().unwrap() += 1;
        Ok(true)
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
