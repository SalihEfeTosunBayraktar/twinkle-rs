use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};

use crate::model::PickEntry;
use crate::ui::app_picker::icon_cache::IconCache;
use crate::ui::app_picker::render::{focus_ring, inset, PickerRenderCtx};
use crate::ui::app_picker::state::{PickerFocus, PickerHit};
use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_rounded_rect, to_d2d_rect};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;

const GLYPH_CHECK: &str = "\u{E73E}";
const GLYPH_APP: &str = "\u{E737}";
// Satır içi boşluklar ve metin satırı yükseklikleri (DIP) / Row insets and text line heights (DIPs)
const ROW_INSET: f32 = 4.0;
const NAME_H: f32 = 20.0;
const PATH_H: f32 = 18.0;
const SCROLLBAR_INSET: f32 = 4.0;
const SCROLLBAR_MIN: f32 = 24.0;

// Liste kabı, satırlar, boş/yükleniyor metni ve ince kaydırma çubuğu / List container, rows, empty/loading text and the thin scrollbar
pub(super) fn draw_list(ctx: &PickerRenderCtx<'_>, icons: &mut IconCache) {
    let (l, b, st) = (ctx.layout, ctx.brushes, ctx.state);
    fill_rounded_rect(ctx.rt, l.list, ctx.radius, &b.card);
    draw_rounded_rect(ctx.rt, inset(l.list, 0.5), ctx.radius, 1.0, &b.card_border);
    let rows = st.visible();
    let message = if st.loading { Some(&ctx.strings.loading) } else if rows.is_empty() && st.query.trim().is_empty() { Some(&ctx.strings.empty) } else if rows.is_empty() { Some(&ctx.strings.no_match) } else { None };
    if let Some(text) = message {
        draw_text(ctx.rt, text, &ctx.formats.empty_desc, inset(l.list, ctx.cfg.pad), &b.text_sec);
        return;
    }
    // SAFETY: Clip is pushed and popped within one BeginDraw/EndDraw.
    unsafe { ctx.rt.PushAxisAlignedClip(&to_d2d_rect(inset(l.list, 1.0)), D2D1_ANTIALIAS_MODE_ALIASED) };
    for row in l.visible_rows(rows.len(), st.scroll) {
        let entry = &st.entries[rows[row]];
        let bitmap = icons.bitmap(ctx.rt, &entry.path, st.icons.get(&entry.path));
        draw_row(ctx, row, entry, bitmap.as_ref());
    }
    unsafe { ctx.rt.PopAxisAlignedClip() };
    draw_scrollbar(ctx, rows.len());
}

fn draw_row(ctx: &PickerRenderCtx<'_>, row: usize, entry: &PickEntry, bitmap: Option<&ID2D1Bitmap>) {
    let (b, f, cfg, st) = (ctx.brushes, ctx.formats, ctx.cfg, ctx.state);
    let rect = inset(ctx.layout.row_rect(row, st.scroll), ROW_INSET);
    let hit = Some(PickerHit::Row(row));
    if st.pressed == hit {
        fill_rounded_rect(ctx.rt, rect, ctx.radius, &b.nav_selected);
    } else if st.hovered == hit {
        fill_rounded_rect(ctx.rt, rect, ctx.radius, &b.nav_hover);
    }
    if st.cursor == row {
        focus_ring(ctx, inset(rect, 3.0), PickerFocus::List);
    }
    let check = RectF::from_xywh(rect.left + cfg.row_pad_x, rect.center_y() - cfg.checkbox_size * 0.5, cfg.checkbox_size, cfg.checkbox_size);
    draw_checkbox(ctx, check, st.is_checked(&entry.exe), st.hovered == hit);
    let icon = RectF::from_xywh(check.right + cfg.row_pad_x, rect.center_y() - cfg.icon_size * 0.5, cfg.icon_size, cfg.icon_size);
    match bitmap {
        // SAFETY: Live bitmap created on this render target.
        Some(bmp) => unsafe { ctx.rt.DrawBitmap(bmp, Some(&to_d2d_rect(icon)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) },
        None => draw_glyph(ctx.rt, &f.card_icon, icon, GLYPH_APP, &b.text_sec),
    }
    let text_left = icon.right + cfg.row_pad_x;
    let text_right = rect.right - cfg.row_pad_x;
    let name = RectF { left: text_left, right: text_right, top: rect.center_y() - NAME_H, bottom: rect.center_y() };
    let path = RectF { left: text_left, right: text_right, top: rect.center_y(), bottom: rect.center_y() + PATH_H };
    draw_text(ctx.rt, &entry.name, &f.body, name, &b.text_pri);
    draw_text(ctx.rt, &entry.path, &f.caption, path, &b.text_sec);
}

// Windows 11 onay kutusu: boşken ince çerçeve, işaretliyken vurgu dolgusu + onay glifi
// Windows 11 checkbox: thin outline when empty, accent fill with a check glyph when checked
fn draw_checkbox(ctx: &PickerRenderCtx<'_>, rect: RectF, checked: bool, hovered: bool) {
    let b = ctx.brushes;
    if checked {
        fill_rounded_rect(ctx.rt, rect, ctx.radius, if hovered { &b.accent_hover } else { &b.accent });
        draw_glyph(ctx.rt, &ctx.formats.small_icon, rect, GLYPH_CHECK, &b.text_on_accent);
    } else {
        fill_rounded_rect(ctx.rt, rect, ctx.radius, if hovered { &b.control_hover } else { &b.control });
        draw_rounded_rect(ctx.rt, inset(rect, 0.5), ctx.radius, 1.0, &b.control_strong);
    }
}

fn draw_scrollbar(ctx: &PickerRenderCtx<'_>, rows: usize) {
    let l = ctx.layout;
    let (max, view) = (l.max_scroll(rows), l.list.height());
    if max <= 0.0 {
        return;
    }
    let track = view - SCROLLBAR_INSET * 2.0;
    let len = (track * view / (view + max)).max(SCROLLBAR_MIN).min(track);
    let top = l.list.top + SCROLLBAR_INSET + (track - len) * (ctx.state.scroll / max);
    let w = ctx.cfg.scrollbar_width;
    let bar = RectF::from_xywh(l.list.right - SCROLLBAR_INSET - w, top, w, len);
    fill_rounded_rect(ctx.rt, bar, w * 0.5, &ctx.brushes.scrollbar);
}
