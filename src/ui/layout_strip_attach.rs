use crate::config::{PresetsConfig, UiConfig};
use crate::ui::layout::FlyoutLayout;
use crate::ui::layout_strip::build_strip;

// Film şeridini monitör satırlarının altına ekler ve paneli büyütür; ön ayar veya monitör yoksa dokunmaz
// Appends the filmstrip under the monitor rows and grows the panel; leaves the layout alone without presets or monitors
pub fn attach_strip(layout: &mut FlyoutLayout, ui: &UiConfig, cfg: &PresetsConfig, count: usize, scroll: f32) {
    if layout.monitor_rows.is_empty() {
        return;
    }
    let pad = ui.flyout_padding as f32;
    let top = layout.height - pad + cfg.strip_top_gap;
    let width = (layout.width - pad * 2.0).max(cfg.tile_width);
    layout.strip = build_strip(cfg, pad, top, width, count, scroll);
    if let Some(strip) = &layout.strip {
        layout.height = strip.viewport.bottom + pad;
    }
}
