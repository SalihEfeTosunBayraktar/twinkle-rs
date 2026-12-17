use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use chrono::Local;

// Konsolsuz sürümde fatal başlangıç hatalarının görünür kalması için dosya günlüğü
// File log so fatal startup errors stay visible in the console-less release build
const FATAL_LOG_FILE: &str = "startup-error.log";
const APPDATA_ENV_VAR: &str = "APPDATA";
const LOCALAPPDATA_ENV_VAR: &str = "LOCALAPPDATA";

// %APPDATA%\<app>\ (ayarların yanı), yoksa %LOCALAPPDATA%\<app>\ altındaki günlük yolu
// Log path next to the settings under %APPDATA%, falling back to %LOCALAPPDATA%
fn fatal_log_path() -> Option<PathBuf> {
    [APPDATA_ENV_VAR, LOCALAPPDATA_ENV_VAR]
        .iter()
        .find_map(std::env::var_os)
        .map(|base| PathBuf::from(base).join(env!("CARGO_PKG_NAME")).join(FATAL_LOG_FILE))
}

// Günlük yazılamazsa sessizce vazgeçer; hata zaten kapanışa yol açıyor
// Best effort: a failing log write must never mask the original error
pub fn log_fatal(message: &str) {
    let Some(path) = fatal_log_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {message}", Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}
