use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};

use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_rounded_rect, to_d2d_rect};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;
use crate::ui::settings_window::layout::{CardLayout, ControlRef, ItemLayout, SwTarget};
use crate::ui::settings_window::page::{CardSpec, ControlKind, PageItem};
use crate::ui::settings_window::renderer_controls::{
    draw_button, draw_icon_button, draw_segmented, draw_slider, draw_toggle, ControlState,
};
use crate::ui::settings_window::renderer_dropdown::draw_dropdown;
use crate::ui::settings_window::renderer_frame::{draw_focus_if, SwRenderCtx};
use crate::ui::settings_window::renderer_inputs::draw_text_input;
use crate::ui::settings_window::renderer_tiles::{draw_badge, draw_grid};

// Bölüm başlığı metni satırın altına yakın durur / Section header text sits near the bottom of its row
const SECTION_TEXT_DROP: f32 = 4.0;
const GLYPH_CHEVRON_UP: &str = "\u{E70E}";
const GLYPH_CHEVRON_DOWN: &str = "\u{E70D}";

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
            (PageItem::Card(spec), ItemLayout::Card(card)) => draw_card(ctx, idx, spec, card, false),
            (PageItem::AppCard { exe, card: spec }, ItemLayout::Card(card)) => {
                let bitmap = ctx.icons.bitmap(ctx.rt, exe);
                draw_card(ctx, idx, spec, card, bitmap.is_some());
                bitmap.zip(card.glyph).into_iter().for_each(|(bmp, rect)| draw_app_icon(ctx, rect, &bmp));
            }
            (PageItem::Badged { icon, color, card: spec }, ItemLayout::Card(card)) => {
                draw_card(ctx, idx, spec, card, false);
                card.glyph.into_iter().for_each(|rect| draw_badge(ctx, rect, icon, color));
            }
            (PageItem::Grid { title, tiles, collapsed }, ItemLayout::Card(card)) => draw_grid(ctx, idx, (title, tiles, *collapsed), card),
            (PageItem::Collapsible { title, expanded, .. }, ItemLayout::Card(card)) => draw_header(ctx, idx, (title, *expanded), card),
            (PageItem::Empty { glyph, title, description }, ItemLayout::Empty { icon, title: t, desc }) => {
                draw_glyph(ctx.rt, &f.empty_icon, *icon, glyph, &b.text_sec);
                draw_text(ctx.rt, title, &f.empty_title, *t, &b.text_pri);
                draw_text(ctx.rt, description, &f.empty_desc, *desc, &b.text_sec);
            }
            _ => {}
        }
    }
}

// Daraltılabilir başlık: metin solda, ok sağda; üzerine gelince hafif vurgu
// Collapsible header: text on the left, chevron on the right, a subtle fill on hover
fn draw_header(ctx: &SwRenderCtx<'_>, item: usize, (title, expanded): (&str, bool), card: &CardLayout) {
    let (b, f) = (ctx.brushes, ctx.formats);
    let target = SwTarget::Control(ControlRef { item, control: 0 });
    if ctx.state.hovered.is_some_and(|h| h.target == target) {
        fill_rounded_rect(ctx.rt, card.rect, ctx.cfg.corner_radius, &b.control_hover);
    }
    let text = RectF { top: card.rect.top + SECTION_TEXT_DROP, bottom: card.rect.bottom + SECTION_TEXT_DROP, ..card.rect };
    draw_text(ctx.rt, title, &f.section, text, &b.text_pri);
    let side = card.rect.height();
    let chevron = RectF::from_xywh(card.rect.right - side - ctx.cfg.card_pad_x, card.rect.top, side, side);
    let glyph = if expanded { GLYPH_CHEVRON_UP } else { GLYPH_CHEVRON_DOWN };
    draw_glyph(ctx.rt, &f.control_icon, chevron, glyph, &b.text_sec);
    draw_focus_if(ctx, card.controls.first().map_or(card.rect, |c| c.rect), target);
}

// Uygulamanın gerçek simgesi, glif sütununda ortalı / The app's real icon, centered in the glyph column
fn draw_app_icon(ctx: &SwRenderCtx<'_>, rect: RectF, bitmap: &ID2D1Bitmap) {
    let side = ctx.app_icon_size;
    let at = RectF::from_xywh(rect.center_x() - side * 0.5, rect.center_y() - side * 0.5, side, side);
    // SAFETY: Live bitmap created on this render target.
    unsafe { ctx.rt.DrawBitmap(bitmap, Some(&to_d2d_rect(at)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
}

fn draw_card(ctx: &SwRenderCtx<'_>, item: usize, spec: &CardSpec, card: &CardLayout, own_icon: bool) {
    let (b, f, radius) = (ctx.brushes, ctx.formats, ctx.cfg.corner_radius);
    fill_rounded_rect(ctx.rt, card.rect, radius, &b.card);
    let edge = RectF::from_xywh(card.rect.left + 0.5, card.rect.top + 0.5, card.rect.width() - 1.0, card.rect.height() - 1.0);
    draw_rounded_rect(ctx.rt, edge, radius, 1.0, &b.card_border);
    if let (Some(glyph), Some(rect), false) = (spec.glyph, card.glyph, own_icon) {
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
            ControlKind::Dropdown { visual, label } => draw_dropdown(ctx, c_layout.rect, visual, label, st),
            ControlKind::Tile { .. } => {}
        }
        let ring = match c_spec.kind {
            ControlKind::Toggle { .. } => c_layout.parts.get(1).copied().unwrap_or(c_layout.rect),
            _ => c_layout.rect,
        };
        draw_focus_if(ctx, ring, target);
    }
}
