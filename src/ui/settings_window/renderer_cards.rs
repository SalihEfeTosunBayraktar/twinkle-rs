use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_rounded_rect};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;
use crate::ui::settings_window::layout::{CardLayout, ControlRef, ItemLayout, SwTarget};
use crate::ui::settings_window::page::{CardSpec, ControlKind, PageItem};
use crate::ui::settings_window::renderer_controls::{
    draw_button, draw_icon_button, draw_segmented, draw_slider, draw_toggle, ControlState,
};
use crate::ui::settings_window::renderer_frame::{draw_focus_if, SwRenderCtx};
use crate::ui::settings_window::renderer_inputs::draw_text_input;
use crate::ui::settings_window::renderer_tiles::{draw_badge, draw_grid};

// Bölüm başlığı metni satırın altına yakın durur / Section header text sits near the bottom of its row
const SECTION_TEXT_DROP: f32 = 4.0;

// İçerik öğelerini içerik koordinatlarında çizer (dönüşüm çağıran tarafından ayarlanır)
// Draws content items in content coordinates (the caller sets the scroll transform)
pub(crate) fn draw_items(ctx: &SwRenderCtx<'_>) {
    let (b, f) = (ctx.brushes, ctx.formats);
    for (idx, (item, layout)) in ctx.frame.items.iter().zip(&ctx.frame.layout.items).enumerate() {
        match (item, layout) {
            (PageItem::Section(text), ItemLayout::Section(r)) => {
                let r = RectF { top: r.top + SECTION_TEXT_DROP, bottom: r.bottom + SECTION_TEXT_DROP, ..*r };
                draw_text(ctx.rt, text, &f.section, r, &b.text_pri);
            }
            (PageItem::Card(spec), ItemLayout::Card(card)) => draw_card(ctx, idx, spec, card),
            (PageItem::Badged { icon, color, card: spec }, ItemLayout::Card(card)) => {
                draw_card(ctx, idx, spec, card);
                card.glyph.into_iter().for_each(|rect| draw_badge(ctx, rect, icon, color));
            }
            (PageItem::Grid { title, tiles }, ItemLayout::Card(card)) => draw_grid(ctx, idx, title, tiles, card),
            (PageItem::Empty { glyph, title, description }, ItemLayout::Empty { icon, title: t, desc }) => {
                draw_glyph(ctx.rt, &f.empty_icon, *icon, glyph, &b.text_sec);
                draw_text(ctx.rt, title, &f.empty_title, *t, &b.text_pri);
                draw_text(ctx.rt, description, &f.empty_desc, *desc, &b.text_sec);
            }
            _ => {}
        }
    }
}

fn draw_card(ctx: &SwRenderCtx<'_>, item: usize, spec: &CardSpec, card: &CardLayout) {
    let (b, f, radius) = (ctx.brushes, ctx.formats, ctx.cfg.corner_radius);
    fill_rounded_rect(ctx.rt, card.rect, radius, &b.card);
    let edge = RectF::from_xywh(card.rect.left + 0.5, card.rect.top + 0.5, card.rect.width() - 1.0, card.rect.height() - 1.0);
    draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.card_border);
    if let (Some(glyph), Some(rect)) = (spec.glyph, card.glyph) {
        draw_glyph(ctx.rt, &f.card_icon, rect, glyph, &b.text_pri);
    }
    draw_text(ctx.rt, &spec.title, &f.body, card.title, &b.text_pri);
    if !spec.description.is_empty() {
        draw_text(ctx.rt, &spec.description, &f.caption, card.desc, &b.text_sec);
    }
    for (control, (c_spec, c_layout)) in spec.controls.iter().zip(&card.controls).enumerate() {
        let target = SwTarget::Control(ControlRef { item, control });
        let st = ControlState {
            hovered_option: ctx.state.hovered.filter(|h| h.target == target).map(|h| h.option),
            pressed: ctx.state.pressed.is_some_and(|p| p.target == target),
        };
        match &c_spec.kind {
            ControlKind::Toggle { on } => draw_toggle(ctx, c_layout, *on, st),
            ControlKind::Segmented { labels, selected } => draw_segmented(ctx, c_layout, labels, *selected, st),
            ControlKind::Slider { value, min, max } => draw_slider(ctx, c_layout, (*value, *min, *max), st),
            ControlKind::TextInput { field, text, invalid } => draw_text_input(ctx, c_layout.rect, *field, text, *invalid, st),
            ControlKind::Button { label, enabled } => draw_button(ctx, c_layout.rect, label, *enabled, st),
            ControlKind::IconButton { glyph, .. } => draw_icon_button(ctx, c_layout.rect, glyph, st),
            ControlKind::Tile { .. } => {}
        }
        let ring = match c_spec.kind {
            ControlKind::Toggle { .. } => c_layout.parts.get(1).copied().unwrap_or(c_layout.rect),
            _ => c_layout.rect,
        };
        draw_focus_if(ctx, ring, target);
    }
}
