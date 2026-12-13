use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::config::AppConfig;
use crate::model::{AppError, UserSettings};
use crate::ports::SettingsRepository;

// Windows kullanıcı veri dizini ortam değişkeni ve geçici dosya uzantısı
// Windows user data directory env var and atomic write temp extension
const APPDATA_ENV_VAR: &str = "APPDATA";
const TEMP_FILE_SUFFIX: &str = "tmp";

// Kullanıcı ayarlarını JSON olarak atomik biçimde saklayan dosya deposu
// File-backed repository that atomically persists user settings as pretty JSON
pub struct FileSettingsRepository {
    path: PathBuf,
    defaults: UserSettings,
}

impl FileSettingsRepository {
    pub fn new(path: PathBuf, defaults: UserSettings) -> Self {
        Self { path, defaults }
    }

    // Yapılandırmadan %APPDATA%\<app_name>\<settings_filename> yolunu üretir
    // Resolves %APPDATA%\<app_name>\<settings_filename> from centralized config
    pub fn from_config(config: &AppConfig) -> Result<Self, AppError> {
        let base_dir = std::env::var_os(APPDATA_ENV_VAR).ok_or_else(|| {
            AppError::Storage(format!(
                "environment variable '{APPDATA_ENV_VAR}' is not set"
            ))
        })?;
        let path = PathBuf::from(base_dir)
            .join(&config.app.app_name)
            .join(&config.app.settings_filename);
        let defaults =
            UserSettings::with_defaults(config.app.default_theme, config.app.default_language);
        Ok(Self::new(path, defaults))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    // Aynı dizinde geçici dosya üreterek atomik yeniden adlandırmayı garanti eder
    // Places temp file in the same directory so rename stays atomic on the same volume
    fn temp_path(&self) -> Result<PathBuf, AppError> {
        let file_name = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| AppError::Storage("settings path must end with a file name".into()))?;
        Ok(self.path.with_file_name(format!("{file_name}.{TEMP_FILE_SUFFIX}")))
    }

    fn ensure_parent_dir(&self) -> Result<(), AppError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| {
                    AppError::Storage(format!("failed to create settings directory: {err}"))
                })?;
            }
        }
        Ok(())
    }
}

impl SettingsRepository for FileSettingsRepository {
    fn load(&self) -> Result<UserSettings, AppError> {
        let raw = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(self.defaults.clone()),
            Err(err) => {
                return Err(AppError::Storage(format!(
                    "failed to read settings file: {err}"
                )));
            }
        };
        serde_json::from_str(&raw)
            .map_err(|err| AppError::Storage(format!("failed to parse settings JSON: {err}")))
    }

    fn save(&self, settings: &UserSettings) -> Result<(), AppError> {
        self.ensure_parent_dir()?;
        let payload = serde_json::to_string_pretty(settings)
            .map_err(|err| AppError::Storage(format!("failed to serialize settings: {err}")))?;
        let tmp_path = self.temp_path()?;

        // Önce geçici dosyaya yazıp diske eşitle, sonra hedef dosyanın üzerine taşı
        // Write and fsync temp file first so crashes never leave half-written JSON
        let write_result = (|| -> io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(payload.as_bytes())?;
            file.sync_all()?;
            Ok(())
        })();
        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(AppError::Storage(format!(
                "failed to write temp settings file: {err}"
            )));
        }

        if let Err(err) = fs::rename(&tmp_path, &self.path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(AppError::Storage(format!(
                "failed to atomically replace settings file: {err}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::model::{BrightnessLevel, Language, ScheduleEntry, ThemeMode};

    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("twinkle_rs_{label}_{nanos}"))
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
}
