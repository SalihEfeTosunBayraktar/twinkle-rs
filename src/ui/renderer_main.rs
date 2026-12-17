use crate::model::{AppError, MonitorInfo, MonitorStatus};
use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_circle, fill_rounded_rect};
use crate::ui::icons::{
    draw_back_arrow, draw_chevron, draw_gear, draw_laptop, draw_link, draw_monitor, draw_refresh,
};
use crate::ui::layout::{brightness_to_x, ContrastRowLayout, MonitorRowLayout, RectF};
use crate::ui::renderer::RenderCtx;
use crate::ui::state::{HitTarget, UiView};

const BUTTON_RADIUS: f32 = 6.0;
const STATUS_DOT_RADIUS: f32 = 3.5;

pub fn draw_header(ctx: &RenderCtx<'_>) {
    let b = ctx.brushes;
    let icon_fmt = &ctx.formats.icon;
    let title = match ctx.interaction.view {
        UiView::Main => &ctx.locale.app.title,
        UiView::Settings => &ctx.locale.settings.title,
    };
    draw_text(ctx.rt, title, &ctx.formats.title_left, ctx.layout.header.title_rect, &b.text_pri);

    if let Some(back) = ctx.layout.header.back_btn {
        draw_header_btn(ctx, back, HitTarget::BackButton, false);
        draw_back_arrow(ctx.rt, icon_fmt, back, &b.text_pri);
    }
    if let Some(link) = ctx.layout.header.link_btn {
        let active = ctx.snapshot.settings.linked;
        let hovered = ctx.interaction.hovered == Some(HitTarget::LinkButton);
        draw_header_btn(ctx, link, HitTarget::LinkButton, active);
        let glyph_brush = if active { &b.accent } else if hovered { &b.text_pri } else { &b.text_sec };
        draw_link(ctx.rt, icon_fmt, link, glyph_brush);
    }
    if let Some(refresh) = ctx.layout.header.refresh_btn {
        draw_header_btn(ctx, refresh, HitTarget::RefreshButton, false);
        draw_refresh(ctx.rt, icon_fmt, refresh, &b.text_pri);
    }
    if let Some(settings) = ctx.layout.header.settings_btn {
        draw_header_btn(ctx, settings, HitTarget::SettingsButton, false);
        draw_gear(ctx.rt, icon_fmt, settings, &b.text_pri);
    }
}

fn draw_header_btn(ctx: &RenderCtx<'_>, rect: RectF, target: HitTarget, active: bool) {
    let hovered = ctx.interaction.hovered == Some(target);
    let focused = ctx.interaction.focused_target == Some(target);
    if active {
        fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &ctx.brushes.accent_subtle);
        draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, 1.2, &ctx.brushes.accent);
    } else if hovered {
        fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &ctx.brushes.elevated);
        draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, 1.0, &ctx.brushes.border);
    }
    if focused {
        draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, 1.6, &ctx.brushes.focus);
    }
}

pub fn draw_error_banner(ctx: &RenderCtx<'_>, rect: RectF, err: &AppError) {
    fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &ctx.brushes.elevated);
    draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, 1.0, &ctx.brushes.offline);
    let status = &ctx.locale.status;
    let text = format!("{}: {}", status.error_prefix, crate::config::localized_error(err, status));
    let inset = RectF::from_xywh(rect.left + 8.0, rect.top, (rect.width() - 16.0).max(20.0), rect.height());
    draw_text(ctx.rt, &text, &ctx.formats.caption_left, inset, &ctx.brushes.offline);
}

pub fn draw_empty_or_loading(ctx: &RenderCtx<'_>, rect: RectF) {
    let msg = if ctx.snapshot.loading {
        &ctx.locale.status.loading
    } else {
        &ctx.locale.status.empty_monitors
    };
    let msg_rect = RectF::from_xywh(rect.left, rect.top + 12.0, rect.width(), 28.0);
    draw_text(ctx.rt, msg, &ctx.formats.body_center, msg_rect, &ctx.brushes.text_sec);

    if let Some(btn) = ctx.layout.empty_refresh_btn {
        let hovered = ctx.interaction.hovered == Some(HitTarget::EmptyRefreshButton);
        let focused = ctx.interaction.focused_target == Some(HitTarget::EmptyRefreshButton);
        fill_rounded_rect(ctx.rt, btn, BUTTON_RADIUS, &ctx.brushes.elevated);
        let stroke = if focused { &ctx.brushes.focus } else { &ctx.brushes.border };
        let width = if focused { 1.6 } else if hovered { 1.4 } else { 1.0 };
        draw_rounded_rect(ctx.rt, btn, BUTTON_RADIUS, width, stroke);
        draw_text(ctx.rt, &ctx.locale.tray.refresh_monitors, &ctx.formats.body_center, btn, &ctx.brushes.text_pri);
    }
}

pub fn draw_monitor_row(
    ctx: &RenderCtx<'_>,
    idx: usize,
    row: &MonitorRowLayout,
    monitor: &MonitorInfo,
    focused: bool,
) {
    if focused {
        let ring = RectF::from_xywh(
            row.bounds.left - 4.0,
            row.bounds.top - 2.0,
            row.bounds.width() + 8.0,
            row.bounds.height() + 4.0,
        );
        draw_rounded_rect(ctx.rt, ring, BUTTON_RADIUS, 1.4, &ctx.brushes.focus);
    }
    let value = ctx.interaction.display_brightness(monitor);
    draw_monitor_header(ctx, idx, row, monitor, value);
    draw_slider_track(ctx, row.slider_track, value);
    if let (Some(c_row), Some(c_val)) = (&row.contrast, ctx.interaction.display_contrast(monitor)) {
        draw_contrast_subrow(ctx, idx, c_row, c_val);
    }
}

fn draw_monitor_header(
    ctx: &RenderCtx<'_>,
    idx: usize,
    row: &MonitorRowLayout,
    monitor: &MonitorInfo,
    value: u8,
) {
    let b = ctx.brushes;
    let icon_fmt = &ctx.formats.icon;
    if monitor.is_internal {
        draw_laptop(ctx.rt, icon_fmt, row.icon_rect, &b.text_pri);
    } else {
        draw_monitor(ctx.rt, icon_fmt, row.icon_rect, &b.text_pri);
    }
    // Sakin arayüz: yalnızca Recovering veya Offline durumunda durum işareti gösterilir
    // Calm UI: surface status badge ONLY when monitor is Recovering or Offline
    let name_text = match monitor.status {
        MonitorStatus::Online => monitor.name.clone(),
        MonitorStatus::Recovering => format!("{} · {}", monitor.name, ctx.locale.status.monitor_recovering),
        MonitorStatus::Offline => format!("{} · {}", monitor.name, ctx.locale.status.monitor_offline),
    };
    draw_text(ctx.rt, &name_text, &ctx.formats.body_left, row.name_rect, &b.text_pri);
    if monitor.status != MonitorStatus::Online {
        let dot_b = if monitor.status == MonitorStatus::Recovering { &b.recovering } else { &b.offline };
        fill_circle(ctx.rt, row.value_rect.left - 6.0, row.name_rect.center_y(), STATUS_DOT_RADIUS, dot_b);
    }
    draw_text(ctx.rt, &value.to_string(), &ctx.formats.value_right, row.value_rect, &b.text_pri);
    if let Some(expand_rect) = row.expand_btn {
        let expanded = ctx.interaction.expanded_monitors.contains(&monitor.id);
        draw_header_btn(ctx, expand_rect, HitTarget::MonitorExpand(idx), expanded);
        draw_chevron(ctx.rt, icon_fmt, expand_rect, expanded, if expanded { &b.accent } else { &b.text_sec });
    }
}

fn draw_contrast_subrow(
    ctx: &RenderCtx<'_>,
    idx: usize,
    sub: &ContrastRowLayout,
    value: u8,
) {
    let focused = ctx.interaction.focused_target == Some(HitTarget::MonitorContrastSlider(idx));
    if focused {
        let ring = RectF::from_xywh(sub.bounds.left - 2.0, sub.bounds.top, sub.bounds.width() + 4.0, sub.bounds.height());
        draw_rounded_rect(ctx.rt, ring, BUTTON_RADIUS, 1.4, &ctx.brushes.focus);
    }
    draw_text(ctx.rt, &ctx.locale.flyout.contrast_label, &ctx.formats.caption_left, sub.label_rect, &ctx.brushes.text_sec);
    draw_text(ctx.rt, &value.to_string(), &ctx.formats.value_right, sub.value_rect, &ctx.brushes.text_pri);
    draw_slider_track(ctx, sub.slider_track, value);
}

fn draw_slider_track(ctx: &RenderCtx<'_>, track: RectF, value: u8) {
    let b = ctx.brushes;
    let track_h = ctx.theme.slider.track_height;
    let track_r = track_h * 0.5;
    let track_rect = RectF::from_xywh(track.left, track.center_y() - track_r, track.width(), track_h);
    fill_rounded_rect(ctx.rt, track_rect, track_r, &b.track);

    let thumb_x = brightness_to_x(
        track_rect,
        value,
        ctx.app.brightness.min_brightness,
        ctx.app.brightness.max_brightness,
    );
    let fill_rect = RectF::from_xywh(track_rect.left, track_rect.top, (thumb_x - track_rect.left).max(0.0), track_h);
    if fill_rect.width() > 0.5 {
        fill_rounded_rect(ctx.rt, fill_rect, track_r, &b.fill);
    }
    fill_circle(ctx.rt, thumb_x, track_rect.center_y(), ctx.theme.slider.thumb_radius, &b.thumb);
    fill_circle(ctx.rt, thumb_x, track_rect.center_y(), ctx.theme.slider.thumb_inner_radius, &b.fill);
}
