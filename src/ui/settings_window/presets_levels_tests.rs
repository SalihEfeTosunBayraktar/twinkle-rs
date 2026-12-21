use crate::config::ConfigBundle;
use crate::model::preset::PresetLevel;
use crate::model::{BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, PresetCommand};
use crate::ui::settings_window::input::mouse_down;
use crate::ui::settings_window::layout::ControlRef;
use crate::ui::settings_window::page::{ControlKind, PageItem};
use crate::ui::settings_window::presets_tests::{click, editing_state, env, only_preset_command, snapshot};

// Düzenleme öğeleri: 5 ad, 6 simge, 7 renk, 8.. monitör kartları / Edit items: 5 name, 6 icon, 7 color, 8.. monitor cards
const FIRST_LEVEL_ITEM: usize = 8;

fn level(brightness: u8, contrast: Option<u8>) -> PresetLevel {
    PresetLevel {
        brightness: BrightnessLevel::clamped(brightness, 0, 100),
        contrast: contrast.map(|c| BrightnessLevel::clamped(c, 0, 100)),
    }
}

fn connected(id: &str, brightness: u8) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(),
        name: format!("Display {id}"),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Online,
        brightness: BrightnessLevel::clamped(brightness, 0, 100),
        contrast: Some(BrightnessLevel::clamped(33, 0, 100)),
        is_internal: false,
    }
}

fn controls_of(item: &PageItem) -> Vec<ControlKind> {
    match item {
        PageItem::Card(c) => c.controls.iter().map(|c| c.kind.clone()).collect(),
        _ => panic!("not a card"),
    }
}

#[test]
fn every_stored_monitor_gets_a_card_with_a_brightness_slider() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = editing_state().build_frame(&env(&bundle, &snapshot(2)));
    assert_eq!(frame.items.len(), FIRST_LEVEL_ITEM + 2);
    let PageItem::Card(card) = &frame.items[FIRST_LEVEL_ITEM] else { panic!() };
    assert_eq!(card.title, "Display M1");
    assert!(card.description.contains("Brightness 10%"));
    assert!(matches!(controls_of(&frame.items[FIRST_LEVEL_ITEM])[..], [ControlKind::Slider { value: 10, .. }]));
}

#[test]
fn a_contrast_slider_appears_only_when_the_preset_stores_contrast() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let mut snap = snapshot(2);
    let m2 = MonitorId::new("M2").unwrap();
    snap.settings.presets[1].levels.insert(m2, level(60, Some(45)));
    let frame = editing_state().build_frame(&env(&bundle, &snap));
    assert_eq!(controls_of(&frame.items[FIRST_LEVEL_ITEM]).len(), 1);
    let two = controls_of(&frame.items[FIRST_LEVEL_ITEM + 1]);
    assert!(matches!(two[..], [ControlKind::Slider { value: 60, .. }, ControlKind::Slider { value: 45, .. }]));
}

#[test]
fn dragging_a_slider_updates_only_that_monitor_through_set_levels() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(2);
    let mut state = editing_state();
    let (env, r) = (env(&bundle, &snap), ControlRef { item: FIRST_LEVEL_ITEM + 1, control: 0 });
    let frame = state.build_frame(&env);
    let rect = frame.layout.control(r).unwrap().rect;
    state.scroll = (rect.top - frame.layout.viewport.height() * 0.5).clamp(0.0, frame.layout.max_scroll());
    let p = frame.layout.to_window(rect, state.scroll);
    let (out, _) = mouse_down(&mut state, &frame, &env, p.center_x(), p.center_y());
    let PresetCommand::SetLevels { id, monitor, level } = only_preset_command(&out) else { panic!() };
    assert_eq!((id.as_str(), monitor.as_str()), ("p1", "M2"));
    assert!((40..=60).contains(&level.brightness.value()), "slider centre is about 50, got {}", level.brightness.value());
    assert_eq!(level.contrast, None);
}

#[test]
fn a_connected_monitor_missing_from_the_preset_can_be_added_with_its_live_values() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let mut snap = snapshot(2);
    snap.monitors.push(connected("M3", 77));
    let mut state = editing_state();
    let frame = state.build_frame(&env(&bundle, &snap));
    assert!(matches!(controls_of(&frame.items[FIRST_LEVEL_ITEM + 2])[..], [ControlKind::Button { enabled: true, .. }]));
    let out = click(&bundle, &snap, &mut state, ControlRef { item: FIRST_LEVEL_ITEM + 2, control: 0 });
    let PresetCommand::SetLevels { monitor, level: added, .. } = only_preset_command(&out) else { panic!() };
    assert_eq!(monitor.as_str(), "M3");
    assert_eq!((added.brightness.value(), added.contrast.map(|c| c.value())), (77, Some(33)));
}

#[test]
fn apply_reads_active_when_the_preset_equals_the_live_values() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = editing_state().build_frame(&env(&bundle, &snapshot(2)));
    let label = |item: usize| match &frame.items[item] {
        PageItem::Badged { card, .. } => match &card.controls[0].kind {
            ControlKind::Button { label, enabled } => (label.clone(), *enabled),
            _ => panic!(),
        },
        _ => panic!(),
    };
    assert_eq!(label(3), ("Active".to_string(), false));
    assert_eq!(label(4), ("Apply".to_string(), true));
}
