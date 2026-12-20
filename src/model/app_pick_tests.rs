use super::*;
use crate::model::ProfileTarget;

fn link(name: &str, path: &str) -> InstalledApp {
    InstalledApp { name: name.into(), path: path.into() }
}

fn win(title: &str, path: &str) -> RunningApp {
    RunningApp { title: title.into(), exe: file_name(path).to_lowercase(), path: path.into() }
}

fn rule(exe: &str) -> AppProfile {
    AppProfile { id: "r".into(), exe: exe.into(), target: ProfileTarget::Brightness(30), fullscreen_only: false, enabled: true, path: None, name: None }
}

fn names(list: &[PickEntry]) -> Vec<&str> {
    list.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn merge_lists_running_apps_first_then_installed_by_name() {
    let installed = [link("Zoom", r"C:\Z\zoom.exe"), link("Audacity", r"C:\A\audacity.exe"), link("VLC media player", r"C:\V\vlc.exe")];
    let running = [win("Movie - VLC", r"C:\V\vlc.exe"), win("Untitled - Paint", r"C:\W\mspaint.exe")];
    let list = merge(&installed, &running, &[], 50);
    assert_eq!(names(&list), ["Untitled - Paint", "VLC media player", "Audacity", "Zoom"]);
    assert!(list[0].running && list[1].running && !list[2].running);
    assert_eq!((list[1].exe.as_str(), list[1].path.as_str()), ("vlc.exe", r"C:\V\vlc.exe"), "a running app in the Start menu keeps the shortcut name");
}

#[test]
fn merge_dedupes_by_normalized_exe_and_drops_non_exe_targets() {
    let installed = [
        link("Code", r"C:\Code\Code.exe"), link("Code (copy)", r"D:\Other\CODE.EXE"),
        link("Readme", r"C:\Code\readme.txt"), link("Website", "https://example.com"),
    ];
    let list = merge(&installed, &[win("Editor", r"C:\Code\code.exe")], &[], 50);
    assert_eq!(names(&list), ["Code"]);
    assert_eq!(list[0].exe, "code.exe");
}

#[test]
fn merge_hides_uninstallers_setups_updaters_and_apps_with_a_rule() {
    let installed = [
        link("Uninstall Foo", r"C:\Foo\foo-remove.exe"), link("Foo", r"C:\Foo\unins000.exe"),
        link("Bar Setup", r"C:\Bar\setup.exe"), link("Bar Updater", r"C:\Bar\BarUpdate.exe"),
        link("Game", r"C:\G\game.exe"), link("Notes", r"C:\N\notes.exe"),
    ];
    let list = merge(&installed, &[win("Game window", r"C:\G\GAME.exe")], &[rule("Game.exe")], 50);
    assert_eq!(names(&list), ["Notes"]);
}

#[test]
fn merge_caps_the_list_at_the_limit() {
    let installed: Vec<InstalledApp> = (0..10).map(|i| link(&format!("App {i}"), &format!(r"C:\a{i}.exe"))).collect();
    assert_eq!(merge(&installed, &[], &[], 4).len(), 4);
}

#[test]
fn search_matches_name_or_path_case_insensitively() {
    let e = PickEntry { name: "Visual Studio Code".into(), path: r"C:\Program Files\Microsoft VS Code\Code.exe".into(), exe: "code.exe".into(), running: false };
    assert!(matches(&e, "studio"));
    assert!(matches(&e, "program files"));
    assert!(matches(&e, "  "));
    assert!(!matches(&e, "firefox"));
}

#[test]
fn browsed_path_becomes_an_entry_only_for_exe_files() {
    let e = entry_from_path(r"C:\Games\Elden Ring\eldenring.EXE").unwrap();
    assert_eq!((e.name.as_str(), e.exe.as_str()), ("eldenring", "eldenring.exe"));
    assert!(entry_from_path(r"C:\notes.txt").is_none());
}
