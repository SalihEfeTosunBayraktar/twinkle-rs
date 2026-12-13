pub mod app_config;
pub mod i18n;
pub mod theme_config;

#[cfg(test)]
mod theme_config_tests;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub use app_config::{AppConfig, AppMetaConfig, BrightnessConfig, TimingConfig, UiConfig};
pub use i18n::{
    AppStrings, FlyoutStrings, LocaleBundle, Locales, SettingsStrings, StatusStrings, TrayStrings,
};
pub use theme_config::{FontSizes, RgbaColor, SliderMetrics, ThemeConfig, ThemePalette};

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
        let app_src = read_override_or_default(override_dirs, APP_FILE, DEFAULT_APP_TOML)?;
        let theme_src = read_override_or_default(override_dirs, THEME_FILE, DEFAULT_THEME_TOML)?;
        let tr_src = read_override_or_default(override_dirs, TR_LOCALE_REL, DEFAULT_TR_TOML)?;
        let en_src = read_override_or_default(override_dirs, EN_LOCALE_REL, DEFAULT_EN_TOML)?;

        Ok(Self {
            app: AppConfig::from_toml_str(&app_src)?,
            theme: ThemeConfig::from_toml_str(&theme_src)?,
            locales: Locales {
                tr: LocaleBundle::from_toml_str(&tr_src)?,
                en: LocaleBundle::from_toml_str(&en_src)?,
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
        assert_eq!(bundle.app.app.app_name, "twinkle-rs");
        assert!(!bundle.theme.font_family.is_empty());
        assert_eq!(bundle.locales.tr.status.backend_wmi, "WMI");
    }

    #[test]
    fn disk_override_replaces_embedded_app_config() {
        let temp_dir = env::temp_dir().join("twinkle_rs_config_override_test");
        let _ = fs::create_dir_all(&temp_dir);
        let overridden = DEFAULT_APP_TOML.replace("flyout_width = 360", "flyout_width = 420");
        fs::write(temp_dir.join(APP_FILE), overridden).unwrap();

        let bundle = ConfigBundle::load_with_overrides(std::slice::from_ref(&temp_dir)).unwrap();
        let _ = fs::remove_dir_all(&temp_dir);

        assert_eq!(bundle.app.ui.flyout_width, 420);
    }
}
