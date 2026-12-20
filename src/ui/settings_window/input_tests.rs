use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_RIGHT, VK_TAB};

use crate::config::ConfigBundle;
use crate::model::{Language, ThemeMode};
use crate::ui::draft::DraftField;
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::{char_input, key_down};
use crate::ui::settings_window::layout::{ControlRef, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 700.0);
// Zamanlama sayfasında "yeni giriş" kartının öğe dizini (konum, geçiş, tetikleyici kartlarından sonra)
// Item index of the "new entry" card on the schedule page (after the location, transition and trigger cards)
const ADD_ITEM: usize = 9;

fn key(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, vk: u16, shift: bool) -> Outcome {
    let env = Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE };
    let frame = state.build_frame(&env);
    key_down(state, &frame, &env, vk, shift)
}

fn click(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef, option: usize) -> Outcome {
    let env = Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE };
    let frame = state.build_frame(&env);
    let c = frame.layout.control(r).unwrap();
    let part = c.parts[option.min(c.parts.len() - 1)];
    let p = frame.layout.to_window(part, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

#[test]
fn clicking_general_controls_sends_matching_commands() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState::default();
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 0, control: 0 }, 1);
    assert!(matches!(out.commands[..], [UiCommand::SetAutostart(true)]));
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 1, control: 0 }, 2);
    assert!(matches!(out.commands[..], [UiCommand::SetTheme(ThemeMode::Dark)]));
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 2, control: 0 }, 0);
    assert!(matches!(out.commands[..], [UiCommand::SetLanguage(Language::Tr)]));
}

#[test]
fn nav_arrows_switch_pages_and_esc_closes() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState::default();
    key(&bundle, &snap, &mut state, VK_DOWN.0, false);
    assert_eq!(state.focused, Some(SwTarget::Nav(0)));
    key(&bundle, &snap, &mut state, VK_DOWN.0, false);
    assert_eq!((state.page, state.focused), (1, Some(SwTarget::Nav(1))));
    assert!(state.focus_visible);
    assert!(key(&bundle, &snap, &mut state, VK_ESCAPE.0, false).close);
}

#[test]
fn segmented_right_arrow_selects_next_option() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState { focused: Some(SwTarget::Control(ControlRef { item: 1, control: 0 })), ..Default::default() };
    let out = key(&bundle, &snap, &mut state, VK_RIGHT.0, false);
    assert!(matches!(out.commands[..], [UiCommand::SetTheme(ThemeMode::Light)]));
    assert!(key(&bundle, &snap, &mut state, VK_RETURN.0, false).commands.is_empty());
}

#[test]
fn schedule_draft_typing_and_enter_adds_an_entry() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState { page: 1, ..Default::default() };
    for _ in 0..7 {
        key(&bundle, &snap, &mut state, VK_TAB.0, false);
    }
    // Klavye ilk denetime (enlem) iner; saat kutusuna tıklanır / Keyboard lands on the first control (latitude); the time box is clicked
    assert_eq!(state.focused, Some(SwTarget::Control(ControlRef { item: 2, control: 0 })));
    assert_eq!(state.draft.active_field, Some(DraftField::Latitude));
    click(&bundle, &snap, &mut state, ControlRef { item: ADD_ITEM, control: 0 }, 0);
    assert_eq!(state.draft.active_field, Some(DraftField::Time));
    for ch in "0745".chars() {
        assert!(char_input(&mut state, ch).repaint);
    }
    let out = key(&bundle, &snap, &mut state, VK_RETURN.0, false);
    let [UiCommand::AddSchedule(entry)] = &out.commands[..] else { panic!("{:?}", out.commands) };
    assert_eq!((entry.hour, entry.minute, entry.brightness.value()), (7, 45, 50));
    assert!(state.draft.active_field.is_none());
}

#[test]
fn invalid_draft_is_flagged_and_esc_only_blurs_while_editing() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState { page: 1, ..Default::default() };
    click(&bundle, &snap, &mut state, ControlRef { item: ADD_ITEM, control: 1 }, 0);
    assert_eq!(state.draft.active_field, Some(DraftField::Brightness));
    char_input(&mut state, '\u{8}');
    assert!(key(&bundle, &snap, &mut state, VK_RETURN.0, false).commands.is_empty());
    assert!(state.draft.invalid_input);
    assert!(!key(&bundle, &snap, &mut state, VK_ESCAPE.0, false).close);
    assert!(state.draft.active_field.is_none());
}

#[test]
fn schedule_entry_toggle_and_delete_target_the_right_entry() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(2);
    let mut state = SwState { page: 1, ..Default::default() };
    // Girişler uzun sayfanın altında kalır; en alta kaydırılır / The entries sit at the bottom of the long page, so scroll down
    let env = Env { snapshot: &snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE };
    state.scroll = state.build_frame(&env).layout.max_scroll();
    let out = click(&bundle, &snap, &mut state, ControlRef { item: ADD_ITEM + 2, control: 0 }, 1);
    assert!(matches!(&out.commands[..], [UiCommand::ToggleSchedule(id)] if id == "s1"));
    let out = click(&bundle, &snap, &mut state, ControlRef { item: ADD_ITEM + 1, control: 2 }, 0);
    assert!(matches!(&out.commands[..], [UiCommand::RemoveSchedule(id)] if id == "s0"));
}
