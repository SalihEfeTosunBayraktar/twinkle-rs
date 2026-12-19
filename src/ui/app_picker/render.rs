use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::Graphics::DirectWrite::IDWriteFactory;

use crate::config::{AppPickerConfig, AppPickerStrings};
use crate::ui::app_picker::icon_cache::IconCache;
use crate::ui::app_picker::layout::PickerLayout;
use crate::ui::app_picker::render_list::draw_list;
use crate::ui::app_picker::state::{PickerFocus, PickerHit, PickerState};
use crate::ui::d2d_helpers::{draw_line, draw_rounded_rect, draw_text, fill_rounded_rect, measure_text_width};
use crate::ui::geometry::RectF;
use crate::ui::icons::draw_glyph;
use crate::ui::settings_window::resources::{SwBrushes, SwFormats};

const GLYPH_SEARCH: &str = "\u{E721}";
const SEARCH_TEXT_PAD: f32 = 11.0;
const CARET_HALF: f32 = 8.0;
const CARET_BEFORE: f32 = 2.0;
const FOCUS_GAP: f32 = 3.0;
const FOCUS_STROKE: f32 = 2.0;
const ACTIVE_UNDERLINE: f32 = 2.0;

// Bir karelik seçici çizim bağlamı / Per-frame drawing context of the picker
pub struct PickerRenderCtx<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub dwrite: &'a IDWriteFactory,
    pub formats: &'a SwFormats,
    pub brushes: &'a SwBrushes,
    pub cfg: &'a AppPickerConfig,
    pub radius: f32,
    pub strings: &'a AppPickerStrings,
    pub state: &'a PickerState,
    pub layout: &'a PickerLayout,
    // false = Mica görünsün diye saydam temizlenir / false clears transparent so Mica shows through
    pub opaque: bool,
}

pub fn draw_picker(ctx: &PickerRenderCtx<'_>, icons: &mut IconCache) {
    let (l, b, f) = (ctx.layout, ctx.brushes, ctx.formats);
    // SAFETY: Reads a live brush color; Clear runs between BeginDraw/EndDraw.
    let color = if ctx.opaque { unsafe { b.background.GetColor() } } else { D2D1_COLOR_F::default() };
    unsafe { ctx.rt.Clear(Some(&color)) };
    draw_text(ctx.rt, &ctx.strings.title, &f.dialog_title, l.title, &b.text_pri);
    draw_text(ctx.rt, &ctx.strings.subtitle, &f.body_wrap, l.subtitle, &b.text_sec);
    draw_search(ctx);
    draw_list(ctx, icons);
    draw_footer(ctx);
}

// Windows 11 arama kutusu: ince çerçeve, odakta vurgu alt çizgisi, sağda büyüteç
// Windows 11 search box: thin border, accent underline while focused, magnifier on the right
fn draw_search(ctx: &PickerRenderCtx<'_>) {
    let (b, r, st) = (ctx.brushes, ctx.layout.search, ctx.state);
    let active = st.focus == PickerFocus::Search;
    let fill = if active { &b.control_pressed } else if st.hovered == Some(PickerHit::Search) { &b.control_hover } else { &b.control };
    fill_rounded_rect(ctx.rt, r, ctx.radius, fill);
    draw_rounded_rect(ctx.rt, inset(r, 0.5), ctx.radius, 1.0, &b.control_border);
    let (stroke, line) = if active { (ACTIVE_UNDERLINE, &b.accent) } else { (1.0, &b.control_strong) };
    draw_line(ctx.rt, r.left + ctx.radius, r.bottom - stroke * 0.5, r.right - ctx.radius, r.bottom - stroke * 0.5, stroke, line);
    let icon = RectF { left: r.right - ctx.cfg.search_icon_width, ..r };
    draw_glyph(ctx.rt, &ctx.formats.control_icon, icon, GLYPH_SEARCH, &b.text_sec);
    let text = RectF { left: r.left + SEARCH_TEXT_PAD, right: icon.left, ..r };
    if st.query.is_empty() {
        draw_text(ctx.rt, &ctx.strings.search_placeholder, &ctx.formats.body, text, &b.text_sec);
    } else {
        draw_text(ctx.rt, &st.query, &ctx.formats.body, text, &b.text_pri);
    }
    if active {
        // Boşken imleç yer tutucunun hemen önünde durur / When empty the caret sits just before the placeholder
        let x = if st.query.is_empty() { text.left - CARET_BEFORE } else { (text.left + measure_text_width(ctx.dwrite, &st.query, &ctx.formats.body) + 1.0).min(text.right) };
        draw_line(ctx.rt, x, r.center_y() - CARET_HALF, x, r.center_y() + CARET_HALF, 1.2, &b.text_pri);
    }
}

fn draw_footer(ctx: &PickerRenderCtx<'_>) {
    let (l, b, s) = (ctx.layout, ctx.brushes, ctx.strings);
    fill_rounded_rect(ctx.rt, l.footer, 0.0, &b.card);
    draw_line(ctx.rt, l.footer.left, l.footer.top + 0.5, l.footer.right, l.footer.top + 0.5, 1.0, &b.card_border);
    let n = ctx.state.checked.len();
    let add = if n == 0 { s.add_selected.clone() } else { s.add_selected_count.replace("{n}", &n.to_string()) };
    draw_button(ctx, l.browse, &s.browse, (false, true), PickerHit::Browse);
    draw_button(ctx, l.add, &add, (true, ctx.state.can_add()), PickerHit::Add);
    draw_button(ctx, l.cancel, &s.cancel, (false, true), PickerHit::Cancel);
}

// (vurgu, etkin) / (accent, enabled)
fn draw_button(ctx: &PickerRenderCtx<'_>, rect: RectF, label: &str, (accent, enabled): (bool, bool), hit: PickerHit) {
    let (b, st) = (ctx.brushes, ctx.state);
    let (hovered, pressed) = (st.hovered == Some(hit), st.pressed == Some(hit));
    if accent && enabled {
        fill_rounded_rect(ctx.rt, rect, ctx.radius, if hovered || pressed { &b.accent_hover } else { &b.accent });
        draw_text(ctx.rt, label, &ctx.formats.body_center, rect, &b.text_on_accent);
    } else {
        let fill = if !enabled { &b.control } else if pressed { &b.control_pressed } else if hovered { &b.control_hover } else { &b.control };
        fill_rounded_rect(ctx.rt, rect, ctx.radius, fill);
        draw_rounded_rect(ctx.rt, inset(rect, 0.5), ctx.radius, 1.0, &b.control_border);
        draw_text(ctx.rt, label, &ctx.formats.body_center, rect, if enabled { &b.text_pri } else { &b.text_sec });
    }
    let focus = match hit {
        PickerHit::Browse => PickerFocus::Browse,
        PickerHit::Add => PickerFocus::Add,
        _ => PickerFocus::Cancel,
    };
    focus_ring(ctx, rect, focus);
}

// Klavye odak çerçevesi / Keyboard focus ring
pub(super) fn focus_ring(ctx: &PickerRenderCtx<'_>, rect: RectF, focus: PickerFocus) {
    if ctx.state.focus_visible && ctx.state.focus == focus {
        let ring = RectF { left: rect.left - FOCUS_GAP, top: rect.top - FOCUS_GAP, right: rect.right + FOCUS_GAP, bottom: rect.bottom + FOCUS_GAP };
        draw_rounded_rect(ctx.rt, ring, ctx.radius + FOCUS_GAP, FOCUS_STROKE, &ctx.brushes.focus);
    }
}

pub(super) fn inset(r: RectF, by: f32) -> RectF {
    RectF { left: r.left + by, top: r.top + by, right: r.right - by, bottom: r.bottom - by }
}
