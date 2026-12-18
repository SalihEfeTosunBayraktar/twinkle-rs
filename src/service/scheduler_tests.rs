use std::sync::{Arc, Mutex};

use chrono::NaiveDate;

use crate::model::{BrightnessLevel, MonitorStatus, ScheduleEntry, UserSettings};
use crate::ports::Clock;
use crate::service::test_mocks::{monitor, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};

struct MockClock(Mutex<(u8, u8, NaiveDate)>);

impl MockClock {
    fn new(hour: u8, minute: u8) -> Arc<Self> {
        let day = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        Arc::new(Self(Mutex::new((hour, minute, day))))
    }

    fn set(&self, hour: u8, minute: u8) {
        let mut state = self.0.lock().unwrap();
        state.0 = hour;
        state.1 = minute;
    }

    fn next_day(&self) {
        let mut state = self.0.lock().unwrap();
        state.2 = state.2.succ_opt().unwrap();
    }
}

impl Clock for MockClock {
    fn now_hm(&self) -> (u8, u8) {
        let state = self.0.lock().unwrap();
        (state.0, state.1)
    }

    fn today(&self) -> NaiveDate {
        self.0.lock().unwrap().2
    }
}

fn entry(id: &str, hour: u8, minute: u8, level: u8, enabled: bool) -> ScheduleEntry {
    ScheduleEntry {
        id: id.to_string(),
        hour,
        minute,
        brightness: BrightnessLevel::clamped(level, 0, 100),
        enabled,
        trigger: Default::default(),
    }
}

// Değerlendirir ve başarılı uygulamayı simüle ederek dilimi işaretler
// Evaluates and marks the slot as applied, simulating a successful write
fn fire(scheduler: &mut TimeOfDayScheduler, schedules: &[ScheduleEntry]) -> Option<ScheduleEntry> {
    let due = scheduler.evaluate(schedules)?;
    scheduler.mark_applied(schedules);
    Some(due)
}

#[test]
fn exact_match_and_between_slots_select_expected_entry() {
    let clock = MockClock::new(7, 0);
    let mut scheduler = TimeOfDayScheduler::new(clock.clone());
    let schedules = vec![entry("morning", 7, 0, 80, true), entry("evening", 21, 0, 30, true)];

    assert_eq!(fire(&mut scheduler, &schedules).unwrap().id, "morning");
    clock.set(14, 30);
    // Manuel ayarla çakışmamak için aynı dilimde tekrar tetiklenmemeli
    // Must not re-trigger within the same slot so manual adjustments stick
    assert!(fire(&mut scheduler, &schedules).is_none());

    clock.set(21, 0);
    assert_eq!(fire(&mut scheduler, &schedules).unwrap().id, "evening");
}

#[test]
fn midnight_wrap_around_picks_previous_day_latest_entry() {
    let clock = MockClock::new(2, 15);
    let mut scheduler = TimeOfDayScheduler::new(clock);
    let schedules = vec![entry("morning", 7, 30, 85, true), entry("night", 22, 0, 20, true)];

    let active = fire(&mut scheduler, &schedules).unwrap();
    assert_eq!(active.id, "night");
    assert_eq!(active.brightness.value(), 20);
}

#[test]
fn disabled_entries_are_ignored_and_reset_re_enables_firing() {
    let clock = MockClock::new(22, 30);
    let mut scheduler = TimeOfDayScheduler::new(clock);
    let schedules = vec![entry("morning", 8, 0, 80, true), entry("night", 22, 0, 20, false)];

    assert_eq!(fire(&mut scheduler, &schedules).unwrap().id, "morning");
    assert!(fire(&mut scheduler, &schedules).is_none());

    scheduler.reset();
    assert_eq!(fire(&mut scheduler, &schedules).unwrap().id, "morning");
}

#[test]
fn single_entry_re_fires_next_day() {
    let clock = MockClock::new(8, 0);
    let mut scheduler = TimeOfDayScheduler::new(clock.clone());
    let schedules = vec![entry("only", 8, 0, 60, true)];

    assert!(fire(&mut scheduler, &schedules).is_some());
    clock.set(13, 0);
    assert!(fire(&mut scheduler, &schedules).is_none());

    // Gece yarısı sonrası aynı dilim tekrar tetiklenmemeli, ertesi gün 08:00'de tetiklenmeli
    // Past midnight the same slot must stay quiet; the next day's 08:00 must fire again
    clock.next_day();
    clock.set(0, 30);
    assert!(fire(&mut scheduler, &schedules).is_none());
    clock.set(8, 0);
    assert!(fire(&mut scheduler, &schedules).is_some());
}

#[test]
fn unmarked_slot_keeps_being_due() {
    let clock = MockClock::new(8, 0);
    let scheduler = TimeOfDayScheduler::new(clock);
    let schedules = vec![entry("only", 8, 0, 60, true)];

    assert!(scheduler.evaluate(&schedules).is_some());
    assert!(scheduler.evaluate(&schedules).is_some());
}

#[test]
fn failed_apply_retries_on_next_poll() {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.schedules.push(entry("morning", 8, 0, 40, true));
    initial.ramp_minutes = Some(0);
    let backend = MockBackend::new(vec![monitor("M1", 80, MonitorStatus::Online)]);
    let repo = MockSettingsRepo::new(initial);
    let mut coord =
        BrightnessCoordinator::new(backend.clone(), repo, MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    let mut scheduler = TimeOfDayScheduler::new(MockClock::new(8, 5));

    backend.fail_on("M1");
    assert!(coord.apply_due_schedule(&mut scheduler).is_err());

    backend.clear_failure("M1");
    assert!(coord.apply_due_schedule(&mut scheduler).unwrap().is_some());
    assert_eq!(coord.monitors()[0].brightness.value(), 40);
    assert!(coord.apply_due_schedule(&mut scheduler).unwrap().is_none());
}
