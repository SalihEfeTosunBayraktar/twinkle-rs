use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tracing::warn;

use crate::backend::DisplayEvent;
use crate::model::{AppError, MonitorInfo, MonitorStatus};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::{UiCommand, UiSnapshot};
use crate::ui::worker::UiNotifier;
use crate::ui::worker_commands::{drain_and_coalesce, execute_command};
use crate::ui::worker_transitions::TransitionPoll;

const WORKER_POLL_SLICE: Duration = Duration::from_millis(50);

// Periyodik görevlerin zamanlama durumu / Timing state for the worker's periodic tasks
struct PollState {
    last_schedule_check: Instant,
    last_probe: Instant,
    schedule_interval: Duration,
    reprobe_interval: Duration,
    transitions: TransitionPoll,
}

// Offline monitör varsa ve son yoklamadan yeterli süre geçtiyse yeniden yoklanmalı
// Offline monitors are re-probed once the interval has elapsed since the last probe
pub(crate) fn needs_reprobe(
    monitors: &[MonitorInfo],
    since_last_probe: Duration,
    interval: Duration,
) -> bool {
    since_last_probe >= interval && monitors.iter().any(|m| m.status == MonitorStatus::Offline)
}

pub(crate) fn run_worker(
    mut coordinator: BrightnessCoordinator,
    mut scheduler: TimeOfDayScheduler,
    rx: Receiver<UiCommand>,
    display_events: Option<Receiver<DisplayEvent>>,
    snapshot: Arc<Mutex<UiSnapshot>>,
    notifier: Arc<dyn UiNotifier>,
) {
    let shell = &coordinator.config().shell;
    let mut poll = PollState {
        last_schedule_check: Instant::now(),
        last_probe: Instant::now(),
        schedule_interval: Duration::from_secs(coordinator.config().timing.schedule_poll_secs.max(1)),
        reprobe_interval: Duration::from_secs(shell.offline_reprobe_secs.max(1)),
        transitions: TransitionPoll::new(&coordinator),
    };

    let last_err = coordinator.refresh_monitors().err().map(Arc::new);
    if last_err.is_none() {
        apply_schedule_logged(&mut coordinator, &mut scheduler);
    }
    publish(&snapshot, &coordinator, false, last_err, &notifier);

    loop {
        match rx.recv_timeout(WORKER_POLL_SLICE) {
            Ok(first) => {
                let batch = drain_and_coalesce(first, &rx);
                if process_batch(batch, &mut coordinator, &mut scheduler, &snapshot, &notifier) {
                    break;
                }
                poll.last_probe = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        poll_periodic_tasks(&mut coordinator, &mut scheduler, &display_events, &mut poll, &snapshot, &notifier);
    }
}

// Zamanlanmış uygulama hatasını yutmak yerine günlüğe yazar / Logs schedule apply errors instead of dropping them
fn apply_schedule_logged(
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
) -> bool {
    match coordinator.apply_due_schedule(scheduler) {
        Ok(applied) => applied.is_some(),
        Err(err) => {
            warn!(error = %err, "scheduled brightness apply failed; will retry on next poll");
            false
        }
    }
}

fn poll_periodic_tasks(
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
    display_events: &Option<Receiver<DisplayEvent>>,
    poll: &mut PollState,
    snapshot: &Arc<Mutex<UiSnapshot>>,
    notifier: &Arc<dyn UiNotifier>,
) {
    let reprobe = needs_reprobe(coordinator.monitors(), poll.last_probe.elapsed(), poll.reprobe_interval);
    if drain_display_events(display_events) || reprobe {
        poll.last_probe = Instant::now();
        let err = coordinator.refresh_monitors().err().map(Arc::new);
        publish(snapshot, coordinator, false, err, notifier);
    }
    if poll.transitions.poll(coordinator) {
        publish(snapshot, coordinator, false, None, notifier);
    }
    if poll.last_schedule_check.elapsed() >= poll.schedule_interval {
        poll.last_schedule_check = Instant::now();
        if apply_schedule_logged(coordinator, scheduler) {
            publish(snapshot, coordinator, false, None, notifier);
        }
    }
}

fn process_batch(
    batch: Vec<UiCommand>,
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
    snapshot: &Arc<Mutex<UiSnapshot>>,
    notifier: &Arc<dyn UiNotifier>,
) -> bool {
    let mut dirty = false;
    let mut last_error: Option<Arc<AppError>> = None;

    for cmd in batch {
        if matches!(cmd, UiCommand::Shutdown) {
            return true;
        }
        if matches!(cmd, UiCommand::Refresh) {
            publish(snapshot, coordinator, true, None, notifier);
        }
        if let Err(err) = execute_command(cmd, coordinator, scheduler) {
            warn!(error = %err, "worker command failed");
            last_error = Some(Arc::new(err));
        }
        dirty = true;
    }

    if dirty {
        publish(snapshot, coordinator, false, last_error, notifier);
    }
    false
}

fn drain_display_events(rx: &Option<Receiver<DisplayEvent>>) -> bool {
    let Some(receiver) = rx else {
        return false;
    };
    let mut changed = false;
    while receiver.try_recv().is_ok() {
        changed = true;
    }
    changed
}

fn publish(
    snapshot: &Arc<Mutex<UiSnapshot>>,
    coordinator: &BrightnessCoordinator,
    loading: bool,
    error: Option<Arc<AppError>>,
    notifier: &Arc<dyn UiNotifier>,
) {
    if let Ok(mut guard) = snapshot.lock() {
        guard.monitors = coordinator.monitors().to_vec();
        guard.settings = coordinator.settings().clone();
        guard.loading = loading;
        guard.error = error;
    }
    notifier.notify();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BrightnessLevel, MonitorBackend, MonitorId};

    fn monitor(status: MonitorStatus) -> MonitorInfo {
        MonitorInfo {
            id: MonitorId::new("M").unwrap(),
            name: "M".to_string(),
            backend: MonitorBackend::DdcCi,
            status,
            brightness: BrightnessLevel::clamped(50, 0, 100),
            contrast: None,
            is_internal: false,
        }
    }

    const INTERVAL: Duration = Duration::from_secs(30);

    #[test]
    fn offline_monitor_is_reprobed_only_after_the_interval() {
        let list = [monitor(MonitorStatus::Online), monitor(MonitorStatus::Offline)];
        assert!(!needs_reprobe(&list, Duration::from_secs(29), INTERVAL));
        assert!(needs_reprobe(&list, INTERVAL, INTERVAL));
    }

    #[test]
    fn healthy_monitors_never_trigger_a_reprobe() {
        let list = [monitor(MonitorStatus::Online), monitor(MonitorStatus::Recovering)];
        assert!(!needs_reprobe(&list, Duration::from_secs(3600), INTERVAL));
        assert!(!needs_reprobe(&[], Duration::from_secs(3600), INTERVAL));
    }
}
