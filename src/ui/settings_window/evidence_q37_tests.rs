use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::draft::ScheduleDraft;
use crate::ui::settings_window::evidence_presets_tests::presets_snapshot;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::layout_tests::snapshot as schedule_snapshot;
use crate::ui::settings_window::state::SwState;

const SIZE: (f32, f32) = (980.0, 620.0);

fn state(page: usize, selection: Option<&str>, collapsed: &[&str]) -> SwState {
    let draft = ScheduleDraft {
        rename_text: "Night".into(),
        collapsed: collapsed.iter().map(|k| k.to_string()).collect(),
        ..Default::default()
    };
    SwState { page, selection: selection.map(str::to_string), draft, ..Default::default() }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa Q37 PNG'lerini yazar / Writes the Q37 PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_collapsible_list_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let shots = [
        ("q37-presets-expanded-en-dark.png", Shot { state: state(2, None, &[]), snap: presets_snapshot(3), palettes: dark, language: Language::En, size: SIZE }),
        ("q37-presets-list-collapsed-tr-light.png", Shot { state: state(2, None, &["presets"]), snap: presets_snapshot(3), palettes: light, language: Language::Tr, size: SIZE }),
        ("q37-preset-folded-en-dark.png", Shot { state: state(2, Some("p1"), &["p1"]), snap: presets_snapshot(3), palettes: dark, language: Language::En, size: SIZE }),
        ("q37-schedule-collapsed-en-dark.png", Shot { state: state(1, None, &["schedule_entries"]), snap: schedule_snapshot(5), palettes: dark, language: Language::En, size: SIZE }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
