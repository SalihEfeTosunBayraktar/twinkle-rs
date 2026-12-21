pub mod app_picker;
pub mod d2d_helpers;
pub mod draft;
mod draft_edit;
mod draft_geo;
mod draft_input;
pub mod dwrite_helpers;
pub mod flyout_guard;
pub mod geometry;
pub mod icons;
pub mod input;
pub mod input_actions;
mod input_sliders;
pub mod input_keyboard;
pub mod layout;
pub mod layout_main;
pub mod layout_strip;
pub mod layout_strip_attach;
pub mod input_strip;
pub mod renderer_strip;
pub mod osd;
pub mod osd_logic;
pub mod osd_render;
pub mod path_geometry;
pub mod preset_icons;
pub mod renderer;
pub mod renderer_brushes;
pub mod renderer_main;
pub mod renderer_tooltip;
pub mod settings_window;
pub mod state;
pub mod svg_path;
pub mod theme_resolver;
pub mod tray;
pub mod tray_icon_art;
pub mod tray_presets;
pub mod tray_wheel;
pub mod tray_wheel_logic;
pub mod tray_recovery;
pub mod tray_rect;
pub mod tray_window_class;
pub mod window;
pub mod window_actions;
pub mod window_run;
pub mod window_events;
pub mod window_position;
pub mod window_proc;
pub mod window_tray;
pub mod window_win32;
pub mod worker;
pub mod worker_coalesce;
pub mod worker_commands;
pub mod foreground;
pub mod window_foreground;
pub mod worker_presets;
pub mod worker_profiles;
pub mod worker_join;
pub mod worker_loop;
pub mod worker_settings;
pub mod worker_transitions;

#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod focus_visible_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod osd_logic_tests;
#[cfg(test)]
mod osd_render_tests;
#[cfg(test)]
mod renderer_evidence_tests;
#[cfg(test)]
mod tray_wheel_tests;
#[cfg(test)]
mod worker_commands_tests;
#[cfg(test)]
mod worker_tests;

use std::sync::Arc;

use tracing::{info, warn};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::backend::{DisplayWatcher, WindowsDisplayBackend};
use crate::config::ConfigBundle;
use crate::model::AppError;
use crate::ports::DisplayBackend;
use crate::service::{
    BrightnessCoordinator, FileSettingsRepository, SystemClock, TimeOfDayScheduler,
    WindowsAutostartGateway,
};
use crate::ui::window_run::run_flyout_loop;
use crate::ui::window_win32::to_wide_null;

// Çift tepsi simgesini önleyen tek örnek mutex koruması
// Single-instance mutex guard preventing duplicate system tray icons
struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    fn acquire(app_name: &str) -> Result<Option<Self>, AppError> {
        let mutex_name = to_wide_null(&crate::migration::instance_mutex_name(app_name));
        // SAFETY: mutex_name is NUL-terminated UTF-16; returned handle is owned by this guard.
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) }
            .map_err(|err| AppError::Ui(format!("CreateMutexW failed: {err}")))?;
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already_exists {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Releases our owned mutex handle on process exit.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

// Tam yerel Windows 11 tepsi ve açılır panel uygulamasını başlatır
// Bootstraps and runs the full native Windows 11 tray and flyout application
pub fn run_app(bundle: ConfigBundle) -> Result<(), AppError> {
    if crate::migration::legacy_instance_blocks(&bundle.app) {
        return Ok(());
    }
    let Some(_instance_guard) = SingleInstanceGuard::acquire(&bundle.app.app.app_name)? else {
        info!("another instance is already running; exiting cleanly");
        return Ok(());
    };
    crate::migration::migrate_user_data(&bundle.app);

    // SAFETY: Configures per-monitor V2 DPI awareness before creating any Win32 window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let backend = Arc::new(WindowsDisplayBackend::new(bundle.app.timing.clone()));
    let repo = Arc::new(FileSettingsRepository::from_config(&bundle.app)?);
    let autostart = Arc::new(WindowsAutostartGateway::from_config(&bundle.app));
    let coordinator = BrightnessCoordinator::new(backend, repo, autostart, bundle.app.clone())?;
    let scheduler = TimeOfDayScheduler::new(Arc::new(SystemClock));

    let (watcher, display_rx) = match DisplayWatcher::start(bundle.app.timing.hotplug_debounce_ms) {
        Ok((w, rx)) => (Some(w), Some(rx)),
        Err(err) => {
            warn!(error = %err, "display watcher unavailable; continuing without hotplug events");
            (None, None)
        }
    };

    run_flyout_loop(bundle, coordinator, scheduler, watcher, display_rx)
}

// --probe bayrağı için donanım monitörlerini JSON olarak yazdırır ve çıkar
// Discovers monitors and prints JSON output for the headless --probe CLI flag
pub fn run_probe(bundle: &ConfigBundle) -> Result<(), AppError> {
    let backend = WindowsDisplayBackend::new(bundle.app.timing.clone());
    let monitors = backend.discover_monitors()?;
    let json = serde_json::to_string_pretty(&monitors)
        .map_err(|err| AppError::Ui(format!("failed to serialize probe result: {err}")))?;
    println!("{json}");
    Ok(())
}

#[cfg(test)]
mod icon_sheet_tests;
#[cfg(test)]
pub(crate) mod test_render;
#[cfg(test)]
mod layout_strip_tests;
#[cfg(test)]
mod renderer_strip_tests;
