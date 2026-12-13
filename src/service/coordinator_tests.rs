use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::{BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, ScheduleEntry, UserSettings};
use crate::service::test_mocks::{
    monitor, monitor_with_contrast, test_config, MockAutostart, MockBackend, MockClock,
    MockSettingsRepo,
};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};

fn setup(monitors: Vec<MonitorInfo>) -> (BrightnessCoordinator, Arc<MockBackend>) {
    let cfg = test_config();
    let backend = MockBackend::new(monitors);
    let repo = MockSettingsRepo::new(UserSettings::with_defaults(
        cfg.app.default_theme,
        cfg.app.default_language,
    ));
    let mut coord =
        BrightnessCoordinator::new(backend.clone(), repo, MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    (coord, backend)
}

#[test]
fn unlinked_mode_updates_only_target_monitor() {
    let (mut coord, backend) = setup(vec![
        monitor("M1", 50, MonitorStatus::Online),
        monitor("M2", 60, MonitorStatus::Online),
    ]);
    let m1 = MonitorId::new("M1").unwrap();
    coord.set_monitor_brightness(&m1, BrightnessLevel::clamped(80, 0, 100)).unwrap();

    assert_eq!(backend.writes(), vec![(m1, 80)]);
    assert_eq!(coord.monitors()[0].brightness.value(), 80);
    assert_eq!(coord.monitors()[1].brightness.value(), 60);
}

#[test]
fn linked_mode_applies_offsets_and_clamps_to_config_bounds() {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.linked = true;
    initial.per_monitor_offsets = BTreeMap::from([
        (MonitorId::new("M1").unwrap(), 15),
        (MonitorId::new("M2").unwrap(), -10),
    ]);
    let backend = MockBackend::new(vec![
        monitor("M1", 40, MonitorStatus::Online),
        monitor("M2", 40, MonitorStatus::Online),
        monitor("M3", 40, MonitorStatus::Offline),
    ]);
    let mut coord = BrightnessCoordinator::new(
        backend.clone(), MockSettingsRepo::new(initial), MockAutostart::new(), cfg,
    ).unwrap();
    coord.refresh_monitors().unwrap();

    let m1 = MonitorId::new("M1").unwrap();
    coord.set_monitor_brightness(&m1, BrightnessLevel::clamped(95, 0, 100)).unwrap();

    assert_eq!(coord.monitors()[0].brightness.value(), 100);
    assert_eq!(coord.monitors()[1].brightness.value(), 85);
    assert_eq!(coord.monitors()[2].brightness.value(), 40);
    assert_eq!(backend.writes().len(), 2);
}

#[test]
fn partial_backend_failure_updates_healthy_and_marks_failed_recovering() {
    let (mut coord, backend) = setup(vec![
        monitor("M1", 50, MonitorStatus::Online),
        monitor("M2", 50, MonitorStatus::Online),
    ]);
    backend.fail_on("M1");
    assert!(coord.set_linked_brightness(BrightnessLevel::clamped(70, 0, 100)).is_err());
    assert_eq!(coord.monitors()[0].status, MonitorStatus::Recovering);
    assert_eq!(coord.monitors()[0].brightness.value(), 50);
    assert_eq!(coord.monitors()[1].status, MonitorStatus::Online);
    assert_eq!(coord.monitors()[1].brightness.value(), 70);
}

#[test]
fn autostart_toggle_and_schedule_application_sync_state_once() {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.schedules.push(ScheduleEntry {
        id: "evening".into(), hour: 20, minute: 0,
        brightness: BrightnessLevel::clamped(30, 0, 100), enabled: true,
    });
    let backend = MockBackend::new(vec![monitor("M1", 80, MonitorStatus::Online)]);
    let repo = MockSettingsRepo::new(initial);
    let autostart = MockAutostart::new();
    let mut coord =
        BrightnessCoordinator::new(backend.clone(), repo.clone(), autostart.clone(), cfg).unwrap();
    coord.refresh_monitors().unwrap();

    coord.set_autostart(true).unwrap();
    assert!(autostart.enabled() && repo.saved().autostart && repo.saves() == 1);
    coord.toggle_linked(true).unwrap();
    assert!(repo.saved().linked && repo.saves() == 2);

    let mut scheduler = TimeOfDayScheduler::new(MockClock::new(20, 15));
    assert!(coord.apply_due_schedule(&mut scheduler).unwrap().is_some());
    assert_eq!(coord.monitors()[0].brightness.value(), 30);
    // İkinci çağrıda aynı dilim tekrar uygulanmamalı / Same slot must not re-apply
    assert!(coord.apply_due_schedule(&mut scheduler).unwrap().is_none());
    assert_eq!(backend.writes().len(), 1);
}

#[test]
fn step_all_adjusts_only_online_monitors_with_clamping() {
    let (mut coord, backend) = setup(vec![
        monitor("M1", 95, MonitorStatus::Online),
        monitor("M2", 10, MonitorStatus::Online),
        monitor("M3", 50, MonitorStatus::Offline),
    ]);
    coord.step_all(10).unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 100);
    assert_eq!(coord.monitors()[1].brightness.value(), 20);
    assert_eq!(coord.monitors()[2].brightness.value(), 50);

    coord.step_all(-30).unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 70);
    assert_eq!(coord.monitors()[1].brightness.value(), 0);
    assert_eq!(backend.writes().len(), 4);
}

#[test]
fn recovering_monitor_is_retried_in_linked_mode_and_returns_online() {
    let (mut coord, backend) = setup(vec![
        monitor("M1", 50, MonitorStatus::Online),
        monitor("M2", 50, MonitorStatus::Online),
    ]);
    backend.fail_on("M1");
    assert!(coord.set_linked_brightness(BrightnessLevel::clamped(70, 0, 100)).is_err());
    assert_eq!(coord.monitors()[0].status, MonitorStatus::Recovering);

    // Donanım toparlandığında sonraki bağlı yazım M1'i yeniden dener ve Online yapar
    // Once hardware recovers, the next linked write retries M1 and restores Online status
    backend.clear_failure("M1");
    coord.set_linked_brightness(BrightnessLevel::clamped(85, 0, 100)).unwrap();
    assert_eq!(coord.monitors()[0].status, MonitorStatus::Online);
    assert_eq!(coord.monitors()[0].brightness.value(), 85);
    assert_eq!(coord.monitors()[1].brightness.value(), 85);
}

#[test]
fn startup_reconciles_autostart_with_os_registry_state() {
    let cfg = test_config();
    let mut stored = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    stored.autostart = true;

    let coord_disabled = BrightnessCoordinator::new(
        MockBackend::new(vec![]), MockSettingsRepo::new(stored.clone()),
        MockAutostart::with_enabled(false), cfg.clone(),
    ).unwrap();
    assert!(!coord_disabled.settings().autostart);

    let coord_fallback = BrightnessCoordinator::new(
        MockBackend::new(vec![]), MockSettingsRepo::new(stored),
        MockAutostart::failing_query(), cfg,
    ).unwrap();
    assert!(coord_fallback.settings().autostart);
}

#[test]
fn contrast_update_is_per_monitor_clamped_and_handles_failures() {
    let mut cfg = test_config();
    cfg.brightness.min_brightness = 10;
    cfg.brightness.max_brightness = 90;
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.linked = true;
    let backend = MockBackend::new(vec![
        monitor_with_contrast("M1", 50, Some(50), MonitorStatus::Online),
        monitor_with_contrast("M2", 50, Some(60), MonitorStatus::Online),
    ]);
    let mut coord = BrightnessCoordinator::new(
        backend.clone(), MockSettingsRepo::new(initial), MockAutostart::new(), cfg,
    ).unwrap();
    coord.refresh_monitors().unwrap();

    let m1 = MonitorId::new("M1").unwrap();
    coord.set_monitor_contrast(&m1, BrightnessLevel::clamped(100, 0, 100)).unwrap();
    assert_eq!(backend.contrast_writes(), vec![(m1.clone(), 90)]);
    assert_eq!(coord.monitors()[0].contrast.map(BrightnessLevel::value), Some(90));
    assert_eq!(coord.monitors()[1].contrast.map(BrightnessLevel::value), Some(60));

    backend.fail_on("M1");
    assert!(coord.set_monitor_contrast(&m1, BrightnessLevel::clamped(40, 0, 100)).is_err());
    assert_eq!(coord.monitors()[0].status, MonitorStatus::Recovering);
}

#[test]
fn step_monitor_individual_bypasses_linked_mode_and_clamps() {
    let mut cfg = test_config();
    cfg.brightness.min_brightness = 10;
    cfg.brightness.max_brightness = 90;
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.linked = true;
    let backend = MockBackend::new(vec![
        monitor("M1", 50, MonitorStatus::Online),
        monitor("M2", 60, MonitorStatus::Online),
    ]);
    let mut coord = BrightnessCoordinator::new(
        backend.clone(), MockSettingsRepo::new(initial), MockAutostart::new(), cfg,
    ).unwrap();
    coord.refresh_monitors().unwrap();

    let m1 = MonitorId::new("M1").unwrap();
    coord.step_monitor_individual(&m1, 50).unwrap();
    assert_eq!(backend.writes(), vec![(m1.clone(), 90)]);
    assert_eq!(coord.monitors()[0].brightness.value(), 90);
    assert_eq!(coord.monitors()[1].brightness.value(), 60);

    coord.step_monitor_individual(&m1, -100).unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 10);
    assert_eq!(coord.monitors()[1].brightness.value(), 60);

    let unknown = MonitorId::new("MISSING").unwrap();
    assert!(coord.step_monitor_individual(&unknown, 5).is_err());
}
