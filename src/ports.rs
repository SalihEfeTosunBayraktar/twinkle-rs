use crate::model::{AppError, BrightnessLevel, MonitorId, MonitorInfo, UserSettings};

// Donanım parlaklık arka ucu için soyutlama; Q2 uygular, Q3 mock ile test eder
// Abstraction for hardware brightness backend; implemented in Q2, mocked in Q3 tests
pub trait DisplayBackend: Send + Sync {
    fn discover_monitors(&self) -> Result<Vec<MonitorInfo>, AppError>;
    fn get_brightness(&self, id: &MonitorId) -> Result<BrightnessLevel, AppError>;
    fn set_brightness(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError>;

    // Kontrast yalnızca DDC/CI destekli monitörlerde bulunur; varsayılan olarak desteklenmez
    // Contrast is only available on DDC/CI-capable monitors; unsupported by default
    fn get_contrast(&self, _id: &MonitorId) -> Result<Option<BrightnessLevel>, AppError> {
        Ok(None)
    }

    fn set_contrast(&self, id: &MonitorId, _level: BrightnessLevel) -> Result<(), AppError> {
        Err(AppError::BrightnessWrite {
            monitor: id.to_string(),
            reason: "contrast adjustment is not supported".to_string(),
        })
    }
}

// Kullanıcı ayarlarının kalıcı depolanması için depo arayüzü
// Repository boundary for persisting user settings
pub trait SettingsRepository: Send + Sync {
    fn load(&self) -> Result<UserSettings, AppError>;
    fn save(&self, settings: &UserSettings) -> Result<(), AppError>;
}

// Windows başlangıç kayıt defteri erişimi için soyutlama
// Gateway abstraction for Windows startup registry management
pub trait AutostartGateway: Send + Sync {
    fn is_enabled(&self) -> Result<bool, AppError>;
    fn set_enabled(&self, enabled: bool) -> Result<(), AppError>;

    // Etkin kaydı mevcut exe yoluna onarır; yeniden yazıldıysa true döner
    // Repairs an enabled entry to the current exe path; true when it was rewritten
    fn repair(&self) -> Result<bool, AppError> {
        Ok(false)
    }
}

// Saat bazlı zamanlayıcıyı deterministik test etmek için saat arayüzü
// Clock abstraction enabling deterministic tests for the time-of-day scheduler
pub trait Clock: Send + Sync {
    fn now_hm(&self) -> (u8, u8);

    // Yerel takvim günü; varsayılan sistem tarihidir, testler geçersiz kılar
    // Local calendar date; defaults to the system date, tests override it
    fn today(&self) -> chrono::NaiveDate {
        chrono::Local::now().date_naive()
    }

    // Yerel UTC farkı (dakika); güneş saatleri için gerekir, varsayılan sistem dilimidir
    // Local UTC offset in minutes, needed for sun times; defaults to the system zone
    fn utc_offset_min(&self) -> i32 {
        chrono::Local::now().offset().local_minus_utc() / 60
    }
}

// Boşta karartma için kullanıcı etkinliği ve ekran durumu; testlerde sahte uygulanır
// User activity and display state for idle dimming; faked in tests
pub trait ActivityProbe: Send {
    // Son klavye/fare girdisinden bu yana geçen süre; okunamazsa None
    // Time since the last keyboard/mouse input; None when unreadable
    fn idle_for(&self) -> Option<std::time::Duration>;

    // Tam ekran uygulama, sunum modu veya ekran-gerekli isteği varken true
    // True during a fullscreen app, presentation mode or a display-required request
    fn display_busy(&self) -> bool;
}

// Açık uygulamaları listeleyen kaynak (pencereler); sayfa testleri sahte liste kullanır
// Source of the currently open apps (windows); page tests use a fake list
pub trait RunningAppsSource: Send + Sync {
    fn list(&self) -> Vec<crate::model::RunningApp>;
}

// Başlat menüsü kısayollarından yüklü uygulamalar; seçici testleri sahte liste kullanır
// Installed apps from Start menu shortcuts; picker tests use a fake list
pub trait InstalledAppsSource: Send + Sync {
    fn list(&self) -> Vec<crate::model::InstalledApp>;
}
