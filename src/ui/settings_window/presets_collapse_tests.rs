use crate::config::ConfigBundle;
use crate::ui::settings_window::layout::{ControlRef, ItemLayout, SwTarget};
use crate::ui::settings_window::page::{ControlKind, PageItem};
use crate::ui::settings_window::presets_tests::{click, editing_state, env, snapshot};
use crate::ui::settings_window::scroll_focus::focus_order;
use crate::ui::settings_window::state::{Frame, SwState};

const ICON_ITEM: usize = 6;
const COLOR_ITEM: usize = 7;

fn frame_of(bundle: &ConfigBundle, state: &SwState) -> Frame {
    state.build_frame(&env(bundle, &snapshot(2)))
}

// Görünen (boyutu olan) karolar ve görünen satır sayısı / Visible (non-empty) tiles and the number of visible rows
fn visible(frame: &Frame, item: usize) -> (Vec<usize>, usize) {
    let ItemLayout::Card(grid) = &frame.layout.items[item] else { panic!() };
    let shown: Vec<usize> = grid.controls.iter().enumerate().filter(|(_, c)| c.rect.width() > 0.0).map(|(i, _)| i).collect();
    let tops: std::collections::BTreeSet<i32> = shown.iter().map(|i| grid.controls[*i].rect.top as i32).collect();
    (shown, tops.len())
}

fn tile_count(frame: &Frame, item: usize) -> usize {
    let PageItem::Grid { tiles, .. } = &frame.items[item] else { panic!() };
    tiles.iter().filter(|t| matches!(t.kind, ControlKind::Tile { .. })).count()
}

#[test]
fn icon_grid_starts_collapsed_to_two_rows_plus_the_toggle() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = frame_of(&bundle, &editing_state());
    let (shown, rows) = visible(&frame, ICON_ITEM);
    let toggle = tile_count(&frame, ICON_ITEM);
    assert!(shown.contains(&toggle), "the show more control must be visible");
    assert_eq!(rows, 3, "two tile rows plus the footer row");
    assert!(shown.len() - 1 < tile_count(&frame, ICON_ITEM));
}

#[test]
fn expanding_shows_every_tile_and_collapsing_again_restores_two_rows() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let mut state = editing_state();
    let toggle = tile_count(&frame_of(&bundle, &state), ICON_ITEM);
    click(&bundle, &snapshot(2), &mut state, ControlRef { item: ICON_ITEM, control: toggle });
    let open = frame_of(&bundle, &state);
    assert_eq!(visible(&open, ICON_ITEM).0.len(), toggle + 1, "all tiles and the toggle");
    click(&bundle, &snapshot(2), &mut state, ControlRef { item: ICON_ITEM, control: toggle });
    assert_eq!(visible(&frame_of(&bundle, &state), ICON_ITEM).1, 3);
}

#[test]
fn a_selected_icon_beyond_row_two_stays_visible_while_collapsed() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let last = crate::ui::preset_icons::icon_keys().last().unwrap();
    let mut snap = snapshot(2);
    snap.settings.presets[1].icon = last.to_string();
    let state = editing_state();
    let frame = state.build_frame(&env(&bundle, &snap));
    let PageItem::Grid { tiles, .. } = &frame.items[ICON_ITEM] else { panic!() };
    let picked = tiles.iter().position(|t| matches!(t.kind, ControlKind::Tile { selected: true, .. })).unwrap();
    assert!(visible(&frame, ICON_ITEM).0.contains(&picked));
    assert_eq!(visible(&frame, ICON_ITEM).1, 3);
}

#[test]
fn hidden_tiles_are_not_reachable_with_tab() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = frame_of(&bundle, &editing_state());
    let (shown, _) = visible(&frame, ICON_ITEM);
    let focusable = focus_order(&frame.layout)
        .into_iter()
        .filter(|t| matches!(t, SwTarget::Control(r) if r.item == ICON_ITEM))
        .count();
    assert_eq!(focusable, shown.len());
}

#[test]
fn color_grid_has_more_colors_and_a_toggle_only_when_it_overflows() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let frame = frame_of(&bundle, &editing_state());
    assert!(bundle.app.presets.color_keys.len() >= 24);
    let (shown, rows) = visible(&frame, COLOR_ITEM);
    assert_eq!(tile_count(&frame, COLOR_ITEM), bundle.app.presets.color_keys.len());
    assert!(rows <= 2, "24 swatches fit in two rows at the default width");
    assert!(!shown.contains(&bundle.app.presets.color_keys.len()), "no toggle when everything fits");
}

#[test]
fn narrow_window_collapses_the_color_grid_too() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let state = editing_state();
    let snap = snapshot(2);
    let mut e = env(&bundle, &snap);
    e.size = (640.0, 700.0);
    let frame = state.build_frame(&e);
    let (shown, rows) = visible(&frame, COLOR_ITEM);
    assert_eq!(rows, 3, "two swatch rows plus the toggle");
    assert!(shown.len() - 1 < bundle.app.presets.color_keys.len());
}
