use super::*;
use crate::model::MonitorBackend;

fn monitor(id: &str, level: u8, contrast: Option<u8>, status: MonitorStatus) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(id).unwrap(),
        name: id.to_string(),
        backend: MonitorBackend::DdcCi,
        status,
        brightness: BrightnessLevel::clamped(level, 0, 100),
        contrast: contrast.map(|c| BrightnessLevel::clamped(c, 0, 100)),
        is_internal: false,
    }
}

fn two() -> Vec<MonitorInfo> {
    vec![
        monitor("A", 40, None, MonitorStatus::Online),
        monitor("B", 60, Some(50), MonitorStatus::Online),
    ]
}

fn create(id: &str, name: &str) -> PresetCommand {
    PresetCommand::Create { id: id.into(), name: name.into(), icon: "sun".into(), color: "sage".into() }
}

const LIMITS: (usize, usize) = (3, 8);

#[test]
fn capture_skips_offline_monitors_and_keeps_contrast() {
    let mut list = two();
    list.push(monitor("C", 10, None, MonitorStatus::Offline));
    let levels = capture_levels(&list);
    assert_eq!(levels.len(), 2);
    assert_eq!(levels[&MonitorId::new("B").unwrap()].contrast.map(|c| c.value()), Some(50));
}

#[test]
fn create_stores_current_levels_and_enforces_limits() {
    let current = capture_levels(&two());
    let mut list = Vec::new();
    edit_presets(&mut list, &create("p1", "  Night  "), &current, LIMITS);
    edit_presets(&mut list, &create("p1", "Dup"), &current, LIMITS);
    edit_presets(&mut list, &create("p2", "   "), &current, LIMITS);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Night");
    assert_eq!(list[0].levels, current);
    for n in 3..8 {
        edit_presets(&mut list, &create(&format!("p{n}"), "x"), &current, LIMITS);
    }
    assert_eq!(list.len(), 3);
}

#[test]
fn rename_trims_truncates_and_rejects_blank() {
    let mut list = Vec::new();
    edit_presets(&mut list, &create("p1", "Movie"), &BTreeMap::new(), LIMITS);
    let rename = |name: &str| PresetCommand::Rename { id: "p1".into(), name: name.into() };
    edit_presets(&mut list, &rename("Very long preset name"), &BTreeMap::new(), LIMITS);
    assert_eq!(list[0].name, "Very lon");
    edit_presets(&mut list, &rename("   "), &BTreeMap::new(), LIMITS);
    assert_eq!(list[0].name, "Very lon");
}

#[test]
fn delete_icon_color_and_overwrite_target_only_the_named_preset() {
    let mut list = Vec::new();
    let current = capture_levels(&two());
    edit_presets(&mut list, &create("p1", "A"), &BTreeMap::new(), LIMITS);
    edit_presets(&mut list, &create("p2", "B"), &BTreeMap::new(), LIMITS);
    edit_presets(&mut list, &PresetCommand::SetIcon { id: "p2".into(), icon: "moon".into() }, &current, LIMITS);
    edit_presets(&mut list, &PresetCommand::SetColor { id: "p2".into(), color: "rose".into() }, &current, LIMITS);
    edit_presets(&mut list, &PresetCommand::Overwrite("p2".into()), &current, LIMITS);
    assert_eq!((list[0].icon.as_str(), list[0].levels.len()), ("sun", 0));
    assert_eq!((list[1].icon.as_str(), list[1].color.as_str(), list[1].levels.len()), ("moon", "rose", 2));
    edit_presets(&mut list, &PresetCommand::Delete("p1".into()), &current, LIMITS);
    assert_eq!(list.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p2"]);
}

#[test]
fn apply_plan_skips_missing_and_offline_monitors_and_unsupported_contrast() {
    let current = capture_levels(&two());
    let preset = Preset { id: "p".into(), name: "n".into(), icon: String::new(), color: String::new(), levels: current };
    let mut live = vec![monitor("A", 90, Some(20), MonitorStatus::Online), monitor("B", 90, None, MonitorStatus::Online)];
    let plan = apply_plan(&preset, &live);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].contrast, None, "A stored no contrast");
    assert_eq!(plan[1].contrast, None, "B no longer supports contrast");
    live[1].status = MonitorStatus::Offline;
    live.remove(0);
    assert!(apply_plan(&preset, &live).is_empty());
}

#[test]
fn preset_is_active_only_when_all_connected_monitors_match() {
    let live = two();
    let preset = Preset {
        id: "p".into(), name: "n".into(), icon: String::new(), color: String::new(), levels: capture_levels(&live),
    };
    assert!(is_active(&preset, &live));
    let mut moved = live.clone();
    moved[1].brightness = BrightnessLevel::clamped(61, 0, 100);
    assert!(!is_active(&preset, &moved));
    let mut contrast_moved = live.clone();
    contrast_moved[1].contrast = Some(BrightnessLevel::clamped(10, 0, 100));
    assert!(!is_active(&preset, &contrast_moved));
    assert!(is_active(&preset, &live[..1]), "unplugged monitors are ignored");
    assert!(!is_active(&preset, &[]));
}

#[test]
fn preset_json_roundtrip_and_legacy_fields_default() {
    let preset = Preset {
        id: "p".into(), name: "n".into(), icon: "sun".into(), color: "sage".into(), levels: capture_levels(&two()),
    };
    let json = serde_json::to_string(&preset).unwrap();
    assert_eq!(serde_json::from_str::<Preset>(&json).unwrap(), preset);
    let legacy: Preset = serde_json::from_str(r#"{"id":"x","name":"y"}"#).unwrap();
    assert!(legacy.icon.is_empty() && legacy.levels.is_empty());
}

#[test]
fn set_levels_adds_and_replaces_one_monitor_without_touching_others() {
    let mut list = Vec::new();
    edit_presets(&mut list, &create("p1", "Day"), &capture_levels(&two()), LIMITS);
    let (a, c) = (MonitorId::new("A").unwrap(), MonitorId::new("C").unwrap());
    let level = |b: u8, k: Option<u8>| PresetLevel {
        brightness: BrightnessLevel::clamped(b, 0, 100),
        contrast: k.map(|v| BrightnessLevel::clamped(v, 0, 100)),
    };
    let set = |monitor: &MonitorId, l| PresetCommand::SetLevels { id: "p1".into(), monitor: monitor.clone(), level: l };
    edit_presets(&mut list, &set(&a, level(15, None)), &BTreeMap::new(), LIMITS);
    edit_presets(&mut list, &set(&c, level(80, Some(30))), &BTreeMap::new(), LIMITS);
    let levels = &list[0].levels;
    assert_eq!(levels.len(), 3);
    assert_eq!(levels[&a].brightness.value(), 15);
    assert_eq!(levels[&c].contrast.map(|v| v.value()), Some(30));
    assert_eq!(levels[&MonitorId::new("B").unwrap()].brightness.value(), 60);
    let before = list.clone();
    edit_presets(&mut list, &PresetCommand::SetLevels { id: "missing".into(), monitor: a, level: level(1, None) }, &BTreeMap::new(), LIMITS);
    assert_eq!(list, before);
}
