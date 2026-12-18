use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{AppProfile, Language, ProfileCommand, ProfileTarget};
use crate::ui::settings_window::actions::drag_slider;
use crate::ui::settings_window::evidence_presets_tests::presets_snapshot;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::layout::{ControlRef, ItemLayout};
use crate::ui::settings_window::page::{ControlKind, PageItem};
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 720.0);
const PAGE: usize = 3;

fn rule(id: &str, exe: &str, target: ProfileTarget, fullscreen_only: bool) -> AppProfile {
    AppProfile { id: id.into(), exe: exe.into(), target, fullscreen_only, enabled: true }
}

fn snapshot(rules: Vec<AppProfile>) -> UiSnapshot {
    let mut snap = presets_snapshot(3);
    snap.settings.app_profiles = rules;
    snap
}

fn state() -> SwState {
    SwState { page: PAGE, ..Default::default() }
}

fn env<'a>(bundle: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE }
}

fn click(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef, option: usize) -> Outcome {
    let env = env(bundle, snap);
    let frame = state.build_frame(&env);
    let layout = frame.layout.control(r).unwrap();
    let rect = layout.parts.get(option).copied().unwrap_or(layout.rect);
    state.scroll = (rect.top - frame.layout.viewport.height() * 0.5).clamp(0.0, frame.layout.max_scroll());
    let p = frame.layout.to_window(rect, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

fn only(out: &Outcome) -> &ProfileCommand {
    match &out.commands[..] {
        [UiCommand::Profile(cmd)] => cmd,
        other => panic!("expected one profile command, got {other:?}"),
    }
}

fn ctl(item: usize, control: usize) -> ControlRef {
    ControlRef { item, control }
}

#[test]
fn empty_list_shows_only_the_add_card() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![]);
    let frame = state().build_frame(&env(&bundle, &snap));
    assert_eq!(frame.items.len(), 2);
    assert!(matches!(frame.items[1], PageItem::Card(_)));
}

#[test]
fn typed_exe_is_added_with_the_first_preset_as_target_and_the_box_clears() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![]);
    let mut s = state();
    s.draft.exe_text = "VLC".into();
    let out = click(&bundle, &snap, &mut s, ctl(1, 1), 0);
    let ProfileCommand::Add { exe, target, .. } = only(&out) else { panic!() };
    assert_eq!((exe.as_str(), target), ("VLC", &ProfileTarget::Preset("p0".into())));
    assert!(s.draft.exe_text.is_empty());
    let none = click(&bundle, &snap, &mut s, ctl(1, 1), 0);
    assert!(none.commands.is_empty(), "an empty box adds nothing");
}

#[test]
fn rule_controls_toggle_scope_cycle_target_and_delete() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(vec![rule("r", "vlc.exe", ProfileTarget::Preset("p2".into()), false)]);
    let mut s = state();
    let card = 3;
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 0), 0)), &ProfileCommand::SetEnabled { id: "r".into(), enabled: false });
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 1), 1)), &ProfileCommand::SetFullscreenOnly { id: "r".into(), fullscreen_only: true });
    let next = ProfileTarget::Brightness(bundle.app.app_profiles.default_brightness);
    assert_eq!(only(&click(&bundle, &snap, &mut s, ctl(card, 2), 0)), &ProfileCommand::SetTarget { id: "r".into(), target: next }, "after the last preset comes a fixed brightness");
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
    let snap = snapshot(vec![rule("r", "a-rather-long-name.exe", ProfileTarget::Brightness(30), true)]);
    let env = Env { snapshot: &snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: (cfg.min_width, cfg.min_height) };
    let frame = state().build_frame(&env);
    for item in &frame.layout.items {
        if let ItemLayout::Card(c) = item {
            assert!(c.controls.iter().all(|k| k.rect.right <= c.rect.right && k.rect.left >= c.rect.left));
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
