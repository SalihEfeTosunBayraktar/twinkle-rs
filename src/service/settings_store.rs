use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::config::AppConfig;
use crate::model::{AppError, UserSettings};
use crate::ports::SettingsRepository;

// Windows kullanıcı veri dizini ortam değişkeni ve geçici dosya uzantısı
// Windows user data directory env var and atomic write temp extension
const APPDATA_ENV_VAR: &str = "APPDATA";
const TEMP_FILE_SUFFIX: &str = "tmp";
const CORRUPT_FILE_SUFFIX: &str = "bad";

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

    // Bozuk dosyayı `.bad` olarak kenara alır (eskisinin üzerine yazar) ve varsayılanlarla devam edilir
    // Moves an unparsable file aside as `.bad` (overwriting an older one) so startup continues with defaults
    fn quarantine_corrupt_file(&self, parse_err: &serde_json::Error) {
        let bad_path = self.path.with_file_name(format!(
            "{}.{CORRUPT_FILE_SUFFIX}",
            self.path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
        ));
        warn!(error = %parse_err, backup = %bad_path.display(), "settings file is corrupt; using defaults");
        let _ = fs::remove_file(&bad_path);
        if let Err(err) = fs::rename(&self.path, &bad_path) {
            warn!(error = %err, "failed to move corrupt settings file aside");
        }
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
        match serde_json::from_str(&raw) {
            Ok(settings) => Ok(settings),
            Err(err) => {
                self.quarantine_corrupt_file(&err);
                Ok(self.defaults.clone())
            }
        }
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
