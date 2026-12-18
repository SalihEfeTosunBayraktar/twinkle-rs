use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::{BrightnessLevel, GeoPoint, Language, ScheduleEntry, ScheduleTrigger, ThemeMode, UserSettings};
use crate::ui::draft::TriggerKind;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::state::SwState;
use crate::ui::state::UiSnapshot;

const SIZE: (f32, f32) = (980.0, 980.0);
const SCHEDULE_PAGE: usize = 1;

fn entry(id: &str, (hour, minute): (u8, u8), level: u8, trigger: ScheduleTrigger) -> ScheduleEntry {
    ScheduleEntry { id: id.into(), hour, minute, brightness: BrightnessLevel::clamped(level, 0, 100), enabled: true, trigger }
}

fn snapshot(location: Option<GeoPoint>) -> UiSnapshot {
    let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::En);
    settings.location = location;
    settings.schedules = vec![
        entry("a", (0, 0), 85, ScheduleTrigger::Sunrise { offset_min: 30 }),
        entry("b", (0, 0), 45, ScheduleTrigger::Sunset { offset_min: -15 }),
        entry("c", (23, 0), 20, ScheduleTrigger::Fixed),
    ];
    UiSnapshot { monitors: Vec::new(), settings, loading: false, error: None }
}

// SETTINGS_EVIDENCE_DIR ayarlıysa zamanlama sayfası PNG'lerini yazar / Writes schedule page PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_schedule_page_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let istanbul = GeoPoint::from_degrees(41.0082, 28.9784);
    let tromso = GeoPoint::from_degrees(69.6492, 18.9553);
    let base = || SwState { page: SCHEDULE_PAGE, ..Default::default() };
    let mut sunrise = base();
    sunrise.draft.geo.kind = TriggerKind::Sunrise;
    sunrise.draft.geo.offset = "-15".into();
    sunrise.focused = Some(SwTarget::Control(ControlRef { item: 9, control: 0 }));
    sunrise.focus_visible = true;
    sunrise.hovered = Some(Hit { target: SwTarget::Control(ControlRef { item: 4, control: 1 }), option: 0 });
    let shots = [
        ("q23-schedule-dark.png", base(), snapshot(istanbul), dark, Language::En),
        ("q23-schedule-light.png", base(), snapshot(istanbul), light, Language::En),
        ("q23-schedule-sunrise-draft-tr-dark.png", sunrise, snapshot(istanbul), dark, Language::Tr),
        ("q23-schedule-polar-tr-light.png", base(), snapshot(tromso), light, Language::Tr),
        ("q23-schedule-no-location-en-dark.png", base(), snapshot(None), dark, Language::En),
    ];
    for (file, state, snap, palettes, language) in shots {
        let shot = Shot { state, snap, palettes, language, size: SIZE };
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
