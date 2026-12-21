use std::io;
use std::path::Path;

// Taşıma için dosya sistemi arayüzü / File system port for the migration
pub trait MigrationFs {
    fn exists(&self, path: &Path) -> bool;
    // `from` altındaki dosyaları `to` altına kopyalar; var olan dosyaların üzerine yazmaz, `from` silinmez
    // Copies files under `from` into `to`, never overwriting existing files and never touching `from`
    fn copy_missing(&self, from: &Path, to: &Path) -> io::Result<()>;
}

// Eski adla çalışan örnek için arayüz / Port for an instance running under the old name
pub trait LegacyInstance {
    fn is_running(&self) -> bool;
    // Eski örnekten düzgünce kapanmasını ister / Asks the old instance to shut down cleanly
    fn request_exit(&self);
    fn pause(&self, millis: u64);
}
