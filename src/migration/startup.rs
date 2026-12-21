use std::path::PathBuf;

use tracing::{error, warn};

use crate::config::AppConfig;
use crate::fatal_log::log_fatal;
use crate::migration::fs_copy::StdFs;
use crate::migration::run::{
    ensure_legacy_instance_gone, migrate_autostart, migrate_settings, InstanceCheck, Names,
};
use crate::migration::windows::WinLegacyInstance;
use crate::migration::instance_mutex_name;
use crate::service::WindowsAutostartGateway;

fn names(config: &AppConfig) -> Names<'_> {
    Names {
        current: &config.app.app_name,
        legacy: &config.app.legacy_app_name,
        settings_filename: &config.app.settings_filename,
        exit_wait_ms: config.app.legacy_exit_wait_ms,
        poll_ms: config.app.legacy_poll_ms,
    }
}

// true: eski adlı örnek kapanmadı, bu örnek monitörlere yazmadan çıkmalı
// true: an old-named instance did not exit, so this one must quit without touching the monitors
pub fn legacy_instance_blocks(config: &AppConfig) -> bool {
    let instance = WinLegacyInstance::new(
        &instance_mutex_name(&config.app.legacy_app_name),
        &config.app.legacy_window_class,
    );
    if ensure_legacy_instance_gone(&names(config), &instance) == InstanceCheck::Clear {
        return false;
    }
    let message = "old twinkle-rs instance is still running; exiting so two instances never drive the monitors";
    error!("{message}");
    log_fatal(message);
    true
}

// Ayar klasörünü ve Run değerini taşır; hata başlangıcı asla engellemez
// Migrates the settings folder and Run value; a failure never blocks startup
pub fn migrate_user_data(config: &AppConfig) {
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        if let Err(err) = migrate_settings(&appdata, &names(config), &StdFs) {
            warn!(error = %err, "settings migration failed");
        }
    }
    let run_key = config.app.registry_run_key.clone();
    let old = WindowsAutostartGateway::new(run_key.clone(), config.app.legacy_app_name.clone(), None);
    let new = WindowsAutostartGateway::from_config(config);
    if let Err(err) = migrate_autostart(&old, &new) {
        warn!(error = %err, "autostart migration failed");
    }
}
