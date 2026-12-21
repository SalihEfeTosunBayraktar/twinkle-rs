use crate::model::preset::edit_presets;
use crate::model::{AppError, PresetCommand};
use crate::service::BrightnessCoordinator;

// Ön ayar komutlarını işçide yürütür; değişiklikler hemen kalıcı kaydedilir
// Runs preset commands on the worker; edits are persisted immediately
pub fn execute_preset(cmd: PresetCommand, coordinator: &mut BrightnessCoordinator) -> Result<(), AppError> {
    if let PresetCommand::Apply(id) = &cmd {
        return coordinator.apply_preset(id);
    }
    let limits = (coordinator.config().presets.max_presets, coordinator.config().presets.max_name_len);
    let current = coordinator.current_levels();
    let mut next = coordinator.settings().clone();
    edit_presets(&mut next.presets, &cmd, &current, limits);
    if next == *coordinator.settings() {
        return Ok(());
    }
    coordinator.update_settings(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MonitorStatus, UserSettings};
    use crate::service::test_mocks::{monitor, test_config, MockAutostart, MockBackend, MockSettingsRepo};

    fn coordinator() -> (BrightnessCoordinator, std::sync::Arc<MockBackend>, std::sync::Arc<MockSettingsRepo>) {
        let cfg = test_config();
        let backend = MockBackend::new(vec![monitor("M1", 35, MonitorStatus::Online)]);
        let repo = MockSettingsRepo::new(UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language));
        let mut c = BrightnessCoordinator::new(backend.clone(), repo.clone(), MockAutostart::new(), cfg).unwrap();
        c.refresh_monitors().unwrap();
        (c, backend, repo)
    }

    fn create(id: &str) -> PresetCommand {
        PresetCommand::Create { id: id.into(), name: "Night".into(), icon: "moon".into(), color: "sky".into() }
    }

    #[test]
    fn create_persists_current_values_and_apply_writes_them_back() {
        let (mut c, backend, repo) = coordinator();
        execute_preset(create("p1"), &mut c).unwrap();
        assert_eq!(repo.saved().presets.len(), 1);
        c.set_monitor_brightness(&crate::model::MonitorId::new("M1").unwrap(), crate::model::BrightnessLevel::clamped(90, 0, 100)).unwrap();
        execute_preset(PresetCommand::Apply("p1".into()), &mut c).unwrap();
        assert_eq!(backend.writes().last().map(|w| w.1), Some(35));
    }

    #[test]
    fn set_levels_is_saved_without_writing_to_any_monitor() {
        let (mut c, backend, repo) = coordinator();
        execute_preset(create("p1"), &mut c).unwrap();
        let writes = backend.writes().len();
        let level = crate::model::preset::PresetLevel { brightness: crate::model::BrightnessLevel::clamped(12, 0, 100), contrast: None };
        let monitor = crate::model::MonitorId::new("M1").unwrap();
        execute_preset(PresetCommand::SetLevels { id: "p1".into(), monitor: monitor.clone(), level }, &mut c).unwrap();
        assert_eq!(repo.saved().presets[0].levels[&monitor].brightness.value(), 12);
        assert_eq!(backend.writes().len(), writes, "editing a preset must not touch the hardware");
    }

    #[test]
    fn rejected_edits_do_not_touch_the_store() {
        let (mut c, _, repo) = coordinator();
        let before = repo.saves();
        execute_preset(PresetCommand::Delete("missing".into()), &mut c).unwrap();
        assert_eq!(repo.saves(), before);
    }
}
