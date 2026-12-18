use crate::model::{BrightnessLevel, MonitorStatus, ScheduleEntry, UserSettings};
use crate::service::test_mocks::{
    monitor, test_config, MockAutostart, MockBackend, MockClock, MockSettingsRepo,
};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};

#[test]
fn autostart_toggle_and_schedule_application_sync_state_once() {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.schedules.push(ScheduleEntry {
        id: "evening".into(), hour: 20, minute: 0,
        brightness: BrightnessLevel::clamped(30, 0, 100), enabled: true,
        trigger: Default::default(),
    });
    initial.ramp_minutes = Some(0);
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
fn startup_repairs_autostart_only_when_enabled() {
    let cfg = test_config();
    let stored = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    let enabled = MockAutostart::with_enabled(true);
    BrightnessCoordinator::new(
        MockBackend::new(vec![]), MockSettingsRepo::new(stored.clone()), enabled.clone(), cfg.clone(),
    ).unwrap();
    assert_eq!(enabled.repairs(), 1);

    let disabled = MockAutostart::with_enabled(false);
    BrightnessCoordinator::new(
        MockBackend::new(vec![]), MockSettingsRepo::new(stored), disabled.clone(), cfg,
    ).unwrap();
    assert_eq!(disabled.repairs(), 0);
}
