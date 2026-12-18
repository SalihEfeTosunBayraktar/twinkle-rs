use std::time::{Duration, Instant};

use crate::model::app_profile::{find_profile, profile_step, profile_targets, ProfileStep};
use crate::model::AppError;
use crate::service::brightness_coordinator::BrightnessCoordinator;
use crate::service::override_stack::OverrideOwner;

// Uygulama profili durumu: etkin kural ve son bilinen ön plan uygulaması
// App profile state: the active rule and the last known foreground app
#[derive(Debug, Default)]
pub struct ProfileState {
    active: Option<String>,
    foreground: Option<(String, bool)>,
}

impl BrightnessCoordinator {
    // Ön plan uygulaması değişti: eşleşen kurala girer, kurallar arası geçer ya da çıkıp önceki değerleri geri yükler
    // The foreground app changed: enters the matching rule, switches between rules, or leaves and restores the old values
    pub fn apply_foreground(&mut self, exe: &str, fullscreen: bool, now: Instant) -> Result<(), AppError> {
        self.profiles.foreground = Some((exe.to_string(), fullscreen));
        self.evaluate_profiles(now)
    }

    // Kurallar düzenlendiğinde son ön plan uygulamasına göre yeniden değerlendirir
    // Re-evaluates against the last foreground app after the rules were edited
    pub fn reevaluate_profiles(&mut self, now: Instant) -> Result<(), AppError> {
        self.evaluate_profiles(now)
    }

    fn evaluate_profiles(&mut self, now: Instant) -> Result<(), AppError> {
        let matched = self
            .profiles
            .foreground
            .as_ref()
            .and_then(|(exe, full)| find_profile(&self.settings.app_profiles, exe, *full))
            .map(|p| (p.id.clone(), p.target.clone()));
        let ramp = Duration::from_millis(self.config.app_profiles.ramp_ms);
        let id = matched.as_ref().map(|(id, _)| id.as_str());
        match profile_step(self.profiles.active.as_deref(), id) {
            ProfileStep::Nothing => Ok(()),
            ProfileStep::Leave => {
                self.profiles.active = None;
                self.leave_override(OverrideOwner::AppProfile, ramp, now).map(|_| ())
            }
            ProfileStep::Enter(id) => {
                let targets = self.profile_target_levels(matched.map(|m| m.1));
                self.profiles.active = Some(id);
                self.enter_override(OverrideOwner::AppProfile, targets, ramp, now)
            }
            ProfileStep::Switch(id) => {
                let targets = self.profile_target_levels(matched.map(|m| m.1));
                self.profiles.active = Some(id);
                self.start_ramp_to(targets, ramp, now)
            }
        }
    }

    fn profile_target_levels(&self, target: Option<crate::model::ProfileTarget>) -> Vec<(crate::model::MonitorId, crate::model::BrightnessLevel)> {
        target.map(|t| profile_targets(&t, &self.settings.presets, &self.monitors)).unwrap_or_default()
    }
}
