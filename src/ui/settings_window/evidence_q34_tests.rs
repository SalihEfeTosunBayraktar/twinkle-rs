use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::settings_window::evidence_presets_tests::presets_snapshot;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::state::SwState;

const SIZE: (f32, f32) = (980.0, 900.0);
const NARROW: (f32, f32) = (640.0, 900.0);
const PRESETS_PAGE: usize = 2;

fn editing(icons: bool, colors: bool) -> SwState {
    let draft = crate::ui::draft::ScheduleDraft { rename_text: "Night".into(), icons_expanded: icons, colors_expanded: colors, ..Default::default() };
    SwState { page: PRESETS_PAGE, selection: Some("p1".into()), draft, ..Default::default() }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa Q34/Q35 PNG'lerini yazar / Writes the Q34/Q35 PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_collapsible_picker_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let shots = [
        ("q34-icons-collapsed-dark.png", Shot { state: editing(false, false), snap: presets_snapshot(3), palettes: dark, language: Language::En, size: SIZE }),
        ("q34-icons-expanded-light.png", Shot { state: editing(true, false), snap: presets_snapshot(3), palettes: light, language: Language::Tr, size: SIZE }),
        ("q35-colors-narrow-collapsed-dark.png", Shot { state: editing(false, false), snap: presets_snapshot(3), palettes: dark, language: Language::En, size: NARROW }),
        ("q35-colors-narrow-expanded-light.png", Shot { state: editing(false, true), snap: presets_snapshot(3), palettes: light, language: Language::En, size: NARROW }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
