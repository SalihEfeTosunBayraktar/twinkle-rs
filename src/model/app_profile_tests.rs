use super::*;
use crate::model::{MonitorBackend, PresetLevel};

fn rule(id: &str, exe: &str) -> AppProfile {
    AppProfile { id: id.into(), exe: exe.into(), target: ProfileTarget::Brightness(20), fullscreen_only: false, enabled: true, path: None, name: None }
}

fn monitor(id: &str, status: MonitorStatus) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(), name: id.into(), backend: MonitorBackend::DdcCi, status,
        brightness: BrightnessLevel::clamped(70, 0, 100), contrast: None, is_internal: false,
    }
}

#[test]
fn typed_names_become_lowercase_file_names() {
    assert_eq!(normalize_exe("  VLC  "), "vlc.exe");
    assert_eq!(normalize_exe("C:\\Program Files\\VideoLAN\\VLC.EXE"), "vlc.exe");
    assert_eq!(normalize_exe("\"D:/Games/Game.exe\""), "game.exe");
    assert_eq!(normalize_exe("tool.bin"), "tool.bin");
    assert_eq!(normalize_exe("   "), "");
}

#[test]
fn matching_ignores_case_and_disabled_rules_and_first_rule_wins() {
    let mut off = rule("a", "vlc.exe");
    off.enabled = false;
    let list = [off, rule("b", "vlc.exe"), rule("c", "vlc.exe")];
    assert_eq!(find_profile(&list, "VLC.exe", false).map(|p| p.id.as_str()), Some("b"));
    assert!(find_profile(&list, "mpv.exe", false).is_none());
}

#[test]
fn fullscreen_only_rules_need_a_fullscreen_window() {
    let mut r = rule("a", "game.exe");
    r.fullscreen_only = true;
    assert!(find_profile(std::slice::from_ref(&r), "game.exe", false).is_none());
    assert!(find_profile(std::slice::from_ref(&r), "game.exe", true).is_some());
}

#[test]
fn foreground_state_machine_enters_switches_and_leaves() {
    assert_eq!(profile_step(None, None), ProfileStep::Nothing);
    assert_eq!(profile_step(None, Some("a")), ProfileStep::Enter("a".into()));
    assert_eq!(profile_step(Some("a"), Some("a")), ProfileStep::Nothing, "same app again changes nothing");
    assert_eq!(profile_step(Some("a"), Some("b")), ProfileStep::Switch("b".into()));
    assert_eq!(profile_step(Some("b"), None), ProfileStep::Leave);
}

#[test]
fn targets_come_from_a_preset_or_a_fixed_value_for_online_monitors_only() {
    let monitors = [monitor("A", MonitorStatus::Online), monitor("B", MonitorStatus::Offline)];
    let levels = [("A", 35u8), ("B", 10)].map(|(id, v)| (MonitorId::new(id).unwrap(), PresetLevel { brightness: BrightnessLevel::clamped(v, 0, 100), contrast: None }));
    let preset = Preset { id: "p".into(), name: "Night".into(), icon: String::new(), color: String::new(), levels: levels.into() };
    let fixed = profile_targets(&ProfileTarget::Brightness(25), &[], &monitors);
    assert_eq!(fixed.len(), 1);
    assert_eq!(fixed[0].1.value(), 25);
    let from_preset = profile_targets(&ProfileTarget::Preset("p".into()), &[preset], &monitors);
    assert_eq!(from_preset.len(), 1);
    assert_eq!(from_preset[0].1.value(), 35);
    assert!(profile_targets(&ProfileTarget::Preset("gone".into()), &[], &monitors).is_empty());
}

#[test]
fn edits_respect_the_limit_and_blank_names() {
    let mut list = Vec::new();
    let add = |id: &str, exe: &str| ProfileCommand::Add { id: id.into(), exe: exe.into(), target: ProfileTarget::Brightness(30), path: None, name: None };
    edit_profiles(&mut list, &add("a", "VLC"), 2);
    edit_profiles(&mut list, &add("b", "  "), 2);
    edit_profiles(&mut list, &add("c", "mpv.exe"), 2);
    edit_profiles(&mut list, &add("d", "extra.exe"), 2);
    assert_eq!(list.iter().map(|p| p.exe.as_str()).collect::<Vec<_>>(), ["vlc.exe", "mpv.exe"]);
    edit_profiles(&mut list, &ProfileCommand::SetFullscreenOnly { id: "a".into(), fullscreen_only: true }, 2);
    edit_profiles(&mut list, &ProfileCommand::SetEnabled { id: "c".into(), enabled: false }, 2);
    edit_profiles(&mut list, &ProfileCommand::SetTarget { id: "a".into(), target: ProfileTarget::Preset("p".into()) }, 2);
    assert!(list[0].fullscreen_only && !list[1].enabled && list[0].target == ProfileTarget::Preset("p".into()));
    edit_profiles(&mut list, &ProfileCommand::Remove("a".into()), 2);
    assert_eq!(list.len(), 1);
}

#[test]
fn old_settings_files_without_profile_fields_still_load() {
    let r: AppProfile = serde_json::from_str(r#"{"id":"a","exe":"x.exe","target":{"Brightness":40}}"#).unwrap();
    assert!(r.enabled && !r.fullscreen_only);
    assert_eq!((r.path, r.name), (None, None), "old rules have no path or name yet");
}

#[test]
fn adding_a_rule_stores_the_path_and_the_display_name() {
    let mut list = Vec::new();
    let add = ProfileCommand::Add {
        id: "a".into(), exe: "Notepad.exe".into(), target: ProfileTarget::Brightness(30),
        path: Some(r"C:\Windows\notepad.exe".into()), name: Some("Notepad".into()),
    };
    edit_profiles(&mut list, &add, 5);
    assert_eq!(list[0].path.as_deref(), Some(r"C:\Windows\notepad.exe"));
    assert_eq!((list[0].name.as_deref(), list[0].title()), (Some("Notepad"), "Notepad"));
    let json = serde_json::to_string(&list[0]).unwrap();
    assert_eq!(serde_json::from_str::<AppProfile>(&json).unwrap(), list[0]);
}

#[test]
fn the_title_falls_back_to_the_exe_and_set_info_only_fills_given_fields() {
    let mut list = vec![rule("a", "vlc.exe")];
    assert_eq!(list[0].title(), "vlc.exe");
    let info = |path: Option<&str>, name: Option<&str>| ProfileCommand::SetInfo { id: "a".into(), path: path.map(Into::into), name: name.map(Into::into) };
    edit_profiles(&mut list, &info(Some(r"C:\vlc.exe"), None), 5);
    assert_eq!((list[0].path.as_deref(), list[0].name.as_deref()), (Some(r"C:\vlc.exe"), None));
    edit_profiles(&mut list, &info(None, Some("VLC")), 5);
    assert_eq!((list[0].path.as_deref(), list[0].title()), (Some(r"C:\vlc.exe"), "VLC"), "the path stays when only a name is set");
    let blank = AppProfile { name: Some("  ".into()), ..list[0].clone() };
    assert_eq!(blank.title(), "vlc.exe");
}
