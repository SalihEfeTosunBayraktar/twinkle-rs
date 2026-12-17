use std::collections::HashSet;

use crate::config::UiConfig;
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus,
    ScheduleEntry, ThemeMode, UserSettings,
};
use crate::ui::layout::{
    brightness_to_x, compute_flyout_origin, compute_layout, hit_test, x_to_brightness, RectF,
};
use crate::ui::state::{HitTarget, UiSnapshot, UiView};

fn sample_ui_config() -> UiConfig {
    UiConfig {
        flyout_width: 360,
        flyout_padding: 16,
        row_height: 64,
        corner_radius: 12,
        max_schedules: 5,
    }
}

fn sample_monitor(id: &str, brightness: u8) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(),
        name: id.to_string(),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Online,
        brightness: BrightnessLevel::clamped(brightness, 0, 100),
        contrast: None,
        is_internal: false,
    }
}

fn sample_snapshot(monitor_count: usize) -> UiSnapshot {
    let monitors = (0..monitor_count)
        .map(|i| sample_monitor(&format!("MON{i}"), 50))
        .collect();
    UiSnapshot {
        monitors,
        settings: UserSettings::with_defaults(ThemeMode::System, Language::Tr),
        loading: false,
        error: None,
    }
}

#[test]
fn slider_value_and_x_roundtrip_across_full_range() {
    let track = RectF::from_xywh(25.0, 80.0, 310.0, 4.0);
    for value in [0_u8, 1, 25, 50, 73, 99, 100] {
        let x = brightness_to_x(track, value, 0, 100);
        assert_eq!(x_to_brightness(track, x, 0, 100), value);
    }
    assert_eq!(x_to_brightness(track, track.left - 50.0, 10, 90), 10);
    assert_eq!(x_to_brightness(track, track.right + 50.0, 10, 90), 90);
}

#[test]
fn main_view_hit_tests_header_and_monitor_sliders() {
    let empty_exp = HashSet::new();
    let layout = compute_layout(&sample_ui_config(), UiView::Main, &sample_snapshot(2), &empty_exp);
    assert_eq!(layout.monitor_rows.len(), 2);

    let link = layout.header.link_btn.unwrap();
    let refresh = layout.header.refresh_btn.unwrap();
    let settings = layout.header.settings_btn.unwrap();
    assert_eq!(
        hit_test(&layout, link.center_x(), link.center_y()),
        Some(HitTarget::LinkButton)
    );
    assert_eq!(
        hit_test(&layout, refresh.center_x(), refresh.center_y()),
        Some(HitTarget::RefreshButton)
    );
    assert_eq!(
        hit_test(&layout, settings.center_x(), settings.center_y()),
        Some(HitTarget::SettingsButton)
    );

    let row1 = &layout.monitor_rows[1];
    assert_eq!(
        hit_test(&layout, row1.slider_hit.center_x(), row1.slider_hit.center_y()),
        Some(HitTarget::MonitorSlider(1))
    );
}

#[test]
fn flyout_height_grows_with_monitor_count_and_error_banner() {
    let ui = sample_ui_config();
    let empty_exp = HashSet::new();
    let one = compute_layout(&ui, UiView::Main, &sample_snapshot(1), &empty_exp);
    let three = compute_layout(&ui, UiView::Main, &sample_snapshot(3), &empty_exp);
    assert!(three.height > one.height);

    let mut with_error = sample_snapshot(1);
    with_error.error = Some(std::sync::Arc::new(crate::model::AppError::Ui("DDC timeout".into())));
    let err_layout = compute_layout(&ui, UiView::Main, &with_error, &empty_exp);
    assert!(err_layout.height > one.height);
    assert!(err_layout.error_banner.is_some());
}

#[test]
fn empty_state_exposes_refresh_button_when_not_loading() {
    let ui = sample_ui_config();
    let empty_exp = HashSet::new();
    let empty = sample_snapshot(0);
    let layout = compute_layout(&ui, UiView::Main, &empty, &empty_exp);
    let btn = layout.empty_refresh_btn.unwrap();
    assert_eq!(
        hit_test(&layout, btn.center_x(), btn.center_y()),
        Some(HitTarget::EmptyRefreshButton)
    );

    let mut loading = sample_snapshot(0);
    loading.loading = true;
    let loading_layout = compute_layout(&ui, UiView::Main, &loading, &empty_exp);
    assert!(loading_layout.empty_refresh_btn.is_none());
}

#[test]
fn settings_view_hit_tests_toggles_and_segments() {
    let empty_exp = HashSet::new();
    let layout = compute_layout(&sample_ui_config(), UiView::Settings, &sample_snapshot(1), &empty_exp);
    let back = layout.header.back_btn.unwrap();
    assert_eq!(hit_test(&layout, back.center_x(), back.center_y()), Some(HitTarget::BackButton));

    let s = layout.settings.as_ref().unwrap();
    assert_eq!(
        hit_test(&layout, s.autostart_toggle.center_x(), s.autostart_toggle.center_y()),
        Some(HitTarget::AutostartToggle)
    );
    let (dark_mode, dark_rect) = s.theme_options[2];
    assert_eq!(dark_mode, ThemeMode::Dark);
    assert_eq!(
        hit_test(&layout, dark_rect.center_x(), dark_rect.center_y()),
        Some(HitTarget::ThemeOption(ThemeMode::Dark))
    );
    let (en_lang, en_rect) = s.language_options[1];
    assert_eq!(en_lang, Language::En);
    assert_eq!(
        hit_test(&layout, en_rect.center_x(), en_rect.center_y()),
        Some(HitTarget::LanguageOption(Language::En))
    );
}

#[test]
fn settings_view_hit_tests_schedules_draft_and_focus_order() {
    let mut snap = sample_snapshot(1);
    snap.settings.schedules.push(ScheduleEntry {
        id: "night".into(),
        hour: 22,
        minute: 0,
        brightness: BrightnessLevel::clamped(30, 0, 100),
        enabled: true,
    });
    let empty_exp = HashSet::new();
    let layout = compute_layout(&sample_ui_config(), UiView::Settings, &snap, &empty_exp);
    let s = layout.settings.as_ref().unwrap();
    let sched = &s.schedule_rows[0];
    assert_eq!(
        hit_test(&layout, sched.toggle_rect.center_x(), sched.toggle_rect.center_y()),
        Some(HitTarget::ScheduleToggle(0))
    );
    assert_eq!(
        hit_test(&layout, sched.delete_rect.center_x(), sched.delete_rect.center_y()),
        Some(HitTarget::ScheduleDelete(0))
    );
    assert_eq!(hit_test(&layout, s.draft_row.time_input.center_x(), s.draft_row.time_input.center_y()), Some(HitTarget::DraftTimeInput));
    assert_eq!(hit_test(&layout, s.draft_row.brightness_input.center_x(), s.draft_row.brightness_input.center_y()), Some(HitTarget::DraftBrightnessInput));
    assert_eq!(hit_test(&layout, s.draft_row.add_btn.center_x(), s.draft_row.add_btn.center_y()), Some(HitTarget::DraftAddButton));
    assert!(s.draft_row.time_input.right < s.draft_row.brightness_input.left);
    assert!(s.draft_row.brightness_input.right < s.draft_row.add_btn.left);

    let order = crate::ui::input_actions::settings_focus_order(&snap, 5);
    assert_eq!(order.first(), Some(&HitTarget::BackButton));
    assert!(order.contains(&HitTarget::ScheduleToggle(0)));
    assert_eq!(&order[order.len() - 3..], &[HitTarget::DraftTimeInput, HitTarget::DraftBrightnessInput, HitTarget::DraftAddButton]);
    assert!(!crate::ui::input_actions::settings_focus_order(&snap, 1).contains(&HitTarget::DraftAddButton));
}

#[test]
fn flyout_origin_anchors_bottom_right_within_work_area() {
    let work = RectF::from_xywh(0.0, 0.0, 1920.0, 1032.0);
    let (x, y) = compute_flyout_origin(work, 360, 220, 12);
    assert_eq!(x, 1920 - 360 - 12);
    assert_eq!(y, 1032 - 220 - 12);
}

#[test]
fn expandable_contrast_row_appears_only_when_supported_and_expanded() {
    let ui = sample_ui_config();
    let mut snap = sample_snapshot(2);
    snap.monitors[1].contrast = Some(BrightnessLevel::clamped(50, 0, 100));

    let collapsed = compute_layout(&ui, UiView::Main, &snap, &HashSet::new());
    assert!(collapsed.monitor_rows[0].expand_btn.is_none());
    let exp_btn = collapsed.monitor_rows[1].expand_btn.unwrap();
    assert!(collapsed.monitor_rows[1].contrast.is_none());
    assert_eq!(
        hit_test(&collapsed, exp_btn.center_x(), exp_btn.center_y()),
        Some(HitTarget::MonitorExpand(1))
    );

    let expanded_set = HashSet::from([snap.monitors[1].id.clone()]);
    let expanded = compute_layout(&ui, UiView::Main, &snap, &expanded_set);
    assert!(expanded.height > collapsed.height);
    let c_row = expanded.monitor_rows[1].contrast.as_ref().unwrap();
    assert_eq!(
        hit_test(&expanded, c_row.slider_hit.center_x(), c_row.slider_hit.center_y()),
        Some(HitTarget::MonitorContrastSlider(1))
    );
}
