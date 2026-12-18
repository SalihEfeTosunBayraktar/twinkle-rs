use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{AppProfile, BrightnessLevel, GeoPoint, IdleSettings, MonitorId, Preset, ScheduleTrigger};

// Saat ve dakika geçerlilik sınırları / Valid 24-hour clock bounds
const MAX_HOUR_EXCLUSIVE: u8 = 24;
const MAX_MINUTE_EXCLUSIVE: u8 = 60;

// Kullanıcının tema tercihi / User theme preference
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

// Desteklenen arayüz dilleri / Supported UI languages
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Tr,
    En,
}

// Saat bazlı otomatik parlaklık kuralı / Time-of-day automatic brightness rule
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleEntry {
    pub id: String,
    pub hour: u8,
    pub minute: u8,
    pub brightness: BrightnessLevel,
    pub enabled: bool,
    // Eski dosyalarda yoktur; sabit saat varsayılır / Absent in old files; defaults to a fixed time
    #[serde(default)]
    pub trigger: ScheduleTrigger,
}

impl ScheduleEntry {
    pub fn is_valid_time(&self) -> bool {
        self.hour < MAX_HOUR_EXCLUSIVE && self.minute < MAX_MINUTE_EXCLUSIVE
    }

    pub fn minutes_since_midnight(&self) -> u16 {
        u16::from(self.hour) * u16::from(MAX_MINUTE_EXCLUSIVE) + u16::from(self.minute)
    }
}

// Ayarlar penceresinin fiziksel piksel konumu/boyutu / Settings window bounds in physical pixels
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

// Diskte kalıcı saklanan kullanıcı ayarları; eski dosyalarda eksik alanlar varsayılan alır
// Persisted user settings; fields missing from older files fall back to defaults
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub linked: bool,
    pub autostart: bool,
    pub theme: ThemeMode,
    pub language: Language,
    pub schedules: Vec<ScheduleEntry>,
    // Deterministik JSON çıktısı için BTreeMap kullanılır / BTreeMap keeps JSON key order stable
    pub per_monitor_offsets: BTreeMap<MonitorId, i8>,
    // Ayarlar penceresi son konumu; yoksa varsayılan boyutta ortalanır / Last settings window bounds
    pub settings_window: Option<WindowBounds>,
    // Kullanıcı ön ayarları (Q24) / User brightness presets (Q24)
    pub presets: Vec<Preset>,
    // Uygulama profilleri (Q25) / Per-app brightness rules (Q25)
    pub app_profiles: Vec<AppProfile>,
    // Güneş hesabı için konum; yoksa gün doğumu/batımı kuralları atlanır / Location for solar entries; without it they are skipped
    pub location: Option<GeoPoint>,
    // Geçiş süresi (dk); None = app.toml varsayılanı, 0 = anında / Ramp minutes; None = app.toml default, 0 = instant
    pub ramp_minutes: Option<u16>,
    // Boşta karartma tercihleri (Q26) / Idle dimming preferences (Q26)
    pub idle: IdleSettings,
    // Saat bazlı parlaklık ana anahtarı; eski dosyalarda açık sayılır / Master switch for time-based brightness; on for older files
    pub time_based_enabled: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self::with_defaults(ThemeMode::default(), Language::default())
    }
}

impl UserSettings {
    pub fn with_defaults(theme: ThemeMode, language: Language) -> Self {
        Self {
            linked: false,
            autostart: false,
            theme,
            language,
            schedules: Vec::new(),
            per_monitor_offsets: BTreeMap::new(),
            settings_window: None,
            presets: Vec::new(),
            app_profiles: Vec::new(),
            location: None,
            ramp_minutes: None,
            idle: IdleSettings::default(),
            time_based_enabled: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_settings_json_roundtrip_preserves_all_fields() {
        let mut settings = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
        settings.linked = true;
        settings.autostart = true;
        settings.schedules.push(ScheduleEntry {
            id: "evening".to_string(),
            hour: 21,
            minute: 30,
            brightness: BrightnessLevel::clamped(35, 0, 100),
            enabled: true,
            trigger: ScheduleTrigger::Fixed,
        });
        settings
            .per_monitor_offsets
            .insert(MonitorId::new("H25T7").unwrap(), -5);
        settings.settings_window =
            Some(WindowBounds { x: -1200, y: 80, width: 980, height: 700, maximized: false });

        let encoded = serde_json::to_string_pretty(&settings).unwrap();
        let decoded: UserSettings = serde_json::from_str(&encoded).unwrap();
        assert_eq!(settings, decoded);
    }

    #[test]
    fn schedule_entry_validates_clock_bounds() {
        let valid = ScheduleEntry {
            id: "morning".to_string(),
            hour: 8,
            minute: 15,
            brightness: BrightnessLevel::clamped(80, 0, 100),
            enabled: true,
            trigger: ScheduleTrigger::Fixed,
        };
        assert!(valid.is_valid_time());
        assert_eq!(valid.minutes_since_midnight(), 495);

        let invalid = ScheduleEntry { hour: 24, ..valid };
        assert!(!invalid.is_valid_time());
    }
}

#[cfg(test)]
mod master_switch_tests {
    use super::*;

    #[test]
    fn old_settings_files_keep_time_based_brightness_on() {
        let s: UserSettings = serde_json::from_str(r#"{"linked":true}"#).unwrap();
        assert!(s.time_based_enabled && UserSettings::default().time_based_enabled);
    }
}
