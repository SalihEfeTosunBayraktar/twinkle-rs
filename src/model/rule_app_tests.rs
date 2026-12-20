use super::*;
use crate::model::ProfileTarget;

fn rule(exe: &str, path: Option<&str>) -> AppProfile {
    AppProfile {
        id: "r".into(), exe: exe.into(), target: ProfileTarget::Brightness(30), fullscreen_only: false, enabled: true,
        path: path.map(Into::into), name: None,
    }
}

fn installed(name: &str, path: &str) -> InstalledApp {
    InstalledApp { name: name.into(), path: path.into() }
}

fn running(exe: &str, path: &str) -> RunningApp {
    RunningApp { title: "Window title".into(), exe: exe.into(), path: path.into() }
}

fn always(_: &str) -> bool {
    true
}

#[test]
fn a_stored_path_wins_while_the_file_exists() {
    let found = resolve_rule_app(&rule("a.exe", Some(r"C:\x\a.exe")), &[installed("Other", r"C:\y\a.exe")], &[], always);
    assert_eq!(found, Some(RuleApp { path: r"C:\x\a.exe".into(), name: None }));
}

#[test]
fn a_stored_path_that_is_gone_falls_back_to_the_start_menu() {
    let gone = |p: &str| p != r"C:\x\a.exe";
    let found = resolve_rule_app(&rule("a.exe", Some(r"C:\x\a.exe")), &[installed("App A", r"D:\apps\A.EXE")], &[], gone);
    assert_eq!(found, Some(RuleApp { path: r"D:\apps\A.EXE".into(), name: Some("App A".into()) }));
}

#[test]
fn an_old_rule_without_a_path_resolves_from_the_start_menu_then_running_processes() {
    let old = rule("vlc.exe", None);
    let from_menu = resolve_rule_app(&old, &[installed("VLC", r"C:\vlc\vlc.exe")], &[running("vlc.exe", r"C:\run\vlc.exe")], always);
    assert_eq!(from_menu, Some(RuleApp { path: r"C:\vlc\vlc.exe".into(), name: Some("VLC".into()) }));
    let from_process = resolve_rule_app(&old, &[installed("Other", r"C:\o\o.exe")], &[running("VLC.exe", r"C:\run\vlc.exe")], always);
    assert_eq!(from_process, Some(RuleApp { path: r"C:\run\vlc.exe".into(), name: None }), "a window title is not used as the name");
}

#[test]
fn nothing_resolves_to_none_so_the_generic_glyph_stays() {
    assert_eq!(resolve_rule_app(&rule("ghost.exe", None), &[installed("Other", r"C:\o\o.exe")], &[running("x.exe", "")], always), None);
    assert_eq!(resolve_rule_app(&rule("a.exe", None), &[installed("A", r"C:\a\a.exe")], &[], |_| false), None);
}

#[test]
fn only_new_information_is_saved_back_onto_the_rule() {
    let app = RuleApp { path: r"C:\v\vlc.exe".into(), name: Some("VLC".into()) };
    let old = rule("vlc.exe", None);
    assert_eq!(learned_info(&old, &app), Some(ProfileCommand::SetInfo { id: "r".into(), path: Some(r"C:\v\vlc.exe".into()), name: Some("VLC".into()) }));
    let known = AppProfile { name: Some("Mine".into()), ..rule("vlc.exe", Some(r"C:\v\vlc.exe")) };
    assert_eq!(learned_info(&known, &app), None, "nothing new, no write");
    let named = AppProfile { name: Some("Mine".into()), ..rule("vlc.exe", None) };
    assert_eq!(learned_info(&named, &app), Some(ProfileCommand::SetInfo { id: "r".into(), path: Some(r"C:\v\vlc.exe".into()), name: None }), "a stored name is kept");
}
