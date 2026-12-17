use windows::Win32::Foundation::RECT;

use crate::config::{ConfigBundle, OsdConfig};
use crate::model::{BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus};
use crate::ui::osd_logic::{
    bar_fraction, compute_osd_origin, osd_alpha, osd_content, osd_layout, osd_value_text,
};

fn mon(name: &str, level: u8) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(name).unwrap(),
        name: name.to_string(),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Online,
        brightness: BrightnessLevel::clamped(level, 0, 100),
        contrast: None,
        is_internal: false,
    }
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

#[test]
fn alpha_is_opaque_while_idle_then_fades_monotonically_to_gone() {
    assert_eq!(osd_alpha(0, 1200, 250), Some(255));
    assert_eq!(osd_alpha(1199, 1200, 250), Some(255));
    assert_eq!(osd_alpha(1200, 1200, 250), Some(255));
    let mut prev = 255u8;
    for step in 1..250u64 {
        let a = osd_alpha(1200 + step, 1200, 250).expect("still fading");
        assert!(a <= prev, "alpha must never increase while fading");
        prev = a;
    }
    let mid = osd_alpha(1325, 1200, 250).unwrap();
    assert!((120..=135).contains(&mid), "smoothstep midpoint is ~half alpha, got {mid}");
    assert_eq!(osd_alpha(1450, 1200, 250), None);
    assert_eq!(osd_alpha(99_999, 1200, 250), None);
}

#[test]
fn alpha_survives_zero_fade_duration() {
    assert_eq!(osd_alpha(10, 10, 0), Some(255));
    assert_eq!(osd_alpha(11, 10, 0), None);
}

#[test]
fn origin_centers_above_tray_icon() {
    let work = rect(0, 0, 1920, 1040);
    let tray = rect(1700, 1040, 1724, 1080);
    let (x, y) = compute_osd_origin(tray, work, (232, 72), 12, 8);
    assert_eq!(x, 1712 - 116);
    assert_eq!(y, 1040 - 12 - 72, "sits one gap above the icon");
    let (_, low_y) = compute_osd_origin(rect(1700, 1200, 1724, 1240), work, (232, 72), 12, 8);
    assert_eq!(low_y, 1040 - 8 - 72, "clamped so the OSD stays inside the work area");
}

#[test]
fn origin_clamps_to_right_edge_and_flips_below_for_top_taskbar() {
    let work = rect(0, 48, 1920, 1080);
    let tray = rect(1890, 0, 1914, 48);
    let (x, y) = compute_osd_origin(tray, work, (232, 72), 12, 8);
    assert_eq!(x, 1920 - 8 - 232);
    assert_eq!(y, 48 + 12, "no room above: placed below the icon");
}

#[test]
fn origin_stays_inside_tiny_work_area() {
    let work = rect(0, 0, 100, 50);
    let (x, y) = compute_osd_origin(rect(40, 50, 60, 70), work, (232, 72), 12, 8);
    assert_eq!((x, y), (8, 8));
}

#[test]
fn bar_fraction_maps_bounds() {
    assert_eq!(bar_fraction(0, 0, 100), 0.0);
    assert_eq!(bar_fraction(100, 0, 100), 1.0);
    assert!((bar_fraction(25, 0, 100) - 0.25).abs() < 1e-6);
    assert_eq!(bar_fraction(5, 10, 90), 0.0);
    assert_eq!(bar_fraction(50, 50, 50), 0.0);
}

#[test]
fn content_uses_monitor_name_all_label_and_localized_percent() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let monitors = [mon("Dell U2720Q", 40), mon("Laptop", 60)];
    let tr = &bundle.locales.tr;
    let one = osd_content(tr, &monitors, Some(1), 5, None, (0, 100));
    assert_eq!((one.label.as_str(), one.value, one.target), ("Laptop", 65, Some(1)));
    let all = osd_content(&bundle.locales.en, &monitors, None, -5, None, (0, 100));
    assert_eq!(all.label, bundle.locales.en.flyout.all_displays);
    assert_eq!(all.value, 45, "mean of 40 and 60 minus one step");
    assert_eq!(osd_value_text(65, tr), "65%");
}

#[test]
fn content_continues_from_live_value_on_same_target_only() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let monitors = [mon("A", 40), mon("B", 60)];
    let l = &bundle.locales.en;
    let cont = osd_content(l, &monitors, Some(0), 5, Some((Some(0), 55)), (0, 100));
    assert_eq!(cont.value, 60, "stale snapshot must not override the live OSD value");
    let other = osd_content(l, &monitors, Some(1), 5, Some((Some(0), 55)), (0, 100));
    assert_eq!(other.value, 65, "target change re-reads the snapshot");
}

#[test]
fn content_clamps_and_resets_out_of_range_target() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let monitors = [mon("A", 98)];
    let l = &bundle.locales.en;
    assert_eq!(osd_content(l, &monitors, Some(0), 5, None, (0, 100)).value, 100);
    assert_eq!(osd_content(l, &monitors, Some(0), -200, None, (0, 100)).value, 0);
    let stale = osd_content(l, &monitors, Some(4), 5, None, (0, 100));
    assert_eq!((stale.target, stale.label.as_str()), (None, l.flyout.all_displays.as_str()));
}

#[test]
fn layout_stays_inside_card_without_overlap() {
    let cfg = OsdConfig::default();
    let lay = osd_layout(&cfg);
    assert!(lay.name.right <= lay.value.left + 0.01);
    assert!(lay.icon.right <= lay.name.left + 0.01);
    assert!(lay.bar.bottom <= cfg.height - cfg.padding + 0.01);
    assert!(lay.value.right <= cfg.width - cfg.padding + 0.01);
    assert!(lay.bar.top >= lay.name.bottom);
}
