use std::collections::BTreeMap;

use tracing::warn;

use crate::model::preset::{apply_plan, capture_levels, PresetLevel, PresetStep};
use crate::model::{AppError, BrightnessLevel, MonitorId, MonitorStatus};
use crate::service::brightness_coordinator::BrightnessCoordinator;

impl BrightnessCoordinator {
    // Çevrimiçi monitörlerin anlık değerleri / Live values of the online monitors
    pub fn current_levels(&self) -> BTreeMap<MonitorId, PresetLevel> {
        capture_levels(&self.monitors)
    }

    // Ön ayarı her monitöre ayrı ayrı yazar; bağlı mod yok sayılır ve bir monitörün hatası diğerlerini durdurmaz
    // Writes a preset per monitor, bypassing linked mode; one monitor failing never stops the others
    pub fn apply_preset(&mut self, id: &str) -> Result<(), AppError> {
        let Some(preset) = self.settings.presets.iter().find(|p| p.id == id).cloned() else {
            return Ok(());
        };
        self.begin_manual_change();
        let mut failures = Vec::new();
        for step in apply_plan(&preset, &self.monitors) {
            if let Err(err) = self.write_step(&step) {
                failures.push(err.to_string());
            }
        }
        if failures.is_empty() {
            return Ok(());
        }
        Err(AppError::BrightnessWrite { monitor: format!("preset {}", preset.name), reason: failures.join("; ") })
    }

    fn write_step(&mut self, step: &PresetStep<'_>) -> Result<(), AppError> {
        let idx = self.find_monitor_idx(step.id)?;
        let brightness = self.clamp_to_config(step.brightness);
        let first = self.apply_single_monitor(idx, brightness);
        let second = step.contrast.map_or(Ok(()), |c| self.write_contrast(idx, c));
        first.and(second)
    }

    fn write_contrast(&mut self, idx: usize, contrast: BrightnessLevel) -> Result<(), AppError> {
        let id = self.monitors[idx].id.clone();
        let level = self.clamp_to_config(contrast);
        self.backend.set_contrast(&id, level).map(|()| self.monitors[idx].contrast = Some(level)).inspect_err(|err| {
            warn!(monitor = %id, error = %err, "preset contrast write failed");
            self.monitors[idx].status = MonitorStatus::Recovering;
        })
    }
}
