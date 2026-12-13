use crate::config::theme_config::{RgbaColor, ThemeConfig};

const EMBEDDED_THEME_TOML: &str = include_str!("../../config/theme.toml");

#[test]
fn hex_color_parses_rgb_and_rgba_accurately() {
    let opaque = RgbaColor::from_hex("#0067C0").unwrap();
    assert_eq!(opaque.to_u8_tuple(), (0, 103, 192, 255));

    let translucent = RgbaColor::from_hex("#202020EE").unwrap();
    assert_eq!(translucent.to_u8_tuple(), (32, 32, 32, 238));
}

#[test]
fn hex_color_rejects_malformed_inputs() {
    assert!(RgbaColor::from_hex("#FFF").is_err());
    assert!(RgbaColor::from_hex("#ZZZZZZ").is_err());
    assert!(RgbaColor::from_hex("ağğb").is_err());
    assert!(RgbaColor::from_hex("").is_err());
}

#[test]
fn embedded_theme_config_loads_both_palettes_and_icon_fallback() {
    let theme = ThemeConfig::from_toml_str(EMBEDDED_THEME_TOML).unwrap();
    assert_eq!(theme.font_family, "Segoe UI Variable");
    assert_eq!(theme.icon_font_family, "Segoe Fluent Icons");
    assert_eq!(theme.icon_font_fallback, "Segoe MDL2 Assets");
    assert_eq!(theme.icon_size, 15.0);
    assert_eq!(theme.dark.text_primary.to_u8_tuple(), (255, 255, 255, 255));

    // Eski theme.toml dosyasında icon_font_fallback yoksa varsayılan Windows 10 yazı tipi gelmeli
    // Omitting icon_font_fallback in custom theme.toml falls back to Segoe MDL2 Assets via serde
    let without_fallback = EMBEDDED_THEME_TOML.replace("icon_font_fallback = \"Segoe MDL2 Assets\"\n", "");
    let parsed = ThemeConfig::from_toml_str(&without_fallback).unwrap();
    assert_eq!(parsed.icon_font_fallback, "Segoe MDL2 Assets");
}
