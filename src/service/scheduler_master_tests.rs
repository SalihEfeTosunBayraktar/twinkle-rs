use std::time::Instant;

use crate::model::ScheduleTrigger;
use crate::service::scheduler_ramp_tests::{entry, level, setup, Clk, MINUTE};
use crate::service::TimeOfDayScheduler;

#[test]
fn master_off_applies_nothing_and_cancel_stops_the_ramp() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(22, 0, (2026, 12, 18)));
    let t0 = Instant::now();
    coord.apply_due_schedule_at(&mut scheduler, t0).unwrap();
    assert!(coord.ramp_active());

    let mut off = coord.settings().clone();
    off.time_based_enabled = false;
    coord.update_settings(off).unwrap();
    coord.cancel_schedule_ramp();
    assert!(!coord.ramp_active());
    assert!(!coord.tick_ramp(t0 + 5 * MINUTE));
    scheduler.reset();
    assert!(coord.apply_due_schedule_at(&mut scheduler, t0 + 6 * MINUTE).unwrap().is_none());
    assert!(backend.writes().is_empty(), "no hardware writes from the schedule while off");
    assert_eq!(level(&coord), 80);
}

#[test]
fn master_back_on_applies_the_currently_due_slot_like_a_startup() {
    let (mut coord, backend) = setup(vec![entry("night", 22, 0, 20, ScheduleTrigger::Fixed)], None);
    let mut off = coord.settings().clone();
    off.time_based_enabled = false;
    coord.update_settings(off).unwrap();
    let clock = Clk::at(23, 0, (2026, 12, 18));
    let mut scheduler = TimeOfDayScheduler::new(clock.clone());
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_none());

    let mut on = coord.settings().clone();
    on.time_based_enabled = true;
    coord.update_settings(on).unwrap();
    scheduler.reset();
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_some());
    assert_eq!(backend.writes().len(), 1, "an hour past the slot lands instantly, no stale replay of older slots");
    assert_eq!(level(&coord), 20);
}
