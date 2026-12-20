use super::*;
use crate::model::ProfileTarget;

struct Installed(Vec<InstalledApp>);
struct Running(Vec<RunningApp>);
struct Forbidden;

impl InstalledAppsSource for Installed {
    fn list(&self) -> Vec<InstalledApp> {
        self.0.clone()
    }
}

impl RunningAppsSource for Running {
    fn list(&self) -> Vec<RunningApp> {
        self.0.clone()
    }
}

impl InstalledAppsSource for Forbidden {
    fn list(&self) -> Vec<InstalledApp> {
        panic!("the Start menu must not be read when every rule has a usable path");
    }
}

impl RunningAppsSource for Forbidden {
    fn list(&self) -> Vec<RunningApp> {
        panic!("running processes must not be read when every rule has a usable path");
    }
}

fn rule(id: &str, exe: &str, path: Option<&str>) -> AppProfile {
    AppProfile {
        id: id.into(), exe: exe.into(), target: ProfileTarget::Brightness(30), fullscreen_only: false, enabled: true,
        path: path.map(Into::into), name: None,
    }
}

#[test]
fn rules_with_a_stored_path_never_touch_the_slow_sources() {
    let rules = [rule("a", "a.exe", Some(r"C:\a\a.exe"))];
    let out = resolve_rules(&rules, &Forbidden, &Forbidden, &|_| true);
    assert_eq!(out[0].1, Some(RuleApp { path: r"C:\a\a.exe".into(), name: None }));
}

#[test]
fn old_rules_resolve_from_the_start_menu_then_running_processes_and_unknown_ones_stay_unresolved() {
    let rules = [rule("a", "vlc.exe", None), rule("b", "game.exe", None), rule("c", "ghost.exe", None)];
    let installed = Installed(vec![InstalledApp { name: "VLC".into(), path: r"C:\vlc\vlc.exe".into() }]);
    let running = Running(vec![RunningApp { title: "Game".into(), exe: "game.exe".into(), path: r"D:\g\game.exe".into() }]);
    let out = resolve_rules(&rules, &installed, &running, &|_| true);
    assert_eq!(out[0].1, Some(RuleApp { path: r"C:\vlc\vlc.exe".into(), name: Some("VLC".into()) }));
    assert_eq!(out[1].1, Some(RuleApp { path: r"D:\g\game.exe".into(), name: None }));
    assert_eq!(out[2].1, None, "nothing found: the card keeps the generic glyph");
}

#[test]
fn a_real_system_exe_resolves_and_yields_pixels_for_the_card() {
    let _com = ComApartment::enter();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let old = [rule("e", "explorer.exe", Some(&format!(r"{windir}\explorer.exe"))), rule("n", "notepad.exe", None)];
    let exists = |p: &str| std::path::Path::new(p).is_file();
    let out = resolve_rules(&old, &StartMenuApps, &WindowApps, &exists);
    let explorer = out[0].1.as_ref().expect("a stored path resolves");
    assert!(icon_pixels(&explorer.path, 24).is_some(), "explorer.exe has an icon");
}
