use serde::Deserialize;

use crate::config::settings_window_config::SettingsWindowFonts;
use crate::config::theme_config::RgbaColor;
use crate::model::AppError;

// Windows 11 Ayarlar tarzı yüzey renkleri / Windows 11 Settings-style surface colors (theme.toml [settings_window.*])
#[derive(Debug, Clone)]
pub struct SettingsPalette {
    pub background: RgbaColor,
    pub card: RgbaColor,
    pub card_border: RgbaColor,
    pub nav_hover: RgbaColor,
    pub nav_selected: RgbaColor,
    pub control: RgbaColor,
    pub control_hover: RgbaColor,
    pub control_pressed: RgbaColor,
    pub control_border: RgbaColor,
    pub control_strong: RgbaColor,
    pub text_on_accent: RgbaColor,
    pub focus_outer: RgbaColor,
    pub scrollbar: RgbaColor,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawSettingsPalette {
    background: String,
    card: String,
    card_border: String,
    nav_hover: String,
    nav_selected: String,
    control: String,
    control_hover: String,
    control_pressed: String,
    control_border: String,
    control_strong: String,
    text_on_accent: String,
    focus_outer: String,
    scrollbar: String,
}

impl SettingsPalette {
    fn try_from_raw(raw: &RawSettingsPalette) -> Result<Self, AppError> {
        let c = |v: &str| RgbaColor::from_hex(v);
        Ok(Self {
            background: c(&raw.background)?,
            card: c(&raw.card)?,
            card_border: c(&raw.card_border)?,
            nav_hover: c(&raw.nav_hover)?,
            nav_selected: c(&raw.nav_selected)?,
            control: c(&raw.control)?,
            control_hover: c(&raw.control_hover)?,
            control_pressed: c(&raw.control_pressed)?,
            control_border: c(&raw.control_border)?,
            control_strong: c(&raw.control_strong)?,
            text_on_accent: c(&raw.text_on_accent)?,
            focus_outer: c(&raw.focus_outer)?,
            scrollbar: c(&raw.scrollbar)?,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct RawSettingsWindowTheme {
    #[serde(flatten)]
    fonts: SettingsWindowFonts,
    light: RawSettingsPalette,
    dark: RawSettingsPalette,
}

// Ayarlar penceresi teması: yazı ölçüleri + açık/koyu yüzeyler / Settings window theme: fonts + light/dark surfaces
#[derive(Debug, Clone)]
pub struct SettingsWindowTheme {
    pub fonts: SettingsWindowFonts,
    pub light: SettingsPalette,
    pub dark: SettingsPalette,
}

impl SettingsWindowTheme {
    pub(crate) fn try_from_raw(raw: RawSettingsWindowTheme) -> Result<Self, AppError> {
        Ok(Self {
            light: SettingsPalette::try_from_raw(&raw.light)?,
            dark: SettingsPalette::try_from_raw(&raw.dark)?,
            fonts: raw.fonts,
        })
    }
}
