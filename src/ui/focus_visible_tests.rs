// Odak halkası yalnız klavye gezintisinde görünür (Win11 focus-visible); Q39
// The focus ring shows only during keyboard navigation (Win11 focus-visible); Q39
use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::d2d_helpers::{to_d2d_color, TextFormats};
use crate::ui::layout::compute_layout;
use crate::ui::layout_strip_attach::attach_strip;
use crate::ui::renderer::{draw_frame, PaletteBrushes, RenderCtx};
use crate::ui::renderer_strip_tests::{snapshot, NAMES};
use crate::ui::state::{HitTarget, UiInteraction};
use crate::ui::test_render::{render_offscreen, write_png, Pixels};

#[test]
fn ring_hidden_until_keyboard_navigation() {
    let mut i = UiInteraction { focused_row: Some(1), focused_target: Some(HitTarget::PresetTile(0)), ..Default::default() };
    assert!(!i.ring_row(1) && !i.ring_target(HitTarget::PresetTile(0)), "stale focus from a click must not draw");
    i.note_key();
    assert!(i.ring_row(1) && i.ring_target(HitTarget::PresetTile(0)));
    i.note_pointer();
    assert!(!i.ring_row(1) && !i.ring_target(HitTarget::PresetTile(0)), "mouse input hides the ring");
}

#[test]
fn reopen_resets_focus() {
    let mut i = UiInteraction { focused_row: Some(1), focused_target: Some(HitTarget::PresetTile(2)), keyboard_nav: true, ..Default::default() };
    i.reset_focus();
    assert!(i.focused_row.is_none() && i.focused_target.is_none() && !i.keyboard_nav);
}

#[test]
fn contrast_slider_ring_replaces_row_ring() {
    let i = UiInteraction { focused_row: Some(0), focused_target: Some(HitTarget::MonitorContrastSlider(0)), keyboard_nav: true, ..Default::default() };
    assert!(!i.ring_row(0) && i.ring_target(HitTarget::MonitorContrastSlider(0)));
}

fn render(bundle: &ConfigBundle, dark: bool, interaction: &UiInteraction) -> Pixels {
    let palette = if dark { &bundle.theme.dark } else { &bundle.theme.light };
    let snap = snapshot(4, &NAMES, Language::En);
    let mut layout = compute_layout(&bundle.app.ui, &snap, &Default::default());
    attach_strip(&mut layout, &bundle.app.ui, &bundle.app.presets, 4, 0.0);
    let locale = bundle.locales.for_language(Language::En);
    render_offscreen((layout.width, layout.height), |rt, dwrite| {
        unsafe { rt.Clear(Some(&to_d2d_color(palette.surface))) };
        let (brushes, formats) = (PaletteBrushes::new(rt, palette).unwrap(), TextFormats::new(dwrite, &bundle.theme).unwrap());
        let ctx = RenderCtx {
            rt, dwrite, layout: &layout, snapshot: &snap, interaction, app: &bundle.app, theme: &bundle.theme,
            locale, formats: &formats, brushes: &brushes, dark,
        };
        draw_frame(&ctx);
    })
}

#[test]
fn rendered_ring_follows_keyboard_flag() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let base = UiInteraction { focused_row: Some(1), focused_target: Some(HitTarget::PresetTile(1)), ..Default::default() };
    let keyed = UiInteraction { keyboard_nav: true, focused_row: Some(1), focused_target: Some(HitTarget::PresetTile(1)), ..Default::default() };
    let (plain, clean) = (render(&bundle, true, &UiInteraction::default()), render(&bundle, true, &base));
    let ringed = render(&bundle, true, &keyed);
    assert_eq!(plain.data, clean.data, "stale focus without keyboard nav must render identically to no focus");
    assert_ne!(plain.data, ringed.data, "keyboard focus must draw a ring");
    if let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") {
        write_png(&Path::new(&dir).join("q39-flyout-mouse-no-ring-dark.png"), &clean);
        write_png(&Path::new(&dir).join("q39-flyout-keyboard-ring-dark.png"), &ringed);
    }
}
