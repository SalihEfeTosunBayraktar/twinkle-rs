use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{IdleDimMode, IdleSettings, Language};
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::layout::{ControlRef, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::state::SwState;

const SIZE: (f32, f32) = (980.0, 760.0);
const IDLE_PAGE: usize = 4;

// SETTINGS_EVIDENCE_DIR ayarlıysa boşta karartma sayfası PNG'lerini yazar / Writes idle dimming page PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_idle_page_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let mut enabled = snapshot(0);
    enabled.settings.idle = IdleSettings { enabled: true, ..Default::default() };
    let mut custom = snapshot(0);
    custom.settings.idle = IdleSettings {
        enabled: true, minutes: Some(10), mode: IdleDimMode::Absolute, level: Some(20), ramp_secs: Some(0),
        dim_during_fullscreen: true,
    };
    let focus = SwState { page: IDLE_PAGE, focused: Some(SwTarget::Control(ControlRef { item: 1, control: 0 })), focus_visible: true, ..Default::default() };
    let plain = || SwState { page: IDLE_PAGE, ..Default::default() };
    let shots = [
        ("q26-idle-dimming-dark.png", plain(), snapshot(0), dark, Language::En),
        ("q26-idle-dimming-enabled-light.png", focus, enabled, light, Language::En),
        ("q26-idle-dimming-custom-tr-dark.png", plain(), custom.clone(), dark, Language::Tr),
        ("q26-idle-dimming-custom-tr-light.png", plain(), custom, light, Language::Tr),
    ];
    for (file, state, snap, palettes, language) in shots {
        let shot = Shot { state, snap, palettes, language, size: SIZE };
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
