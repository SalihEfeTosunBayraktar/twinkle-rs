use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{GeoPoint, Language, ScheduleEntry, ScheduleTrigger, ThemeMode, UserSettings};
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::state::SwState;
use crate::ui::state::UiSnapshot;

const SIZE: (f32, f32) = (980.0, 760.0);
const SCHEDULE_PAGE: usize = 1;

fn snapshot(on: bool) -> UiSnapshot {
    let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::Tr);
    settings.time_based_enabled = on;
    settings.location = GeoPoint::from_degrees(41.0082, 28.9784);
    let entry = |id: &str, hour, level, trigger| ScheduleEntry {
        id: id.into(),
        hour,
        minute: 0,
        brightness: crate::model::BrightnessLevel::clamped(level, 0, 100),
        enabled: true,
        trigger,
    };
    settings.schedules = vec![entry("a", 0, 85, ScheduleTrigger::Sunrise { offset_min: 30 }), entry("b", 23, 20, ScheduleTrigger::Fixed)];
    UiSnapshot { monitors: Vec::new(), settings, loading: false, error: None }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa ana anahtarın açık/kapalı sayfa PNG'lerini yazar / Writes master switch on/off page PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_master_switch_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let dark = (&bundle.theme.dark, &bundle.theme.settings_window.dark);
    for (file, on) in [("q28-schedule-master-off-tr-dark.png", false), ("q28-schedule-master-on-tr-dark.png", true)] {
        let state = SwState { page: SCHEDULE_PAGE, ..Default::default() };
        let shot = Shot { state, snap: snapshot(on), palettes: dark, language: Language::Tr, size: SIZE };
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
