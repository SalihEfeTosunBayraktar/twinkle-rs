use std::path::Path;

use tracing::{info, warn};

use crate::migration::ports::{LegacyInstance, MigrationFs};
use crate::model::AppError;
use crate::ports::AutostartGateway;

// Taşıma için kimlik ve zamanlama değerleri (yapılandırmadan) / Identity and timing values (from config)
pub struct Names<'a> {
    pub current: &'a str,
    pub legacy: &'a str,
    pub settings_filename: &'a str,
    pub exit_wait_ms: u64,
    pub poll_ms: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InstanceCheck {
    Clear,
    StillRunning,
}

// Eski adla çalışan örnek varsa kapanmasını ister ve süre dolana kadar bekler
// Asks a running old-named instance to exit and waits until the timeout
pub fn ensure_legacy_instance_gone(names: &Names, instance: &dyn LegacyInstance) -> InstanceCheck {
    if !instance.is_running() {
        return InstanceCheck::Clear;
    }
    info!("old-named instance is running; asking it to exit");
    instance.request_exit();
    let mut waited = 0;
    while waited < names.exit_wait_ms {
        instance.pause(names.poll_ms);
        waited += names.poll_ms.max(1);
        if !instance.is_running() {
            return InstanceCheck::Clear;
        }
    }
    InstanceCheck::StillRunning
}

// Yeni ayar dosyası yoksa ve eski klasör varsa eski klasörü kopyalar; eskiyi silmez
// Copies the old settings folder when the new settings file is missing; never deletes the old one
pub fn migrate_settings(
    appdata: &Path,
    names: &Names,
    fs: &dyn MigrationFs,
) -> Result<bool, AppError> {
    let old_dir = appdata.join(names.legacy);
    let new_dir = appdata.join(names.current);
    if !fs.exists(&old_dir) || fs.exists(&new_dir.join(names.settings_filename)) {
        return Ok(false);
    }
    fs.copy_missing(&old_dir, &new_dir)
        .map_err(|err| AppError::Storage(format!("settings migration failed: {err}")))?;
    info!(from = %old_dir.display(), to = %new_dir.display(), "migrated settings folder");
    Ok(true)
}

// Eski Run değeri varsa yenisini yazıp eskisini siler; eski yoksa hiçbir şey etkinleştirmez
// Moves an existing old Run value to the new one; never enables autostart when the old one is absent
pub fn migrate_autostart(
    old: &dyn AutostartGateway,
    new: &dyn AutostartGateway,
) -> Result<bool, AppError> {
    if !old.is_enabled()? {
        return Ok(false);
    }
    // Yeni değer yazılamazsa (ör. debug derleme) eski değer korunur
    // If the new value cannot be written (e.g. a debug build) the old value stays
    if let Err(err) = new.set_enabled(true) {
        warn!(error = %err, "autostart migration skipped; keeping the old Run value");
        return Err(err);
    }
    old.set_enabled(false)?;
    info!("migrated the autostart Run value");
    Ok(true)
}
