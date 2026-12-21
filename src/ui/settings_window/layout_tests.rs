use crate::config::{ConfigBundle, SettingsWindowConfig};
use crate::model::{BrightnessLevel, Language, ScheduleEntry, ThemeMode, UserSettings};
use crate::ui::geometry::RectF;
use crate::ui::settings_window::layout::{hit_test, layout_nav, ControlRef, ItemLayout, SwTarget};
use crate::ui::settings_window::layout_cards::layout_card;
use crate::ui::settings_window::page::{CardSpec, ControlId, ControlKind, ControlSpec, PageItem};
use crate::ui::settings_window::pages::registry;
use crate::ui::settings_window::scroll_focus::{ensure_visible, focus_order, step_focus, wheel_scroll};
use crate::ui::settings_window::state::{Env, Frame, SwState};
use crate::ui::state::UiSnapshot;

pub(super) fn snapshot(schedules: usize) -> UiSnapshot {
    let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::En);
    settings.schedules = (0..schedules)
        .map(|i| ScheduleEntry { id: format!("s{i}"), hour: 7 + i as u8, minute: 30, brightness: BrightnessLevel::clamped(60, 0, 100), enabled: i % 2 == 0, trigger: Default::default() })
        .collect();
    UiSnapshot { monitors: Vec::new(), settings, loading: false, error: None }
}

pub(super) fn frame(bundle: &ConfigBundle, snap: &UiSnapshot, state: &SwState, size: (f32, f32)) -> Frame {
    let env = Env { snapshot: snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size };
    state.build_frame(&env)
}

fn toggle_card() -> CardSpec {
    CardSpec { glyph: Some("x"), title: "t".into(), description: "d".into(), controls: vec![
        ControlSpec { id: ControlId(1), kind: ControlKind::Segmented { labels: vec!["a".into(), "b".into(), "c".into()], selected: Some(0) } },
    ] }
}

#[test]
fn registry_lists_five_categories_with_unique_keys_in_nav_order() {
    let keys: Vec<_> = registry().iter().map(|p| p.key()).collect();
    assert_eq!(keys, ["general", "schedule", "presets", "app_profiles", "idle_dimming"]);
    let bundle = ConfigBundle::load_embedded().unwrap();
    for lang in [Language::En, Language::Tr] {
        let strings = &bundle.locales.for_language(lang).settings_window;
        assert!(registry().iter().all(|p| !p.title(strings).trim().is_empty() && !p.glyph().is_empty()));
    }
}

#[test]
fn nav_collapses_to_icons_below_the_compact_width() {
    let cfg = SettingsWindowConfig::default();
    let wide = layout_nav(&cfg, cfg.nav_compact_below + 1.0, 5);
    let narrow = layout_nav(&cfg, cfg.nav_compact_below - 1.0, 5);
    assert!(!wide.compact && narrow.compact);
    assert_eq!(wide.width, cfg.nav_width);
    assert_eq!(narrow.items[0].width(), cfg.nav_compact_width - cfg.nav_pad * 2.0);
    assert!(wide.items[1].top - wide.items[0].bottom == cfg.nav_item_gap);
}

#[test]
fn card_controls_align_right_and_wrap_below_when_text_gets_too_narrow() {
    let cfg = SettingsWindowConfig::default();
    let card = layout_card(&cfg, 300.0, 0.0, 700.0, &toggle_card());
    let seg = &card.controls[0];
    assert_eq!(seg.rect.right, 300.0 + 700.0 - cfg.card_pad_x);
    assert_eq!(card.rect.height(), cfg.card_height);
    assert_eq!(seg.parts.len(), 3);
    assert!((seg.rect.center_y() - card.rect.center_y()).abs() < 0.01);
    assert!(card.title.right <= seg.rect.left);

    let narrow = layout_card(&cfg, 0.0, 0.0, 420.0, &toggle_card());
    assert!(narrow.rect.height() > cfg.card_height);
    assert_eq!(narrow.controls[0].rect.left, narrow.title.left);
    assert!(narrow.controls[0].rect.top >= narrow.desc.bottom);
    assert!(narrow.controls[0].rect.bottom < narrow.rect.bottom);
}

#[test]
fn every_page_lays_out_inside_the_content_column_at_min_size() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let cfg = &bundle.app.settings_window;
    let snap = snapshot(bundle.app.ui.max_schedules);
    for page in 0..registry().len() {
        let state = SwState { page, ..Default::default() };
        let f = frame(&bundle, &snap, &state, (cfg.min_width, cfg.min_height));
        for item in &f.layout.items {
            if let ItemLayout::Card(c) = item {
                assert!(c.rect.left >= f.layout.nav.width && c.rect.right <= cfg.min_width, "page {page}");
                assert!(c.controls.iter().all(|k| k.rect.right <= c.rect.right && k.rect.left >= c.rect.left));
            }
        }
    }
}

#[test]
fn hit_test_maps_nav_items_and_scrolled_controls() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let state = SwState::default();
    let f = frame(&bundle, &snapshot(0), &state, (980.0, 700.0));
    let nav1 = f.layout.nav.items[1];
    assert_eq!(hit_test(&f.layout, nav1.center_x(), nav1.center_y(), 0.0).unwrap().target, SwTarget::Nav(1));
    let theme = f.layout.control(ControlRef { item: 1, control: 0 }).unwrap();
    let dark = theme.parts[2];
    let at = |scroll: f32| hit_test(&f.layout, dark.center_x(), f.layout.to_window(dark, scroll).center_y(), scroll);
    let hit = at(0.0).unwrap();
    assert_eq!((hit.target, hit.option), (SwTarget::Control(ControlRef { item: 1, control: 0 }), 2));
    assert_eq!(at(30.0).unwrap().option, 2);
    assert!(hit_test(&f.layout, f.layout.width - 2.0, 2.0, 0.0).is_none());
}

#[test]
fn scrolling_clamps_and_brings_focused_rect_into_view() {
    assert_eq!(wheel_scroll(0.0, 1.0, 64.0, 300.0), 0.0);
    assert_eq!(wheel_scroll(0.0, -2.0, 64.0, 300.0), 128.0);
    assert_eq!(wheel_scroll(250.0, -2.0, 64.0, 300.0), 300.0);
    let below = RectF::from_xywh(0.0, 600.0, 10.0, 32.0);
    assert_eq!(ensure_visible(0.0, below, 400.0, 1000.0), 600.0 + 32.0 + 12.0 - 400.0);
    let above = RectF::from_xywh(0.0, 50.0, 10.0, 32.0);
    assert_eq!(ensure_visible(200.0, above, 400.0, 1000.0), 38.0);
    assert_eq!(ensure_visible(100.0, RectF::from_xywh(0.0, 200.0, 10.0, 32.0), 400.0, 1000.0), 100.0);
}

#[test]
fn schedule_page_overflows_and_reports_scroll_range_at_small_height() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let state = SwState { page: 1, ..Default::default() };
    let f = frame(&bundle, &snapshot(bundle.app.ui.max_schedules), &state, (980.0, 480.0));
    assert!(f.layout.max_scroll() > 0.0);
    assert!(matches!(f.items[0], PageItem::Card(_)));
    assert_eq!(f.items.len(), 10 + bundle.app.ui.max_schedules);
}

#[test]
fn focus_order_is_nav_then_controls_and_wraps_both_ways() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let state = SwState { page: 1, ..Default::default() };
    let f = frame(&bundle, &snapshot(1), &state, (980.0, 700.0));
    let order = focus_order(&f.layout);
    let n = registry().len();
    assert_eq!(order[..n], (0..n).map(SwTarget::Nav).collect::<Vec<_>>()[..]);
    // Ana anahtar 1, enlem 1, boylam 1, konum 2, geçiş kaydırıcısı 1, giriş başlığı 1, tetikleyici 1, yeni giriş 3, giriş kartı 3 denetim
    // Master 1, latitude 1, longitude 1, location 2, ramp slider 1, entries header 1, trigger 1, new entry 3, entry card 3 controls
    assert_eq!(order.len(), n + 1 + 1 + 1 + 2 + 1 + 1 + 1 + 3 + 3);
    assert_eq!(order[n], SwTarget::Control(ControlRef { item: 0, control: 0 }));
    assert_eq!(step_focus(&order, None, true), Some(order[0]));
    assert_eq!(step_focus(&order, Some(order[order.len() - 1]), true), Some(order[0]));
    assert_eq!(step_focus(&order, Some(order[0]), false), Some(order[order.len() - 1]));
}
