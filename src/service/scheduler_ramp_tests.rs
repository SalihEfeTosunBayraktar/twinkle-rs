use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::NaiveDate;

use crate::model::{BrightnessLevel, GeoPoint, MonitorId, MonitorStatus, ScheduleEntry, ScheduleTrigger, UserSettings};
use crate::ports::Clock;
use crate::service::test_mocks::{monitor, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};

const SECOND: Duration = Duration::from_secs(1);
pub(super) const MINUTE: Duration = Duration::from_secs(60);

// Saat, tarih ve UTC farkı ayarlanabilen sahte saat / Mock clock with settable time, date and UTC offset
pub(super) struct Clk(Mutex<(u8, u8, NaiveDate)>);

impl Clk {
    pub(super) fn at(hour: u8, minute: u8, date: (i32, u32, u32)) -> Arc<Self> {
        Arc::new(Self(Mutex::new((hour, minute, NaiveDate::from_ymd_opt(date.0, date.1, date.2).unwrap()))))
    }

    fn set(&self, hour: u8, minute: u8) {
        let mut s = self.0.lock().unwrap();
        (s.0, s.1) = (hour, minute);
    }
}

impl Clock for Clk {
    fn now_hm(&self) -> (u8, u8) {
        let s = self.0.lock().unwrap();
        (s.0, s.1)
    }

    fn today(&self) -> NaiveDate {
        self.0.lock().unwrap().2
    }

    fn utc_offset_min(&self) -> i32 {
        180
    }
}

pub(super) fn entry(id: &str, hour: u8, minute: u8, level: u8, trigger: ScheduleTrigger) -> ScheduleEntry {
    ScheduleEntry { id: id.into(), hour, minute, brightness: BrightnessLevel::clamped(level, 0, 100), enabled: true, trigger }
}

pub(super) fn setup(schedules: Vec<ScheduleEntry>, location: Option<GeoPoint>) -> (BrightnessCoordinator, Arc<MockBackend>) {
    let cfg = test_config();
    let mut settings = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    settings.schedules = schedules;
    settings.location = location;
    let backend = MockBackend::new(vec![monitor("M1", 80, MonitorStatus::Online)]);
    let mut coord =
        BrightnessCoordinator::new(backend.clone(), MockSettingsRepo::new(settings), MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    (coord, backend)
}

pub(super) fn level(coord: &BrightnessCoordinator) -> u8 {
    coord.monitors()[0].brightness.value()
}

#[test]
fn due_slot_ramps_smoothly_instead_of_jumping() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 0, (2026, 12, 18)));
    let t0 = Instant::now();

    assert!(coord.apply_due_schedule_at(&mut scheduler, t0).unwrap().is_some());
    assert!(coord.ramp_active());
    assert!(backend.writes().is_empty(), "starting a ramp must not jump the screen");

    assert!(coord.tick_ramp(t0 + 5 * MINUTE + SECOND));
    let mid = level(&coord);
    assert!((60..=74).contains(&mid), "after a third of 15 min from 80 to 20 expected ~60, got {mid}");
    assert!(coord.tick_ramp(t0 + 15 * MINUTE));
    assert_eq!(level(&coord), 20);
    assert!(!coord.ramp_active(), "ramp ends once the target is written");
    let writes: Vec<u8> = backend.writes().iter().map(|(_, v)| *v).collect();
    assert!(writes.windows(2).all(|w| w[0] >= w[1]), "monotonic descent: {writes:?}");
}

#[test]
fn old_slot_is_applied_instantly_and_zero_ramp_never_ramps() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 40, (2026, 12, 18)));
    coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap();
    assert!(!coord.ramp_active());
    assert_eq!(backend.writes().len(), 1, "40 min past the slot is beyond a 15 min ramp window");
    assert_eq!(level(&coord), 20);
}

#[test]
fn late_start_ramps_only_the_remaining_window() {
    let (mut coord, _backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 10, (2026, 12, 18)));
    let t0 = Instant::now();
    coord.apply_due_schedule_at(&mut scheduler, t0).unwrap();
    assert!(coord.ramp_active());
    coord.tick_ramp(t0 + 5 * MINUTE);
    assert_eq!(level(&coord), 20, "10 of 15 minutes already elapsed leaves a 5 minute ramp");
}

#[test]
fn manual_change_cancels_the_ramp_and_it_does_not_come_back() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 0, (2026, 12, 18)));
    let t0 = Instant::now();
    coord.apply_due_schedule_at(&mut scheduler, t0).unwrap();
    coord.tick_ramp(t0 + 3 * MINUTE);

    coord.set_monitor_brightness(&MonitorId::new("M1").unwrap(), BrightnessLevel::clamped(90, 0, 100)).unwrap();
    assert!(!coord.ramp_active());
    let writes_after_manual = backend.writes().len();
    assert!(!coord.tick_ramp(t0 + 10 * MINUTE));
    assert_eq!(backend.writes().len(), writes_after_manual);
    assert_eq!(level(&coord), 90);
    assert!(coord.apply_due_schedule_at(&mut scheduler, t0 + 10 * MINUTE).unwrap().is_none(), "same slot does not re-fire");
}

#[test]
fn ramp_step_failure_is_retried_until_the_target_lands() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 0, (2026, 12, 18)));
    let t0 = Instant::now();
    coord.apply_due_schedule_at(&mut scheduler, t0).unwrap();

    backend.fail_on("M1");
    assert!(!coord.tick_ramp(t0 + 8 * MINUTE));
    assert!(coord.ramp_active(), "a failed step keeps the ramp alive");
    backend.clear_failure("M1");
    assert!(coord.tick_ramp(t0 + 16 * MINUTE));
    assert_eq!(level(&coord), 20);
}

#[test]
fn single_entry_ramps_again_the_next_day() {
    let (mut coord, _backend) = setup(vec![entry("only", 8, 0, 30, ScheduleTrigger::Fixed)], None);
    let clock = Clk::at(8, 0, (2026, 12, 18));
    let mut scheduler = TimeOfDayScheduler::new(clock.clone());
    let t0 = Instant::now();
    coord.apply_due_schedule_at(&mut scheduler, t0).unwrap();
    coord.tick_ramp(t0 + 16 * MINUTE);
    assert_eq!(level(&coord), 30);

    coord.set_monitor_brightness(&MonitorId::new("M1").unwrap(), BrightnessLevel::clamped(75, 0, 100)).unwrap();
    *clock.0.lock().unwrap() = (8, 0, NaiveDate::from_ymd_opt(2026, 12, 19).unwrap());
    assert!(coord.apply_due_schedule_at(&mut scheduler, t0 + 24 * 60 * MINUTE).unwrap().is_some());
    assert!(coord.ramp_active());
}

#[test]
fn sunrise_and_sunset_entries_follow_the_sun_for_the_saved_location() {
    let istanbul = GeoPoint::from_degrees(41.0082, 28.9784);
    let schedules = vec![
        entry("dawn", 0, 0, 90, ScheduleTrigger::Sunrise { offset_min: 30 }),
        entry("dusk", 0, 0, 25, ScheduleTrigger::Sunset { offset_min: -15 }),
    ];
    let (mut coord, _backend) = setup(schedules.clone(), istanbul);
    let clock = Clk::at(5, 40, (2026, 6, 21));
    let mut scheduler = TimeOfDayScheduler::new(clock.clone());
    let t0 = Instant::now();

    // 05:32 doğuş + 30 dk = 06:02; 05:40'ta henüz gelmedi, önceki günün "dusk" dilimi etkin
    // sunrise 05:32 + 30 min = 06:02; at 05:40 it is not due, so yesterday's "dusk" slot is active
    scheduler.set_location(istanbul);
    assert_eq!(scheduler.evaluate(&schedules).unwrap().id, "dusk");
    clock.set(6, 10);
    let due = coord.apply_due_schedule_at(&mut scheduler, t0).unwrap().unwrap();
    assert_eq!(due.id, "dawn");
    clock.set(20, 30);
    assert_eq!(coord.apply_due_schedule_at(&mut scheduler, t0).unwrap().unwrap().id, "dusk", "20:40 sunset - 15 min = 20:25");
}

#[test]
fn solar_entries_without_a_location_are_skipped_calmly() {
    let schedules = vec![entry("dawn", 0, 0, 90, ScheduleTrigger::Sunrise { offset_min: 0 })];
    let (mut coord, backend) = setup(schedules, None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(12, 0, (2026, 6, 21)));
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_none());
    assert!(backend.writes().is_empty());
}

#[test]
fn polar_night_skips_a_sunrise_entry_but_fixed_entries_still_run() {
    let tromso = GeoPoint::from_degrees(69.6492, 18.9553);
    let schedules = vec![
        entry("dawn", 0, 0, 90, ScheduleTrigger::Sunrise { offset_min: 0 }),
        entry("fixed", 9, 0, 55, ScheduleTrigger::Fixed),
    ];
    let (mut coord, _backend) = setup(schedules, tromso);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(12, 0, (2026, 12, 21)));
    let due = coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().unwrap();
    assert_eq!(due.id, "fixed");
}
