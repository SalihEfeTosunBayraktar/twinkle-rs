use crate::config::PresetsConfig;
use crate::ui::layout_strip::{build_strip, drag_scroll, hit_tile, scroll_to_show, wheel_scroll};

const LEFT: f32 = 16.0;
const WIDTH: f32 = 328.0;

fn cfg() -> PresetsConfig {
    PresetsConfig::default()
}

#[test]
fn no_presets_means_no_strip() {
    assert!(build_strip(&cfg(), LEFT, 200.0, WIDTH, 0, 0.0).is_none());
}

#[test]
fn few_tiles_fit_without_scrolling_or_fades() {
    let c = cfg();
    let s = build_strip(&c, LEFT, 200.0, WIDTH, 3, 50.0).unwrap();
    assert_eq!((s.max_scroll, s.scroll), (0.0, 0.0), "scroll clamps to zero when everything fits");
    assert!(!s.fade_left() && !s.fade_right());
    assert_eq!(s.tiles.len(), 3);
    assert_eq!(s.tiles[0].left, LEFT);
    assert_eq!(s.tiles[1].left, LEFT + c.tile_width + c.tile_gap);
    assert_eq!(s.viewport.height(), c.tile_height);
}

#[test]
fn overflow_reports_range_and_shifts_tiles_by_the_scroll() {
    let c = cfg();
    let content = 8.0 * c.tile_width + 7.0 * c.tile_gap;
    let s = build_strip(&c, LEFT, 200.0, WIDTH, 8, 30.0).unwrap();
    assert_eq!(s.max_scroll, content - WIDTH);
    assert_eq!(s.tiles[0].left, LEFT - 30.0);
    assert!(s.fade_left() && s.fade_right());
    let end = build_strip(&c, LEFT, 200.0, WIDTH, 8, 9999.0).unwrap();
    assert_eq!(end.scroll, end.max_scroll);
    assert!(end.fade_left() && !end.fade_right());
    assert!((end.tiles[7].right - (LEFT + WIDTH)).abs() < 0.01);
}

#[test]
fn hit_test_ignores_gaps_and_clipped_parts_outside_the_viewport() {
    let c = cfg();
    let s = build_strip(&c, LEFT, 200.0, WIDTH, 8, 40.0).unwrap();
    let y = 200.0 + c.tile_height * 0.5;
    assert_eq!(hit_tile(&s, s.tiles[1].center_x(), y), Some(1));
    assert_eq!(hit_tile(&s, s.tiles[1].right + c.tile_gap * 0.5, y), None, "gap between tiles");
    assert_eq!(hit_tile(&s, s.tiles[1].center_x(), 200.0 - 1.0), None, "above the strip");
    assert_eq!(hit_tile(&s, LEFT - 4.0, y), None, "left of the viewport even if tile 0 extends there");
    assert_eq!(hit_tile(&s, LEFT + WIDTH + 4.0, y), None);
}

#[test]
fn wheel_scrolls_in_steps_and_clamps() {
    assert_eq!(wheel_scroll(0.0, 120, 80.0, 300.0), 0.0, "wheel up at the start stays put");
    assert_eq!(wheel_scroll(0.0, -120, 80.0, 300.0), 80.0);
    assert_eq!(wheel_scroll(250.0, -120, 80.0, 300.0), 300.0);
    assert_eq!(wheel_scroll(100.0, 120, 80.0, 300.0), 20.0);
}

#[test]
fn drag_needs_the_threshold_then_follows_the_pointer_inverted() {
    // Eşik altında kaydırma yok; eşik aşılınca içerik işaretçiyle birlikte hareket eder
    // Below the threshold nothing moves; past it the content follows the pointer
    assert_eq!(drag_scroll(100.0, 200.0, 198.0, 4.0, 300.0, false), None);
    assert_eq!(drag_scroll(100.0, 200.0, 190.0, 4.0, 300.0, false), Some(110.0));
    assert_eq!(drag_scroll(100.0, 200.0, 215.0, 4.0, 300.0, false), Some(85.0));
    assert_eq!(drag_scroll(100.0, 200.0, 199.0, 4.0, 300.0, true), Some(101.0), "once started, small moves keep following");
    assert_eq!(drag_scroll(10.0, 200.0, 300.0, 4.0, 300.0, true), Some(0.0));
    assert_eq!(drag_scroll(290.0, 200.0, 100.0, 4.0, 300.0, true), Some(300.0));
}

#[test]
fn keyboard_focus_scrolls_just_enough_to_reveal_the_tile() {
    let c = cfg();
    let step = c.tile_width + c.tile_gap;
    assert_eq!(scroll_to_show(0.0, 2, &c, WIDTH, 10), 0.0, "already visible");
    let to_last = scroll_to_show(0.0, 9, &c, WIDTH, 10);
    let content = 10.0 * c.tile_width + 9.0 * c.tile_gap;
    assert_eq!(to_last, content - WIDTH);
    let back = scroll_to_show(to_last, 0, &c, WIDTH, 10);
    assert_eq!(back, 0.0);
    let mid = scroll_to_show(0.0, 5, &c, WIDTH, 10);
    assert!((mid + WIDTH - (5.0 * step + c.tile_width)).abs() < 0.01, "right edge of tile 5 meets the right edge");
}

#[test]
fn attached_strip_sits_under_the_rows_and_grows_the_panel() {
    use crate::ui::layout::{compute_layout, hit_test};
    use crate::ui::layout_strip_attach::attach_strip;
    use crate::ui::layout_tests::{sample_snapshot, sample_ui_config};
    use crate::ui::state::HitTarget;
    let (ui, c, none) = (sample_ui_config(), cfg(), Default::default());
    let mut empty = compute_layout(&ui, &sample_snapshot(0), &none);
    let bare_h = empty.height;
    attach_strip(&mut empty, &ui, &c, 3, 0.0);
    assert!(empty.strip.is_none() && empty.height == bare_h, "no monitors, no strip");
    let mut rows = compute_layout(&ui, &sample_snapshot(2), &none);
    let before = rows.height;
    attach_strip(&mut rows, &ui, &c, 0, 0.0);
    assert!(rows.strip.is_none() && rows.height == before, "no presets, no strip");
    attach_strip(&mut rows, &ui, &c, 3, 0.0);
    let strip = rows.strip.as_ref().unwrap();
    assert!(strip.viewport.top >= rows.monitor_rows.last().unwrap().bounds.bottom);
    assert_eq!(rows.height, strip.viewport.bottom + ui.flyout_padding as f32);
    let tile = strip.tiles[1];
    assert_eq!(hit_test(&rows, tile.center_x(), tile.center_y()), Some(HitTarget::PresetTile(1)));
}
