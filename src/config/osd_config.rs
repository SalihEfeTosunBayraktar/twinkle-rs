use serde::Deserialize;

// Tekerlek OSD'si zamanlama ve geometri ayarları / Wheel OSD timing and geometry (app.toml [osd])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct OsdConfig {
    pub idle_ms: u64,
    pub fade_ms: u64,
    pub fade_tick_ms: u32,
    pub width: f32,
    pub height: f32,
    pub corner_radius: f32,
    pub padding: f32,
    pub icon_width: f32,
    pub value_width: f32,
    pub bar_height: f32,
    pub bar_gap: f32,
    pub anchor_gap: f32,
    pub screen_margin: f32,
    // OSD GPU ile mi çizilsin (Q44) / Draw the OSD on the GPU (Q44)
    pub gpu_rendering: bool,
}

// Eski app.toml geçersiz kılmalarıyla uyumluluk için varsayılanlar (embedded app.toml ile aynı)
// Fallbacks keep older on-disk app.toml overrides loadable (mirrors the embedded app.toml)
impl Default for OsdConfig {
    fn default() -> Self {
        Self {
            idle_ms: 1200,
            fade_ms: 250,
            fade_tick_ms: 16,
            width: 232.0,
            height: 72.0,
            corner_radius: 12.0,
            padding: 16.0,
            icon_width: 26.0,
            value_width: 64.0,
            bar_height: 4.0,
            bar_gap: 10.0,
            anchor_gap: 12.0,
            screen_margin: 8.0,
            gpu_rendering: false,
        }
    }
}

impl OsdConfig {
    pub fn is_valid(&self) -> bool {
        let inner = self.width - self.padding * 2.0 - self.icon_width - self.value_width;
        self.fade_ms > 0
            && self.fade_tick_ms > 0
            && self.bar_height > 0.0
            && inner > 0.0
            && self.height > self.padding * 2.0 + self.bar_gap + self.bar_height
    }
}

// Tema tarafı OSD ölçüleri / Theme-side OSD metrics (theme.toml [osd])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct OsdThemeMetrics {
    pub value_font_size: f32,
    pub icon_size: f32,
    pub border_width: f32,
}

impl Default for OsdThemeMetrics {
    fn default() -> Self {
        Self { value_font_size: 20.0, icon_size: 18.0, border_width: 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_toml_section_is_optional() {
        assert!(OsdConfig::default().is_valid());
        let cfg: OsdConfig = toml::from_str("idle_ms = 900").unwrap();
        assert_eq!(cfg.idle_ms, 900);
        assert_eq!(cfg.fade_ms, 250);
    }

    #[test]
    fn zero_fade_is_invalid() {
        let cfg = OsdConfig { fade_ms: 0, ..OsdConfig::default() };
        assert!(!cfg.is_valid());
    }
}
