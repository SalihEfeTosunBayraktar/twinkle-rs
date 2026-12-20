use serde::Deserialize;

use crate::config::theme_config::RgbaColor;
use crate::model::AppError;

// Ön ayar sınırları ve film şeridi/seçici ölçüleri (DIP) / Preset limits and strip/picker metrics in DIPs (app.toml [presets])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PresetsConfig {
    pub max_presets: usize,
    pub max_name_len: usize,
    pub strip_top_gap: f32,
    pub tile_width: f32,
    pub tile_height: f32,
    pub tile_gap: f32,
    pub tile_radius: f32,
    pub tile_icon_size: f32,
    pub tile_label_height: f32,
    pub scroll_step: f32,
    pub fade_width: f32,
    pub drag_threshold: f32,
    // Renk anahtarları seçici sırasıdır ve yeni ön ayarlar sırayla alır / Color keys set the picker order; new presets take them in turn
    pub color_keys: Vec<String>,
    pub default_icon: String,
}

// Eski app.toml geçersiz kılmalarıyla uyumluluk için varsayılanlar (embedded app.toml ile aynı)
// Fallbacks keep older on-disk app.toml overrides loadable (mirrors the embedded app.toml)
impl Default for PresetsConfig {
    fn default() -> Self {
        Self {
            max_presets: 24, max_name_len: 24, strip_top_gap: 4.0, tile_width: 72.0, tile_height: 62.0,
            tile_gap: 8.0, tile_radius: 10.0, tile_icon_size: 22.0, tile_label_height: 18.0, scroll_step: 80.0,
            fade_width: 28.0, drag_threshold: 4.0, default_icon: "sun".to_string(),
            color_keys: ["sage", "sky", "lavender", "amber", "rose", "teal", "coral", "indigo", "moss", "sand", "slate", "mauve",
                "mint", "cyan", "cobalt", "orchid", "plum", "blush", "peach", "olive", "khaki", "clay", "stone", "steel"]
                .map(String::from).to_vec(),
        }
    }
}

impl PresetsConfig {
    pub fn is_valid(&self) -> bool {
        self.max_presets > 0
            && self.max_name_len > 0
            && self.tile_width > 0.0
            && self.tile_height > self.tile_icon_size + self.tile_label_height
            && self.scroll_step > 0.0
            && !self.color_keys.is_empty()
    }
}

// Tek bir ön ayar rengi: açık ve koyu temada ayrı ton / One preset color with a tone per theme
#[derive(Debug, Clone, PartialEq)]
pub struct PresetSwatch {
    pub key: String,
    pub light: RgbaColor,
    pub dark: RgbaColor,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RawSwatch {
    key: String,
    light: String,
    dark: String,
}

// Tema tarafı: sakin renk paleti ve karo tonlaması (theme.toml [presets])
// Theme side: calm color palette and tile tinting (theme.toml [presets])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub(crate) struct RawPresetsTheme {
    tint_alpha: f32,
    tint_hover_alpha: f32,
    border_alpha: f32,
    palette: Vec<RawSwatch>,
}

impl Default for RawPresetsTheme {
    fn default() -> Self {
        Self { tint_alpha: 0.16, tint_hover_alpha: 0.26, border_alpha: 0.38, palette: Vec::new() }
    }
}

#[derive(Debug, Clone)]
pub struct PresetsTheme {
    pub tint_alpha: f32,
    pub tint_hover_alpha: f32,
    pub border_alpha: f32,
    pub palette: Vec<PresetSwatch>,
}

impl PresetsTheme {
    pub(crate) fn try_from_raw(raw: RawPresetsTheme) -> Result<Self, AppError> {
        let palette = raw
            .palette
            .iter()
            .map(|s| {
                Ok(PresetSwatch {
                    key: s.key.clone(),
                    light: RgbaColor::from_hex(&s.light)?,
                    dark: RgbaColor::from_hex(&s.dark)?,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        Ok(Self { tint_alpha: raw.tint_alpha, tint_hover_alpha: raw.tint_hover_alpha, border_alpha: raw.border_alpha, palette })
    }

    // Anahtara göre renk; bilinmeyen anahtarda ilk renk, palet boşsa None
    // Swatch by key; unknown keys fall back to the first swatch, None when the palette is empty
    // Renk anahtarının tema tonu (açık/koyu); palet boşsa None / Theme tone of a color key (light or dark); None when the palette is empty
    pub fn tone(&self, key: &str, dark: bool) -> Option<crate::config::RgbaColor> {
        self.swatch(key).map(|s| if dark { s.dark } else { s.light })
    }

    pub fn swatch(&self, key: &str) -> Option<&PresetSwatch> {
        self.palette.iter().find(|s| s.key == key).or_else(|| self.palette.first())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_section_is_optional() {
        assert!(PresetsConfig::default().is_valid());
        let cfg: PresetsConfig = toml::from_str("max_presets = 3").unwrap();
        assert_eq!((cfg.max_presets, cfg.max_name_len), (3, 24));
    }

    #[test]
    fn unknown_swatch_key_falls_back_to_the_first_one() {
        let raw: RawPresetsTheme = toml::from_str(
            "[[palette]]\nkey = \"a\"\nlight = \"#112233\"\ndark = \"#445566\"\n[[palette]]\nkey = \"b\"\nlight = \"#000000\"\ndark = \"#ffffff\"\n",
        )
        .unwrap();
        let theme = PresetsTheme::try_from_raw(raw).unwrap();
        assert_eq!(theme.swatch("b").unwrap().key, "b");
        assert_eq!(theme.swatch("zzz").unwrap().key, "a");
    }
}
