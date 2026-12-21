use crate::config::ConfigBundle;
use crate::ui::settings_window::app_profiles_tests::{rule, snapshot as rules_snapshot};
use crate::ui::settings_window::layout::ControlRef;
use crate::ui::settings_window::layout_tests::snapshot as schedule_snapshot;
use crate::ui::settings_window::page::PageItem;
use crate::ui::settings_window::presets_tests::{click, editing_state, env, snapshot as presets_snapshot};
use crate::ui::settings_window::state::{Frame, SwState};
use crate::ui::state::UiSnapshot;
use crate::model::ProfileTarget;

fn frame(bundle: &ConfigBundle, snap: &UiSnapshot, state: &SwState) -> Frame {
    state.build_frame(&env(bundle, snap))
}

fn header_index(frame: &Frame) -> usize {
    frame.items.iter().position(|i| matches!(i, PageItem::Collapsible { .. })).expect("a collapsible header")
}

// Başlığa tıklar ve yeni kareyi döndürür / Clicks the header and returns the new frame
fn toggle(bundle: &ConfigBundle, snap: &UiSnapshot, state: &mut SwState) -> Frame {
    let item = header_index(&frame(bundle, snap, state));
    click(bundle, snap, state, ControlRef { item, control: 0 });
    frame(bundle, snap, state)
}

#[test]
fn schedule_entries_collapse_and_expand_with_the_header() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (schedule_snapshot(4), SwState { page: 1, ..Default::default() });
    let open = frame(&bundle, &snap, &state).items.len();
    let folded = toggle(&bundle, &snap, &mut state);
    assert_eq!(folded.items.len(), open - 4, "the four entry cards are hidden, the add card stays");
    assert_eq!(toggle(&bundle, &snap, &mut state).items.len(), open);
}

#[test]
fn collapsed_state_survives_page_switches_within_the_session() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (schedule_snapshot(3), SwState { page: 1, ..Default::default() });
    let open = frame(&bundle, &snap, &state).items.len();
    toggle(&bundle, &snap, &mut state);
    state.select_page(0);
    state.select_page(1);
    assert_eq!(frame(&bundle, &snap, &state).items.len(), open - 3);
}

#[test]
fn preset_list_collapses_to_just_its_header() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (presets_snapshot(2), SwState { page: 2, ..Default::default() });
    assert_eq!(frame(&bundle, &snap, &state).items.len(), 5);
    assert_eq!(toggle(&bundle, &snap, &mut state).items.len(), 3);
}

#[test]
fn app_rules_collapse_with_their_extra_cards() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let rules = vec![rule("r", "vlc.exe", ProfileTarget::Brightness(40), false)];
    let (snap, mut state) = (rules_snapshot(rules), SwState { page: 3, ..Default::default() });
    assert_eq!(frame(&bundle, &snap, &state).items.len(), 5, "rule card plus its level card");
    assert_eq!(toggle(&bundle, &snap, &mut state).items.len(), 3);
}

#[test]
fn one_preset_folds_its_edit_cards_and_editing_it_again_unfolds_them() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (snap, mut state) = (presets_snapshot(2), editing_state());
    let open = frame(&bundle, &snap, &state);
    let chevron = ControlRef { item: 4, control: 3 };
    assert!(open.spec(chevron).is_some(), "the edited preset shows a fold control");
    assert!(frame(&bundle, &snap, &SwState { selection: None, ..editing_state() }).spec(chevron).is_none());
    click(&bundle, &snap, &mut state, chevron);
    let folded = frame(&bundle, &snap, &state);
    assert_eq!(folded.items.len(), 5, "only the header, add cards and both summary rows remain");
    assert_eq!(state.selection.as_deref(), Some("p1"), "folding keeps the preset selected");
    click(&bundle, &snap, &mut state, chevron);
    assert_eq!(frame(&bundle, &snap, &state).items.len(), open.items.len());
}
