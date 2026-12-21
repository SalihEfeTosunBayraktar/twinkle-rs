use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{BrightnessLevel, Language, ScheduleEntry, ThemeMode, UserSettings};
use crate::ports::SettingsRepository;
use crate::service::FileSettingsRepository;

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rusty_twinkles_{label}_{nanos}"))
}

#[test]
fn missing_file_returns_configured_defaults() {
    let dir = unique_temp_dir("missing");
    let defaults = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
    let repo = FileSettingsRepository::new(dir.join("nested").join("settings.json"), defaults.clone());

    let loaded = repo.load().unwrap();
    assert_eq!(loaded, defaults);
}

#[test]
fn save_and_load_roundtrip_creates_directories() {
    let dir = unique_temp_dir("roundtrip");
    let path = dir.join("deep").join("settings.json");
    let defaults = UserSettings::with_defaults(ThemeMode::System, Language::En);
    let repo = FileSettingsRepository::new(path.clone(), defaults);

    let mut custom = UserSettings::with_defaults(ThemeMode::Light, Language::Tr);
    custom.linked = true;
    custom.schedules.push(ScheduleEntry {
        id: "night".into(),
        hour: 22,
        minute: 0,
        brightness: BrightnessLevel::clamped(25, 0, 100),
        enabled: true,
        trigger: Default::default(),
    });

    repo.save(&custom).unwrap();
    let loaded = repo.load().unwrap();
    assert_eq!(loaded, custom);
    assert!(!path.with_file_name("settings.json.tmp").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn atomic_overwrite_replaces_previous_contents_cleanly() {
    let dir = unique_temp_dir("overwrite");
    let path = dir.join("settings.json");
    let defaults = UserSettings::with_defaults(ThemeMode::System, Language::Tr);
    let repo = FileSettingsRepository::new(path.clone(), defaults);

    let first = UserSettings::with_defaults(ThemeMode::Light, Language::En);
    let mut second = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
    second.autostart = true;

    repo.save(&first).unwrap();
    repo.save(&second).unwrap();
    assert_eq!(repo.load().unwrap(), second);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_falls_back_to_defaults_and_keeps_bad_copy() {
    let dir = unique_temp_dir("corrupt");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    fs::write(&path, "{ not json").unwrap();
    fs::write(dir.join("settings.json.bad"), "older").unwrap();
    let defaults = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
    let repo = FileSettingsRepository::new(path.clone(), defaults.clone());

    assert_eq!(repo.load().unwrap(), defaults);
    assert!(!path.exists());
    assert_eq!(fs::read_to_string(dir.join("settings.json.bad")).unwrap(), "{ not json");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn file_missing_fields_loads_with_defaults() {
    let dir = unique_temp_dir("oldfile");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    fs::write(&path, r#"{"linked": true}"#).unwrap();
    let defaults = UserSettings::with_defaults(ThemeMode::Dark, Language::Tr);
    let repo = FileSettingsRepository::new(path, defaults.clone());

    let loaded = repo.load().unwrap();
    assert!(loaded.linked);
    assert_eq!(loaded.theme, ThemeMode::System);
    assert!(loaded.schedules.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

