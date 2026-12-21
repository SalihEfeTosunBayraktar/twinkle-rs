use serde::Deserialize;

use crate::config::behavior_config::{IdleConfig, TransitionConfig};
use crate::config::osd_config::OsdConfig;
use crate::config::app_picker_config::AppPickerConfig;
use crate::config::app_profiles_config::AppProfilesConfig;
use crate::config::presets_config::PresetsConfig;
use crate::config::settings_window_config::SettingsWindowConfig;
use crate::config::shell_config::ShellConfig;
use crate::model::{AppError, Language, ThemeMode, PERCENT_MAX};

// Uygulama kimliği ve varsayılan tercihler / Application identity and defaults
#[derive(Debug, Clone, Deserialize)]
pub struct AppMetaConfig {
    pub app_name: String,
    // Yeniden adlandırma öncesi kimlik; yalnızca başlangıç taşıması kullanır / Pre-rename identity used only by the startup migration
    pub legacy_app_name: String,
    pub legacy_window_class: String,
    pub legacy_exit_wait_ms: u64,
    pub legacy_poll_ms: u64,
    pub default_language: Language,
    pub default_theme: ThemeMode,
    pub registry_run_key: String,
    pub settings_filename: String,
}

// Parlaklık sınırları ve klavye adımı / Brightness bounds and keyboard step
#[derive(Debug, Clone, Deserialize)]
pub struct BrightnessConfig {
    pub min_brightness: u8,
    pub max_brightness: u8,
    pub default_step: u8,
}

// Yapılandırma varsayılanları / Configuration defaults for backwards-compatible overrides
fn default_stale_refresh_secs() -> u64 {
    5
}

fn default_wmi_timeout_ms() -> u32 {
    3000
}

// Ayarlar penceresi giriş başına 1000 kimlik ayırır; sınır bunun altında kalmalı / The settings window reserves 1000 control ids per entry kind, so the cap stays below that
const MAX_SCHEDULE_ENTRIES: usize = 999;

fn default_max_schedules() -> usize {
    5
}

// Donanım yeniden deneme ve zamanlayıcı aralıkları / Hardware retry and polling timings
#[derive(Debug, Clone, Deserialize)]
pub struct TimingConfig {
    pub ddc_retry_count: u32,
    pub ddc_retry_base_ms: u64,
    pub ddc_min_interval_ms: u64,
    pub hotplug_debounce_ms: u64,
    pub schedule_poll_secs: u64,
    #[serde(default = "default_stale_refresh_secs")]
    pub stale_refresh_secs: u64,
    #[serde(default = "default_wmi_timeout_ms")]
    pub wmi_timeout_ms: u32,
}

// Açılır pencere geometri sabitleri / Flyout window layout geometry
#[derive(Debug, Clone, Deserialize)]
pub struct UiConfig {
    pub flyout_width: u32,
    pub flyout_padding: u32,
    pub row_height: u32,
    pub corner_radius: u32,
    #[serde(default = "default_max_schedules")]
    pub max_schedules: usize,
    // Panel GPU ile mi çizilsin; kapalıyken boşta D3D cihazı tutulmaz (Q44) / Draw the flyout on the GPU; off keeps no D3D device while idle (Q44)
    #[serde(default)]
    pub gpu_rendering: bool,
}

// Merkezi app.toml kök yapısı / Root structure for centralized app.toml
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub app: AppMetaConfig,
    pub brightness: BrightnessConfig,
    pub timing: TimingConfig,
    pub ui: UiConfig,
    #[serde(default)]
    pub osd: OsdConfig,
    #[serde(default)]
    pub shell: ShellConfig,
    #[serde(default)]
    pub settings_window: SettingsWindowConfig,
    #[serde(default)]
    pub presets: PresetsConfig,
    #[serde(default)]
    pub app_profiles: AppProfilesConfig,
    #[serde(default)]
    pub app_picker: AppPickerConfig,
    #[serde(default)]
    pub transitions: TransitionConfig,
    #[serde(default)]
    pub idle: IdleConfig,
}

impl AppConfig {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let parsed: Self = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse app.toml: {err}")))?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if self.app.app_name.trim().is_empty() || self.app.registry_run_key.trim().is_empty() {
            return Err(AppError::Config(
                "app_name and registry_run_key must not be empty".to_string(),
            ));
        }
        if self.brightness.min_brightness >= self.brightness.max_brightness
            || self.brightness.max_brightness > PERCENT_MAX
            || self.brightness.default_step == 0
        {
            return Err(AppError::Config(
                "invalid brightness bounds or step in app.toml".to_string(),
            ));
        }
        if self.timing.ddc_retry_count == 0
            || self.timing.schedule_poll_secs == 0
            || self.timing.wmi_timeout_ms == 0
        {
            return Err(AppError::Config(
                "ddc_retry_count, schedule_poll_secs and wmi_timeout_ms must be positive".to_string(),
            ));
        }
        if self.ui.flyout_width == 0 || self.ui.row_height == 0 || self.ui.max_schedules == 0 {
            return Err(AppError::Config(
                "flyout_width, row_height, and max_schedules must be positive".to_string(),
            ));
        }
        if self.ui.max_schedules > MAX_SCHEDULE_ENTRIES {
            return Err(AppError::Config(format!("max_schedules must be at most {MAX_SCHEDULE_ENTRIES}")));
        }
        if !self.settings_window.is_valid() {
            return Err(AppError::Config("invalid [settings_window] geometry in app.toml".to_string()));
        }
        if !self.presets.is_valid() {
            return Err(AppError::Config("invalid [presets] limits or geometry in app.toml".to_string()));
        }
        if !self.app_profiles.is_valid() || !self.app_picker.is_valid() {
            return Err(AppError::Config("invalid [app_profiles] or [app_picker] values in app.toml".to_string()));
        }
        if !self.transitions.is_valid() || !self.idle.is_valid() {
            return Err(AppError::Config("invalid [transitions] or [idle] values in app.toml".to_string()));
        }
        if !self.osd.is_valid() {
            return Err(AppError::Config("invalid [osd] timings or geometry in app.toml".to_string()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMBEDDED_APP_TOML: &str = include_str!("../../config/app.toml");

    #[test]
    fn embedded_app_config_parses_and_validates() {
        let cfg = AppConfig::from_toml_str(EMBEDDED_APP_TOML).unwrap();
        assert_eq!(cfg.app.app_name, "RustyTwinkles");
        assert_eq!(cfg.app.default_language, Language::En);
        assert_eq!(cfg.app.default_theme, ThemeMode::System);
        assert_eq!(cfg.brightness.max_brightness, 100);
        assert_eq!(cfg.timing.stale_refresh_secs, 5);
        assert_eq!(cfg.timing.wmi_timeout_ms, 3000);
        assert_eq!(cfg.ui.max_schedules, 100);
    }

    #[test]
    fn schedule_cap_beyond_the_control_id_space_is_rejected() {
        let broken = EMBEDDED_APP_TOML.replace("max_schedules = 100", "max_schedules = 1000");
        assert!(AppConfig::from_toml_str(&broken).is_err());
    }

    #[test]
    fn invalid_brightness_bounds_are_rejected() {
        let broken = EMBEDDED_APP_TOML.replace("max_brightness = 100", "max_brightness = 0");
        assert!(AppConfig::from_toml_str(&broken).is_err());
    }
}
