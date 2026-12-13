use crate::ui::d2d_helpers::{
    draw_rounded_rect, draw_text, fill_rounded_rect, measure_text_width,
};
use crate::ui::layout::RectF;
use crate::ui::renderer::RenderCtx;
use crate::ui::state::HitTarget;

// İpucu balonu yerleşim ve görünüm sabitleri (DIP) / Tooltip pill geometry constants (DIPs)
const TOOLTIP_PAD_X: f32 = 8.0;
const TOOLTIP_HEIGHT: f32 = 24.0;
const TOOLTIP_GAP: f32 = 6.0;
const TOOLTIP_MARGIN: f32 = 6.0;
const TOOLTIP_RADIUS: f32 = 6.0;
const TOOLTIP_BORDER_STROKE: f32 = 1.0;
const TOOLTIP_MIN_WIDTH: f32 = 24.0;

// Üzerine gelinen simge düğmesi için yerelleştirilmiş ipucu balonunu çizer
// Renders a localized floating tooltip pill for the currently hovered icon button
pub fn draw_tooltip(ctx: &RenderCtx<'_>) {
    let Some((anchor, text)) = resolve_tooltip(ctx) else {
        return;
    };
    if text.trim().is_empty() {
        return;
    }
    let text_w = measure_text_width(ctx.dwrite, text, &ctx.formats.caption_center);
    let rect = compute_tooltip_rect(anchor, text_w, ctx.layout.width, ctx.layout.height);
    fill_rounded_rect(ctx.rt, rect, TOOLTIP_RADIUS, &ctx.brushes.elevated);
    draw_rounded_rect(ctx.rt, rect, TOOLTIP_RADIUS, TOOLTIP_BORDER_STROKE, &ctx.brushes.border);
    draw_text(ctx.rt, text, &ctx.formats.caption_center, rect, &ctx.brushes.text_pri);
}

// Aktif hover hedefini çapa dikdörtgeni ve yerelleştirilmiş metinle eşleştirir
// Maps the active hovered target to its anchor rectangle and localized label
fn resolve_tooltip<'a>(ctx: &'a RenderCtx<'_>) -> Option<(RectF, &'a str)> {
    if ctx.interaction.dragging_monitor.is_some() || ctx.interaction.dragging_contrast.is_some() {
        return None;
    }
    match ctx.interaction.hovered? {
        HitTarget::LinkButton => {
            let rect = ctx.layout.header.link_btn?;
            let text = if ctx.snapshot.settings.linked {
                non_empty_or(&ctx.locale.flyout.unlink_tooltip, &ctx.locale.tray.unlink_displays)
            } else {
                non_empty_or(&ctx.locale.flyout.link_tooltip, &ctx.locale.tray.link_displays)
            };
            Some((rect, text))
        }
        HitTarget::RefreshButton => {
            Some((ctx.layout.header.refresh_btn?, ctx.locale.flyout.refresh_tooltip.as_str()))
        }
        HitTarget::SettingsButton => {
            Some((ctx.layout.header.settings_btn?, ctx.locale.flyout.settings_tooltip.as_str()))
        }
        HitTarget::BackButton => {
            Some((ctx.layout.header.back_btn?, ctx.locale.flyout.back_tooltip.as_str()))
        }
        HitTarget::MonitorExpand(idx) => {
            let rect = ctx.layout.monitor_rows.get(idx)?.expand_btn?;
            Some((rect, ctx.locale.flyout.contrast_label.as_str()))
        }
        HitTarget::ScheduleDelete(idx) => {
            let rect = ctx.layout.settings.as_ref()?.schedule_rows.get(idx)?.delete_rect;
            Some((rect, ctx.locale.settings.schedule_remove.as_str()))
        }
        _ => None,
    }
}

fn non_empty_or<'a>(primary: &'a str, fallback: &'a str) -> &'a str {
    if primary.trim().is_empty() { fallback } else { primary }
}

// İpucu balonunu panel sınırları içinde kırpılmayacak biçimde konumlandırır
// Computes the tooltip rectangle clamped strictly inside flyout bounds
pub fn compute_tooltip_rect(anchor: RectF, text_width: f32, layout_w: f32, layout_h: f32) -> RectF {
    let max_w = (layout_w - TOOLTIP_MARGIN * 2.0).max(TOOLTIP_MIN_WIDTH);
    let width = (text_width + TOOLTIP_PAD_X * 2.0).clamp(TOOLTIP_MIN_WIDTH, max_w);
    let max_x = (layout_w - TOOLTIP_MARGIN - width).max(TOOLTIP_MARGIN);
    let x = (anchor.center_x() - width * 0.5).clamp(TOOLTIP_MARGIN, max_x);

    let below_y = anchor.bottom + TOOLTIP_GAP;
    let max_y = (layout_h - TOOLTIP_MARGIN - TOOLTIP_HEIGHT).max(TOOLTIP_MARGIN);
    let y = if below_y + TOOLTIP_HEIGHT <= layout_h - TOOLTIP_MARGIN {
        below_y
    } else {
        (anchor.top - TOOLTIP_GAP - TOOLTIP_HEIGHT).clamp(TOOLTIP_MARGIN, max_y)
    };
    RectF::from_xywh(x, y, width, TOOLTIP_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_clamps_inside_left_edge() {
        let anchor = RectF::from_xywh(14.0, 14.0, 30.0, 30.0);
        let tip = compute_tooltip_rect(anchor, 130.0, 360.0, 260.0);
        assert!(tip.left >= TOOLTIP_MARGIN);
        assert!(tip.right <= 360.0 - TOOLTIP_MARGIN);
        assert!((tip.top - (anchor.bottom + TOOLTIP_GAP)).abs() < 0.01);
    }

    #[test]
    fn tooltip_clamps_inside_right_edge() {
        let anchor = RectF::from_xywh(316.0, 14.0, 30.0, 30.0);
        let tip = compute_tooltip_rect(anchor, 120.0, 360.0, 260.0);
        assert!(tip.left >= TOOLTIP_MARGIN);
        assert!(tip.right <= 360.0 - TOOLTIP_MARGIN);
        assert!((tip.top - (anchor.bottom + TOOLTIP_GAP)).abs() < 0.01);
    }

    #[test]
    fn tooltip_flips_above_when_near_bottom_edge() {
        let anchor = RectF::from_xywh(300.0, 224.0, 26.0, 26.0);
        let tip = compute_tooltip_rect(anchor, 64.0, 360.0, 260.0);
        assert!(tip.bottom <= anchor.top);
        assert!(tip.top >= TOOLTIP_MARGIN);
        assert!(tip.right <= 360.0 - TOOLTIP_MARGIN);
    }
}
