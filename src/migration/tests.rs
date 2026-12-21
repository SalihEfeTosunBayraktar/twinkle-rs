use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::io;
use std::path::{Path, PathBuf};

use crate::migration::fs_copy::StdFs;
use crate::migration::ports::{LegacyInstance, MigrationFs};
use crate::migration::run::{
    ensure_legacy_instance_gone, migrate_autostart, migrate_settings, InstanceCheck, Names,
};
use crate::model::AppError;
use crate::ports::AutostartGateway;

fn names() -> Names<'static> {
    Names { current: "New", legacy: "Old", settings_filename: "settings.json", exit_wait_ms: 300, poll_ms: 100 }
}

#[derive(Default)]
struct FakeFs {
    existing: RefCell<Vec<PathBuf>>,
    copies: RefCell<Vec<(PathBuf, PathBuf)>>,
}

impl FakeFs {
    fn with(paths: &[&str]) -> Self {
        Self { existing: RefCell::new(paths.iter().map(PathBuf::from).collect()), ..Default::default() }
    }
}

impl MigrationFs for FakeFs {
    fn exists(&self, path: &Path) -> bool {
        self.existing.borrow().iter().any(|p| p == path)
    }
    fn copy_missing(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.copies.borrow_mut().push((from.to_path_buf(), to.to_path_buf()));
        Ok(())
    }
}

#[test]
fn copies_old_folder_when_new_settings_are_missing() {
    let fs = FakeFs::with(&["root/Old"]);
    assert!(migrate_settings(Path::new("root"), &names(), &fs).unwrap());
    assert_eq!(fs.copies.borrow()[0], (PathBuf::from("root/Old"), PathBuf::from("root/New")));
}

#[test]
fn keeps_new_settings_and_skips_when_no_old_folder() {
    let both = FakeFs::with(&["root/Old", "root/New/settings.json"]);
    assert!(!migrate_settings(Path::new("root"), &names(), &both).unwrap());
    let none = FakeFs::with(&[]);
    assert!(!migrate_settings(Path::new("root"), &names(), &none).unwrap());
    assert!(both.copies.borrow().is_empty() && none.copies.borrow().is_empty());
}

#[test]
fn real_copy_keeps_the_old_folder_and_existing_files() {
    let base = std::env::temp_dir().join(format!("rusty_twinkles_mig_{}", std::process::id()));
    let (old, new) = (base.join("Old"), base.join("New"));
    std::fs::create_dir_all(old.join("config")).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    std::fs::write(old.join("settings.json"), "old").unwrap();
    std::fs::write(old.join("config/app.toml"), "cfg").unwrap();
    std::fs::write(new.join("startup-error.log"), "log").unwrap();
    assert!(migrate_settings(&base, &names(), &StdFs).unwrap());
    assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(new.join("config/app.toml")).unwrap(), "cfg");
    assert!(old.join("settings.json").exists());
    std::fs::remove_dir_all(&base).unwrap();
}

struct FakeAutostart {
    enabled: AtomicBool,
    fail_enable: bool,
}

impl FakeAutostart {
    fn new(enabled: bool, fail_enable: bool) -> Self {
        Self { enabled: AtomicBool::new(enabled), fail_enable }
    }
}

impl AutostartGateway for FakeAutostart {
    fn is_enabled(&self) -> Result<bool, AppError> {
        Ok(self.enabled.load(Ordering::SeqCst))
    }
    fn set_enabled(&self, enabled: bool) -> Result<(), AppError> {
        if enabled && self.fail_enable {
            return Err(AppError::Registry("debug build".into()));
        }
        self.enabled.store(enabled, Ordering::SeqCst);
        Ok(())
    }
}

#[test]
fn old_run_value_moves_to_the_new_one() {
    let (old, new) = (FakeAutostart::new(true, false), FakeAutostart::new(false, false));
    assert!(migrate_autostart(&old, &new).unwrap());
    assert!(new.enabled.load(Ordering::SeqCst) && !old.enabled.load(Ordering::SeqCst));
}

#[test]
fn absent_old_value_never_enables_autostart() {
    let (old, new) = (FakeAutostart::new(false, false), FakeAutostart::new(false, false));
    assert!(!migrate_autostart(&old, &new).unwrap());
    assert!(!new.enabled.load(Ordering::SeqCst));
}

#[test]
fn failed_new_write_keeps_the_old_value() {
    let (old, new) = (FakeAutostart::new(true, false), FakeAutostart::new(false, true));
    assert!(migrate_autostart(&old, &new).is_err());
    assert!(old.enabled.load(Ordering::SeqCst) && !new.enabled.load(Ordering::SeqCst));
}

struct FakeInstance {
    running: Cell<bool>,
    exits_on_request: bool,
    requests: Cell<u32>,
}

impl LegacyInstance for FakeInstance {
    fn is_running(&self) -> bool {
        self.running.get()
    }
    fn request_exit(&self) {
        self.requests.set(self.requests.get() + 1);
        if self.exits_on_request {
            self.running.set(false);
        }
    }
    fn pause(&self, _millis: u64) {}
}

fn instance(running: bool, exits: bool) -> FakeInstance {
    FakeInstance { running: Cell::new(running), exits_on_request: exits, requests: Cell::new(0) }
}

#[test]
fn no_old_instance_is_clear_without_a_request() {
    let inst = instance(false, false);
    assert_eq!(ensure_legacy_instance_gone(&names(), &inst), InstanceCheck::Clear);
    assert_eq!(inst.requests.get(), 0);
}

#[test]
fn old_instance_that_exits_is_clear() {
    let inst = instance(true, true);
    assert_eq!(ensure_legacy_instance_gone(&names(), &inst), InstanceCheck::Clear);
    assert_eq!(inst.requests.get(), 1);
}

#[test]
fn old_instance_that_stays_blocks_startup() {
    let inst = instance(true, false);
    assert_eq!(ensure_legacy_instance_gone(&names(), &inst), InstanceCheck::StillRunning);
}
