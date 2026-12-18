// Windows ekran keşfi, WMI/LCD, DDC/CI ve sıcak bağlantı izleme arka ucu
// Windows display discovery, WMI/LCD, DDC/CI, and hotplug watcher backend

pub mod activity;
pub mod ddc_ci;
mod ddc_handles;
pub mod ddc_helpers;
mod ddc_vcp;
pub mod display_config;
pub mod fallback_names;
pub mod geolocation;
pub mod instance_id;
pub mod lcd_ioctl;
pub mod merge;
mod merge_offline;
pub mod watcher;
mod watcher_events;
mod watcher_filter;
mod watcher_win32;
pub mod windows_backend;
pub mod wmi_brightness;
mod wmi_com;
mod wmi_session;

pub use watcher::{DisplayEvent, DisplayWatcher};
pub use windows_backend::WindowsDisplayBackend;
