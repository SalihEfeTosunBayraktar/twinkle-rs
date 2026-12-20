use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_SPACE, VK_TAB};

use crate::config::ConfigBundle;
use crate::model::{AppProfile, Language, ProfileCommand, ProfileTarget};
use crate::ui::settings_window::app_profiles_tests::{card_text, click, ctl, env, rule, snapshot, state};
use crate::ui::settings_window::input_keyboard::key_down;
use crate::ui::settings_window::layout::SwTarget;
use crate::ui::settings_window::page::{ControlKind, DropdownVisual, PageItem};
use crate::ui::settings_window::scroll_focus::focus_order;
use crate::ui::settings_window::state::{MenuRequest, Outcome, SwState};
use crate::ui::state::UiCommand;

const RULE_CARD: usize = 3;
const SELECTOR: usize = 2;

fn menu_of(out: Outcome) -> MenuRequest {
    assert!(out.commands.is_empty(), "opening the menu sends nothing yet: {:?}", out.commands);
    out.menu.expect("a menu request")
}

fn labels(menu: &MenuRequest) -> Vec<(String, bool)> {
    menu.entries.iter().map(|e| (e.label.clone(), e.checked)).collect()
}

fn command(menu: &MenuRequest, row: usize) -> ProfileCommand {
    match &menu.entries[row].command {
        UiCommand::Profile(c) => c.clone(),
        other => panic!("unexpected {other:?}"),
    }
}

fn selector_kind(rule: AppProfile) -> ControlKind {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = state().build_frame(&env(&bundle, &snapshot(vec![rule])));
    let PageItem::AppCard { card, .. } = &frame.items[RULE_CARD] else { panic!("app card expected") };
    card.controls[SELECTOR].kind.clone()
}

#[test]
fn the_selector_shows_the_fixed_level_or_the_presets_icon_color_and_name() {
    let fixed = selector_kind(rule("r", "a.exe", ProfileTarget::Brightness(30), false));
    assert_eq!(fixed, ControlKind::Dropdown { visual: DropdownVisual::Glyph("\u{E706}"), label: "Fixed brightness · 30%".into() });
    let ControlKind::Dropdown { visual, label } = selector_kind(rule("r", "a.exe", ProfileTarget::Preset("p1".into()), false)) else { panic!() };
    assert_eq!(label, "Night");
    assert_eq!(visual, DropdownVisual::Preset { icon: "moon".into(), color: "indigo".into() });
}

#[test]
fn the_turkish_selector_reads_sabit_parlaklik() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "a.exe", ProfileTarget::Brightness(30), false)]);
    let mut env = env(&bundle, &snap);
    env.locale = bundle.locales.for_language(Language::Tr);
    let frame = state().build_frame(&env);
    let PageItem::AppCard { card, .. } = &frame.items[RULE_CARD] else { panic!() };
    assert!(matches!(&card.controls[SELECTOR].kind, ControlKind::Dropdown { label, .. } if label == "Sabit parlaklık · %30"));
}

#[test]
fn the_menu_lists_fixed_brightness_and_every_preset_with_the_current_one_checked() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "a.exe", ProfileTarget::Preset("p1".into()), false)]);
    let menu = menu_of(click(&bundle, &snap, &mut state(), ctl(RULE_CARD, SELECTOR), 0));
    let want = [("Fixed brightness", false), ("Day", false), ("Night", true), ("Movie", false)];
    assert_eq!(labels(&menu), want.map(|(l, c)| (l.to_string(), c)));
    let fixed = snapshot(vec![rule("r", "a.exe", ProfileTarget::Brightness(45), false)]);
    let menu = menu_of(click(&bundle, &fixed, &mut state(), ctl(RULE_CARD, SELECTOR), 0));
    assert_eq!(labels(&menu).iter().map(|(_, c)| *c).collect::<Vec<_>>(), [true, false, false, false]);
}

#[test]
fn the_menu_opens_right_under_the_button() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "a.exe", ProfileTarget::Brightness(45), false)]);
    let mut s = state();
    let menu = menu_of(click(&bundle, &snap, &mut s, ctl(RULE_CARD, SELECTOR), 0));
    let frame = s.build_frame(&env(&bundle, &snap));
    let rect = frame.layout.to_window(frame.layout.control(ctl(RULE_CARD, SELECTOR)).unwrap().rect, s.scroll);
    assert_eq!((menu.anchor.left, menu.anchor.bottom), (rect.left, rect.bottom));
}

#[test]
fn picking_an_entry_sends_the_existing_set_target_command() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "a.exe", ProfileTarget::Preset("p1".into()), false)]);
    let menu = menu_of(click(&bundle, &snap, &mut state(), ctl(RULE_CARD, SELECTOR), 0));
    let set = |target| ProfileCommand::SetTarget { id: "r".into(), target };
    assert_eq!(command(&menu, 0), set(ProfileTarget::Brightness(bundle.app.app_profiles.default_brightness)), "a preset rule switches to the default fixed level");
    assert_eq!(command(&menu, 1), set(ProfileTarget::Preset("p0".into())));
    assert_eq!(command(&menu, 3), set(ProfileTarget::Preset("p2".into())));
    let fixed = snapshot(vec![rule("r", "a.exe", ProfileTarget::Brightness(45), false)]);
    let menu = menu_of(click(&bundle, &fixed, &mut state(), ctl(RULE_CARD, SELECTOR), 0));
    assert_eq!(command(&menu, 0), set(ProfileTarget::Brightness(45)), "re-picking fixed keeps the level");
}

#[test]
fn the_slider_card_exists_only_for_a_fixed_brightness_target() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let items = |t: ProfileTarget| state().build_frame(&env(&bundle, &snapshot(vec![rule("r", "a.exe", t, false)]))).items;
    let (fixed, preset) = (items(ProfileTarget::Brightness(30)), items(ProfileTarget::Preset("p0".into())));
    assert_eq!((fixed.len(), preset.len()), (5, 4));
    assert!(matches!(&fixed[4], PageItem::Card(c) if matches!(c.controls[0].kind, ControlKind::Slider { value: 30, .. })));
}

#[test]
fn enter_and_space_open_the_selector_and_tab_reaches_it_between_the_scope_and_delete_controls() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "a.exe", ProfileTarget::Preset("p0".into()), false)]);
    let mut s = state();
    let frame = s.build_frame(&env(&bundle, &snap));
    let order = focus_order(&frame.layout);
    let at = |c: usize| order.iter().position(|t| *t == SwTarget::Control(ctl(RULE_CARD, c))).expect("in the Tab order");
    assert_eq!((at(SELECTOR), at(SELECTOR + 1)), (at(SELECTOR - 1) + 1, at(SELECTOR) + 1));
    s.focused = Some(SwTarget::Control(ctl(RULE_CARD, SELECTOR - 1)));
    let key = |s: &mut SwState, vk: u16| {
        let env = env(&bundle, &snap);
        let frame = s.build_frame(&env);
        key_down(s, &frame, &env, vk, false)
    };
    let _ = key(&mut s, VK_TAB.0);
    assert_eq!(s.focused, Some(SwTarget::Control(ctl(RULE_CARD, SELECTOR))));
    for vk in [VK_RETURN.0, VK_SPACE.0] {
        assert!(menu_of(key(&mut s, vk)).entries.len() == 4, "vk {vk:#x} opens the menu");
    }
}

#[test]
fn the_card_title_is_the_display_name_with_the_dimmed_exe_next_to_the_summary() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let named = AppProfile { name: Some("Notepad".into()), ..rule("r", "notepad.exe", ProfileTarget::Brightness(30), false) };
    let old = rule("o", "vlc.exe", ProfileTarget::Preset("p1".into()), false);
    let frame = state().build_frame(&env(&bundle, &snapshot(vec![named, old])));
    assert_eq!(card_text(&frame, RULE_CARD), ("Notepad".to_string(), "notepad.exe · Brightness: 30%".to_string()));
    assert_eq!(card_text(&frame, RULE_CARD + 2), ("vlc.exe".to_string(), "Preset: Night".to_string()), "an old rule without a name keeps its exe as the title");
}
