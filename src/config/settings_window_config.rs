use serde::Deserialize;

// Ayarlar penceresi geometrisi ve davranışı (DIP) / Settings window geometry and behavior in DIPs (app.toml [settings_window])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SettingsWindowConfig {
    pub default_width: f32,
    pub default_height: f32,
    pub min_width: f32,
    pub min_height: f32,
    pub mica: bool,
    // GPU hedefi; Mica'nın saydam yüzeyi için açık, pencere kapanınca serbest kalır / GPU target; on for the Mica surface, freed when the window closes
    pub gpu_rendering: bool,
    pub nav_width: f32,
    pub nav_compact_width: f32,
    pub nav_compact_below: f32,
    pub nav_pad: f32,
    pub nav_item_height: f32,
    pub nav_item_gap: f32,
    pub content_pad_x: f32,
    pub content_max_width: f32,
    pub header_height: f32,
    pub content_bottom_pad: f32,
    pub card_height: f32,
    pub card_gap: f32,
    pub card_pad_x: f32,
    pub card_icon_column: f32,
    pub card_min_text_width: f32,
    pub section_height: f32,
    pub section_gap: f32,
    pub control_height: f32,
    pub control_gap: f32,
    pub toggle_width: f32,
    pub toggle_height: f32,
    pub toggle_label_width: f32,
    pub segment_width: f32,
    pub slider_width: f32,
    pub time_input_width: f32,
    pub brightness_input_width: f32,
    pub button_width: f32,
    // Uzun etiketli düğme genişliği: karakter başına + dolgu / Long-label button width: per character plus padding
    pub button_char_width: f32,
    pub button_pad: f32,
    pub coord_input_width: f32,
    pub icon_button_size: f32,
    pub dropdown_width: f32,
    pub empty_height: f32,
    // Ön ayar sayfası: ad kutusu, simge/renk seçici ölçüleri / Presets page: name box and icon/color picker metrics
    pub name_input_width: f32,
    pub picker_tile_size: f32,
    pub picker_icon_size: f32,
    pub picker_gap: f32,
    // Daraltılmış seçicide görünen satır sayısı ve "daha fazla" düğmesinin yüksekliği / Rows shown by a collapsed picker and the height of its show more button
    pub picker_collapsed_rows: usize,
    pub picker_toggle_height: f32,
    pub swatch_size: f32,
    pub corner_radius: f32,
    pub scroll_step: f32,
}

// Eski app.toml geçersiz kılmalarıyla uyumluluk için varsayılanlar (embedded app.toml ile aynı)
// Fallbacks keep older on-disk app.toml overrides loadable (mirrors the embedded app.toml)
impl Default for SettingsWindowConfig {
    fn default() -> Self {
        Self {
            default_width: 980.0, default_height: 700.0, min_width: 640.0, min_height: 480.0,
            mica: true, gpu_rendering: true, nav_width: 280.0, nav_compact_width: 56.0, nav_compact_below: 860.0,
            nav_pad: 8.0, nav_item_height: 36.0, nav_item_gap: 4.0, content_pad_x: 32.0,
            content_max_width: 1000.0, header_height: 68.0, content_bottom_pad: 32.0,
            card_height: 68.0, card_gap: 4.0, card_pad_x: 16.0, card_icon_column: 40.0,
            card_min_text_width: 200.0, section_height: 32.0, section_gap: 20.0,
            control_height: 32.0, control_gap: 8.0, toggle_width: 40.0, toggle_height: 20.0,
            toggle_label_width: 44.0, segment_width: 96.0, slider_width: 200.0,
            time_input_width: 88.0, brightness_input_width: 72.0, button_width: 96.0, button_char_width: 7.0, button_pad: 28.0, coord_input_width: 112.0,
            icon_button_size: 32.0, dropdown_width: 224.0, empty_height: 200.0, name_input_width: 200.0, picker_tile_size: 40.0,
            picker_icon_size: 20.0, picker_gap: 6.0, picker_collapsed_rows: 2, picker_toggle_height: 32.0, swatch_size: 28.0, corner_radius: 4.0, scroll_step: 64.0,
        }
    }
}

impl SettingsWindowConfig {
    pub fn is_valid(&self) -> bool {
        self.min_width > self.nav_compact_width
            && self.min_height > self.header_height
            && self.default_width >= self.min_width
            && self.default_height >= self.min_height
            && self.nav_compact_width < self.nav_width
            && self.card_height >= self.control_height
            && self.scroll_step > 0.0
            && self.picker_tile_size > self.picker_icon_size
            && self.picker_collapsed_rows > 0
    }
}

// Tema tarafı yazı tipi ölçüleri / Theme-side font metrics (theme.toml [settings_window])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SettingsWindowFonts {
    pub page_title_size: f32,
    pub section_size: f32,
    pub body_size: f32,
    pub caption_size: f32,
    pub nav_icon_size: f32,
    pub card_icon_size: f32,
    pub control_icon_size: f32,
    pub empty_icon_size: f32,
    pub empty_title_size: f32,
    // Uygulama seçici penceresinin başlığı / Title of the app picker window
    pub picker_title_size: f32,
}

impl Default for SettingsWindowFonts {
    fn default() -> Self {
        Self {
            page_title_size: 28.0, section_size: 14.0, body_size: 14.0, caption_size: 12.0,
            nav_icon_size: 16.0, card_icon_size: 20.0, control_icon_size: 16.0,
            empty_icon_size: 40.0, empty_title_size: 20.0, picker_title_size: 20.0,
        }
    }
}
