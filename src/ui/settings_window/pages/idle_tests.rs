use windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT;

use crate::config::ConfigBundle;
use crate::model::{IdleDimMode, IdleSettings, Language};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::key_down;
use crate::ui::settings_window::layout::{ControlRef, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::page::{PageCtx, PageItem};
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{SettingChange, UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 900.0);
const IDLE_PAGE: usize = 4;
const ENABLE: ControlRef = ControlRef { item: 0, control: 0 };
const MINUTES: ControlRef = ControlRef { item: 1, control: 0 };
const MODE: ControlRef = ControlRef { item: 2, control: 0 };
const FULLSCREEN: ControlRef = ControlRef { item: 5, control: 0 };

fn env<'a>(b: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &b.app, locale: b.locales.for_language(Language::En), size: SIZE }
}

fn click(b: &ConfigBundle, snap: &UiSnapshot, r: ControlRef, option: usize) -> Outcome {
    let mut state = SwState { page: IDLE_PAGE, ..Default::default() };
    let env = env(b, snap);
    let frame = state.build_frame(&env);
    let part = frame.layout.control(r).unwrap().parts[option];
    let p = frame.layout.to_window(part, 0.0);
    let _ = mouse_down(&mut state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(&mut state, &frame, &env, p.center_x(), p.center_y())
}

fn sent(out: &Outcome) -> IdleSettings {
    let [UiCommand::Setting(SettingChange::Idle(idle))] = &out.commands[..] else { panic!("{:?}", out.commands) };
    *idle
}

#[test]
fn toggles_and_mode_segment_send_the_updated_idle_settings() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    assert!(sent(&click(&b, &snap, ENABLE, 1)).enabled);
    assert!(sent(&click(&b, &snap, FULLSCREEN, 1)).dim_during_fullscreen);
    assert_eq!(sent(&click(&b, &snap, MODE, 1)).mode, IdleDimMode::Absolute);
}

#[test]
fn minutes_slider_keys_change_only_the_minutes() {
    let b = ConfigBundle::load_embedded().unwrap();
    let mut snap = snapshot(0);
    snap.settings.idle.enabled = true;
    let mut state = SwState { page: IDLE_PAGE, focused: Some(SwTarget::Control(MINUTES)), ..Default::default() };
    let env = env(&b, &snap);
    let frame = state.build_frame(&env);
    let idle = sent(&key_down(&mut state, &frame, &env, VK_RIGHT.0, false));
    assert_eq!(idle.minutes, Some(b.app.idle.default_minutes + u16::from(b.app.brightness.default_step)));
    assert!(idle.enabled, "other fields are preserved");
}

#[test]
fn cards_show_effective_values_in_both_languages() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    for lang in [Language::En, Language::Tr] {
        let ctx = PageCtx { snapshot: &snap, app: &b.app, locale: b.locales.for_language(lang), draft: &Default::default(), selection: None };
        let items = crate::ui::settings_window::pages::registry()[IDLE_PAGE].items(&ctx);
        assert_eq!(items.len(), 6);
        let PageItem::Card(minutes) = &items[1] else { panic!("card expected") };
        assert!(minutes.description.contains(&b.app.idle.default_minutes.to_string()), "{}", minutes.description);
        let PageItem::Card(level) = &items[3] else { panic!("card expected") };
        assert!(level.description.contains(&b.app.idle.default_level.to_string()));
    }
}
