use serde::Deserialize;

// Uygulama seçici penceresi ölçüleri (DIP) ve sınırları (app.toml [app_picker])
// App picker window metrics in DIPs and limits (app.toml [app_picker])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AppPickerConfig {
    pub width: f32,
    pub height: f32,
    pub pad: f32,
    pub title_height: f32,
    pub subtitle_height: f32,
    pub search_height: f32,
    pub search_icon_width: f32,
    pub gap: f32,
    pub row_height: f32,
    pub row_pad_x: f32,
    pub checkbox_size: f32,
    pub icon_size: f32,
    pub footer_height: f32,
    pub button_width: f32,
    // "Seçilenleri ekle (n)" düğmesi daha geniş / The "Add selected (n)" button is wider
    pub wide_button_width: f32,
    pub button_height: f32,
    pub button_gap: f32,
    pub scrollbar_width: f32,
    pub scroll_step: f32,
    // Listede en çok satır / Most rows in the list
    pub max_listed: usize,
    // Simgeler arka planda bu kadarlık gruplarla gelir / Icons arrive from the background in batches of this size
    pub icon_batch: usize,
}

impl Default for AppPickerConfig {
    fn default() -> Self {
        Self {
            width: 600.0, height: 640.0, pad: 24.0, title_height: 32.0, subtitle_height: 40.0,
            search_height: 32.0, search_icon_width: 32.0, gap: 12.0, row_height: 52.0, row_pad_x: 12.0,
            checkbox_size: 20.0, icon_size: 32.0, footer_height: 80.0, button_width: 120.0, wide_button_width: 176.0,
            button_height: 32.0, button_gap: 8.0, scrollbar_width: 3.0, scroll_step: 104.0,
            max_listed: 500, icon_batch: 16,
        }
    }
}

impl AppPickerConfig {
    pub fn is_valid(&self) -> bool {
        self.width > self.pad * 2.0
            && self.height > self.footer_height + self.title_height + self.search_height
            && self.row_height >= self.icon_size.max(self.checkbox_size)
            && self.scroll_step > 0.0
            && self.max_listed > 0
            && self.icon_batch > 0
    }
}
