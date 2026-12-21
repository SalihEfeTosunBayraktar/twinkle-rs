pub mod app_config;
pub mod behavior_config;
pub mod i18n;
mod i18n_behavior;
mod i18n_errors;
mod i18n_picker;
pub mod osd_config;
pub mod app_profiles_config;
pub mod app_picker_config;
pub mod presets_config;
pub mod settings_window_config;
pub mod settings_window_theme;
pub mod shell_config;
pub mod theme_config;

#[cfg(test)]
mod theme_config_tests;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub use behavior_config::{IdleConfig, TransitionConfig};
pub use app_config::{AppConfig, AppMetaConfig, BrightnessConfig, TimingConfig, UiConfig};
pub use i18n_behavior::{IdlePageStrings, SchedulePageStrings};
pub use i18n_errors::localized_error;
pub use i18n_picker::AppPickerStrings;
pub use osd_config::{OsdConfig, OsdThemeMetrics};
pub use app_profiles_config::AppProfilesConfig;
pub use app_picker_config::AppPickerConfig;
pub use presets_config::{PresetSwatch, PresetsConfig, PresetsTheme};
pub use settings_window_config::{SettingsWindowConfig, SettingsWindowFonts};
pub use settings_window_theme::{SettingsPalette, SettingsWindowTheme};
pub use shell_config::ShellConfig;
pub use i18n::{
    AppStrings, FlyoutStrings, LocaleBundle, Locales, PresetsStrings, SettingsStrings, SettingsWindowStrings,
    StatusStrings, TrayStrings,
};
pub use theme_config::{FontSizes, RgbaColor, SliderMetrics, ThemeConfig, ThemePalette};

use tracing::warn;

use crate::model::AppError;

// Tek çalıştırılabilir dağıtım için gömülü varsayılan dosyalar / Embedded defaults for single-binary distribution
const DEFAULT_APP_TOML: &str = include_str!("../../config/app.toml");
const DEFAULT_THEME_TOML: &str = include_str!("../../config/theme.toml");
const DEFAULT_TR_TOML: &str = include_str!("../../config/locales/tr.toml");
const DEFAULT_EN_TOML: &str = include_str!("../../config/locales/en.toml");

// İsteğe bağlı disk geçersiz kılma yolları / Optional disk override relative paths
const CONFIG_DIR_NAME: &str = "config";
const APP_FILE: &str = "app.toml";
const THEME_FILE: &str = "theme.toml";
const TR_LOCALE_REL: &str = "locales/tr.toml";
const EN_LOCALE_REL: &str = "locales/en.toml";

// Uygulamanın tüm salt okunur yapılandırma demeti / Unified read-only configuration bundle
#[derive(Debug, Clone)]
pub struct ConfigBundle {
    pub app: AppConfig,
    pub theme: ThemeConfig,
    pub locales: Locales,
}

impl ConfigBundle {
    pub fn load_embedded() -> Result<Self, AppError> {
        Self::load_with_overrides(&[])
    }

    // Önce gömülü varsayılanları yükler, ardından sırayla disk dizinlerinden geçersiz kılar
    // Loads embedded defaults first, then applies overrides from disk directories in order
    pub fn load_with_overrides(override_dirs: &[PathBuf]) -> Result<Self, AppError> {
        Ok(Self {
            app: load_section(override_dirs, APP_FILE, DEFAULT_APP_TOML, AppConfig::from_toml_str)?,
            theme: load_section(override_dirs, THEME_FILE, DEFAULT_THEME_TOML, ThemeConfig::from_toml_str)?,
            locales: Locales {
                tr: load_section(override_dirs, TR_LOCALE_REL, DEFAULT_TR_TOML, LocaleBundle::from_toml_str)?,
                en: load_section(override_dirs, EN_LOCALE_REL, DEFAULT_EN_TOML, LocaleBundle::from_toml_str)?,
            },
        })
    }

    // Yürütülebilir dosya yanı ve %APPDATA% dizinlerini otomatik tarar
    // Discovers optional overrides next to the executable and under %APPDATA%
    pub fn load_default_paths() -> Result<Self, AppError> {
        let base_app = AppConfig::from_toml_str(DEFAULT_APP_TOML)?;
        let mut dirs = Vec::new();
        if let Ok(exe_path) = env::current_exe() {
            if let Some(parent) = exe_path.parent() {
                dirs.push(parent.join(CONFIG_DIR_NAME));
            }
        }
        if let Ok(appdata) = env::var("APPDATA") {
            dirs.push(
                PathBuf::from(appdata)
                    .join(&base_app.app.app_name)
                    .join(CONFIG_DIR_NAME),
            );
        }
        Self::load_with_overrides(&dirs)
    }
}

// Geçersiz veya okunamayan geçersiz kılma dosyasını günlüğe yazıp gömülü varsayılana döner
// Logs and falls back to the embedded default when an override is unreadable or malformed
fn load_section<T>(
    override_dirs: &[PathBuf],
    relative_path: &str,
    default_content: &str,
    parse: fn(&str) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let source = read_override_or_default(override_dirs, relative_path, default_content);
    match source.and_then(|src| parse(&src)) {
        Ok(value) => Ok(value),
        Err(err) => {
            warn!(file = relative_path, error = %err, "invalid config override; using embedded default");
            parse(default_content)
        }
    }
}

fn read_override_or_default(
    override_dirs: &[PathBuf],
    relative_path: &str,
    default_content: &str,
) -> Result<String, AppError> {
    let mut selected: Option<PathBuf> = None;
    for dir in override_dirs {
        let candidate = dir.join(Path::new(relative_path));
        if candidate.is_file() {
            selected = Some(candidate);
        }
    }
    match selected {
        Some(path) => fs::read_to_string(&path).map_err(|err| {
            AppError::Config(format!("failed to read override '{}': {err}", path.display()))
        }),
        None => Ok(default_content.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_embedded_bundle_succeeds() {
        let bundle = ConfigBundle::load_embedded().unwrap();
        assert_eq!(bundle.app.app.app_name, "RustyTwinkles");
        assert!(!bundle.theme.font_family.is_empty());
        assert_eq!(bundle.locales.tr.status.backend_wmi, "WMI");
    }

    #[test]
    fn disk_override_replaces_embedded_app_config() {
        let temp_dir = env::temp_dir().join("rusty_twinkles_config_override_test");
        let _ = fs::create_dir_all(&temp_dir);
        let overridden = DEFAULT_APP_TOML.replace("flyout_width = 360", "flyout_width = 420");
        fs::write(temp_dir.join(APP_FILE), overridden).unwrap();

        let bundle = ConfigBundle::load_with_overrides(std::slice::from_ref(&temp_dir)).unwrap();
        let _ = fs::remove_dir_all(&temp_dir);

        assert_eq!(bundle.app.ui.flyout_width, 420);
    }

    #[test]
    fn malformed_override_falls_back_to_embedded_default() {
        let temp_dir = env::temp_dir().join("rusty_twinkles_config_malformed_test");
        let _ = fs::create_dir_all(&temp_dir);
        fs::write(temp_dir.join(APP_FILE), "this is = = not toml").unwrap();

        let bundle = ConfigBundle::load_with_overrides(std::slice::from_ref(&temp_dir)).unwrap();
        let _ = fs::remove_dir_all(&temp_dir);

        assert_eq!(bundle.app.app.app_name, "RustyTwinkles");
    }
}
