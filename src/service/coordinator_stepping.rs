use tracing::{debug, warn};

use crate::model::{AppError, BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus};
use crate::service::brightness_coordinator::BrightnessCoordinator;

impl BrightnessCoordinator {
    // Tüm aktif monitörleri verilen adım farkı kadar güvenli biçimde kaydırır
    // Steps all non-offline monitors by relative delta while clamping to configured bounds
    pub fn step_all(&mut self, delta: i16) -> Result<(), AppError> {
        self.begin_manual_change();
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;
        self.apply_to_active_monitors(|monitor, _| monitor.brightness.apply_delta(delta, min, max))
    }

    // Bağlı mod açık olsa bile yalnızca hedef monitörün parlaklığını adım kadar değiştirir
    // Steps only the specified monitor by relative delta, intentionally bypassing linked mode
    pub fn step_monitor_individual(&mut self, id: &MonitorId, delta: i16) -> Result<(), AppError> {
        self.begin_manual_change();
        let idx = self.find_monitor_idx(id)?;
        let min = self.config.brightness.min_brightness;
        let max = self.config.brightness.max_brightness;
        let next = self.monitors[idx].brightness.apply_delta(delta, min, max);
        self.apply_single_monitor(idx, next)
    }

    // Kısmi donanım hatalarında diğer monitörlerin güncellenmesini engellemez; Recovering monitörleri yeniden dener
    // Isolates per-monitor hardware failures and retries Recovering monitors so they can return Online
    pub(super) fn apply_to_active_monitors<F>(&mut self, mut compute_target: F) -> Result<(), AppError>
    where
        F: FnMut(&MonitorInfo, &std::collections::BTreeMap<MonitorId, i8>) -> BrightnessLevel,
    {
        let targets: Vec<(usize, BrightnessLevel)> = self
            .monitors
            .iter()
            .enumerate()
            .filter(|(_, monitor)| monitor.status != MonitorStatus::Offline)
            .map(|(idx, monitor)| (idx, compute_target(monitor, &self.settings.per_monitor_offsets)))
            .collect();

        let mut failures = Vec::new();
        for (idx, level) in targets {
            if let Err(err) = self.apply_single_monitor(idx, level) {
                failures.push(err.to_string());
            }
        }

        if failures.is_empty() {
            return Ok(());
        }
        Err(AppError::BrightnessWrite {
            monitor: format!("{} monitor(s)", failures.len()),
            reason: failures.join("; "),
        })
    }

    pub(super) fn apply_single_monitor(
        &mut self,
        idx: usize,
        level: BrightnessLevel,
    ) -> Result<(), AppError> {
        let id = self.monitors[idx].id.clone();
        match self.backend.set_brightness(&id, level) {
            Ok(()) => {
                debug!(monitor = %id, value = level.value(), "monitor brightness written");
                self.monitors[idx].brightness = level;
                self.monitors[idx].status = MonitorStatus::Online;
                Ok(())
            }
            Err(err) => {
                warn!(monitor = %id, error = %err, "monitor brightness write failed");
                self.monitors[idx].status = MonitorStatus::Recovering;
                Err(err)
            }
        }
    }
}
