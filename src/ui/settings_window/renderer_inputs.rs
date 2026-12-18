use crate::ui::d2d_helpers::{draw_line, draw_rounded_rect, draw_text, fill_rounded_rect, measure_text_width};
use crate::ui::draft::DraftField;
use crate::ui::geometry::RectF;
use crate::ui::settings_window::renderer_controls::ControlState;
use crate::ui::settings_window::renderer_frame::SwRenderCtx;

// Metin kutusu imleç/seçim ölçüleri (DIP) / Text box caret and selection metrics in DIPs
const CARET_HALF_HEIGHT: f32 = 8.0;
const CARET_STROKE: f32 = 1.2;
const SELECTION_HALF_HEIGHT: f32 = 9.0;
const SELECTION_PAD_X: f32 = 3.0;
const ACTIVE_UNDERLINE: f32 = 2.0;
const INVALID_STROKE: f32 = 1.5;

// Windows 11 TextBox: ince çerçeve, altta koyu çizgi; düzenlerken vurgu renginde kalın alt çizgi
// Windows 11 TextBox: thin border with a darker bottom line; accent underline while editing
pub(crate) fn draw_text_input(ctx: &SwRenderCtx<'_>, rect: RectF, field: DraftField, text: &str, invalid: bool, st: ControlState) {
    let (b, radius) = (ctx.brushes, ctx.cfg.corner_radius);
    let active = ctx.state.draft.active_field == Some(field);
    let fill = if active { &b.control_pressed } else if st.hovered_option.is_some() { &b.control_hover } else { &b.control };
    fill_rounded_rect(ctx.rt, rect, radius, fill);
    let edge = RectF::from_xywh(rect.left + 0.5, rect.top + 0.5, rect.width() - 1.0, rect.height() - 1.0);
    if invalid {
        draw_rounded_rect(ctx.rt, edge, radius, INVALID_STROKE, &b.invalid);
    } else {
        draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.control_border);
        let (stroke, brush) = if active { (ACTIVE_UNDERLINE, &b.accent) } else { (1.0, &b.control_strong) };
        let y = rect.bottom - stroke * 0.5;
        draw_line(ctx.rt, rect.left + radius, y, rect.right - radius, y, stroke, brush);
    }
    let measured = active.then(|| measure_text_width(ctx.dwrite, text, &ctx.formats.body_center));
    let selecting = ctx.state.draft.replace_on_type && !text.is_empty();
    if let (Some(w), true) = (measured, selecting) {
        draw_selection(ctx, rect, w);
    }
    draw_text(ctx.rt, text, &ctx.formats.body_center, rect, &b.text_pri);
    if let (Some(w), false) = (measured, selecting) {
        let cx = (rect.center_x() + w * 0.5 + if text.is_empty() { 0.0 } else { 1.5 }).min(rect.right - 6.0);
        let cy = rect.center_y();
        draw_line(ctx.rt, cx, cy - CARET_HALF_HEIGHT, cx, cy + CARET_HALF_HEIGHT, CARET_STROKE, &b.text_pri);
    }
}

// İlk tuşta metnin tamamen değişeceğini gösteren seçim vurgusu / Selection highlight: first key replaces the text
fn draw_selection(ctx: &SwRenderCtx<'_>, rect: RectF, text_w: f32) {
    let w = (text_w + SELECTION_PAD_X * 2.0).min(rect.width() - 6.0).max(0.0);
    let sel = RectF::from_xywh(rect.center_x() - w * 0.5, rect.center_y() - SELECTION_HALF_HEIGHT, w, SELECTION_HALF_HEIGHT * 2.0);
    fill_rounded_rect(ctx.rt, sel, 2.0, &ctx.brushes.selection);
}
