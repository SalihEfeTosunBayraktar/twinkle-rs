use serde::Deserialize;

use crate::model::{AppError, Language};

// Uygulama başlığı metinleri / Application header strings
#[derive(Debug, Clone, Deserialize)]
pub struct AppStrings {
    pub title: String,
}

// Sistem tepsisi menü metinleri / System tray context menu strings
#[derive(Debug, Clone, Deserialize)]
pub struct TrayStrings {
    pub open_panel: String,
    pub refresh_monitors: String,
    pub link_displays: String,
    pub unlink_displays: String,
    pub settings: String,
    pub exit: String,
}

// Açılır panel kontrollerinin metinleri / Flyout panel control strings
#[derive(Debug, Clone, Deserialize)]
pub struct FlyoutStrings {
    pub link_label: String,
    pub unlink_label: String,
    #[serde(default)]
    pub link_tooltip: String,
    #[serde(default)]
    pub unlink_tooltip: String,
    pub all_displays: String,
    pub refresh_tooltip: String,
    pub settings_tooltip: String,
    pub back_tooltip: String,
    pub percent_suffix: String,
    pub contrast_label: String,
}

// Ayarlar görünümü metinleri / Settings view strings
#[derive(Debug, Clone, Deserialize)]
pub struct SettingsStrings {
    pub title: String,
    pub autostart_label: String,
    pub autostart_description: String,
    pub theme_label: String,
    pub theme_system: String,
    pub theme_light: String,
    pub theme_dark: String,
    pub language_label: String,
    pub language_tr: String,
    pub language_en: String,
    pub schedules_title: String,
    pub schedule_add: String,
    pub schedule_remove: String,
    pub schedule_time: String,
    pub schedule_brightness: String,
    pub schedule_empty: String,
}

// Yükleme, boş, hata ve arka uç durum metinleri / Loading, empty, error, and backend status strings
#[derive(Debug, Clone, Deserialize)]
pub struct StatusStrings {
    pub loading: String,
    pub empty_monitors: String,
    pub error_prefix: String,
    pub monitor_online: String,
    pub monitor_recovering: String,
    pub monitor_offline: String,
    pub backend_wmi: String,
    pub backend_ddcci: String,
    pub internal_display: String,
    pub unknown_display: String,
    pub error_config: String,
    pub error_discovery: String,
    pub error_brightness_read: String,
    pub error_brightness_write: String,
    pub error_invalid_brightness: String,
    pub error_registry: String,
    pub error_storage: String,
    pub error_ui: String,
}

// Tek bir dil için tam metin paketi / Complete localized string bundle for one language
#[derive(Debug, Clone, Deserialize)]
pub struct LocaleBundle {
    pub app: AppStrings,
    pub tray: TrayStrings,
    pub flyout: FlyoutStrings,
    pub settings: SettingsStrings,
    pub status: StatusStrings,
}

impl LocaleBundle {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let bundle: Self = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse locale file: {err}")))?;
        if bundle.app.title.trim().is_empty() || bundle.tray.exit.trim().is_empty() {
            return Err(AppError::Config(
                "locale bundle contains empty required strings".to_string(),
            ));
        }
        Ok(bundle)
    }
}

// Çalışma zamanında dil geçişi için tüm desteklenen paketler / All loaded locale bundles for instant switching
#[derive(Debug, Clone)]
pub struct Locales {
    pub tr: LocaleBundle,
    pub en: LocaleBundle,
}

impl Locales {
    pub fn for_language(&self, language: Language) -> &LocaleBundle {
        match language {
            Language::Tr => &self.tr,
            Language::En => &self.en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMBEDDED_TR: &str = include_str!("../../config/locales/tr.toml");
    const EMBEDDED_EN: &str = include_str!("../../config/locales/en.toml");

    #[test]
    fn embedded_locales_load_for_both_languages() {
        let locales = Locales {
            tr: LocaleBundle::from_toml_str(EMBEDDED_TR).unwrap(),
            en: LocaleBundle::from_toml_str(EMBEDDED_EN).unwrap(),
        };
        assert_eq!(locales.for_language(Language::Tr).settings.title, "Ayarlar");
        assert_eq!(locales.for_language(Language::En).settings.title, "Settings");
    }
}
