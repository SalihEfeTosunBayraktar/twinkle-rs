use std::sync::Arc;

use crate::model::preset::edit_presets;
use crate::model::{MonitorInfo, MonitorStatus, PresetCommand, UserSettings};
use crate::service::test_mocks::{monitor, monitor_with_contrast, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::BrightnessCoordinator;

fn setup(linked: bool, monitors: Vec<MonitorInfo>) -> (BrightnessCoordinator, Arc<MockBackend>) {
    let cfg = test_config();
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.linked = linked;
    let backend = MockBackend::new(monitors);
    let mut coord = BrightnessCoordinator::new(backend.clone(), MockSettingsRepo::new(initial), MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    (coord, backend)
}

fn save(coord: &mut BrightnessCoordinator, id: &str) {
    let mut next = coord.settings().clone();
    let create = PresetCommand::Create { id: id.into(), name: id.into(), icon: String::new(), color: String::new() };
    edit_presets(&mut next.presets, &create, &coord.current_levels(), (8, 24));
    coord.update_settings(next).unwrap();
}

#[test]
fn applying_a_preset_restores_each_monitor_even_in_linked_mode() {
    let monitors = vec![monitor("M1", 30, MonitorStatus::Online), monitor_with_contrast("M2", 80, Some(40), MonitorStatus::Online)];
    let (mut coord, backend) = setup(true, monitors);
    save(&mut coord, "night");
    coord.set_linked_brightness(crate::model::BrightnessLevel::clamped(90, 0, 100)).unwrap();
    assert_ne!(coord.monitors()[0].brightness.value(), 30);

    coord.apply_preset("night").unwrap();
    assert_eq!(coord.monitors()[0].brightness.value(), 30);
    assert_eq!(coord.monitors()[1].brightness.value(), 80);
    assert_eq!(backend.contrast_writes().len(), 1, "only the contrast-capable monitor gets a contrast write");
    assert_eq!(coord.monitors()[1].contrast.map(|c| c.value()), Some(40));
}

#[test]
fn a_failing_monitor_does_not_block_the_others_and_reports_an_error() {
    let (mut coord, backend) = setup(false, vec![monitor("M1", 30, MonitorStatus::Online), monitor("M2", 70, MonitorStatus::Online)]);
    save(&mut coord, "p");
    coord.set_linked_brightness(crate::model::BrightnessLevel::clamped(10, 0, 100)).unwrap();
    backend.fail_on("M1");
    assert!(coord.apply_preset("p").is_err());
    assert_eq!(coord.monitors()[1].brightness.value(), 70);
    assert_eq!(coord.monitors()[0].status, MonitorStatus::Recovering);
}

#[test]
fn unknown_preset_id_is_a_noop() {
    let (mut coord, backend) = setup(false, vec![monitor("M1", 30, MonitorStatus::Online)]);
    coord.apply_preset("missing").unwrap();
    assert!(backend.writes().is_empty());
}
