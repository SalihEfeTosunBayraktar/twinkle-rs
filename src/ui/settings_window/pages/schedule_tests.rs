use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_RIGHT};

use crate::config::ConfigBundle;
use crate::model::{BrightnessLevel, GeoPoint, Language, ScheduleEntry, ScheduleTrigger};
use crate::service::solar_entry::EntryTime;
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::{char_input, key_down};
use crate::ui::settings_window::layout::{ControlRef, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::page::{PageCtx, PageItem};
use crate::ui::settings_window::pages::schedule_cards::solar_description;
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{SettingChange, UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 700.0);
const LAT: ControlRef = ControlRef { item: 2, control: 0 };
const LON: ControlRef = ControlRef { item: 3, control: 0 };
const SAVE: ControlRef = ControlRef { item: 4, control: 0 };
const RAMP: ControlRef = ControlRef { item: 6, control: 0 };
const TRIGGER: ControlRef = ControlRef { item: 8, control: 0 };
const WHEN: ControlRef = ControlRef { item: 9, control: 0 };
const BRIGHT: ControlRef = ControlRef { item: 9, control: 1 };
const ADD: ControlRef = ControlRef { item: 9, control: 2 };

fn env<'a>(b: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &b.app, locale: b.locales.for_language(Language::En), size: SIZE }
}

// Uzun sayfada hedef denetimi görünür kılmak için en alta kaydırarak tıklar / Scrolls to the bottom so the target is visible, then clicks
fn click(b: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef, option: usize) -> Outcome {
    let env = env(b, snap);
    state.scroll = state.build_frame(&env).layout.max_scroll();
    let frame = state.build_frame(&env);
    let part = frame.layout.control(r).unwrap().parts[option];
    let p = frame.layout.to_window(part, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

fn type_text(state: &mut SwState, text: &str) {
    text.chars().for_each(|c| {
        char_input(state, c);
    });
}

fn press(b: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, vk: u16) -> Outcome {
    let env = env(b, snap);
    let frame = state.build_frame(&env);
    key_down(state, &frame, &env, vk, false)
}

fn page_state() -> SwState {
    SwState { page: 1, ..Default::default() }
}

#[test]
fn sunrise_entry_is_added_with_the_typed_offset() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = page_state();
    click(&b, &snap, &mut state, TRIGGER, 1);
    click(&b, &snap, &mut state, WHEN, 0);
    type_text(&mut state, "-15");
    click(&b, &snap, &mut state, BRIGHT, 0);
    type_text(&mut state, "70");
    let out = click(&b, &snap, &mut state, ADD, 0);
    let [UiCommand::AddSchedule(e)] = &out.commands[..] else { panic!("{:?}", out.commands) };
    assert_eq!(e.trigger, ScheduleTrigger::Sunrise { offset_min: -15 });
    assert_eq!(e.brightness.value(), 70);
}

#[test]
fn offset_beyond_the_configured_bound_is_rejected() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = page_state();
    click(&b, &snap, &mut state, TRIGGER, 2);
    click(&b, &snap, &mut state, WHEN, 0);
    type_text(&mut state, "999");
    let out = click(&b, &snap, &mut state, ADD, 0);
    assert!(out.commands.is_empty(), "the Add button is disabled for an out-of-range offset");
}

#[test]
fn location_is_saved_from_the_typed_coordinates_and_rejects_bad_ones() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = page_state();
    click(&b, &snap, &mut state, LAT, 0);
    type_text(&mut state, "41,0082");
    click(&b, &snap, &mut state, LON, 0);
    type_text(&mut state, "28.9784");
    let out = click(&b, &snap, &mut state, SAVE, 0);
    let expected = GeoPoint::from_degrees(41.0082, 28.9784);
    assert!(matches!(&out.commands[..], [UiCommand::Setting(SettingChange::Location(p))] if *p == expected));

    let mut bad = page_state();
    click(&b, &snap, &mut bad, LAT, 0);
    type_text(&mut bad, "95");
    click(&b, &snap, &mut bad, LON, 0);
    type_text(&mut bad, "10");
    state = bad;
    assert!(press(&b, &snap, &mut state, VK_RETURN.0).commands.is_empty());
    assert!(state.draft.invalid_input);
}

#[test]
fn ramp_slider_keys_send_the_new_duration() {
    let b = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let mut state = SwState { page: 1, focused: Some(SwTarget::Control(RAMP)), ..Default::default() };
    let out = press(&b, &snap, &mut state, VK_RIGHT.0);
    let step = u16::from(b.app.brightness.default_step);
    let default = b.app.transitions.default_ramp_minutes;
    assert!(matches!(&out.commands[..], [UiCommand::Setting(SettingChange::RampMinutes(m))] if *m == default + step));
}

#[test]
fn sun_entries_describe_todays_time_or_a_calm_skip_note() {
    let b = ConfigBundle::load_embedded().unwrap();
    let p = &b.locales.for_language(Language::En).schedule_page;
    assert!(solar_description(p, EntryTime::At(362)).contains("06:02"));
    assert_eq!(solar_description(p, EntryTime::NoSun), p.entry_no_sun);
    assert_eq!(solar_description(p, EntryTime::NoLocation), p.entry_no_location);
    assert!(!p.entry_no_sun.contains('!') && !p.entry_no_sun.to_lowercase().contains("error"));
}

#[test]
fn entry_cards_show_computed_sun_time_once_a_location_is_saved() {
    let b = ConfigBundle::load_embedded().unwrap();
    let mut snap = snapshot(0);
    let sun = ScheduleEntry { id: "d".into(), hour: 0, minute: 0, brightness: BrightnessLevel::clamped(80, 0, 100), enabled: true, trigger: ScheduleTrigger::Sunrise { offset_min: 30 } };
    snap.settings.schedules.push(sun);
    let locale = b.locales.for_language(Language::En);
    let desc = |snap: &UiSnapshot| {
        let ctx = PageCtx { snapshot: snap, app: &b.app, locale, draft: &Default::default(), selection: None };
        let items = crate::ui::settings_window::pages::registry()[1].items(&ctx);
        let Some(PageItem::Card(c)) = items.last() else { panic!("no entry card") };
        (c.title.clone(), c.description.clone())
    };
    let (title, without) = desc(&snap);
    assert!(title.contains("+30"), "{title}");
    assert_eq!(without, locale.schedule_page.entry_no_location);
    snap.settings.location = GeoPoint::from_degrees(41.0082, 28.9784);
    assert!(desc(&snap).1.starts_with("Today at "));
}

// Sayfanın başındaki denetimi kaydırmadan tıklar / Clicks a control at the top of the page without scrolling
fn click_top(b: &ConfigBundle, snap: &UiSnapshot, r: ControlRef) -> Outcome {
    let (env, mut state) = (env(b, snap), page_state());
    let frame = state.build_frame(&env);
    let p = frame.layout.to_window(frame.layout.control(r).unwrap().parts[0], 0.0);
    let _ = mouse_down(&mut state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(&mut state, &frame, &env, p.center_x(), p.center_y())
}

fn items_for(b: &ConfigBundle, on: bool) -> Vec<PageItem> {
    let mut snap = snapshot(1);
    snap.settings.time_based_enabled = on;
    let locale = b.locales.for_language(Language::Tr);
    let ctx = PageCtx { snapshot: &snap, app: &b.app, locale, draft: &Default::default(), selection: None };
    crate::ui::settings_window::pages::registry()[1].items(&ctx)
}

#[test]
fn master_off_shows_only_the_master_card() {
    let b = ConfigBundle::load_embedded().unwrap();
    let off = items_for(&b, false);
    let [PageItem::Card(c)] = &off[..] else { panic!("expected one card, got {}", off.len()) };
    assert_eq!(c.title, b.locales.for_language(Language::Tr).schedule_page.master_title);
    let on = items_for(&b, true);
    assert!(on.len() > 5 && matches!(&on[0], PageItem::Card(c) if c.title == c.title.trim() && !c.controls.is_empty()));
}

#[test]
fn master_toggle_click_sends_the_inverse_state() {
    let b = ConfigBundle::load_embedded().unwrap();
    let master = ControlRef { item: 0, control: 0 };
    let mut snap = snapshot(0);
    let out = click_top(&b, &snap, master);
    assert!(matches!(&out.commands[..], [UiCommand::Setting(SettingChange::TimeBased(false))]));
    snap.settings.time_based_enabled = false;
    let out = click_top(&b, &snap, master);
    assert!(matches!(&out.commands[..], [UiCommand::Setting(SettingChange::TimeBased(true))]));
}
