use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{AppProfile, Language, ProfileCommand, ProfileTarget};
use crate::ui::settings_window::actions::drag_slider;
use crate::ui::settings_window::evidence_presets_tests::presets_snapshot;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::layout::{ControlRef, ItemLayout};
use crate::ui::settings_window::page::{ControlKind, ControlSpec, PageItem};
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

pub(super) const SIZE: (f32, f32) = (980.0, 720.0);
const PAGE: usize = 3;

pub(super) fn rule(id: &str, exe: &str, target: ProfileTarget, fullscreen_only: bool) -> AppProfile {
    AppProfile { id: id.into(), exe: exe.into(), target, fullscreen_only, enabled: true, path: None, name: None }
}

pub(super) fn snapshot(rules: Vec<AppProfile>) -> UiSnapshot {
    let mut snap = presets_snapshot(3);
    snap.settings.app_profiles = rules;
    snap
}

pub(super) fn state() -> SwState {
    SwState { page: PAGE, ..Default::default() }
}

pub(super) fn env<'a>(bundle: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE }
}

pub(super) fn click(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef, option: usize) -> Outcome {
    let env = env(bundle, snap);
    let frame = state.build_frame(&env);
    let layout = frame.layout.control(r).unwrap();
    let rect = layout.parts.get(option).copied().unwrap_or(layout.rect);
    state.scroll = (rect.top - frame.layout.viewport.height() * 0.5).clamp(0.0, frame.layout.max_scroll());
    let p = frame.layout.to_window(rect, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

pub(super) fn only(out: &Outcome) -> &ProfileCommand {
    match &out.commands[..] {
        [UiCommand::Profile(cmd)] => cmd,
        other => panic!("expected one profile command, got {other:?}"),
    }
}

pub(super) fn ctl(item: usize, control: usize) -> ControlRef {
    ControlRef { item, control }
}

pub(super) fn card_text(frame: &crate::ui::settings_window::state::Frame, item: usize) -> (String, String) {
    let (PageItem::Card(c) | PageItem::AppCard { card: c, .. }) = &frame.items[item] else { panic!("card expected at {item}") };
    (c.title.clone(), c.description.clone())
}

#[test]
fn the_page_has_a_single_add_app_card_with_a_plus_button() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let s = &bundle.locales.for_language(Language::En).app_profiles;
    let frame = state().build_frame(&env(&bundle, &snapshot(vec![])));
    assert_eq!(frame.items.len(), 2, "section and the add card, no inline app rows");
    assert_eq!(card_text(&frame, 1), (s.add_title.clone(), s.add_description.clone()));
    let PageItem::Card(c) = &frame.items[1] else { panic!() };
    assert!(matches!(&c.controls[..], [ControlSpec { kind: ControlKind::IconButton { glyph: "\u{E710}", .. }, .. }]));
}

#[test]
fn plus_asks_the_window_to_open_the_picker_unless_the_rule_limit_is_reached() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let mut s = state();
    let out = click(&bundle, &snapshot(vec![]), &mut s, ctl(1, 0), 0);
    assert!(out.open_picker && out.commands.is_empty());
    let full: Vec<AppProfile> = (0..bundle.app.app_profiles.max_profiles).map(|i| rule(&format!("r{i}"), &format!("a{i}.exe"), ProfileTarget::Brightness(30), false)).collect();
    let snap = snapshot(full);
    assert!(!click(&bundle, &snap, &mut s, ctl(1, 0), 0).open_picker);
    let frame = state().build_frame(&env(&bundle, &snap));
    assert_eq!(card_text(&frame, 1).1, bundle.locales.for_language(Language::En).app_profiles.full);
}

#[test]
fn rule_cards_follow_the_add_card_unchanged() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = state().build_frame(&env(&bundle, &snapshot(vec![rule("r", "vlc.exe", ProfileTarget::Preset("p1".into()), false)])));
    assert!(matches!(&frame.items[2], PageItem::Collapsible { .. }));
    assert_eq!(card_text(&frame, 3).0, "vlc.exe");
}

#[test]
fn rule_controls_toggle_scope_open_the_target_menu_and_delete() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "vlc.exe", ProfileTarget::Preset("p2".into()), false)]);
    let mut s = state();
    let card = 3;
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 0), 0)), &ProfileCommand::SetEnabled { id: "r".into(), enabled: false });
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 1), 1)), &ProfileCommand::SetFullscreenOnly { id: "r".into(), fullscreen_only: true });
    let menu = click(&bundle, &snap, &mut s, ctl(card, 2), 0);
    assert!(menu.commands.is_empty() && menu.menu.is_some(), "the selector opens a menu instead of cycling");
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 3), 0)), &ProfileCommand::Remove("r".into()));
}

#[test]
fn brightness_rules_get_a_slider_card_that_sets_the_level() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "game.exe", ProfileTarget::Brightness(30), true)]);
    let mut s = state();
    let env = env(&bundle, &snap);
    let frame = s.build_frame(&env);
    let PageItem::Card(level) = &frame.items[4] else { panic!("level card expected") };
    assert!(matches!(level.controls[0].kind, ControlKind::Slider { value: 30, .. }));
    let track = frame.layout.control(ctl(4, 0)).unwrap().rect;
    let out = drag_slider(&mut s, &frame, &env, ctl(4, 0), track.right + 50.0);
    assert_eq!(only(&out), &ProfileCommand::SetTarget { id: "r".into(), target: ProfileTarget::Brightness(bundle.app.brightness.max_brightness) });
}

#[test]
fn rule_cards_fit_inside_the_content_column_at_minimum_size() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let cfg = &bundle.app.settings_window;
    let snap = snapshot(vec![rule("r", "a-rather-long-name.exe", ProfileTarget::Preset("p1".into()), true), rule("s", "b.exe", ProfileTarget::Brightness(30), true)]);
    let env = Env { snapshot: &snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: (cfg.min_width, cfg.min_height) };
    let frame = state().build_frame(&env);
    for item in &frame.layout.items {
        if let ItemLayout::Card(c) = item {
            assert!(c.controls.iter().all(|k| k.rect.right <= c.rect.right && k.rect.left >= c.rect.left && k.rect.bottom <= c.rect.bottom));
        }
    }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa uygulama profili sayfası PNG'lerini yazar / Writes the app profiles page PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_app_profiles_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let rules = || vec![
        rule("a", "vlc.exe", ProfileTarget::Preset("p2".into()), false),
        rule("b", "eldenring.exe", ProfileTarget::Brightness(35), true),
        rule("c", "code.exe", ProfileTarget::Preset("p0".into()), false),
    ];
    let (t, with) = (&bundle.theme, |s: UiSnapshot| s);
    let shots = [
        ("q25-app-profiles-dark.png", Shot { state: state(), snap: with(snapshot(rules())), palettes: (&t.dark, &t.settings_window.dark), language: Language::En, size: (980.0, 900.0) }),
        ("q25-app-profiles-light.png", Shot { state: state(), snap: with(snapshot(rules())), palettes: (&t.light, &t.settings_window.light), language: Language::En, size: (980.0, 900.0) }),
        ("q25-app-profiles-empty-tr-dark.png", Shot { state: state(), snap: snapshot(vec![]), palettes: (&t.dark, &t.settings_window.dark), language: Language::Tr, size: SIZE }),
        ("q25-app-profiles-tr-light.png", Shot { state: state(), snap: snapshot(rules()), palettes: (&t.light, &t.settings_window.light), language: Language::Tr, size: (980.0, 900.0) }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
