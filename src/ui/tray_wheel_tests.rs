use std::sync::atomic::{AtomicI32, Ordering};

use windows::Win32::Foundation::{POINT, RECT};

use crate::config::ConfigBundle;
use crate::model::{
    BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, UserSettings,
};
use crate::service::test_mocks::{
    monitor, test_config, MockAutostart, MockBackend, MockClock, MockSettingsRepo,
};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::UiCommand;
use crate::ui::tray_wheel::{
    accumulate_wheel_delta, clamp_utf16, cycle_tray_target, format_tray_tooltip, is_wheel_burst_start, pack_tray_wheel,
    point_in_rect, resolve_tray_wheel_command, unpack_tray_wheel, TRAY_TIP_MAX_UTF16, WHEEL_DELTA,
};
use crate::ui::worker_commands::execute_command;

fn sample_monitor(name: &str, level: u8) -> MonitorInfo {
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

#[test]
fn cycle_tray_target_wraps_cleanly_for_multiple_and_empty_monitors() {
    assert_eq!(cycle_tray_target(None, 0), None);
    assert_eq!(cycle_tray_target(Some(0), 0), None);

    assert_eq!(cycle_tray_target(None, 2), Some(0));
    assert_eq!(cycle_tray_target(Some(0), 2), Some(1));
    assert_eq!(cycle_tray_target(Some(1), 2), None);
    // Monitör sayısı azaldığında sınır dışı dizin Tüm Ekranlar'a döner
    // Out-of-range index wraps back to All Displays when monitor count shrinks
    assert_eq!(cycle_tray_target(Some(4), 2), None);
}

#[test]
fn point_in_rect_uses_half_open_bounds() {
    let rect = RECT { left: 100, top: 200, right: 124, bottom: 224 };
    assert!(point_in_rect(POINT { x: 100, y: 200 }, rect));
    assert!(point_in_rect(POINT { x: 123, y: 223 }, rect));
    assert!(!point_in_rect(POINT { x: 124, y: 210 }, rect));
    assert!(!point_in_rect(POINT { x: 110, y: 224 }, rect));
    assert!(!point_in_rect(POINT { x: 99, y: 200 }, rect));
}

#[test]
fn pack_and_unpack_tray_wheel_roundtrips_all_variants() {
    for (notch, idx) in [(-1, None), (1, None), (1, Some(0)), (-1, Some(8))] {
        let (w, l) = pack_tray_wheel(notch, idx);
        assert_eq!(unpack_tray_wheel(w, l), (notch, idx));
    }
}

#[test]
fn format_tray_tooltip_uses_locale_and_clamps_to_win32_limit() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let monitors = vec![sample_monitor("BOE0B9E", 55), sample_monitor("H25T7", 80)];

    assert_eq!(
        format_tray_tooltip(&bundle.locales.tr, &monitors, None),
        "RustyTwinkles · Tüm Ekranlar"
    );
    assert_eq!(
        format_tray_tooltip(&bundle.locales.en, &monitors, None),
        "RustyTwinkles · All Displays"
    );
    assert_eq!(
        format_tray_tooltip(&bundle.locales.tr, &monitors, Some(0)),
        "RustyTwinkles · BOE0B9E (55%)"
    );
    assert_eq!(
        format_tray_tooltip(&bundle.locales.en, &monitors, Some(5)),
        "RustyTwinkles · All Displays"
    );

    let long_name = "Ö".repeat(200);
    let long_monitors = vec![sample_monitor(&long_name, 75)];
    let tip = format_tray_tooltip(&bundle.locales.tr, &long_monitors, Some(0));
    assert_eq!(tip.encode_utf16().count(), TRAY_TIP_MAX_UTF16);
    assert!(clamp_utf16(&"a".repeat(200), 127).encode_utf16().count() <= 127);

    // 2 birimlik UTF-16 vekil çifti 127 sınırını aşmadan güvenli biçimde kırpılmalı
    // A 2-unit UTF-16 surrogate pair at the 127 boundary must not overflow max units
    let boundary = format!("{}{}", "a".repeat(126), "\u{1F31E}");
    let clamped = clamp_utf16(&boundary, TRAY_TIP_MAX_UTF16);
    assert_eq!(clamped.encode_utf16().count(), 126);
}

#[test]
fn resolve_tray_wheel_command_routes_explicit_target_and_all_displays() {
    let monitors = vec![sample_monitor("BOE0B9E", 55), sample_monitor("H25T7", 80)];
    let mut target = None;

    assert!(matches!(
        resolve_tray_wheel_command(&monitors, &mut target, None, 5),
        Some(UiCommand::StepAll(5))
    ));

    target = Some(1);
    assert!(matches!(
        resolve_tray_wheel_command(&monitors, &mut target, None, -5),
        Some(UiCommand::StepMonitorIndividual { ref id, delta: -5 }) if id.as_str() == "H25T7"
    ));

    // Ctrl+1 açık dizini mevcut orta tık hedefini geçersiz kılar
    // Explicit Ctrl+1 index overrides active middle-click target without mutating it
    assert!(matches!(
        resolve_tray_wheel_command(&monitors, &mut target, Some(0), 5),
        Some(UiCommand::StepMonitorIndividual { ref id, delta: 5 }) if id.as_str() == "BOE0B9E"
    ));
    assert_eq!(target, Some(1));

    // Sınır dışı açık dizin güvenli boş işlem döndürür; geçersiz orta tık hedefi Tüm Ekranlar'a döner
    // Out-of-range explicit index is a no-op; stale cycled target resets to All Displays
    assert!(resolve_tray_wheel_command(&monitors, &mut target, Some(4), 5).is_none());
    assert_eq!(target, Some(1));

    target = Some(4);
    assert!(matches!(
        resolve_tray_wheel_command(&monitors, &mut target, None, 5),
        Some(UiCommand::StepAll(5))
    ));
    assert_eq!(target, None);
    assert!(resolve_tray_wheel_command(&[], &mut target, None, 5).is_none());
    assert!(resolve_tray_wheel_command(&monitors, &mut target, None, 0).is_none());
}

#[test]
fn execute_command_step_monitor_individual_ignores_linked_mode() {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.linked = true;
    let backend = MockBackend::new(vec![
        monitor("BOE0B9E", 50, MonitorStatus::Online),
        monitor("H25T7", 60, MonitorStatus::Online),
    ]);
    let mut coord = BrightnessCoordinator::new(
        backend.clone(),
        MockSettingsRepo::new(initial),
        MockAutostart::new(),
        cfg,
    )
    .unwrap();
    coord.refresh_monitors().unwrap();
    let mut scheduler = TimeOfDayScheduler::new(MockClock::new(12, 0));

    let first_id = MonitorId::new("BOE0B9E").unwrap();
    execute_command(
        UiCommand::StepMonitorIndividual { id: first_id.clone(), delta: 10 },
        &mut coord,
        &mut scheduler,
    )
    .unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 60);
    assert_eq!(coord.monitors()[1].brightness.value(), 60);
    assert_eq!(backend.writes(), vec![(first_id, 60)]);

    execute_command(UiCommand::StepAll(-5), &mut coord, &mut scheduler).unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 55);
    assert_eq!(coord.monitors()[1].brightness.value(), 55);
}

#[test]
fn accumulate_wheel_delta_handles_sub_notches_remainders_and_reversals() {
    let acc = AtomicI32::new(0);
    // Alt-çentikler 120 birime ulaşana kadar adım üretmemeli
    // High-res sub-notches must accumulate without emitting until reaching WHEEL_DELTA (120)
    assert_eq!(accumulate_wheel_delta(&acc, 30), 0);
    assert_eq!(acc.load(Ordering::Relaxed), 30);
    assert_eq!(accumulate_wheel_delta(&acc, 60), 0);
    assert_eq!(acc.load(Ordering::Relaxed), 90);
    assert_eq!(accumulate_wheel_delta(&acc, 50), 1);
    assert_eq!(acc.load(Ordering::Relaxed), 20);

    // Kalan +20 üzerine tam çentik + fazlası doğru kalan bırakmalı
    // Remainder +20 plus multi-notch delta emits exact notches and preserves new remainder
    assert_eq!(accumulate_wheel_delta(&acc, WHEEL_DELTA * 2 + 10), 2);
    assert_eq!(acc.load(Ordering::Relaxed), 30);

    // Yön tersine dönünce önceki pozitif kalıntı sıfırlanmalı
    // Reversing scroll direction discards stale positive remainder before accumulating
    assert_eq!(accumulate_wheel_delta(&acc, -40), 0);
    assert_eq!(acc.load(Ordering::Relaxed), -40);
    assert_eq!(accumulate_wheel_delta(&acc, -WHEEL_DELTA), -1);
    assert_eq!(acc.load(Ordering::Relaxed), -40);
    assert_eq!(accumulate_wheel_delta(&acc, 0), 0);
    assert_eq!(acc.load(Ordering::Relaxed), -40);
}

#[test]
fn wheel_burst_starts_after_idle_gap_only() {
    let t0 = std::time::Instant::now();
    let later = |ms| t0 + std::time::Duration::from_millis(ms);
    assert!(is_wheel_burst_start(None, t0, 2000));
    assert!(!is_wheel_burst_start(Some(t0), later(300), 2000));
    assert!(is_wheel_burst_start(Some(t0), later(2000), 2000));
}
