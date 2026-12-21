use std::fs;
use std::io;
use std::path::Path;

use crate::migration::ports::MigrationFs;

// std::fs üzerinden gerçek dosya sistemi / Real file system over std::fs
pub struct StdFs;

impl MigrationFs for StdFs {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn copy_missing(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                self.copy_missing(&entry.path(), &target)?;
            } else if !target.exists() {
                fs::copy(entry.path(), &target)?;
            }
        }
        Ok(())
    }
}
