use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_ALIASED};
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;

use crate::config::{LocaleBundle, PresetsTheme, SettingsWindowConfig};
use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_rounded_rect, measure_text_width, to_d2d_rect};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;
use crate::ui::renderer_tooltip::compute_tooltip_rect;
use crate::ui::settings_window::layout::{Hit, SwTarget};
use crate::ui::settings_window::page::ControlKind;
use crate::ui::settings_window::pages::registry;
use crate::ui::settings_window::renderer_cards::draw_items;
use crate::ui::settings_window::resources::{SwBrushes, SwFormats};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::state::{Frame, SwState};

// Gezinme ve kaydırma çubuğu ölçüleri (DIP) / Navigation and scrollbar metrics in DIPs
const NAV_ICON_X: f32 = 12.0;
const NAV_ICON_W: f32 = 24.0;
const NAV_TEXT_X: f32 = 48.0;
const INDICATOR_W: f32 = 3.0;
const INDICATOR_H: f32 = 16.0;
const SCROLLBAR_W: f32 = 3.0;
const SCROLLBAR_INSET: f32 = 4.0;
const SCROLLBAR_MIN_LEN: f32 = 24.0;
pub(crate) const FOCUS_GAP: f32 = 3.0;
pub(crate) const FOCUS_STROKE: f32 = 2.0;

// Bir karelik çizim bağlamı / Per-frame rendering context
pub struct SwRenderCtx<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub dwrite: &'a IDWriteFactory,
    pub frame: &'a Frame,
    pub state: &'a SwState,
    pub cfg: &'a SettingsWindowConfig,
    pub locale: &'a LocaleBundle,
    pub formats: &'a SwFormats,
    pub brushes: &'a SwBrushes,
    // false = Mica arka planı görünsün diye saydam temizlenir / false clears transparent so Mica shows through
    pub opaque: bool,
    // Ön ayar renk tonları ve tema (koyu mu) / Preset color tones and whether the theme is dark
    pub presets: &'a PresetsTheme,
    pub dark: bool,
    // Kural kartlarının uygulama simgeleri ve boyutu (DIP) / App icons of the rule cards and their size in DIPs
    pub icons: &'a RuleIcons,
    pub app_icon_size: f32,
}

pub fn draw_settings_frame(ctx: &SwRenderCtx<'_>) {
    clear_background(ctx);
    draw_nav(ctx);
    let title = ctx.state.current_page().title(&ctx.locale.settings_window);
    draw_text(ctx.rt, title, &ctx.formats.page_title, ctx.frame.layout.title, &ctx.brushes.text_pri);
    draw_content(ctx);
    draw_scrollbar(ctx);
    draw_hover_tooltip(ctx);
}

fn clear_background(ctx: &SwRenderCtx<'_>) {
    let color = if ctx.opaque {
        // SAFETY: Reads the color of a live brush created on this target.
        unsafe { ctx.brushes.background.GetColor() }
    } else {
        D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }
    };
    // SAFETY: Called between BeginDraw/EndDraw on a valid target.
    unsafe { ctx.rt.Clear(Some(&color)) };
}

fn draw_nav(ctx: &SwRenderCtx<'_>) {
    let (b, nav) = (ctx.brushes, &ctx.frame.layout.nav);
    for (idx, (rect, page)) in nav.items.iter().zip(registry()).enumerate() {
        let target = SwTarget::Nav(idx);
        let selected = idx == ctx.state.page;
        let hovered = ctx.state.hovered.is_some_and(|h| h.target == target);
        if selected || hovered {
            fill_rounded_rect(ctx.rt, *rect, ctx.cfg.corner_radius, if selected { &b.nav_selected } else { &b.nav_hover });
        }
        if selected {
            let bar = RectF::from_xywh(rect.left, rect.center_y() - INDICATOR_H * 0.5, INDICATOR_W, INDICATOR_H);
            fill_rounded_rect(ctx.rt, bar, INDICATOR_W * 0.5, &b.accent);
        }
        let icon = if nav.compact { *rect } else { RectF::from_xywh(rect.left + NAV_ICON_X, rect.top, NAV_ICON_W, rect.height()) };
        draw_glyph(ctx.rt, &ctx.formats.nav_icon, icon, page.glyph(), &b.text_pri);
        if !nav.compact {
            let text = RectF { left: rect.left + NAV_TEXT_X, right: rect.right - NAV_ICON_X, ..*rect };
            draw_text(ctx.rt, page.title(&ctx.locale.settings_window), &ctx.formats.body, text, &b.text_pri);
        }
        draw_focus_if(ctx, *rect, target);
    }
}

// Odak çerçevesi (yalnız klavye ile) / Focus rectangle, keyboard navigation only
pub(crate) fn draw_focus_if(ctx: &SwRenderCtx<'_>, rect: RectF, target: SwTarget) {
    if ctx.state.focus_visible && ctx.state.focused == Some(target) {
        let ring = RectF::from_xywh(rect.left - FOCUS_GAP, rect.top - FOCUS_GAP, rect.width() + FOCUS_GAP * 2.0, rect.height() + FOCUS_GAP * 2.0);
        // Anahtar hapı gibi alçak hedeflerde çerçeve hap biçimini izler / Low targets such as the toggle pill get a pill ring
        let radius = if rect.height() < ctx.cfg.control_height { rect.height() * 0.5 } else { ctx.cfg.corner_radius };
        draw_rounded_rect(ctx.rt, ring, radius + FOCUS_GAP, FOCUS_STROKE, &ctx.brushes.focus);
    }
}

// İçerik görünüm alanına kırpılır ve kaydırma kadar ötelenir / Content is clipped to the viewport and offset by scroll
fn draw_content(ctx: &SwRenderCtx<'_>) {
    let l = &ctx.frame.layout;
    let offset = Matrix3x2::translation(0.0, l.viewport.top - ctx.state.scroll);
    // SAFETY: Clip and transform are pushed/popped symmetrically within one BeginDraw/EndDraw.
    unsafe {
        ctx.rt.PushAxisAlignedClip(&to_d2d_rect(l.viewport), D2D1_ANTIALIAS_MODE_ALIASED);
        ctx.rt.SetTransform(&offset);
    }
    draw_items(ctx);
    // SAFETY: Restores the identity transform and pops the clip pushed above.
    unsafe {
        ctx.rt.SetTransform(&Matrix3x2::identity());
        ctx.rt.PopAxisAlignedClip();
    }
}

fn draw_scrollbar(ctx: &SwRenderCtx<'_>) {
    let l = &ctx.frame.layout;
    let (max, view_h) = (l.max_scroll(), l.viewport.height());
    if max <= 0.0 || view_h <= 0.0 {
        return;
    }
    let track_h = view_h - SCROLLBAR_INSET * 2.0;
    let len = (track_h * view_h / l.content_height).max(SCROLLBAR_MIN_LEN).min(track_h);
    let top = l.viewport.top + SCROLLBAR_INSET + (track_h - len) * (ctx.state.scroll / max);
    let bar = RectF::from_xywh(l.viewport.right - SCROLLBAR_INSET - SCROLLBAR_W, top, SCROLLBAR_W, len);
    fill_rounded_rect(ctx.rt, bar, SCROLLBAR_W * 0.5, &ctx.brushes.scrollbar);
}

// Simge düğmeleri ve kompakt gezinme için ipucu / Tooltip for icon buttons and the compact navigation
fn draw_hover_tooltip(ctx: &SwRenderCtx<'_>) {
    let Some((anchor, text)) = ctx.state.hovered.and_then(|h| tooltip_for(ctx, h)) else { return };
    let l = &ctx.frame.layout;
    let text_w = measure_text_width(ctx.dwrite, &text, &ctx.formats.caption);
    let rect = compute_tooltip_rect(anchor, text_w, l.width, l.height);
    fill_rounded_rect(ctx.rt, rect, ctx.cfg.corner_radius, &ctx.brushes.tooltip);
    draw_rounded_rect(ctx.rt, rect, ctx.cfg.corner_radius, 1.0, &ctx.brushes.control_border);
    draw_text(ctx.rt, &text, &ctx.formats.caption, RectF { left: rect.left + 8.0, ..rect }, &ctx.brushes.text_pri);
}

fn tooltip_for(ctx: &SwRenderCtx<'_>, hit: Hit) -> Option<(RectF, String)> {
    let l = &ctx.frame.layout;
    match hit.target {
        SwTarget::Nav(i) if l.nav.compact => {
            Some((*l.nav.items.get(i)?, registry().get(i)?.title(&ctx.locale.settings_window).to_string()))
        }
        SwTarget::Control(r) => match &ctx.frame.spec(r)?.kind {
            ControlKind::IconButton { tooltip, .. } => Some((l.to_window(l.control(r)?.rect, ctx.state.scroll), tooltip.clone())),
            _ => None,
        },
        _ => None,
    }
}
