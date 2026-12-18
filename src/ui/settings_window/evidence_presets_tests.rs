use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::preset::capture_levels;
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, Preset, ThemeMode, UserSettings,
};
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::state::SwState;
use crate::ui::state::UiSnapshot;

const SIZE: (f32, f32) = (980.0, 720.0);
const TALL: (f32, f32) = (980.0, 1240.0);
const PRESETS_PAGE: usize = 2;

fn live_monitors(levels: [u8; 2]) -> Vec<MonitorInfo> {
    [("BOE0B9E (Internal)", true), ("H25T7", false)]
        .iter()
        .zip(levels)
        .map(|((name, internal), level)| MonitorInfo {
            id: MonitorId::new(*name).unwrap(),
            name: (*name).to_string(),
            backend: MonitorBackend::DdcCi,
            status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(level, 0, 100),
            contrast: None,
            is_internal: *internal,
        })
        .collect()
}

// Aktif ön ayar: ilki (canlı değerlerle aynı) / The first preset equals the live values and is active
pub(super) fn presets_snapshot(count: usize) -> UiSnapshot {
    let live = live_monitors([70, 55]);
    let specs = [("Day", [70, 55], "sun", "amber"), ("Night", [20, 15], "moon", "indigo"), ("Movie", [35, 40], "film", "rose")];
    let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::En);
    settings.presets = specs
        .iter()
        .take(count)
        .enumerate()
        .map(|(i, (name, levels, icon, color))| Preset {
            id: format!("p{i}"),
            name: (*name).to_string(),
            icon: (*icon).to_string(),
            color: (*color).to_string(),
            levels: capture_levels(&live_monitors(*levels)),
        })
        .collect();
    UiSnapshot { monitors: live, settings, loading: false, error: None }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa ön ayar sayfası PNG'lerini yazar / Writes presets page PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_presets_page_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let dark = (&t.dark, &t.settings_window.dark);
    let light = (&t.light, &t.settings_window.light);
    let editing = SwState {
        page: PRESETS_PAGE,
        selection: Some("p1".into()),
        draft: crate::ui::draft::ScheduleDraft { rename_text: "Night".into(), ..Default::default() },
        ..Default::default()
    };
    let editing_again = || SwState { page: PRESETS_PAGE, selection: Some("p2".into()), draft: crate::ui::draft::ScheduleDraft { rename_text: "Movie".into(), ..Default::default() }, ..Default::default() };
    let plain = || SwState { page: PRESETS_PAGE, ..Default::default() };
    let shots = [
        ("q24-presets-dark.png", Shot { state: plain(), snap: presets_snapshot(3), palettes: dark, language: Language::En, size: SIZE }),
        ("q24-presets-light.png", Shot { state: plain(), snap: presets_snapshot(3), palettes: light, language: Language::En, size: SIZE }),
        ("q27-presets-picker-dark.png", Shot { state: editing, snap: presets_snapshot(3), palettes: dark, language: Language::En, size: TALL }),
        ("q27-presets-picker-light.png", Shot { state: editing_again(), snap: presets_snapshot(3), palettes: light, language: Language::Tr, size: TALL }),
        ("q24-presets-empty-tr-dark.png", Shot { state: plain(), snap: presets_snapshot(0), palettes: dark, language: Language::Tr, size: SIZE }),
        ("q24-presets-tr-light.png", Shot { state: plain(), snap: presets_snapshot(3), palettes: light, language: Language::Tr, size: SIZE }),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
