use crate::config::RgbaColor;
use crate::ui::d2d_helpers::{create_brush, draw_rounded_rect, draw_text, fill_circle, fill_rounded_rect};
use crate::ui::geometry::RectF;
use crate::ui::path_geometry::fill_icon;
use crate::ui::settings_window::layout::{CardLayout, ControlRef, SwTarget};
use crate::ui::settings_window::page::{ControlSpec, TileVisual};
use crate::ui::settings_window::renderer_controls::ControlState;
use crate::ui::settings_window::renderer_frame::{draw_focus_if, SwRenderCtx};

// Seçili karonun vurgu çerçevesi kalınlığı ve örnek halkası boşluğu / Selected tile outline width and swatch ring gap
const SELECTED_STROKE: f32 = 2.0;
const SWATCH_RING_GAP: f32 = 3.0;

fn tone(ctx: &SwRenderCtx<'_>, key: &str) -> Option<RgbaColor> {
    ctx.presets.tone(key, ctx.dark)
}

// Izgara kartı: zemin, başlık ve karolar / Grid card: background, title and tiles
pub(crate) fn draw_grid(ctx: &SwRenderCtx<'_>, item: usize, title: &str, tiles: &[ControlSpec], card: &CardLayout) {
    let (b, radius) = (ctx.brushes, ctx.cfg.corner_radius);
    fill_rounded_rect(ctx.rt, card.rect, radius, &b.card);
    let edge = RectF::from_xywh(card.rect.left + 0.5, card.rect.top + 0.5, card.rect.width() - 1.0, card.rect.height() - 1.0);
    draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.card_border);
    draw_text(ctx.rt, title, &ctx.formats.body, card.title, &b.text_pri);
    for (control, (spec, layout)) in tiles.iter().zip(&card.controls).enumerate() {
        let target = SwTarget::Control(ControlRef { item, control });
        let st = ControlState {
            hovered_option: ctx.state.hovered.filter(|h| h.target == target).map(|h| h.option),
            pressed: ctx.state.pressed.is_some_and(|p| p.target == target),
        };
        if let crate::ui::settings_window::page::ControlKind::Tile { visual, selected } = &spec.kind {
            draw_tile(ctx, layout.rect, visual, *selected, st);
        }
        draw_focus_if(ctx, layout.rect, target);
    }
}

fn draw_tile(ctx: &SwRenderCtx<'_>, rect: RectF, visual: &TileVisual, selected: bool, st: ControlState) {
    let (b, radius) = (ctx.brushes, ctx.cfg.corner_radius);
    if selected || st.hovered_option.is_some() {
        fill_rounded_rect(ctx.rt, rect, radius, if st.pressed { &b.control_pressed } else { &b.control_hover });
    }
    if selected {
        draw_rounded_rect(ctx.rt, rect, radius, SELECTED_STROKE, &b.accent);
    }
    match visual {
        TileVisual::Icon(key) => {
            let size = ctx.cfg.picker_icon_size;
            let icon = RectF::from_xywh(rect.center_x() - size * 0.5, rect.center_y() - size * 0.5, size, size);
            fill_icon(ctx.rt, key, icon, &b.text_pri);
        }
        TileVisual::Swatch(key) => draw_swatch(ctx, rect, key, selected),
    }
}

fn draw_swatch(ctx: &SwRenderCtx<'_>, rect: RectF, key: &str, selected: bool) {
    let radius = ctx.cfg.swatch_size * 0.5;
    let fill = tone(ctx, key).and_then(|c| create_brush(ctx.rt, c).ok());
    fill_circle(ctx.rt, rect.center_x(), rect.center_y(), radius, fill.as_ref().unwrap_or(&ctx.brushes.text_sec));
    if selected {
        let ring = RectF::from_xywh(rect.center_x() - radius - SWATCH_RING_GAP, rect.center_y() - radius - SWATCH_RING_GAP, (radius + SWATCH_RING_GAP) * 2.0, (radius + SWATCH_RING_GAP) * 2.0);
        draw_rounded_rect(ctx.rt, ring, radius + SWATCH_RING_GAP, SELECTED_STROKE, &ctx.brushes.text_pri);
    }
}

// Kartın solundaki ön ayar simgesi, ön ayar renginde / The preset icon on the left of a card, in the preset color
pub(crate) fn draw_badge(ctx: &SwRenderCtx<'_>, rect: RectF, icon: &str, color: &str) {
    let side = rect.width().min(ctx.cfg.picker_icon_size + 4.0);
    let at = RectF::from_xywh(rect.center_x() - side * 0.5, rect.center_y() - side * 0.5, side, side);
    let brush = tone(ctx, color).and_then(|c| create_brush(ctx.rt, c).ok());
    fill_icon(ctx.rt, icon, at, brush.as_ref().unwrap_or(&ctx.brushes.text_pri));
}
