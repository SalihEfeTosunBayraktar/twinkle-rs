use crate::config::SettingsWindowConfig;
use crate::ui::geometry::RectF;
use crate::ui::settings_window::layout_cards::{CardLayout, ControlLayout};
use crate::ui::settings_window::page::ControlSpec;

// Izgara kartı iç ölçüleri (DIP) / Grid card inner metrics in DIPs
const TITLE_H: f32 = 22.0;
const TITLE_GAP: f32 = 8.0;
const PAD_Y: f32 = 12.0;

// Karolar soldan sağa dizilir, kart genişliğine sığmayınca alt satıra sarılır
// Tiles flow left to right and wrap to the next row when the card width is used up
pub fn layout_grid(cfg: &SettingsWindowConfig, left: f32, top: f32, width: f32, tiles: &[ControlSpec]) -> CardLayout {
    let (size, gap) = (cfg.picker_tile_size, cfg.picker_gap);
    let inner = (width - cfg.card_pad_x * 2.0).max(size);
    let per_row = (((inner + gap) / (size + gap)).floor() as usize).max(1);
    let rows = tiles.len().div_ceil(per_row).max(1);
    let tiles_top = top + PAD_Y + TITLE_H + TITLE_GAP;
    let controls = tiles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (col, row) = ((i % per_row) as f32, (i / per_row) as f32);
            let rect = RectF::from_xywh(left + cfg.card_pad_x + col * (size + gap), tiles_top + row * (size + gap), size, size);
            ControlLayout { id: t.id, rect, parts: vec![rect] }
        })
        .collect();
    let height = PAD_Y * 2.0 + TITLE_H + TITLE_GAP + rows as f32 * size + (rows - 1) as f32 * gap;
    let title = RectF::from_xywh(left + cfg.card_pad_x, top + PAD_Y, inner, TITLE_H);
    CardLayout { rect: RectF::from_xywh(left, top, width, height), glyph: None, title, desc: RectF::from_xywh(title.left, title.bottom, inner, 0.0), controls }
}
