use std::time::{Duration, Instant};

use crate::backend::activity::WindowsActivityProbe;
use crate::service::{BrightnessCoordinator, IdleDimmer};

// Sürmekte olan geçişi yapılandırılmış adım aralığıyla ilerleten ve boşta karartmayı yoklayan durum
// Poll state that advances an in-flight ramp at the configured step interval and polls idle dimming
pub(crate) struct TransitionPoll {
    last_tick: Instant,
    step: Duration,
    idle: IdleDimmer,
}

impl TransitionPoll {
    pub(crate) fn new(coordinator: &BrightnessCoordinator) -> Self {
        let step = Duration::from_millis(coordinator.config().transitions.ramp_step_ms.max(1));
        Self { last_tick: Instant::now(), step, idle: IdleDimmer::new(Box::new(WindowsActivityProbe)) }
    }

    // Ekrana yazım olduysa true döner (arayüz yenilenmeli) / Returns true when the screen was touched (the UI must refresh)
    pub(crate) fn poll(&mut self, coordinator: &mut BrightnessCoordinator) -> bool {
        let now = Instant::now();
        let mut changed = self.idle.poll(coordinator, now);
        if coordinator.ramp_active() && self.last_tick.elapsed() >= self.step {
            self.last_tick = now;
            changed |= coordinator.tick_ramp(now);
        }
        changed
    }
}
