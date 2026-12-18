use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::IdleConfig;
use crate::model::{BrightnessLevel, IdleDimMode, IdleSettings, MonitorId, MonitorStatus, ScheduleEntry, UserSettings};
use crate::ports::ActivityProbe;
use crate::service::idle_logic::{decide, dim_level, resolve, IdleAction, IdleParams};
use crate::service::override_stack::OverrideOwner;
use crate::service::test_mocks::{monitor, MockClock, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::{BrightnessCoordinator, IdleDimmer, TimeOfDayScheduler};

const MIN: Duration = Duration::from_secs(60);
const SEC: Duration = Duration::from_secs(1);

fn params(enabled: bool) -> IdleParams {
    IdleParams { enabled, threshold: 5 * MIN, mode: IdleDimMode::Percent, level: 40, ramp: Duration::ZERO, dim_during_fullscreen: false }
}

#[test]
fn state_machine_dims_only_when_idle_long_enough_and_not_blocked() {
    let p = params(true);
    assert_eq!(decide(false, Some(4 * MIN), false, &p), IdleAction::Nothing);
    assert_eq!(decide(false, Some(5 * MIN), false, &p), IdleAction::Dim);
    assert_eq!(decide(false, Some(9 * MIN), true, &p), IdleAction::Nothing, "fullscreen/presentation blocks dimming");
    assert_eq!(decide(false, None, false, &p), IdleAction::Nothing, "unreadable idle time never dims");
    assert_eq!(decide(false, Some(9 * MIN), false, &params(false)), IdleAction::Nothing);
}

#[test]
fn state_machine_restores_on_input_block_or_disable_and_otherwise_stays() {
    let p = params(true);
    assert_eq!(decide(true, Some(7 * MIN), false, &p), IdleAction::Nothing);
    assert_eq!(decide(true, Some(SEC), false, &p), IdleAction::Restore, "input resets idle below the threshold");
    assert_eq!(decide(true, Some(7 * MIN), true, &p), IdleAction::Restore, "a video or presentation starting restores");
    assert_eq!(decide(true, Some(7 * MIN), false, &params(false)), IdleAction::Restore, "turning the feature off restores");
    assert_eq!(decide(true, None, false, &p), IdleAction::Restore);
}

#[test]
fn dim_level_scales_or_caps_but_never_brightens_or_goes_below_the_floor() {
    assert_eq!(dim_level(80, IdleDimMode::Percent, 40, 0), 32);
    assert_eq!(dim_level(80, IdleDimMode::Absolute, 25, 0), 25);
    assert_eq!(dim_level(20, IdleDimMode::Absolute, 25, 0), 20, "already dimmer than the target: untouched");
    assert_eq!(dim_level(10, IdleDimMode::Percent, 40, 5), 5, "floor");
    assert_eq!(dim_level(3, IdleDimMode::Percent, 40, 5), 3, "floor never raises a dimmer display");
}

#[test]
fn resolve_uses_config_defaults_and_clamps_user_values() {
    let cfg = IdleConfig::default();
    let p = resolve(&IdleSettings::default(), &cfg);
    assert_eq!((p.threshold, p.level, p.ramp), (5 * MIN, 40, 20 * SEC));
    let wild = IdleSettings { minutes: Some(999), level: Some(0), ramp_secs: Some(9999), ..Default::default() };
    let p = resolve(&wild, &cfg);
    assert_eq!((p.threshold, p.level, p.ramp), (60 * MIN, cfg.min_level, 120 * SEC));
}

#[derive(Clone)]
struct FakeProbe(Arc<Mutex<(Option<Duration>, bool, u32)>>);

impl FakeProbe {
    fn new() -> Self {
        Self(Arc::new(Mutex::new((Some(Duration::ZERO), false, 0))))
    }

    fn set(&self, idle: Duration, busy: bool) {
        let mut s = self.0.lock().unwrap();
        (s.0, s.1) = (Some(idle), busy);
    }

    fn calls(&self) -> u32 {
        self.0.lock().unwrap().2
    }
}

impl ActivityProbe for FakeProbe {
    fn idle_for(&self) -> Option<Duration> {
        let mut s = self.0.lock().unwrap();
        s.2 += 1;
        s.0
    }

    fn display_busy(&self) -> bool {
        self.0.lock().unwrap().1
    }
}

struct Rig {
    coord: BrightnessCoordinator,
    backend: Arc<MockBackend>,
    probe: FakeProbe,
    dimmer: IdleDimmer,
    t: Instant,
}

fn rig(idle: IdleSettings, schedules: Vec<ScheduleEntry>) -> Rig {
    let cfg = test_config();
    let mut settings = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    settings.idle = idle;
    settings.schedules = schedules;
    settings.ramp_minutes = Some(0);
    let backend = MockBackend::new(vec![monitor("A", 80, MonitorStatus::Online), monitor("B", 50, MonitorStatus::Online)]);
    let mut coord = BrightnessCoordinator::new(backend.clone(), MockSettingsRepo::new(settings), MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    let probe = FakeProbe::new();
    Rig { coord, backend, dimmer: IdleDimmer::new(Box::new(probe.clone())), probe, t: Instant::now() }
}

fn on() -> IdleSettings {
    IdleSettings { enabled: true, minutes: Some(5), level: Some(50), ramp_secs: Some(0), ..Default::default() }
}

fn levels(r: &Rig) -> Vec<u8> {
    r.coord.monitors().iter().map(|m| m.brightness.value()).collect()
}

fn poll_at(r: &mut Rig, secs: u64) -> bool {
    r.dimmer.poll(&mut r.coord, r.t + Duration::from_secs(secs))
}

#[test]
fn idle_dims_each_monitor_then_input_restores_the_exact_previous_values() {
    let mut r = rig(on(), vec![]);
    r.probe.set(6 * MIN, false);
    assert!(poll_at(&mut r, 0));
    assert_eq!(levels(&r), [40, 25], "percent mode scales each monitor");
    assert!(r.coord.override_active(OverrideOwner::IdleDim));
    r.probe.set(SEC, false);
    assert!(poll_at(&mut r, 1));
    assert_eq!(levels(&r), [80, 50], "input restores instantly");
    assert!(!r.coord.has_overrides());
}

#[test]
fn dimming_ramps_over_the_configured_fade_and_restore_cancels_it() {
    let mut r = rig(IdleSettings { ramp_secs: Some(20), ..on() }, vec![]);
    r.probe.set(6 * MIN, false);
    poll_at(&mut r, 0);
    assert_eq!(levels(&r), [80, 50], "the fade has not moved the screen yet");
    assert!(r.coord.ramp_active());
    assert!(r.coord.tick_ramp(r.t + 10 * SEC));
    assert!(levels(&r)[0] < 80 && levels(&r)[0] > 40);
    r.probe.set(SEC, false);
    poll_at(&mut r, 11);
    assert_eq!(levels(&r), [80, 50]);
    assert!(!r.coord.ramp_active());
}

#[test]
fn fullscreen_blocks_dimming_unless_the_user_allows_it() {
    let mut r = rig(on(), vec![]);
    r.probe.set(9 * MIN, true);
    assert!(!poll_at(&mut r, 0));
    assert_eq!(levels(&r), [80, 50]);
    let mut allowed = rig(IdleSettings { dim_during_fullscreen: true, ..on() }, vec![]);
    allowed.probe.set(9 * MIN, true);
    assert!(poll_at(&mut allowed, 0));
    assert_eq!(levels(&allowed), [40, 25]);
}

#[test]
fn disabled_feature_never_touches_the_probe_or_the_screen() {
    let mut r = rig(IdleSettings::default(), vec![]);
    r.probe.set(9 * MIN, false);
    assert!(!poll_at(&mut r, 0));
    assert_eq!((levels(&r), r.probe.calls()), (vec![80, 50], 0));
}

#[test]
fn polling_is_cheap_when_idle_and_fast_while_dimmed() {
    let mut r = rig(on(), vec![]);
    poll_at(&mut r, 0);
    poll_at(&mut r, 2);
    assert_eq!(r.probe.calls(), 1, "5 s poll interval while not dimmed");
    r.probe.set(6 * MIN, false);
    poll_at(&mut r, 5);
    assert!(r.coord.override_active(OverrideOwner::IdleDim));
    let before = r.probe.calls();
    r.dimmer.poll(&mut r.coord, r.t + Duration::from_millis(5300));
    assert_eq!(r.probe.calls(), before + 1, "250 ms poll interval while dimmed");
}

#[test]
fn schedule_change_while_dimmed_updates_the_restore_target_not_the_screen() {
    let evening = ScheduleEntry { id: "e".into(), hour: 20, minute: 0, brightness: BrightnessLevel::clamped(30, 0, 100), enabled: true, trigger: Default::default() };
    let mut r = rig(on(), vec![evening]);
    r.probe.set(6 * MIN, false);
    poll_at(&mut r, 0);
    let writes = r.backend.writes().len();
    let mut scheduler = TimeOfDayScheduler::new(MockClock::new(20, 0));
    assert!(r.coord.apply_due_schedule_at(&mut scheduler, r.t).unwrap().is_some());
    assert_eq!(r.backend.writes().len(), writes, "the dimmed screen is not touched by the schedule");
    r.probe.set(SEC, false);
    poll_at(&mut r, 1);
    assert_eq!(levels(&r), [30, 30], "restoring lands on the scheduled level");
    assert!(r.coord.apply_due_schedule_at(&mut scheduler, r.t).unwrap().is_none(), "the slot counts as applied");
}

#[test]
fn manual_change_while_dimmed_restores_first_then_applies_the_new_value() {
    let mut r = rig(on(), vec![]);
    r.probe.set(6 * MIN, false);
    poll_at(&mut r, 0);
    r.coord.set_monitor_brightness(&MonitorId::new("A").unwrap(), BrightnessLevel::clamped(65, 0, 100)).unwrap();
    assert_eq!(levels(&r), [65, 50], "B was restored from its dim, A holds the manual value");
    assert!(!r.coord.has_overrides());
    r.probe.set(SEC, false);
    assert!(!poll_at(&mut r, 1), "nothing left to restore, the manual value is not overwritten");
    assert_eq!(levels(&r), [65, 50]);
}

#[test]
fn active_app_profile_blocks_dimming() {
    let mut r = rig(on(), vec![]);
    r.coord.enter_override(OverrideOwner::AppProfile, vec![], Duration::ZERO, r.t).unwrap();
    r.probe.set(9 * MIN, false);
    assert!(!poll_at(&mut r, 0));
    assert!(!r.coord.override_active(OverrideOwner::IdleDim));
}
