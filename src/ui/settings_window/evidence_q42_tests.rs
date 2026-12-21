use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus};
use crate::ui::settings_window::evidence_presets_tests::presets_snapshot;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::state::SwState;
use crate::ui::state::UiSnapshot;

const SIZE: (f32, f32) = (980.0, 1000.0);
const PRESETS_PAGE: usize = 2;

// Ön ayar iki monitörü saklar (biri kontrastlı); üçüncü bağlı monitör henüz ekli değil
// The preset stores two monitors (one with contrast); a third connected monitor is not added yet
fn snapshot() -> UiSnapshot {
    let mut snap = presets_snapshot(3);
    let stored = MonitorId::new("H25T7").unwrap();
    snap.settings.presets[1].levels.get_mut(&stored).unwrap().contrast = Some(BrightnessLevel::clamped(46, 0, 100));
    snap.monitors.push(MonitorInfo {
        id: MonitorId::new("DEL4108").unwrap(),
        name: "DELL U2720Q".into(),
        backend: MonitorBackend::DdcCi,
        status: MonitorStatus::Online,
        brightness: BrightnessLevel::clamped(64, 0, 100),
        contrast: Some(BrightnessLevel::clamped(50, 0, 100)),
        is_internal: false,
    });
    snap
}

// SETTINGS_EVIDENCE_DIR ayarlıysa Q42 PNG'lerini yazar / Writes the Q42 PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_preset_levels_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let editing = |name: &str| {
        let draft = crate::ui::draft::ScheduleDraft { rename_text: name.into(), ..Default::default() };
        SwState { page: PRESETS_PAGE, selection: Some("p1".into()), draft, scroll: 330.0, ..Default::default() }
    };
    let shots = [
        ("q42-preset-levels-en-dark.png", Shot { state: editing("Night"), snap: snapshot(), palettes: dark, language: Language::En, size: SIZE }),
        ("q42-preset-levels-tr-light.png", Shot { state: editing("Gece"), snap: snapshot(), palettes: light, language: Language::Tr, size: SIZE }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
