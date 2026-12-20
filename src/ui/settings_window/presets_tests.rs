use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

use crate::config::ConfigBundle;
use crate::model::preset::capture_levels;
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, Preset, PresetCommand, ThemeMode,
    UserSettings,
};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::{char_input, key_down};
use crate::ui::settings_window::layout::ControlRef;
use crate::ui::settings_window::page::{ControlKind, PageItem};
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 700.0);
const PAGE: usize = 2;

fn monitors() -> Vec<MonitorInfo> {
    [("M1", 40u8), ("M2", 70)]
        .iter()
        .map(|(id, level)| MonitorInfo {
            id: MonitorId::new(*id).unwrap(),
            name: format!("Display {id}"),
            backend: MonitorBackend::DdcCi,
            status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(*level, 0, 100),
            contrast: None,
            is_internal: false,
        })
        .collect()
}

pub(super) fn snapshot(presets: usize) -> UiSnapshot {
    let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::En);
    let live = monitors();
    settings.presets = (0..presets)
        .map(|i| {
            let mut levels = capture_levels(&live);
            if i == 1 {
                levels.values_mut().for_each(|l| l.brightness = BrightnessLevel::clamped(10, 0, 100));
            }
            Preset { id: format!("p{i}"), name: format!("Preset {i}"), icon: "sun".into(), color: "sage".into(), levels }
        })
        .collect();
    UiSnapshot { monitors: live, settings, loading: false, error: None }
}

pub(super) fn env<'a>(bundle: &'a ConfigBundle, snap: &'a UiSnapshot) -> Env<'a> {
    Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size: SIZE }
}

pub(super) fn click(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState, r: ControlRef) -> Outcome {
    let env = env(bundle, snap);
    let frame = state.build_frame(&env);
    let rect = frame.layout.control(r).unwrap().rect;
    state.scroll = (rect.top - frame.layout.viewport.height() * 0.5).clamp(0.0, frame.layout.max_scroll());
    let p = frame.layout.to_window(rect, state.scroll);
    let _ = mouse_down(state, &frame, &env, p.center_x(), p.center_y());
    mouse_up(state, &frame, &env, p.center_x(), p.center_y())
}

fn press_enter(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState) -> Outcome {
    let env = env(bundle, snap);
    let frame = state.build_frame(&env);
    key_down(state, &frame, &env, VK_RETURN.0, false)
}

pub(super) fn only_preset_command(out: &Outcome) -> &PresetCommand {
    match &out.commands[..] {
        [UiCommand::Preset(cmd)] => cmd,
        other => panic!("expected one preset command, got {other:?}"),
    }
}

// Öğe sırası: 0 bölüm, 1 ekleme kartı, 2 bölüm, 3.. ön ayar kartları / Items: 0 section, 1 add card, 2 section, 3.. preset cards
#[test]
fn typed_name_creates_a_preset_with_default_icon_and_first_color() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (snapshot(0), SwState { page: PAGE, ..Default::default() });
    click(&bundle, &snap, &mut state, ControlRef { item: 1, control: 0 });
    for ch in "Movie".chars() {
        char_input(&mut state, ch);
    }
    let out = press_enter(&bundle, &snap, &mut state);
    let PresetCommand::Create { name, icon, color, id } = only_preset_command(&out) else { panic!() };
    assert_eq!((name.as_str(), icon.as_str(), color.as_str()), ("Movie", "sun", "sage"));
    assert!(id.starts_with("preset_"));
    assert!(state.draft.name_text.is_empty());
}

#[test]
fn empty_name_falls_back_to_the_localized_numbered_default_and_next_color() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (snapshot(2), SwState { page: PAGE, ..Default::default() });
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 1, control: 1 });
    let PresetCommand::Create { name, color, .. } = only_preset_command(&out) else { panic!() };
    assert_eq!((name.as_str(), color.as_str()), ("Preset 3", "lavender"));
}

#[test]
fn full_list_blocks_creation() {
    let mut bundle = ConfigBundle::load_embedded().unwrap();
    bundle.app.presets.max_presets = 2;
    let (snap, mut state) = (snapshot(2), SwState { page: PAGE, ..Default::default() });
    assert!(click(&bundle, &snap, &mut state, ControlRef { item: 1, control: 1 }).commands.is_empty());
}

#[test]
fn apply_targets_the_clicked_preset_and_is_disabled_for_the_active_one() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (snapshot(2), SwState { page: PAGE, ..Default::default() });
    let frame = state.build_frame(&env(&bundle, &snap));
    let enabled = |item: usize| match &frame.items[item] {
        PageItem::Card(c) | PageItem::Badged { card: c, .. } => matches!(c.controls[0].kind, ControlKind::Button { enabled: true, .. }),
        _ => panic!(),
    };
    assert!(!enabled(3), "preset 0 equals the live values");
    assert!(enabled(4));
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 4, control: 0 });
    assert_eq!(only_preset_command(&out), &PresetCommand::Apply("p1".into()));
}

#[test]
fn edit_opens_rename_card_and_enter_renames_then_delete_clears_selection() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (snapshot(2), SwState { page: PAGE, ..Default::default() });
    click(&bundle, &snap, &mut state, ControlRef { item: 4, control: 1 });
    assert_eq!(state.selection.as_deref(), Some("p1"));
    assert_eq!(state.draft.rename_text, "Preset 1");
    click(&bundle, &snap, &mut state, ControlRef { item: 5, control: 0 });
    for ch in "Night".chars() {
        char_input(&mut state, ch);
    }
    let out = press_enter(&bundle, &snap, &mut state);
    assert_eq!(only_preset_command(&out), &PresetCommand::Rename { id: "p1".into(), name: "Night".into() });
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 4, control: 2 });
    assert_eq!(only_preset_command(&out), &PresetCommand::Delete("p1".into()));
    assert!(state.selection.is_none());
}

#[test]
fn switching_page_drops_the_selection() {
    let mut state = SwState { page: PAGE, selection: Some("p0".into()), ..Default::default() };
    state.select_page(0);
    assert!(state.selection.is_none());
}

pub(super) fn editing_state() -> SwState {
    SwState { page: PAGE, selection: Some("p1".into()), ..Default::default() }
}

#[test]
fn edit_panel_offers_the_full_icon_catalog_and_every_color_key() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, state) = (snapshot(2), editing_state());
    let frame = state.build_frame(&env(&bundle, &snap));
    let (PageItem::Grid { tiles: icons, .. }, PageItem::Grid { tiles: colors, .. }) = (&frame.items[6], &frame.items[7]) else { panic!() };
    assert!(icons.len() >= 48, "{} icons", icons.len());
    assert_eq!(colors.len(), bundle.app.presets.color_keys.len() + 1, "every color plus the show more toggle");
    let selected = |tiles: &[crate::ui::settings_window::page::ControlSpec]| {
        tiles.iter().filter(|t| matches!(t.kind, ControlKind::Tile { selected: true, .. })).count()
    };
    assert_eq!((selected(icons), selected(colors)), (1, 1), "exactly the preset's own icon and color are marked");
}

#[test]
fn grid_tiles_wrap_inside_the_card_and_never_overlap() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, state) = (snapshot(2), editing_state());
    let f = state.build_frame(&env(&bundle, &snap));
    let crate::ui::settings_window::layout::ItemLayout::Card(grid) = &f.layout.items[6] else { panic!() };
    assert!(grid.controls.iter().filter(|c| c.rect.width() > 0.0).all(|c| c.rect.left >= grid.rect.left && c.rect.right <= grid.rect.right && c.rect.bottom <= grid.rect.bottom));
    let rows: std::collections::BTreeSet<_> = grid.controls.iter().map(|c| c.rect.top as i32).collect();
    assert!(rows.len() > 1, "81 icons must wrap onto several rows");
    let shown: Vec<_> = grid.controls.iter().filter(|c| c.rect.width() > 0.0).collect();
    for pair in shown.windows(2) {
        let (a, b) = (pair[0].rect, pair[1].rect);
        assert!(b.left >= a.right || b.top >= a.bottom, "tiles overlap");
    }
}

#[test]
fn clicking_tiles_sets_icon_and_color_of_the_selected_preset() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (snapshot(2), editing_state());
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 6, control: 5 });
    let expected = crate::ui::preset_icons::icon_keys().nth(5).unwrap();
    assert_eq!(only_preset_command(&out), &PresetCommand::SetIcon { id: "p1".into(), icon: expected.into() });
    let out = click(&bundle, &snap, &mut state, ControlRef { item: 7, control: 3 });
    let key = bundle.app.presets.color_keys[3].clone();
    assert_eq!(only_preset_command(&out), &PresetCommand::SetColor { id: "p1".into(), color: key });
}

#[test]
fn every_color_key_has_a_swatch_in_the_theme_and_a_unique_name() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let keys = &bundle.app.presets.color_keys;
    assert!(keys.len() >= 8);
    for key in keys {
        assert!(bundle.theme.presets.palette.iter().any(|s| &s.key == key), "{key} missing from theme.toml");
    }
    let unique: std::collections::HashSet<_> = keys.iter().collect();
    assert_eq!(unique.len(), keys.len());
    assert!(crate::ui::preset_icons::icon_keys().any(|k| k == bundle.app.presets.default_icon));
}
