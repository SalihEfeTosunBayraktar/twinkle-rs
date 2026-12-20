use crate::config::SettingsWindowConfig;
use crate::ui::geometry::RectF;
use crate::ui::settings_window::layout_cards::{control_width, CardLayout, ControlLayout};
use crate::ui::settings_window::page::{ControlKind, ControlSpec};

// Izgara kartı iç ölçüleri (DIP) / Grid card inner metrics in DIPs
const TITLE_H: f32 = 22.0;
const TITLE_GAP: f32 = 8.0;
const PAD_Y: f32 = 12.0;
const TOGGLE_GAP: f32 = 8.0;
// Daha fazla/az düğmesinin ok sütunu genişliği / Width of the chevron column in the show more/less button
pub const TOGGLE_CHEVRON_W: f32 = 28.0;

// Izgara içeriği: karolar ve (varsa) son karo olan "daha fazla/az" düğmesi
// Grid content: the tiles and, when collapsible, the show more/less button as the last tile
pub type GridContent<'a> = (&'a [ControlSpec], Option<bool>);

// Karolar soldan sağa dizilir, kart genişliğine sığmayınca alt satıra sarılır. Daraltılmışsa ilk satırlar
// görünür; seçili karo dışarıda kalırsa son yuvayı alır. Gizli karoların dikdörtgeni boştur (odak/tıklama almaz)
// Tiles flow left to right and wrap when the card width is used up. When collapsed only the first rows show;
// a selected tile beyond them takes the last slot. Hidden tiles get an empty rect (no focus, no hit)
pub fn layout_grid(cfg: &SettingsWindowConfig, left: f32, top: f32, width: f32, (all, collapsed): GridContent<'_>) -> CardLayout {
    let (size, gap) = (cfg.picker_tile_size, cfg.picker_gap);
    let inner = (width - cfg.card_pad_x * 2.0).max(size);
    let per_row = (((inner + gap) / (size + gap)).floor() as usize).max(1);
    let (tiles, toggle) = if collapsed.is_some() { all.split_at(all.len().saturating_sub(1)) } else { (all, &all[..0]) };
    let limit = cfg.picker_collapsed_rows * per_row;
    let overflow = tiles.len() > limit;
    let hide = overflow && collapsed == Some(true);
    let slots = slot_of(tiles, if hide { limit } else { tiles.len() });
    let rows = slots.iter().flatten().map(|s| s / per_row + 1).max().unwrap_or(1);
    let tiles_top = top + PAD_Y + TITLE_H + TITLE_GAP;
    let at = |slot: usize| (left + cfg.card_pad_x + (slot % per_row) as f32 * (size + gap), tiles_top + (slot / per_row) as f32 * (size + gap));
    let mut controls: Vec<ControlLayout> = tiles.iter().zip(&slots).map(|(t, slot)| {
        let rect = slot.map_or(RectF::from_xywh(0.0, 0.0, 0.0, 0.0), |s| RectF::from_xywh(at(s).0, at(s).1, size, size));
        ControlLayout { id: t.id, rect, parts: vec![rect] }
    }).collect();
    let grid_bottom = tiles_top + rows as f32 * size + (rows - 1) as f32 * gap;
    let mut height = grid_bottom + PAD_Y - top;
    if let Some(spec) = toggle.first() {
        let rect = if overflow { toggle_rect(cfg, spec, (left, width), grid_bottom + TOGGLE_GAP) } else { RectF::from_xywh(0.0, 0.0, 0.0, 0.0) };
        if overflow {
            height += TOGGLE_GAP + cfg.picker_toggle_height;
        }
        controls.push(ControlLayout { id: spec.id, rect, parts: vec![rect] });
    }
    let title = RectF::from_xywh(left + cfg.card_pad_x, top + PAD_Y, inner, TITLE_H);
    CardLayout { rect: RectF::from_xywh(left, top, width, height), glyph: None, title, desc: RectF::from_xywh(title.left, title.bottom, inner, 0.0), controls }
}

// Karo -> yuva eşlemesi; `shown` kadar yuva vardır, seçili karo dışarıda kalırsa son yuvayı alır
// Tile -> slot map with `shown` slots; a selected tile beyond them takes the last slot
fn slot_of(tiles: &[ControlSpec], shown: usize) -> Vec<Option<usize>> {
    let selected = tiles.iter().position(|t| matches!(t.kind, ControlKind::Tile { selected: true, .. }));
    let swapped = selected.filter(|s| *s >= shown && shown > 0);
    (0..tiles.len())
        .map(|i| match swapped {
            Some(s) if i == s => Some(shown - 1),
            Some(_) if i == shown - 1 => None,
            _ => (i < shown).then_some(i),
        })
        .collect()
}

// Alt satırdaki ortalanmış düğme / The centered button on the footer row
fn toggle_rect(cfg: &SettingsWindowConfig, spec: &ControlSpec, (left, width): (f32, f32), top: f32) -> RectF {
    let w = control_width(cfg, &spec.kind) + TOGGLE_CHEVRON_W;
    RectF::from_xywh(left + (width - w) * 0.5, top, w, cfg.picker_toggle_height)
}
