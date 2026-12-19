use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{Language, ProfileTarget};
use crate::ui::settings_window::app_profiles_tests::{rule, snapshot, state, SIZE};
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};

// SETTINGS_EVIDENCE_DIR ayarlıysa "Uygulama ekle" kartlı sayfa PNG'lerini yazar / Writes the page PNGs with the "Add app" card when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_add_app_card_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let rules = || vec![rule("a", "eldenring.exe", ProfileTarget::Brightness(35), true), rule("b", "vlc.exe", ProfileTarget::Preset("p1".into()), false)];
    let hover = Hit { target: SwTarget::Control(ControlRef { item: 1, control: 0 }), option: 0 };
    let hovered = || crate::ui::settings_window::state::SwState { hovered: Some(hover), ..state() };
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let shots = [
        ("q30-app-profiles-en-dark.png", Shot { state: hovered(), snap: snapshot(rules()), palettes: dark, language: Language::En, size: SIZE }),
        ("q30-app-profiles-tr-light.png", Shot { state: state(), snap: snapshot(rules()), palettes: light, language: Language::Tr, size: SIZE }),
        ("q30-app-profiles-empty-tr-dark.png", Shot { state: state(), snap: snapshot(vec![]), palettes: dark, language: Language::Tr, size: SIZE }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
