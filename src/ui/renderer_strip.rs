use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
};

use crate::config::RgbaColor;
use crate::model::preset::is_active;
use crate::ui::d2d_helpers::{create_brush, draw_rounded_rect, draw_text, fill_rounded_rect, point, to_d2d_color, to_d2d_rect};
use crate::ui::layout::RectF;
use crate::ui::path_geometry::fill_icon;
use crate::ui::renderer::RenderCtx;
use crate::ui::state::HitTarget;

// Tile içi dikey yerleşim (DIP) / Vertical placement inside a tile in DIPs
const ICON_TOP: f32 = 10.0;
const LABEL_BOTTOM_PAD: f32 = 7.0;
const LABEL_SIDE_PAD: f32 = 4.0;
const ACTIVE_STROKE: f32 = 1.6;
const FOCUS_STROKE: f32 = 1.6;

fn with_alpha(c: RgbaColor, a: f32) -> RgbaColor {
    RgbaColor { a, ..c }
}

// Film şeridi: yalnızca görünür alana çizilir, taşma varsa kenarlar solar
// Filmstrip: clipped to its viewport, with edge fades when it overflows
pub fn draw_strip(ctx: &RenderCtx<'_>) {
    let Some(strip) = ctx.layout.strip.as_ref() else { return };
    let clip = to_d2d_rect(strip.viewport);
    // SAFETY: Balanced push/pop on a valid render target within BeginDraw/EndDraw.
    unsafe { ctx.rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    for (idx, (tile, preset)) in strip.tiles.iter().zip(&ctx.snapshot.settings.presets).enumerate() {
        if tile.right >= strip.viewport.left && tile.left <= strip.viewport.right {
            draw_tile(ctx, idx, *tile, preset);
        }
    }
    let fade = ctx.app.presets.fade_width.min(strip.viewport.width() * 0.5);
    let surface = ctx.brushes.surface;
    if strip.fade_left() {
        let r = RectF::from_xywh(strip.viewport.left, strip.viewport.top, fade, strip.viewport.height());
        draw_fade(ctx.rt, r, surface, true);
    }
    if strip.fade_right() {
        let r = RectF::from_xywh(strip.viewport.right - fade, strip.viewport.top, fade, strip.viewport.height());
        draw_fade(ctx.rt, r, surface, false);
    }
    // SAFETY: Matches the push above.
    unsafe { ctx.rt.PopAxisAlignedClip() };
}

fn draw_tile(ctx: &RenderCtx<'_>, idx: usize, tile: RectF, preset: &crate::model::Preset) {
    let (cfg, theme) = (&ctx.app.presets, &ctx.theme.presets);
    let target = HitTarget::PresetTile(idx);
    let (hovered, focused) = (ctx.interaction.hovered == Some(target), ctx.interaction.focused_target == Some(target));
    let active = is_active(preset, &ctx.snapshot.monitors);
    let tone = theme.tone(&preset.color, ctx.dark).unwrap_or(RgbaColor { r: 0.6, g: 0.6, b: 0.6, a: 1.0 });
    let fill_alpha = if hovered || active { theme.tint_hover_alpha } else { theme.tint_alpha };
    if let Ok(fill) = create_brush(ctx.rt, with_alpha(tone, fill_alpha)) {
        fill_rounded_rect(ctx.rt, tile, cfg.tile_radius, &fill);
    }
    let (stroke, alpha) = if active { (ACTIVE_STROKE, 1.0) } else { (1.0, theme.border_alpha) };
    if let Ok(edge) = create_brush(ctx.rt, with_alpha(tone, alpha)) {
        draw_rounded_rect(ctx.rt, tile, cfg.tile_radius, stroke, &edge);
    }
    if focused {
        draw_rounded_rect(ctx.rt, tile, cfg.tile_radius, FOCUS_STROKE, &ctx.brushes.focus);
    }
    let icon = RectF::from_xywh(tile.center_x() - cfg.tile_icon_size * 0.5, tile.top + ICON_TOP, cfg.tile_icon_size, cfg.tile_icon_size);
    if let Ok(brush) = create_brush(ctx.rt, tone) {
        fill_icon(ctx.rt, &preset.icon, icon, &brush);
    }
    let label = RectF::from_xywh(tile.left + LABEL_SIDE_PAD, tile.bottom - cfg.tile_label_height - LABEL_BOTTOM_PAD, tile.width() - LABEL_SIDE_PAD * 2.0, cfg.tile_label_height);
    let text = if active { &ctx.brushes.text_pri } else { &ctx.brushes.text_sec };
    draw_text(ctx.rt, &preset.name, &ctx.formats.tile_label, label, text);
}

// Yüzey renginden saydama doğrusal geçiş; solda opak kenar sola, sağda sağa bakar
// Linear surface-to-transparent gradient; the opaque edge faces left on the left fade and right on the right fade
fn draw_fade(rt: &ID2D1RenderTarget, rect: RectF, surface: RgbaColor, opaque_left: bool) {
    let solid: D2D1_COLOR_F = to_d2d_color(with_alpha(surface, 1.0));
    let clear: D2D1_COLOR_F = to_d2d_color(with_alpha(surface, 0.0));
    let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: solid }, D2D1_GRADIENT_STOP { position: 1.0, color: clear }];
    let (from, to): (D2D_POINT_2F, D2D_POINT_2F) = if opaque_left {
        (point(rect.left, 0.0), point(rect.right, 0.0))
    } else {
        (point(rect.right, 0.0), point(rect.left, 0.0))
    };
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to };
    // SAFETY: Valid render target; stops and properties outlive the calls.
    unsafe {
        let Ok(collection) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        if let Ok(brush) = rt.CreateLinearGradientBrush(&props, None, &collection) {
            rt.FillRectangle(&to_d2d_rect(rect), &brush);
        }
    }
}
