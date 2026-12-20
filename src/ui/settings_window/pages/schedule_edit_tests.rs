use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};

use crate::config::ConfigBundle;
use crate::model::{Language, ScheduleEntry, ScheduleTrigger};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::{char_input, key_down};
use crate::ui::settings_window::layout::ControlRef;
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 700.0);
// Sayfadaki ilk giriş kartı / First entry card on the page
const FIRST: usize = 10;
const EDIT_BUTTON: ControlRef = ControlRef { item: FIRST, control: 1 };
const WHEN: ControlRef = ControlRef { item: FIRST, control: 0 };
const BRIGHT: ControlRef = ControlRef { item: FIRST, control: 1 };
const SAVE: ControlRef = ControlRef { item: FIRST, control: 2 };

fn env<'a>(b: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &b.app, locale: b.locales.for_language(Language::En), size: SIZE }
}

fn click(b: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef) -> Outcome {
    let env = env(b, snap);
    state.scroll = state.build_frame(&env).layout.max_scroll();
    let frame = state.build_frame(&env);
    let part = *frame.layout.control(r).unwrap().parts.last().unwrap();
    let p = frame.layout.to_window(part, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

fn type_text(state: &mut SwState, text: &str) {
    text.chars().for_each(|c| {
        char_input(state, c);
    });
}

fn editing() -> (ConfigBundle, UiSnapshot, SwState) {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(3);
    let mut state = SwState { page: 1, ..Default::default() };
    click(&b, &snap, &mut state, EDIT_BUTTON);
    (b, snap, state)
}

#[test]
fn pencil_opens_the_entry_with_its_current_values() {
    let (_, _, state) = editing();
    assert_eq!(state.selection.as_deref(), Some("s0"));
    assert_eq!((state.draft.edit.time.as_str(), state.draft.edit.brightness.as_str()), ("07:30", "60"));
}

#[test]
fn saving_updates_time_and_brightness_in_place_keeping_id_and_enabled() {
    let (b, snap, mut state) = editing();
    click(&b, &snap, &mut state, WHEN);
    type_text(&mut state, "22:15");
    click(&b, &snap, &mut state, BRIGHT);
    type_text(&mut state, "35");
    let out = click(&b, &snap, &mut state, SAVE);
    let [UiCommand::UpdateSchedule(e)] = &out.commands[..] else { panic!("{:?}", out.commands) };
    let old = &snap.settings.schedules[0];
    assert_eq!((e.id.as_str(), e.hour, e.minute, e.brightness.value(), e.enabled), (old.id.as_str(), 22, 15, 35, old.enabled));
    assert!(state.selection.is_none(), "editing closes after save");
    assert_eq!(state.draft.time_text, "21:00", "the add card draft is untouched");
}

#[test]
fn invalid_values_do_not_save_and_stay_open() {
    let (b, snap, mut state) = editing();
    click(&b, &snap, &mut state, WHEN);
    type_text(&mut state, "2599");
    let env = env(&b, &snap);
    let frame = state.build_frame(&env);
    let out = key_down(&mut state, &frame, &env, VK_RETURN.0, false);
    assert!(out.commands.is_empty() && state.selection.is_some() && state.draft.invalid_input);
}

#[test]
fn escape_cancels_the_edit_without_closing_the_window() {
    let (b, snap, mut state) = editing();
    click(&b, &snap, &mut state, WHEN);
    let env = env(&b, &snap);
    let frame = state.build_frame(&env);
    let out = key_down(&mut state, &frame, &env, VK_ESCAPE.0, false);
    assert!(!out.close && out.commands.is_empty() && state.selection.is_none());
}

#[test]
fn sun_entries_edit_their_offset() {
    let b = ConfigBundle::load_embedded().unwrap();
    let mut snap = snapshot(1);
    snap.settings.schedules[0].trigger = ScheduleTrigger::Sunset { offset_min: 10 };
    let mut state = SwState { page: 1, ..Default::default() };
    click(&b, &snap, &mut state, EDIT_BUTTON);
    assert_eq!(state.draft.edit.offset, "10");
    click(&b, &snap, &mut state, WHEN);
    type_text(&mut state, "-20");
    let out = click(&b, &snap, &mut state, SAVE);
    let [UiCommand::UpdateSchedule(ScheduleEntry { trigger, .. })] = &out.commands[..] else { panic!("{:?}", out.commands) };
    assert_eq!(*trigger, ScheduleTrigger::Sunset { offset_min: -20 });
}

#[test]
fn a_long_list_keeps_every_entry_reachable() {
    let b = ConfigBundle::load_embedded().unwrap();
    assert!(b.app.ui.max_schedules >= 100);
    let snap = snapshot(b.app.ui.max_schedules.min(60));
    let state = SwState { page: 1, ..Default::default() };
    let frame = state.build_frame(&env(&b, &snap));
    assert!(frame.layout.max_scroll() > 0.0 && frame.items.len() >= FIRST + 60);
}

// SETTINGS_EVIDENCE_DIR ayarlıysa uzun liste ve düzenleme kartı PNG'lerini yazar / Writes long-list and edit-card PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_edit_evidence_when_requested() {
    use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let b = ConfigBundle::load_embedded().unwrap();
    let pal = (&b.theme.dark, &b.theme.settings_window.dark);
    let snap = snapshot(12);
    let mut state = SwState { page: 1, ..Default::default() };
    let size = (980.0, 760.0);
    let at_bottom = |state: &mut SwState| state.scroll = state.build_frame(&Env { snapshot: &snap, app: &b.app, locale: b.locales.for_language(Language::En), size }).layout.max_scroll();
    at_bottom(&mut state);
    let shot = Shot { state: state.clone(), snap: snap.clone(), palettes: pal, language: Language::En, size };
    write_png(&std::path::Path::new(&dir).join("q36-schedule-12-entries-en-dark.png"), &render(&b, &shot));
    state.selection = Some("s10".into());
    state.draft.begin_edit(&snap.settings.schedules[10]);
    let shot = Shot { state, snap, palettes: pal, language: Language::En, size };
    write_png(&std::path::Path::new(&dir).join("q38-schedule-edit-en-dark.png"), &render(&b, &shot));
}
