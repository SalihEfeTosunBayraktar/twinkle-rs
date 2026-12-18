use std::time::{Duration, Instant};

use tracing::warn;

use crate::model::{AppError, BrightnessLevel, MonitorId, MonitorStatus};
use crate::service::brightness_coordinator::BrightnessCoordinator;
use crate::service::ramp::Ramp;

const SECONDS_PER_MINUTE: u64 = 60;

// Zamanlı/boşta parlaklık geçişleri; yazımlar yalnız değer değiştiğinde yapılır
// Scheduled/idle brightness transitions; writes happen only when the value actually changed
impl BrightnessCoordinator {
    pub fn ramp_active(&self) -> bool {
        self.ramp.is_some()
    }

    // Kullanıcının elle yaptığı değişiklik sürmekte olan geçişi iptal eder
    // A manual user change cancels an in-flight ramp
    pub fn cancel_ramp(&mut self) {
        self.ramp = None;
    }

    // Zamanlama kapatılınca sürmekte olan geçişi iptal eder; boşta/profil katmanı varsa dokunmaz
    // Cancels the running ramp when time-based brightness is switched off; leaves it alone while an idle/profile layer is active
    pub fn cancel_schedule_ramp(&mut self) {
        if !self.has_overrides() {
            self.ramp = None;
        }
    }

    // Kullanıcı ayarı (dk) veya app.toml varsayılanı; üst sınıra kırpılır, 0 = anında
    // User setting (minutes) or the app.toml default, capped at the maximum; 0 means instant
    pub fn schedule_ramp_duration(&self) -> Duration {
        let cfg = &self.config.transitions;
        let minutes = self.settings.ramp_minutes.unwrap_or(cfg.default_ramp_minutes).min(cfg.max_ramp_minutes);
        Duration::from_secs(u64::from(minutes) * SECONDS_PER_MINUTE)
    }

    // Zamanlama hedeflerini ofsetlerle hesaplar (bağlı parlaklıkla aynı formül) / Per-monitor schedule targets with offsets (same formula as linked brightness)
    pub(super) fn scheduled_targets(&self, base: BrightnessLevel) -> Vec<(MonitorId, BrightnessLevel)> {
        let (min, max) = (self.config.brightness.min_brightness, self.config.brightness.max_brightness);
        let base = self.clamp_to_config(base);
        let active = self.monitors.iter().filter(|m| m.status != MonitorStatus::Offline);
        active
            .map(|m| {
                let offset = self.settings.per_monitor_offsets.get(&m.id).copied().unwrap_or(0);
                (m.id.clone(), base.apply_delta(i16::from(offset), min, max))
            })
            .collect()
    }

    // Monitörleri `duration` boyunca hedeflere taşır; süre sıfırsa anında yazar
    // Moves monitors to their targets over `duration`; writes immediately when it is zero
    pub(super) fn start_ramp_to(
        &mut self,
        targets: Vec<(MonitorId, BrightnessLevel)>,
        duration: Duration,
        now: Instant,
    ) -> Result<(), AppError> {
        self.ramp = None;
        let legs: Vec<(MonitorId, u8, u8)> = targets
            .into_iter()
            .filter_map(|(id, to)| {
                let from = self.monitors.iter().find(|m| m.id == id)?.brightness.value();
                (from != to.value()).then(|| (id, from, to.value()))
            })
            .collect();
        if legs.is_empty() {
            return Ok(());
        }
        if duration.is_zero() {
            return self.write_levels(legs.into_iter().map(|(id, _, to)| (id, to)).collect());
        }
        self.ramp = Some(Ramp::new(now, duration, legs, self.config.transitions.final_retry_max));
        Ok(())
    }

    // Geçişi bir adım ilerletir; en az bir yazım yapıldıysa true / Advances the ramp one step; true when anything was written
    pub fn tick_ramp(&mut self, now: Instant) -> bool {
        let Some(mut ramp) = self.ramp.take() else { return false };
        let mut wrote = false;
        for (id, value) in ramp.due(now) {
            let Ok(idx) = self.find_monitor_idx(&id) else {
                ramp.drop_leg(&id);
                continue;
            };
            let level = BrightnessLevel::clamped(value, self.config.brightness.min_brightness, self.config.brightness.max_brightness);
            match self.apply_single_monitor(idx, level) {
                Ok(()) => {
                    ramp.confirm(&id, value);
                    wrote = true;
                }
                Err(err) => warn!(monitor = %id, error = %err, "ramp step failed; retrying on the next tick"),
            }
        }
        if !ramp.is_finished(now) {
            self.ramp = Some(ramp);
        }
        wrote
    }

    // Verilen düzeyleri monitörlere hemen yazar; kısmi hata diğerlerini engellemez
    // Writes the given levels immediately; one failing monitor does not block the rest
    pub(super) fn write_levels(&mut self, levels: Vec<(MonitorId, u8)>) -> Result<(), AppError> {
        let (min, max) = (self.config.brightness.min_brightness, self.config.brightness.max_brightness);
        let mut failures = Vec::new();
        for (id, value) in levels {
            let result = self.find_monitor_idx(&id).and_then(|idx| self.apply_single_monitor(idx, BrightnessLevel::clamped(value, min, max)));
            if let Err(err) = result {
                failures.push(err.to_string());
            }
        }
        if failures.is_empty() {
            return Ok(());
        }
        Err(AppError::BrightnessWrite { monitor: format!("{} monitor(s)", failures.len()), reason: failures.join("; ") })
    }
}
