use crate::ui::d2d_helpers::{draw_line, draw_rounded_rect, draw_text, fill_circle, fill_rounded_rect};
use crate::ui::geometry::{brightness_to_x, RectF};
use crate::ui::icons::draw_glyph;
use crate::ui::settings_window::layout::ControlLayout;
use crate::ui::settings_window::renderer_frame::SwRenderCtx;

// Windows 11 kontrol iç ölçüleri (DIP) / Windows 11 control inner metrics in DIPs
const KNOB_RADIUS: f32 = 6.0;
const KNOB_RADIUS_OFF: f32 = 5.0;
const KNOB_RADIUS_HOVER_GROW: f32 = 1.0;
const SEGMENT_DIVIDER_INSET: f32 = 8.0;
const SEGMENT_PILL_W: f32 = 16.0;
const SEGMENT_PILL_H: f32 = 3.0;
const SLIDER_TRACK_H: f32 = 4.0;
const SLIDER_THUMB_R: f32 = 10.0;
const SLIDER_DOT_R: f32 = 6.0;
const SLIDER_DOT_HOVER_R: f32 = 7.0;

// Kontrolün fare durumu / Mouse state of one control
#[derive(Debug, Clone, Copy)]
pub(crate) struct ControlState {
    pub hovered_option: Option<usize>,
    pub pressed: bool,
}

impl ControlState {
    fn hovered(self) -> bool {
        self.hovered_option.is_some()
    }
}

pub(crate) fn draw_toggle(ctx: &SwRenderCtx<'_>, c: &ControlLayout, on: bool, st: ControlState) {
    let b = ctx.brushes;
    let w = &ctx.locale.settings_window;
    let (Some(label), Some(pill)) = (c.parts.first(), c.parts.get(1)) else { return };
    draw_text(ctx.rt, if on { &w.toggle_on } else { &w.toggle_off }, &ctx.formats.body_trailing, *label, &b.text_pri);
    let radius = pill.height() * 0.5;
    let grow = if st.hovered() { KNOB_RADIUS_HOVER_GROW } else { 0.0 };
    if on {
        fill_rounded_rect(ctx.rt, *pill, radius, if st.hovered() { &b.accent_hover } else { &b.accent });
        fill_circle(ctx.rt, pill.right - radius, pill.center_y(), KNOB_RADIUS + grow, &b.text_on_accent);
    } else {
        fill_rounded_rect(ctx.rt, *pill, radius, if st.hovered() { &b.control_hover } else { &b.control });
        let edge = RectF::from_xywh(pill.left + 0.5, pill.top + 0.5, pill.width() - 1.0, pill.height() - 1.0);
        draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.control_strong);
        fill_circle(ctx.rt, pill.left + radius, pill.center_y(), KNOB_RADIUS_OFF + grow, &b.text_sec);
    }
}

// Birleşik segment grubu: seçili segment hafif dolgu + vurgu çizgisi / Joined segment group: selected = subtle fill + accent pill
pub(crate) fn draw_segmented(ctx: &SwRenderCtx<'_>, c: &ControlLayout, labels: &[String], selected: Option<usize>, st: ControlState) {
    let (b, radius) = (ctx.brushes, ctx.cfg.corner_radius);
    fill_rounded_rect(ctx.rt, c.rect, radius, &b.control);
    for (i, (part, label)) in c.parts.iter().zip(labels).enumerate() {
        let is_sel = selected == Some(i);
        if st.hovered_option == Some(i) && !is_sel {
            fill_rounded_rect(ctx.rt, *part, radius, if st.pressed { &b.control_pressed } else { &b.control_hover });
        }
        if is_sel {
            fill_rounded_rect(ctx.rt, *part, radius, &b.control_hover);
            let pill = RectF::from_xywh(part.center_x() - SEGMENT_PILL_W * 0.5, part.bottom - SEGMENT_PILL_H - 2.0, SEGMENT_PILL_W, SEGMENT_PILL_H);
            fill_rounded_rect(ctx.rt, pill, SEGMENT_PILL_H * 0.5, &b.accent);
        }
        if i > 0 && !is_sel && selected != Some(i - 1) {
            let x = part.left;
            draw_line(ctx.rt, x, part.top + SEGMENT_DIVIDER_INSET, x, part.bottom - SEGMENT_DIVIDER_INSET, 1.0, &b.control_border);
        }
        draw_text(ctx.rt, label, &ctx.formats.body_center, *part, if is_sel { &b.text_pri } else { &b.text_sec });
    }
    let edge = RectF::from_xywh(c.rect.left + 0.5, c.rect.top + 0.5, c.rect.width() - 1.0, c.rect.height() - 1.0);
    draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.control_border);
}

pub(crate) fn draw_slider(ctx: &SwRenderCtx<'_>, c: &ControlLayout, (value, min, max): (u8, u8, u8), st: ControlState) {
    let b = ctx.brushes;
    let track = RectF::from_xywh(c.rect.left, c.rect.center_y() - SLIDER_TRACK_H * 0.5, c.rect.width(), SLIDER_TRACK_H);
    let x = brightness_to_x(c.rect, value, min, max);
    fill_rounded_rect(ctx.rt, track, SLIDER_TRACK_H * 0.5, &b.control_strong);
    let fill = RectF { right: x, ..track };
    fill_rounded_rect(ctx.rt, fill, SLIDER_TRACK_H * 0.5, &b.accent);
    fill_circle(ctx.rt, x, c.rect.center_y(), SLIDER_THUMB_R, &b.thumb);
    let dot = if st.hovered() { SLIDER_DOT_HOVER_R } else { SLIDER_DOT_R };
    fill_circle(ctx.rt, x, c.rect.center_y(), dot, if st.hovered() { &b.accent_hover } else { &b.accent });
}

pub(crate) fn draw_button(ctx: &SwRenderCtx<'_>, rect: RectF, label: &str, enabled: bool, st: ControlState) {
    let (b, radius) = (ctx.brushes, ctx.cfg.corner_radius);
    if !enabled {
        fill_rounded_rect(ctx.rt, rect, radius, &b.control);
        draw_rounded_rect(ctx.rt, rect, radius, 1.0, &b.control_border);
        draw_text(ctx.rt, label, &ctx.formats.body_center, rect, &b.text_sec);
        return;
    }
    let fill = if st.pressed || st.hovered() { &b.accent_hover } else { &b.accent };
    fill_rounded_rect(ctx.rt, rect, radius, fill);
    draw_text(ctx.rt, label, &ctx.formats.body_center, rect, &b.text_on_accent);
}

pub(crate) fn draw_icon_button(ctx: &SwRenderCtx<'_>, rect: RectF, glyph: &str, st: ControlState) {
    let b = ctx.brushes;
    if st.hovered() {
        fill_rounded_rect(ctx.rt, rect, ctx.cfg.corner_radius, if st.pressed { &b.control_pressed } else { &b.control_hover });
    }
    draw_glyph(ctx.rt, &ctx.formats.control_icon, rect, glyph, if st.hovered() { &b.text_pri } else { &b.text_sec });
}
