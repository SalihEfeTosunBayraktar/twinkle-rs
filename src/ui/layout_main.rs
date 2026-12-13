use std::collections::HashSet;

use crate::config::UiConfig;
use crate::model::MonitorId;
use crate::ui::geometry::RectF;
use crate::ui::layout::{FlyoutLayout, HeaderLayout};
use crate::ui::state::{HitTarget, UiSnapshot};

const EMPTY_STATE_HEIGHT: f32 = 96.0;
const EMPTY_BTN_WIDTH: f32 = 148.0;
const EMPTY_BTN_HEIGHT: f32 = 32.0;
const SLIDER_HIT_HEIGHT: f32 = 24.0;
const VALUE_COL_WIDTH: f32 = 38.0;
const ICON_COL_WIDTH: f32 = 22.0;
const EXPAND_BTN_SIZE: f32 = 22.0;
const CONTRAST_SUBROW_HEIGHT: f32 = 46.0;

#[derive(Debug, Clone)]
pub struct ContrastRowLayout {
    pub bounds: RectF,
    pub label_rect: RectF,
    pub value_rect: RectF,
    pub slider_track: RectF,
    pub slider_hit: RectF,
}

#[derive(Debug, Clone)]
pub struct MonitorRowLayout {
    pub bounds: RectF,
    pub icon_rect: RectF,
    pub name_rect: RectF,
    pub value_rect: RectF,
    pub expand_btn: Option<RectF>,
    pub slider_track: RectF,
    pub slider_hit: RectF,
    pub contrast: Option<ContrastRowLayout>,
}

pub fn build_main_layout(
    ui: &UiConfig,
    mut y: f32,
    header: HeaderLayout,
    error_banner: Option<RectF>,
    snapshot: &UiSnapshot,
    expanded: &HashSet<MonitorId>,
) -> FlyoutLayout {
    let width = ui.flyout_width as f32;
    let pad = ui.flyout_padding as f32;
    let content_w = (width - pad * 2.0).max(120.0);

    if snapshot.monitors.is_empty() {
        return build_empty_layout(width, pad, content_w, y, header, error_banner, snapshot.loading);
    }

    let base_h = ui.row_height as f32;
    let mut rows = Vec::with_capacity(snapshot.monitors.len());
    for mon in &snapshot.monitors {
        let has_contrast = mon.contrast.is_some();
        let is_expanded = has_contrast && expanded.contains(&mon.id);
        let row_h = base_h + if is_expanded { CONTRAST_SUBROW_HEIGHT } else { 0.0 };
        rows.push(build_monitor_row(RectF::from_xywh(pad, y, content_w, row_h), base_h, content_w, has_contrast, is_expanded));
        y += row_h + 6.0;
    }

    FlyoutLayout {
        width,
        height: (y - 6.0) + pad,
        header,
        error_banner,
        monitor_rows: rows,
        empty_state_rect: None,
        empty_refresh_btn: None,
        settings: None,
    }
}

fn build_empty_layout(
    width: f32,
    pad: f32,
    content_w: f32,
    y: f32,
    header: HeaderLayout,
    error_banner: Option<RectF>,
    loading: bool,
) -> FlyoutLayout {
    let empty_rect = RectF::from_xywh(pad, y, content_w, EMPTY_STATE_HEIGHT);
    let btn_x = pad + (content_w - EMPTY_BTN_WIDTH) * 0.5;
    let btn_y = empty_rect.bottom - EMPTY_BTN_HEIGHT - 8.0;
    let empty_btn = (!loading)
        .then(|| RectF::from_xywh(btn_x, btn_y, EMPTY_BTN_WIDTH, EMPTY_BTN_HEIGHT));
    FlyoutLayout {
        width,
        height: empty_rect.bottom + pad,
        header,
        error_banner,
        monitor_rows: Vec::new(),
        empty_state_rect: Some(empty_rect),
        empty_refresh_btn: empty_btn,
        settings: None,
    }
}

fn build_monitor_row(
    bounds: RectF,
    base_h: f32,
    content_w: f32,
    has_contrast: bool,
    is_expanded: bool,
) -> MonitorRowLayout {
    let top_h = 24.0;
    let icon_rect = RectF::from_xywh(bounds.left, bounds.top + 4.0, ICON_COL_WIDTH, top_h);
    let expand_btn = has_contrast.then(|| {
        RectF::from_xywh(bounds.right - EXPAND_BTN_SIZE, bounds.top + 3.0, EXPAND_BTN_SIZE, EXPAND_BTN_SIZE)
    });
    let value_right = expand_btn.map_or(bounds.right, |b| b.left - 2.0);
    let value_rect = RectF::from_xywh(value_right - VALUE_COL_WIDTH, bounds.top + 2.0, VALUE_COL_WIDTH, top_h);
    let name_rect = RectF::from_xywh(
        icon_rect.right + 6.0,
        bounds.top + 2.0,
        (value_rect.left - icon_rect.right - 12.0).max(40.0),
        top_h,
    );
    let track_y = bounds.top + base_h - 16.0;
    let slider_track = RectF::from_xywh(bounds.left + 9.0, track_y, (content_w - 18.0).max(40.0), 4.0);
    let slider_hit = RectF::from_xywh(bounds.left, track_y - (SLIDER_HIT_HEIGHT - 4.0) * 0.5, content_w, SLIDER_HIT_HEIGHT);
    let contrast = is_expanded.then(|| build_contrast_subrow(bounds, base_h, content_w));
    MonitorRowLayout { bounds, icon_rect, name_rect, value_rect, expand_btn, slider_track, slider_hit, contrast }
}

fn build_contrast_subrow(bounds: RectF, base_h: f32, content_w: f32) -> ContrastRowLayout {
    let sub_top = bounds.top + base_h;
    let sub_bounds = RectF::from_xywh(bounds.left, sub_top, content_w, CONTRAST_SUBROW_HEIGHT);
    let label_rect = RectF::from_xywh(bounds.left + 9.0, sub_top + 2.0, (content_w - VALUE_COL_WIDTH - 18.0).max(40.0), 20.0);
    let value_rect = RectF::from_xywh(bounds.right - VALUE_COL_WIDTH, sub_top + 1.0, VALUE_COL_WIDTH, 20.0);
    let track_y = sub_bounds.bottom - 14.0;
    let slider_track = RectF::from_xywh(bounds.left + 9.0, track_y, (content_w - 18.0).max(40.0), 4.0);
    let slider_hit = RectF::from_xywh(bounds.left, track_y - (SLIDER_HIT_HEIGHT - 4.0) * 0.5, content_w, SLIDER_HIT_HEIGHT);
    ContrastRowLayout { bounds: sub_bounds, label_rect, value_rect, slider_track, slider_hit }
}

pub fn hit_test_main(rows: &[MonitorRowLayout], x: f32, y: f32) -> Option<HitTarget> {
    for (idx, row) in rows.iter().enumerate() {
        if row.expand_btn.is_some_and(|r| r.contains(x, y)) {
            return Some(HitTarget::MonitorExpand(idx));
        }
        if row.slider_hit.contains(x, y) {
            return Some(HitTarget::MonitorSlider(idx));
        }
        if row.contrast.as_ref().is_some_and(|c| c.slider_hit.contains(x, y)) {
            return Some(HitTarget::MonitorContrastSlider(idx));
        }
    }
    None
}
