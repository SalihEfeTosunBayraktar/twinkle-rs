use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP};

use crate::config::ConfigBundle;
use crate::model::{AppProfile, InstalledApp, PickEntry, ProfileCommand, ProfileTarget, RunningApp};
use crate::ports::{InstalledAppsSource, RunningAppsSource};
use crate::ui::app_picker::input::{char_input, key_down, mouse_down, mouse_up, mouse_wheel};
use crate::ui::app_picker::layout::PickerLayout;
use crate::ui::app_picker::loader::load_entries;
use crate::ui::app_picker::state::{profile_adds, PickerFocus, PickerHit, PickerOutcome, PickerState};
use crate::ui::state::UiCommand;

struct FakeInstalled;
struct FakeRunning;

impl InstalledAppsSource for FakeInstalled {
    fn list(&self) -> Vec<InstalledApp> {
        vec![
            InstalledApp { name: "VLC media player".into(), path: r"C:\Program Files\VideoLAN\VLC\vlc.exe".into() },
            InstalledApp { name: "Uninstall VLC".into(), path: r"C:\Program Files\VideoLAN\VLC\uninstall.exe".into() },
            InstalledApp { name: "Steam".into(), path: r"C:\Program Files (x86)\Steam\steam.exe".into() },
            InstalledApp { name: "Manual".into(), path: r"C:\Docs\manual.pdf".into() },
        ]
    }
}

impl RunningAppsSource for FakeRunning {
    fn list(&self) -> Vec<RunningApp> {
        vec![RunningApp { title: "Untitled - Notepad".into(), exe: "notepad.exe".into(), path: r"C:\Windows\notepad.exe".into() }]
    }
}

fn exes(add: &[PickEntry]) -> Vec<String> {
    add.iter().map(|e| e.exe.clone()).collect()
}

pub(super) fn entry(name: &str, path: &str, running: bool) -> PickEntry {
    let exe = crate::model::app_pick::file_name(path).to_lowercase();
    PickEntry { name: name.into(), path: path.into(), exe, running }
}

fn rule(exe: &str) -> AppProfile {
    AppProfile { id: "r".into(), exe: exe.into(), target: ProfileTarget::Brightness(30), fullscreen_only: false, enabled: true, path: None, name: None }
}

fn layout() -> PickerLayout {
    let bundle = ConfigBundle::load_embedded().unwrap();
    PickerLayout::compute(&bundle.app.app_picker, (bundle.app.app_picker.width, bundle.app.app_picker.height))
}

fn many(n: usize) -> PickerState {
    let mut s = PickerState::loading();
    s.set_entries((0..n).map(|i| entry(&format!("App {i:02}"), &format!(r"C:\Apps\app{i:02}.exe"), false)).collect());
    s
}

fn click(s: &mut PickerState, l: &PickerLayout, hit: PickerHit) -> PickerOutcome {
    let r = match hit {
        PickerHit::Row(row) => l.row_rect(row, s.scroll),
        PickerHit::Search => l.search,
        PickerHit::Browse => l.browse,
        PickerHit::Add => l.add,
        PickerHit::Cancel => l.cancel,
    };
    let _ = mouse_down(s, l, r.center_x(), r.center_y());
    mouse_up(s, l, r.center_x(), r.center_y())
}

fn type_text(s: &mut PickerState, text: &str) {
    text.chars().for_each(|c| { let _ = char_input(s, c); });
}

#[test]
fn sources_merge_with_running_first_and_without_helpers_non_exes_or_ruled_apps() {
    let list = load_entries(&FakeInstalled, &FakeRunning, &[rule("steam.exe")], 50);
    let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Untitled - Notepad", "VLC media player"]);
    assert!(list[0].running && !list[1].running);
}

#[test]
fn typing_filters_the_list_live_by_name_or_path_and_backspace_widens_it() {
    let mut s = PickerState::loading();
    s.set_entries(vec![entry("VLC media player", r"C:\VideoLAN\vlc.exe", false), entry("Steam", r"C:\Valve\steam.exe", true), entry("Notepad", r"C:\Windows\notepad.exe", false)]);
    s.scroll = 40.0;
    type_text(&mut s, "VAL");
    assert_eq!(s.visible(), [1], "matches the path folder of Steam");
    assert_eq!((s.cursor, s.scroll), (0, 0.0), "a new search starts at the top");
    let _ = char_input(&mut s, '\u{8}');
    let _ = char_input(&mut s, '\u{8}');
    assert_eq!(s.query, "V");
    assert_eq!(s.visible(), [0, 1], "vlc and Valve");
}

#[test]
fn clicking_a_row_checks_it_and_clicking_again_unchecks_it() {
    let (mut s, l) = (many(5), layout());
    click(&mut s, &l, PickerHit::Row(2));
    assert!(s.is_checked("app02.exe"));
    assert_eq!((s.cursor, s.focus), (2, PickerFocus::List));
    click(&mut s, &l, PickerHit::Row(2));
    assert!(!s.is_checked("app02.exe"));
}

#[test]
fn checks_survive_a_search_and_follow_the_entry_not_the_row() {
    let (mut s, l) = (many(12), layout());
    type_text(&mut s, "app1");
    click(&mut s, &l, PickerHit::Row(1));
    assert_eq!(s.checked, ["app11.exe"]);
    type_text(&mut s, "\u{8}\u{8}\u{8}\u{8}");
    assert!(s.is_checked("app11.exe") && !s.is_checked("app01.exe"));
}

#[test]
fn add_selected_is_disabled_until_a_row_is_checked() {
    let (mut s, l) = (many(3), layout());
    assert!(!s.can_add());
    assert_eq!(click(&mut s, &l, PickerHit::Add), PickerOutcome::default(), "a disabled button does nothing");
    assert_eq!(key_down(&mut s, &l, VK_RETURN.0, false), PickerOutcome::default(), "Enter in the search box does nothing either");
    click(&mut s, &l, PickerHit::Row(0));
    assert!(s.can_add());
}

#[test]
fn add_selected_sends_one_add_per_checked_exe_with_the_default_target() {
    let (mut s, l) = (many(4), layout());
    click(&mut s, &l, PickerHit::Row(3));
    click(&mut s, &l, PickerHit::Row(1));
    let out = click(&mut s, &l, PickerHit::Add);
    assert!(out.close);
    assert_eq!(exes(&out.add), ["app01.exe", "app03.exe"], "list order");
    let target = ProfileTarget::Preset("p0".into());
    let cmds = profile_adds(&out.add, &target, 7);
    let adds: Vec<(&str, &str)> = cmds.iter().map(|c| match c {
        UiCommand::Profile(ProfileCommand::Add { id, exe, target: t, path, name }) => {
            assert_eq!(t, &target);
            assert!(path.as_deref().is_some_and(|p| p.to_lowercase().ends_with(exe)), "the full path is stored: {path:?}");
            assert!(name.is_some(), "the display name is stored");
            (id.as_str(), exe.as_str())
        }
        other => panic!("unexpected {other:?}"),
    }).collect();
    assert_eq!(adds, [("profile_7_0", "app01.exe"), ("profile_7_1", "app03.exe")], "unique ids even within one millisecond");
}

#[test]
fn escape_and_cancel_close_without_adding() {
    let (mut s, l) = (many(3), layout());
    click(&mut s, &l, PickerHit::Row(0));
    assert_eq!(key_down(&mut s, &l, VK_ESCAPE.0, false), PickerOutcome::close());
    assert_eq!(click(&mut s, &l, PickerHit::Cancel), PickerOutcome::close());
}

#[test]
fn scroll_range_matches_the_rows_and_the_wheel_stays_inside_it() {
    let (mut s, l) = (many(30), layout());
    let max = 30.0 * l.row_height - l.list.height();
    assert!((l.max_scroll(30) - max).abs() < 0.01 && max > 0.0);
    assert_eq!(l.max_scroll(2), 0.0, "a short list does not scroll");
    let _ = mouse_wheel(&mut s, &l, -100.0, 104.0);
    assert_eq!(s.scroll, max);
    let _ = mouse_wheel(&mut s, &l, 100.0, 104.0);
    assert_eq!(s.scroll, 0.0);
    let shown = l.visible_rows(30, 0.0);
    assert_eq!(shown.start, 0);
    assert!(shown.end as f32 >= l.list.height() / l.row_height && shown.end < 30);
}

#[test]
fn arrow_keys_move_through_the_list_scroll_it_and_space_or_enter_act() {
    let (mut s, l) = (many(30), layout());
    let _ = key_down(&mut s, &l, VK_DOWN.0, false);
    assert_eq!((s.focus, s.cursor), (PickerFocus::List, 0));
    (0..25).for_each(|_| { let _ = key_down(&mut s, &l, VK_DOWN.0, false); });
    assert_eq!(s.cursor, 25);
    assert!(l.row_rect(25, s.scroll).bottom <= l.list.bottom + 0.01, "the cursor row is scrolled into view");
    let _ = char_input(&mut s, ' ');
    assert!(s.is_checked("app25.exe"));
    let out = key_down(&mut s, &l, VK_RETURN.0, false);
    assert_eq!(exes(&out.add), ["app25.exe"]);
    (0..30).for_each(|_| { let _ = key_down(&mut s, &l, VK_UP.0, false); });
    assert_eq!(s.focus, PickerFocus::Search, "up from the first row returns to the search box");
}

#[test]
fn tab_cycles_focus_and_shows_the_focus_ring() {
    let (mut s, l) = (many(3), layout());
    let order: Vec<PickerFocus> = (0..5).map(|_| { let _ = key_down(&mut s, &l, VK_TAB.0, false); s.focus }).collect();
    assert_eq!(order, [PickerFocus::List, PickerFocus::Browse, PickerFocus::Add, PickerFocus::Cancel, PickerFocus::Search]);
    let _ = key_down(&mut s, &l, VK_TAB.0, true);
    assert_eq!(s.focus, PickerFocus::Cancel);
    assert!(s.focus_visible);
    assert!(char_input(&mut s, ' ').close, "space on Cancel closes");
}

#[test]
fn browse_button_asks_for_the_file_dialog_and_the_result_is_added_checked() {
    let (mut s, l) = (many(3), layout());
    assert!(click(&mut s, &l, PickerHit::Browse).browse);
    type_text(&mut s, "zzz");
    assert!(s.add_browsed(r"D:\Games\Elden Ring\eldenring.exe", &[]));
    assert_eq!((s.entries[0].name.as_str(), s.query.as_str()), ("eldenring", ""), "added on top, search cleared");
    assert!(s.is_checked("eldenring.exe"));
    assert!(s.add_browsed(r"C:\Apps\APP02.EXE", &[]), "an exe already listed is just checked");
    assert_eq!((s.entries.len(), s.cursor), (4, 3));
    assert!(!s.add_browsed(r"C:\x\game.exe", &[rule("Game.exe")]), "an app with a rule is ignored");
    assert!(!s.add_browsed(r"C:\x\notes.txt", &[]));
}

#[test]
fn a_browsed_exe_is_added_with_its_full_path_and_a_name() {
    let (mut s, l) = (many(1), layout());
    assert!(s.add_browsed(r"D:\Games\Elden Ring\eldenring.exe", &[]));
    let out = click(&mut s, &l, PickerHit::Add);
    let browsed = out.add.iter().find(|e| e.exe == "eldenring.exe").expect("the browsed app is added");
    assert_eq!((browsed.path.as_str(), browsed.name.as_str()), (r"D:\Games\Elden Ring\eldenring.exe", "eldenring"));
    let cmds = profile_adds(&out.add, &ProfileTarget::Brightness(30), 1);
    assert!(cmds.iter().any(|c| matches!(c, UiCommand::Profile(ProfileCommand::Add { path: Some(p), name: Some(n), .. }) if p.ends_with("eldenring.exe") && n == "eldenring")));
}
