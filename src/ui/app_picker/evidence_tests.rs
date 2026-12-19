use std::path::Path;

use crate::backend::app_icons::icon_pixels;
use crate::backend::com_apartment::ComApartment;
use crate::config::ConfigBundle;
use crate::model::{Language, PickEntry};
use crate::ui::app_picker::icon_cache::IconCache;
use crate::ui::app_picker::layout::PickerLayout;
use crate::ui::app_picker::render::{draw_picker, PickerRenderCtx};
use crate::ui::app_picker::state::{PickerFocus, PickerHit, PickerState};
use crate::ui::app_picker::state_tests::entry;
use crate::ui::settings_window::resources::{SwBrushes, SwFormats};
use crate::ui::test_render::{render_offscreen, write_png, Pixels};

fn render(bundle: &ConfigBundle, state: &PickerState, dark: bool, language: Language) -> Pixels {
    let cfg = &bundle.app.app_picker;
    let t = &bundle.theme;
    let (palette, surfaces) = if dark { (&t.dark, &t.settings_window.dark) } else { (&t.light, &t.settings_window.light) };
    let layout = PickerLayout::compute(cfg, (cfg.width, cfg.height));
    let strings = &bundle.locales.for_language(language).app_picker;
    render_offscreen((cfg.width, cfg.height), |rt, dwrite| {
        let formats = SwFormats::new(dwrite, t).unwrap();
        let brushes = SwBrushes::new(rt, palette, surfaces).unwrap();
        let radius = bundle.app.settings_window.corner_radius;
        let ctx = PickerRenderCtx { rt, dwrite, formats: &formats, brushes: &brushes, cfg, radius, strings, state, layout: &layout, opaque: true };
        draw_picker(&ctx, &mut IconCache::default());
    })
}

fn fake_entries() -> Vec<PickEntry> {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let sys = format!(r"{win}\System32");
    vec![
        entry("Untitled - Notepad", &format!(r"{sys}\notepad.exe"), true),
        entry("File Explorer", &format!(r"{win}\explorer.exe"), true),
        entry("Command Prompt", &format!(r"{sys}\cmd.exe"), false),
        entry("Character Map", &format!(r"{sys}\charmap.exe"), false),
        entry("Elden Ring", r"D:\SteamLibrary\steamapps\common\ELDEN RING\Game\eldenring.exe", false),
        entry("Registry Editor", &format!(r"{win}\regedit.exe"), false),
        entry("Task Manager", &format!(r"{sys}\Taskmgr.exe"), false),
        entry("Windows Media Player Legacy with a rather long shortcut name that does not fit", r"C:\Program Files (x86)\Windows Media Player\wmplayer.exe", false),
        entry("Remote Desktop Connection", &format!(r"{sys}\mstsc.exe"), false),
        entry("Paint", &format!(r"{sys}\mspaint.exe"), false),
    ]
}

// Gerçek sistem exe simgeleri; bulunamayan genel glife düşer / Real system exe icons; a missing one falls back to the generic glyph
fn picker(icon_px: u32) -> PickerState {
    let _com = ComApartment::enter();
    let mut s = PickerState::loading();
    s.set_entries(fake_entries());
    for e in &s.entries.clone() {
        if let Some(px) = icon_pixels(&e.path, icon_px) {
            s.icons.insert(e.path.clone(), px);
        }
    }
    s.checked = vec!["explorer.exe".into(), "cmd.exe".into(), "regedit.exe".into()];
    s
}

#[test]
fn picker_renders_title_rows_and_footer() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let px = render(&bundle, &picker(64), true, Language::En);
    let bg = px.data[0] & 0x00FF_FFFF;
    let distinct = px.data.iter().filter(|p| (**p & 0x00FF_FFFF) != bg).count();
    assert!(distinct > (px.width * px.height / 10) as usize, "drew too little: {distinct}");
}

// SETTINGS_EVIDENCE_DIR ayarlıysa seçici PNG'lerini yazar / Writes the picker PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_app_picker_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let icon_px = (bundle.app.app_picker.icon_size * 2.0) as u32;
    let hovered = || PickerState { hovered: Some(PickerHit::Row(3)), ..picker(icon_px) };
    let searched = || {
        let mut s = picker(icon_px);
        s.set_query("system32".into());
        s
    };
    let keyboard = || PickerState { focus: PickerFocus::List, focus_visible: true, cursor: 2, ..searched() };
    let shots = [
        ("q30-picker-en-dark.png", hovered(), true, Language::En),
        ("q30-picker-en-light.png", hovered(), false, Language::En),
        ("q30-picker-search-tr-dark.png", searched(), true, Language::Tr),
        ("q30-picker-search-keyboard-tr-light.png", keyboard(), false, Language::Tr),
        ("q30-picker-loading-en-dark.png", PickerState::loading(), true, Language::En),
        ("q30-picker-no-match-tr-light.png", PickerState { query: "zzz".into(), ..picker(icon_px) }, false, Language::Tr),
    ];
    for (file, state, dark, lang) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &state, dark, lang));
    }
}
