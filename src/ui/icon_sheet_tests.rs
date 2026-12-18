use std::path::Path;

use crate::config::ConfigBundle;
use crate::ui::d2d_helpers::{create_brush, draw_text, to_d2d_color, TextFormats};
use crate::ui::geometry::RectF;
use crate::ui::path_geometry::fill_icon;
use crate::ui::preset_icons::icon_keys;
use crate::ui::test_render::{render_offscreen, write_png};

const COLUMNS: usize = 10;
const CELL: (f32, f32) = (84.0, 76.0);
const ICON: f32 = 36.0;

// ICON_SHEET_DIR ayarlıysa tüm simgelerin tam görünümünü gerçek D2D ile PNG olarak yazar
// Writes a contact sheet of every icon, drawn with the real D2D path code, when ICON_SHEET_DIR is set
#[test]
fn write_icon_sheet_when_requested() {
    let Ok(dir) = std::env::var("ICON_SHEET_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let keys: Vec<_> = icon_keys().collect();
    let rows = keys.len().div_ceil(COLUMNS);
    let size = (CELL.0 * COLUMNS as f32, CELL.1 * rows as f32);
    for (mode, palette) in [("dark", &bundle.theme.dark), ("light", &bundle.theme.light)] {
        let px = render_offscreen(size, |rt, dwrite| {
            unsafe { rt.Clear(Some(&to_d2d_color(palette.surface))) };
            let formats = TextFormats::new(dwrite, &bundle.theme).unwrap();
            let (ink, dim) = (create_brush(rt, palette.text_primary).unwrap(), create_brush(rt, palette.text_secondary).unwrap());
            for (i, key) in keys.iter().enumerate() {
                let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
                let cell = RectF::from_xywh(col * CELL.0, row * CELL.1, CELL.0, CELL.1);
                let icon = RectF::from_xywh(cell.center_x() - ICON * 0.5, cell.top + 8.0, ICON, ICON);
                fill_icon(rt, key, icon, &ink);
                let label = RectF::from_xywh(cell.left, cell.top + 8.0 + ICON + 4.0, cell.width(), 18.0);
                draw_text(rt, key, &formats.caption_center, label, &dim);
            }
        });
        write_png(&Path::new(&dir).join(format!("q27-icons-sheet-{mode}.png")), &px);
    }
}
