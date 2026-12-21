//! One-time migration from the pre-rename "twinkle-rs" identity: settings folder, autostart value and
//! a still-running old instance. Logic is pure over ports; Windows adapters live in `windows.rs`.
//! "twinkle-rs" adından kalan ayar klasörü, otomatik başlatma değeri ve çalışan eski örneği taşır.

mod fs_copy;
mod ports;
mod run;
mod startup;
mod windows;

#[cfg(test)]
mod tests;

pub use ports::{LegacyInstance, MigrationFs};
pub use run::{ensure_legacy_instance_gone, migrate_autostart, migrate_settings, InstanceCheck, Names};
pub use startup::{legacy_instance_blocks, migrate_user_data};

// Tek örnek mutex adı; eski ve yeni kimlik aynı biçimi kullanır
// Single-instance mutex name; the old and new identities share this format
pub fn instance_mutex_name(app_name: &str) -> String {
    format!("Local\\{app_name}_single_instance")
}
