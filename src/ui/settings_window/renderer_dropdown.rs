use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_rounded_rect};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;
use crate::ui::settings_window::page::DropdownVisual;
use crate::ui::settings_window::renderer_controls::ControlState;
use crate::ui::settings_window::renderer_frame::SwRenderCtx;
use crate::ui::settings_window::renderer_tiles::draw_badge;

const GLYPH_CHEVRON: &str = "\u{E70D}";
// Açılır düğme iç ölçüleri (DIP) / Drop-down button inner metrics in DIPs
const PAD_X: f32 = 8.0;
const VISUAL_SIDE: f32 = 20.0;
const CHEVRON_W: f32 = 20.0;
const GAP: f32 = 6.0;

// Açılır seçici: solda görsel, ortada etiket, sağda aşağı ok; Windows 11 ComboBox görünümü
// Drop-down selector: visual on the left, label in the middle, a down chevron on the right (Win11 ComboBox look)
pub(crate) fn draw_dropdown(ctx: &SwRenderCtx<'_>, rect: RectF, visual: &DropdownVisual, label: &str, st: ControlState) {
    let (b, f, radius) = (ctx.brushes, ctx.formats, ctx.cfg.corner_radius);
    let fill = if st.pressed { &b.control_pressed } else if st.hovered_option.is_some() { &b.control_hover } else { &b.control };
    fill_rounded_rect(ctx.rt, rect, radius, fill);
    let edge = RectF::from_xywh(rect.left + 0.5, rect.top + 0.5, rect.width() - 1.0, rect.height() - 1.0);
    draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.control_border);
    let icon = RectF::from_xywh(rect.left + PAD_X, rect.center_y() - VISUAL_SIDE * 0.5, VISUAL_SIDE, VISUAL_SIDE);
    match visual {
        DropdownVisual::Glyph(glyph) => draw_glyph(ctx.rt, &f.control_icon, icon, glyph, &b.text_pri),
        DropdownVisual::Preset { icon: key, color } => draw_badge(ctx, icon, key, color),
    }
    let chevron = RectF { left: rect.right - CHEVRON_W - PAD_X * 0.5, right: rect.right - PAD_X * 0.5, ..rect };
    draw_glyph(ctx.rt, &f.small_icon, chevron, GLYPH_CHEVRON, &b.text_sec);
    let text = RectF { left: icon.right + GAP, right: chevron.left - GAP * 0.5, ..rect };
    draw_text(ctx.rt, label, &f.body, text, &b.text_pri);
}
