use std::time::{Duration, Instant};

use tracing::warn;

use crate::model::{BrightnessLevel, MonitorStatus};
use crate::ports::ActivityProbe;
use crate::service::brightness_coordinator::BrightnessCoordinator;
use crate::service::idle_logic::{decide, dim_level, resolve, IdleAction};
use crate::service::override_stack::OverrideOwner;

// Boşta karartma denetleyicisi: ucuz zamanlayıcıyla yoklar, kararı durum makinesine bırakır
// Idle dimming controller: polls on a cheap timer and leaves the decision to the state machine
pub struct IdleDimmer {
    probe: Box<dyn ActivityProbe>,
    last_poll: Option<Instant>,
}

impl IdleDimmer {
    pub fn new(probe: Box<dyn ActivityProbe>) -> Self {
        Self { probe, last_poll: None }
    }

    // Yoklama aralığı dolduysa değerlendirir; ekrana yazım olduysa true döner
    // Evaluates when the poll interval elapsed; returns true when the screen was touched
    pub fn poll(&mut self, coordinator: &mut BrightnessCoordinator, now: Instant) -> bool {
        let dimmed = coordinator.override_active(OverrideOwner::IdleDim);
        let cfg = &coordinator.config().idle;
        let interval = if dimmed { Duration::from_millis(cfg.dimmed_poll_ms) } else { Duration::from_secs(cfg.poll_secs) };
        if self.last_poll.is_some_and(|t| now.saturating_duration_since(t) < interval) {
            return false;
        }
        self.last_poll = Some(now);
        let params = resolve(&coordinator.settings().idle, cfg);
        if !params.enabled && !dimmed {
            return false;
        }
        let profile_active = coordinator.override_active(OverrideOwner::AppProfile);
        let blocked = profile_active || (!params.dim_during_fullscreen && self.probe.display_busy());
        match decide(dimmed, self.probe.idle_for(), blocked, &params) {
            IdleAction::Nothing => false,
            IdleAction::Dim => start_dim(coordinator, &params, now),
            IdleAction::Restore => restore(coordinator, now),
        }
    }
}

fn start_dim(coordinator: &mut BrightnessCoordinator, p: &crate::service::idle_logic::IdleParams, now: Instant) -> bool {
    let floor = coordinator.config().brightness.min_brightness;
    let (min, max) = (floor, coordinator.config().brightness.max_brightness);
    let targets: Vec<_> = coordinator
        .monitors()
        .iter()
        .filter(|m| m.status != MonitorStatus::Offline)
        .map(|m| (m.id.clone(), BrightnessLevel::clamped(dim_level(m.brightness.value(), p.mode, p.level, floor), min, max)))
        .collect();
    if let Err(err) = coordinator.enter_override(OverrideOwner::IdleDim, targets, p.ramp, now) {
        warn!(error = %err, "idle dimming could not start");
    }
    true
}

// Girdi gelince anında geri yükler / Restores instantly on input
fn restore(coordinator: &mut BrightnessCoordinator, now: Instant) -> bool {
    if let Err(err) = coordinator.leave_override(OverrideOwner::IdleDim, Duration::ZERO, now) {
        warn!(error = %err, "idle dimming restore failed");
    }
    true
}
