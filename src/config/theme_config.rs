use serde::Deserialize;

use crate::config::osd_config::OsdThemeMetrics;
use crate::config::presets_config::{PresetsTheme, RawPresetsTheme};
use crate::config::settings_window_theme::{RawSettingsWindowTheme, SettingsWindowTheme};
use crate::model::AppError;

// Hex renk çözümleme sabitleri / Hex color parsing constants
const HEX_RGB_LEN: usize = 6;
const HEX_RGBA_LEN: usize = 8;
const CHANNEL_MAX_F32: f32 = 255.0;

// Direct2D ile doğrudan uyumlu normalize RGBA renk / Normalized RGBA color for Direct2D
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub fn from_hex(raw: &str) -> Result<Self, AppError> {
        let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
        if !hex.is_ascii() || (hex.len() != HEX_RGB_LEN && hex.len() != HEX_RGBA_LEN) {
            return Err(AppError::Config(format!("invalid hex color '{raw}'")));
        }
        let r = parse_hex_byte(&hex[0..2], raw)?;
        let g = parse_hex_byte(&hex[2..4], raw)?;
        let b = parse_hex_byte(&hex[4..6], raw)?;
        let a = if hex.len() == HEX_RGBA_LEN {
            parse_hex_byte(&hex[6..8], raw)?
        } else {
            u8::MAX
        };
        Ok(Self {
            r: f32::from(r) / CHANNEL_MAX_F32,
            g: f32::from(g) / CHANNEL_MAX_F32,
            b: f32::from(b) / CHANNEL_MAX_F32,
            a: f32::from(a) / CHANNEL_MAX_F32,
        })
    }

    pub fn to_u8_tuple(self) -> (u8, u8, u8, u8) {
        (
            (self.r * CHANNEL_MAX_F32).round() as u8,
            (self.g * CHANNEL_MAX_F32).round() as u8,
            (self.b * CHANNEL_MAX_F32).round() as u8,
            (self.a * CHANNEL_MAX_F32).round() as u8,
        )
    }
}

fn parse_hex_byte(slice: &str, original: &str) -> Result<u8, AppError> {
    u8::from_str_radix(slice, 16)
        .map_err(|_| AppError::Config(format!("invalid hex byte in color '{original}'")))
}

// Tipografi ölçekleri / Typography scale tokens
#[derive(Debug, Clone, Deserialize)]
pub struct FontSizes {
    pub title: f32,
    pub body: f32,
    pub caption: f32,
}

// Kaydırıcı çizim ölçüleri / Slider rendering metrics
#[derive(Debug, Clone, Deserialize)]
pub struct SliderMetrics {
    pub track_height: f32,
    pub thumb_radius: f32,
    pub thumb_inner_radius: f32,
}

#[derive(Debug, Deserialize)]
struct RawPalette {
    surface: String,
    surface_elevated: String,
    border: String,
    text_primary: String,
    text_secondary: String,
    accent: String,
    accent_hover: String,
    slider_track: String,
    slider_fill: String,
    thumb_fill: String,
    status_online: String,
    status_recovering: String,
    status_offline: String,
    focus_ring: String,
}

// Varsayılan simge yazı tipi sabitleri / Default icon font constants
const DEFAULT_ICON_FONT_FAMILY: &str = "Segoe Fluent Icons";
const DEFAULT_ICON_FONT_FALLBACK: &str = "Segoe MDL2 Assets";
const DEFAULT_ICON_SIZE: f32 = 15.0;

fn default_icon_font_family() -> String {
    DEFAULT_ICON_FONT_FAMILY.to_string()
}

fn default_icon_font_fallback() -> String {
    DEFAULT_ICON_FONT_FALLBACK.to_string()
}

fn default_icon_size() -> f32 {
    DEFAULT_ICON_SIZE
}

#[derive(Debug, Deserialize)]
struct RawThemeConfig {
    font_family: String,
    #[serde(default = "default_icon_font_family")]
    icon_font_family: String,
    #[serde(default = "default_icon_font_fallback")]
    icon_font_fallback: String,
    #[serde(default = "default_icon_size")]
    icon_size: f32,
    font_sizes: FontSizes,
    slider: SliderMetrics,
    #[serde(default)]
    osd: OsdThemeMetrics,
    settings_window: RawSettingsWindowTheme,
    #[serde(default)]
    presets: RawPresetsTheme,
    light: RawPalette,
    dark: RawPalette,
}

// Çözümlenmiş tema renk paleti / Resolved theme color palette
#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub surface: RgbaColor,
    pub surface_elevated: RgbaColor,
    pub border: RgbaColor,
    pub text_primary: RgbaColor,
    pub text_secondary: RgbaColor,
    pub accent: RgbaColor,
    pub accent_hover: RgbaColor,
    pub slider_track: RgbaColor,
    pub slider_fill: RgbaColor,
    pub thumb_fill: RgbaColor,
    pub status_online: RgbaColor,
    pub status_recovering: RgbaColor,
    pub status_offline: RgbaColor,
    pub focus_ring: RgbaColor,
}

impl ThemePalette {
    fn try_from_raw(raw: &RawPalette) -> Result<Self, AppError> {
        Ok(Self {
            surface: RgbaColor::from_hex(&raw.surface)?,
            surface_elevated: RgbaColor::from_hex(&raw.surface_elevated)?,
            border: RgbaColor::from_hex(&raw.border)?,
            text_primary: RgbaColor::from_hex(&raw.text_primary)?,
            text_secondary: RgbaColor::from_hex(&raw.text_secondary)?,
            accent: RgbaColor::from_hex(&raw.accent)?,
            accent_hover: RgbaColor::from_hex(&raw.accent_hover)?,
            slider_track: RgbaColor::from_hex(&raw.slider_track)?,
            slider_fill: RgbaColor::from_hex(&raw.slider_fill)?,
            thumb_fill: RgbaColor::from_hex(&raw.thumb_fill)?,
            status_online: RgbaColor::from_hex(&raw.status_online)?,
            status_recovering: RgbaColor::from_hex(&raw.status_recovering)?,
            status_offline: RgbaColor::from_hex(&raw.status_offline)?,
            focus_ring: RgbaColor::from_hex(&raw.focus_ring)?,
        })
    }
}

// Açık ve koyu paletleri barındıran tema yapılandırması / Theme config holding light and dark palettes
#[derive(Debug, Clone)]
pub struct ThemeConfig {
    pub font_family: String,
    pub icon_font_family: String,
    pub icon_font_fallback: String,
    pub icon_size: f32,
    pub font_sizes: FontSizes,
    pub slider: SliderMetrics,
    pub osd: OsdThemeMetrics,
    pub settings_window: SettingsWindowTheme,
    pub presets: PresetsTheme,
    pub light: ThemePalette,
    pub dark: ThemePalette,
}

impl ThemeConfig {
    pub fn from_toml_str(source: &str) -> Result<Self, AppError> {
        let raw: RawThemeConfig = toml::from_str(source)
            .map_err(|err| AppError::Config(format!("failed to parse theme.toml: {err}")))?;
        if raw.font_family.trim().is_empty()
            || raw.icon_font_family.trim().is_empty()
            || raw.icon_font_fallback.trim().is_empty()
            || raw.icon_size <= 0.0
            || raw.font_sizes.title <= 0.0
            || raw.font_sizes.body <= 0.0
            || raw.slider.track_height <= 0.0
        {
            return Err(AppError::Config(
                "invalid font or slider metrics in theme.toml".to_string(),
            ));
        }
        Ok(Self {
            font_family: raw.font_family,
            icon_font_family: raw.icon_font_family,
            icon_font_fallback: raw.icon_font_fallback,
            icon_size: raw.icon_size,
            font_sizes: raw.font_sizes,
            slider: raw.slider,
            osd: raw.osd,
            settings_window: SettingsWindowTheme::try_from_raw(raw.settings_window)?,
            presets: PresetsTheme::try_from_raw(raw.presets)?,
            light: ThemePalette::try_from_raw(&raw.light)?,
            dark: ThemePalette::try_from_raw(&raw.dark)?,
        })
    }
}
