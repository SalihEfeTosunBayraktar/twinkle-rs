use std::time::{Duration, Instant};

use super::ramp::{lerp_level, Ramp};
use crate::model::MonitorId;

const SECOND: Duration = Duration::from_secs(1);

fn id(name: &str) -> MonitorId {
    MonitorId::new(name).unwrap()
}

#[test]
fn lerp_hits_endpoints_midpoint_and_both_directions() {
    let total = 100 * SECOND;
    assert_eq!(lerp_level(20, 80, Duration::ZERO, total), 20);
    assert_eq!(lerp_level(20, 80, 50 * SECOND, total), 50);
    assert_eq!(lerp_level(20, 80, total, total), 80);
    assert_eq!(lerp_level(80, 20, 25 * SECOND, total), 65);
    assert_eq!(lerp_level(80, 20, 500 * SECOND, total), 20);
}

#[test]
fn zero_duration_jumps_straight_to_the_target() {
    assert_eq!(lerp_level(10, 90, Duration::ZERO, Duration::ZERO), 90);
}

#[test]
fn due_lists_only_monitors_whose_value_changed_since_the_last_write() {
    let t0 = Instant::now();
    let mut ramp = Ramp::new(t0, 100 * SECOND, vec![(id("A"), 0, 100), (id("B"), 50, 50)], 3);
    assert!(ramp.due(t0).is_empty(), "nothing moves at t=0 and a constant leg never writes");
    let due = ramp.due(t0 + 10 * SECOND);
    assert_eq!(due, vec![(id("A"), 10)]);
    ramp.confirm(&id("A"), 10);
    assert!(ramp.due(t0 + 10 * SECOND).is_empty(), "confirmed value is not rewritten");
    assert_eq!(ramp.due(t0 + 11 * SECOND), vec![(id("A"), 11)]);
}

#[test]
fn failed_write_is_retried_because_it_was_never_confirmed() {
    let t0 = Instant::now();
    let ramp = Ramp::new(t0, 100 * SECOND, vec![(id("A"), 0, 100)], 3);
    assert_eq!(ramp.due(t0 + 40 * SECOND), vec![(id("A"), 40)]);
    assert_eq!(ramp.due(t0 + 41 * SECOND), vec![(id("A"), 41)]);
}

#[test]
fn ramp_finishes_only_after_time_is_up_and_the_target_is_written() {
    let t0 = Instant::now();
    let mut ramp = Ramp::new(t0, 10 * SECOND, vec![(id("A"), 0, 10)], 2);
    assert!(!ramp.is_finished(t0 + 5 * SECOND));
    assert!(!ramp.is_finished(t0 + 10 * SECOND), "time is up but 10 is not written yet (retry 1 of 2 used)");
    ramp.confirm(&id("A"), 10);
    assert!(ramp.is_finished(t0 + 11 * SECOND));
}

#[test]
fn final_write_retries_are_bounded() {
    let t0 = Instant::now();
    let mut ramp = Ramp::new(t0, 10 * SECOND, vec![(id("A"), 0, 10)], 2);
    assert!(!ramp.is_finished(t0 + 10 * SECOND));
    assert!(ramp.is_finished(t0 + 11 * SECOND), "second failed final attempt gives up");
}

#[test]
fn dropped_monitor_no_longer_blocks_the_end() {
    let t0 = Instant::now();
    let mut ramp = Ramp::new(t0, 10 * SECOND, vec![(id("A"), 0, 10)], 5);
    ramp.drop_leg(&id("A"));
    assert!(ramp.is_finished(t0 + 10 * SECOND));
    assert!(ramp.targets().is_empty());
}
