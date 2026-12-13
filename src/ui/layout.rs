use std::collections::HashSet;

use crate::config::UiConfig;
use crate::model::MonitorId;
pub use crate::ui::geometry::{brightness_to_x, compute_flyout_origin, x_to_brightness, RectF};
pub use crate::ui::layout_main::{ContrastRowLayout, MonitorRowLayout};
use crate::ui::layout_main::{build_main_layout, hit_test_main};
use crate::ui::layout_settings::{build_settings_layout, hit_test_settings, SettingsLayout};
use crate::ui::state::{HitTarget, UiSnapshot, UiView};

// Düzen içi standart ölçüler (DIP) / Standard internal layout metrics in DIPs
pub const HEADER_HEIGHT: f32 = 34.0;
pub const HEADER_ICON_BTN_SIZE: f32 = 30.0;
pub const HEADER_BTN_GAP: f32 = 6.0;
pub const SECTION_GAP: f32 = 10.0;
const ERROR_BANNER_HEIGHT: f32 = 34.0;

#[derive(Debug, Clone)]
pub struct HeaderLayout {
    pub title_rect: RectF,
    pub back_btn: Option<RectF>,
    pub link_btn: Option<RectF>,
    pub refresh_btn: Option<RectF>,
    pub settings_btn: Option<RectF>,
}

#[derive(Debug, Clone)]
pub struct FlyoutLayout {
    pub width: f32,
    pub height: f32,
    pub header: HeaderLayout,
    pub error_banner: Option<RectF>,
    pub monitor_rows: Vec<MonitorRowLayout>,
    pub empty_state_rect: Option<RectF>,
    pub empty_refresh_btn: Option<RectF>,
    pub settings: Option<SettingsLayout>,
}

// Görünüme, monitör sayısına ve genişletilen satırlara göre dinamik panel düzenini hesaplar
// Computes dynamic flyout geometry from view, monitor count, expanded rows, and UiConfig
pub fn compute_layout(
    ui: &UiConfig,
    view: UiView,
    snapshot: &UiSnapshot,
    expanded: &HashSet<MonitorId>,
) -> FlyoutLayout {
    let width = ui.flyout_width as f32;
    let pad = ui.flyout_padding as f32;
    let content_w = (width - pad * 2.0).max(120.0);
    let header = build_header(view, pad, content_w);
    let mut cursor_y = pad + HEADER_HEIGHT + SECTION_GAP;

    let error_banner = snapshot.error.as_ref().map(|_| {
        let rect = RectF::from_xywh(pad, cursor_y, content_w, ERROR_BANNER_HEIGHT);
        cursor_y += ERROR_BANNER_HEIGHT + SECTION_GAP;
        rect
    });

    match view {
        UiView::Main => build_main_layout(ui, cursor_y, header, error_banner, snapshot, expanded),
        UiView::Settings => build_settings_layout(ui, cursor_y, header, error_banner, snapshot),
    }
}

fn build_header(view: UiView, pad: f32, content_w: f32) -> HeaderLayout {
    let btn_y = pad + (HEADER_HEIGHT - HEADER_ICON_BTN_SIZE) * 0.5;
    if view == UiView::Settings {
        let back = RectF::from_xywh(pad, btn_y, HEADER_ICON_BTN_SIZE, HEADER_ICON_BTN_SIZE);
        let title_x = back.right + HEADER_BTN_GAP;
        return HeaderLayout {
            title_rect: RectF::from_xywh(title_x, pad, content_w - (title_x - pad), HEADER_HEIGHT),
            back_btn: Some(back),
            link_btn: None,
            refresh_btn: None,
            settings_btn: None,
        };
    }
    let right = pad + content_w;
    let settings = RectF::from_xywh(right - HEADER_ICON_BTN_SIZE, btn_y, HEADER_ICON_BTN_SIZE, HEADER_ICON_BTN_SIZE);
    let refresh = RectF::from_xywh(settings.left - HEADER_BTN_GAP - HEADER_ICON_BTN_SIZE, btn_y, HEADER_ICON_BTN_SIZE, HEADER_ICON_BTN_SIZE);
    let link = RectF::from_xywh(refresh.left - HEADER_BTN_GAP - HEADER_ICON_BTN_SIZE, btn_y, HEADER_ICON_BTN_SIZE, HEADER_ICON_BTN_SIZE);
    HeaderLayout {
        title_rect: RectF::from_xywh(pad, pad, (link.left - pad - HEADER_BTN_GAP).max(40.0), HEADER_HEIGHT),
        back_btn: None,
        link_btn: Some(link),
        refresh_btn: Some(refresh),
        settings_btn: Some(settings),
    }
}

// Verilen DIP koordinatının hangi etkileşimli bileşene denk geldiğini bulur
// Hit-tests a DIP coordinate against all interactive controls in the current layout
pub fn hit_test(layout: &FlyoutLayout, x: f32, y: f32) -> Option<HitTarget> {
    let header_checks = [
        (layout.header.back_btn, HitTarget::BackButton),
        (layout.header.link_btn, HitTarget::LinkButton),
        (layout.header.refresh_btn, HitTarget::RefreshButton),
        (layout.header.settings_btn, HitTarget::SettingsButton),
    ];
    if let Some(hit) = header_checks
        .into_iter()
        .find_map(|(rect, target)| rect.is_some_and(|r| r.contains(x, y)).then_some(target))
    {
        return Some(hit);
    }
    if let Some(hit) = hit_test_main(&layout.monitor_rows, x, y) {
        return Some(hit);
    }
    if layout.empty_refresh_btn.is_some_and(|r| r.contains(x, y)) {
        return Some(HitTarget::EmptyRefreshButton);
    }
    layout.settings.as_ref().and_then(|s| hit_test_settings(s, x, y))
}
