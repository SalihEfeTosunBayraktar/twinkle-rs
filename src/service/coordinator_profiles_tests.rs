use std::time::Instant;

use crate::model::app_profile::edit_profiles;
use crate::model::{AppProfile, MonitorStatus, ProfileCommand, ProfileTarget, UserSettings};
use crate::service::override_stack::OverrideOwner;
use crate::service::test_mocks::{monitor, test_config, MockAutostart, MockBackend, MockSettingsRepo};
use crate::service::BrightnessCoordinator;

fn setup(profiles: Vec<AppProfile>) -> BrightnessCoordinator {
    let mut cfg = test_config();
    cfg.app_profiles.ramp_ms = 0;
    let mut initial = UserSettings::with_defaults(cfg.app.default_theme, cfg.app.default_language);
    initial.app_profiles = profiles;
    let backend = MockBackend::new(vec![monitor("M1", 80, MonitorStatus::Online), monitor("M2", 60, MonitorStatus::Online)]);
    let mut coord = BrightnessCoordinator::new(backend, MockSettingsRepo::new(initial), MockAutostart::new(), cfg).unwrap();
    coord.refresh_monitors().unwrap();
    coord
}

fn rule(id: &str, exe: &str, level: u8, fullscreen_only: bool) -> AppProfile {
    AppProfile { id: id.into(), exe: exe.into(), target: ProfileTarget::Brightness(level), fullscreen_only, enabled: true, path: None, name: None }
}

fn levels(c: &BrightnessCoordinator) -> Vec<u8> {
    c.monitors().iter().map(|m| m.brightness.value()).collect()
}

#[test]
fn entering_a_matching_app_applies_the_rule_and_leaving_restores_the_previous_values() {
    let mut c = setup(vec![rule("a", "vlc.exe", 20, false)]);
    let now = Instant::now();
    c.apply_foreground("notepad.exe", false, now).unwrap();
    assert_eq!(levels(&c), [80, 60], "an unrelated app changes nothing");
    c.apply_foreground("VLC.exe", false, now).unwrap();
    assert_eq!(levels(&c), [20, 20]);
    assert!(c.override_active(OverrideOwner::AppProfile));
    c.apply_foreground("notepad.exe", false, now).unwrap();
    assert_eq!(levels(&c), [80, 60], "each monitor returns to its own previous value");
    assert!(!c.override_active(OverrideOwner::AppProfile));
}

#[test]
fn switching_between_rules_keeps_the_original_values_for_the_final_restore() {
    let mut c = setup(vec![rule("a", "vlc.exe", 20, false), rule("b", "game.exe", 90, false)]);
    let now = Instant::now();
    c.apply_foreground("vlc.exe", false, now).unwrap();
    c.apply_foreground("game.exe", false, now).unwrap();
    assert_eq!(levels(&c), [90, 90]);
    c.apply_foreground("explorer.exe", false, now).unwrap();
    assert_eq!(levels(&c), [80, 60], "restore goes back to before the first rule, not to the first rule's level");
}

#[test]
fn fullscreen_only_rules_wait_for_fullscreen() {
    let mut c = setup(vec![rule("a", "vlc.exe", 20, true)]);
    let now = Instant::now();
    c.apply_foreground("vlc.exe", false, now).unwrap();
    assert_eq!(levels(&c), [80, 60]);
    c.apply_foreground("vlc.exe", true, now).unwrap();
    assert_eq!(levels(&c), [20, 20]);
}

#[test]
fn deleting_or_disabling_the_active_rule_restores_on_reevaluation() {
    let mut c = setup(vec![rule("a", "vlc.exe", 20, false)]);
    let now = Instant::now();
    c.apply_foreground("vlc.exe", false, now).unwrap();
    let mut next = c.settings().clone();
    edit_profiles(&mut next.app_profiles, &ProfileCommand::SetEnabled { id: "a".into(), enabled: false }, 8);
    c.update_settings(next).unwrap();
    c.reevaluate_profiles(now).unwrap();
    assert_eq!(levels(&c), [80, 60]);
    let mut next = c.settings().clone();
    edit_profiles(&mut next.app_profiles, &ProfileCommand::SetEnabled { id: "a".into(), enabled: true }, 8);
    c.update_settings(next).unwrap();
    c.reevaluate_profiles(now).unwrap();
    assert_eq!(levels(&c), [20, 20], "the app is still in front, so enabling the rule applies it");
}

#[test]
fn a_preset_target_applies_per_monitor_brightness() {
    use crate::model::preset::edit_presets;
    use crate::model::PresetCommand;
    let mut c = setup(vec![rule("a", "vlc.exe", 0, false)]);
    let mut next = c.settings().clone();
    c.set_monitor_brightness(&c.monitors()[1].id.clone(), crate::model::BrightnessLevel::clamped(30, 0, 100)).unwrap();
    let create = PresetCommand::Create { id: "night".into(), name: "Night".into(), icon: String::new(), color: String::new() };
    edit_presets(&mut next.presets, &create, &c.current_levels(), (8, 24));
    next.app_profiles[0].target = ProfileTarget::Preset("night".into());
    c.update_settings(next).unwrap();
    let before = levels(&c);
    c.set_monitor_brightness(&c.monitors()[0].id.clone(), crate::model::BrightnessLevel::clamped(95, 0, 100)).unwrap();
    c.apply_foreground("vlc.exe", false, Instant::now()).unwrap();
    assert_eq!(levels(&c), before, "the preset's stored levels are applied");
}
