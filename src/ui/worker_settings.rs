use crate::model::{AppError, GeoPoint, IdleSettings, UserSettings};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};

// Güneş/geçiş/boşta karartma tercihlerinde tek alan değişikliği (ayarlar penceresinden işçiye)
// One preference change for solar/ramp/idle settings (settings window to worker)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingChange {
    Location(Option<GeoPoint>),
    RampMinutes(u16),
    Idle(IdleSettings),
    // Saat bazlı parlaklık ana anahtarı / Master switch for time-based brightness
    TimeBased(bool),
}

impl SettingChange {
    pub fn apply(self, settings: &mut UserSettings) {
        match self {
            SettingChange::Location(point) => settings.location = point,
            SettingChange::RampMinutes(minutes) => settings.ramp_minutes = Some(minutes),
            SettingChange::Idle(idle) => settings.idle = idle,
            SettingChange::TimeBased(on) => settings.time_based_enabled = on,
        }
    }

    // Aynı alanı yazan ardışık değişiklikte yeni değer eskisini geçersiz kılar / A newer change to the same field supersedes the older one
    pub fn replaced_by(&self, newer: &SettingChange) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(newer)
    }

    // Yalnız ana anahtar geçmişi siler; konum/süre değişimi elle parlaklığı ezmez (dilim değişirse evaluate zaten uygular)
    // Only the master switch clears the memory; a location/ramp change never overwrites manual brightness (a moved slot still applies)
    fn resets_scheduler(&self) -> bool {
        matches!(self, SettingChange::TimeBased(_))
    }
}

pub fn execute_setting(
    change: SettingChange,
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
) -> Result<(), AppError> {
    let reset = change.resets_scheduler();
    let switched_off = change == SettingChange::TimeBased(false);
    let mut next = coordinator.settings().clone();
    change.apply(&mut next);
    coordinator.update_settings(next)?;
    if reset {
        scheduler.reset();
    }
    if switched_off {
        coordinator.cancel_schedule_ramp();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IdleDimMode, Language, ThemeMode};
    use crate::ui::state::UiCommand;

    #[test]
    fn each_change_updates_only_its_own_field() {
        let mut s = UserSettings::with_defaults(ThemeMode::Dark, Language::En);
        SettingChange::Location(GeoPoint::from_degrees(41.0, 29.0)).apply(&mut s);
        SettingChange::RampMinutes(0).apply(&mut s);
        let idle = IdleSettings { enabled: true, mode: IdleDimMode::Absolute, level: Some(20), ..Default::default() };
        SettingChange::Idle(idle).apply(&mut s);
        assert_eq!(s.location, GeoPoint::from_degrees(41.0, 29.0));
        assert_eq!(s.ramp_minutes, Some(0));
        assert_eq!(s.idle, idle);
        assert!(s.schedules.is_empty() && s.theme == ThemeMode::Dark);
    }

    #[test]
    fn time_based_switch_off_is_applied_and_resets_the_scheduler() {
        assert!(SettingChange::TimeBased(true).resets_scheduler() && SettingChange::TimeBased(false).resets_scheduler());
        let mut s = UserSettings::with_defaults(ThemeMode::Dark, Language::En);
        SettingChange::TimeBased(false).apply(&mut s);
        assert!(!s.time_based_enabled);
    }

    #[test]
    fn a_slider_drag_burst_coalesces_to_the_last_value_per_setting() {
        let (tx, rx) = std::sync::mpsc::channel();
        let ramp = |m| UiCommand::Setting(SettingChange::RampMinutes(m));
        let idle = UiCommand::Setting(SettingChange::Idle(IdleSettings::default()));
        for cmd in [ramp(5), ramp(10), idle.clone(), ramp(20), ramp(25)] {
            tx.send(cmd).unwrap();
        }
        let first = rx.recv().unwrap();
        let batch = crate::ui::worker_coalesce::drain_and_coalesce(first, &rx);
        let kinds: Vec<_> = batch
            .iter()
            .map(|c| match c {
                UiCommand::Setting(SettingChange::RampMinutes(m)) => i32::from(*m),
                _ => -1,
            })
            .collect();
        assert_eq!(kinds, vec![10, -1, 25]);
    }
}
