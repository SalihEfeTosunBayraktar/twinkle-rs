use std::sync::atomic::{AtomicU32, Ordering};

use tracing::{info, warn};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, RegisterWindowMessageW, SetTimer};

use crate::config::ThemeConfig;
use crate::ui::theme_resolver::read_windows_system_light_theme;
use crate::ui::tray::{TrayIcon, TRAY_ICON_UID};
use crate::ui::tray_wheel::{format_tray_tooltip, refresh_cached_tray_rect};
use crate::ui::window::FlyoutApp;

// Tepsi yeniden deneme zamanlayıcısı kimliği / Timer id driving tray install retries
pub const TRAY_RETRY_TIMER_ID: usize = 0x7D13;

// Gösterge ikonunun üssel geri çekilme tavanı (2^n taşmasını önler) / Cap on the backoff exponent
const MAX_BACKOFF_EXPONENT: u32 = 16;

// Explorer yeniden başladığında yayınlanan kayıtlı pencere iletisi
// Registered window message broadcast when Explorer (re)creates the taskbar
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

pub fn register_taskbar_created() {
    // SAFETY: Registers a system-wide named message; the returned id is process-independent.
    let id = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    TASKBAR_CREATED_MSG.store(id, Ordering::Release);
}

pub fn is_taskbar_created(msg: u32) -> bool {
    msg != 0 && msg == TASKBAR_CREATED_MSG.load(Ordering::Acquire)
}

// Deneme sayısına göre üssel gecikme (ms), tavanla sınırlı / Exponential delay (ms) capped at `max`
pub fn retry_delay_ms(attempt: u32, initial: u64, max: u64) -> u64 {
    initial
        .saturating_mul(1u64 << attempt.min(MAX_BACKOFF_EXPONENT))
        .min(max)
}

// Kabuk henüz hazır değilse (oturum açılışı) uygulamadan çıkmaz; None döner, çağıran yeniden dener
// A not-yet-ready shell (logon autostart) must not exit the app; None means the caller retries
pub fn install_tray_tolerant(hwnd: HWND, tip: &str, light: bool, theme: &ThemeConfig) -> Option<TrayIcon> {
    TrayIcon::install(hwnd, tip, light, theme)
        .map_err(|err| warn!(error = %err, "tray icon install failed; will retry"))
        .ok()
}

// Bir sonraki tepsi kurulum denemesini zamanlar / Arms the timer for the next tray install attempt
pub fn schedule_tray_retry(app: &mut FlyoutApp) {
    let t = &app.config.app.shell;
    let delay = retry_delay_ms(app.tray_retry_attempt, t.tray_retry_initial_ms, t.tray_retry_max_ms);
    // SAFETY: SetTimer on our own live window; reusing the id replaces any pending timer.
    unsafe { SetTimer(app.hwnd, TRAY_RETRY_TIMER_ID, delay.min(u64::from(u32::MAX)) as u32, None) };
}

// WM_TIMER: tepsi simgesini yeniden kurmayı dener / Tries to (re)install the tray icon
pub fn handle_tray_retry_timer(app: &mut FlyoutApp) {
    // SAFETY: Stops the retry timer on our own window.
    unsafe { let _ = KillTimer(app.hwnd, TRAY_RETRY_TIMER_ID); }
    if app.tray.is_some() {
        return;
    }
    let snap = app.worker.snapshot();
    let locale = app.config.locales.for_language(snap.settings.language);
    let tip = format_tray_tooltip(locale, &snap.monitors, app.tray_scroll_target);
    let light = read_windows_system_light_theme();
    match TrayIcon::install(app.hwnd, &tip, light, &app.config.theme) {
        Ok(tray) => {
            info!(attempts = app.tray_retry_attempt, "tray icon installed");
            app.tray = Some(tray);
            app.tray_retry_attempt = 0;
            refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
        }
        Err(err) => {
            warn!(error = %err, attempt = app.tray_retry_attempt, "tray icon install retry failed");
            app.tray_retry_attempt = app.tray_retry_attempt.saturating_add(1);
            schedule_tray_retry(app);
        }
    }
}

// TaskbarCreated: Explorer yeniden başladı; simgeyi yeniden ekler ve tepsi dikdörtgenini tazeler
// TaskbarCreated: Explorer restarted; re-adds the icon and refreshes the cached tray rect
pub fn handle_taskbar_created(app: &mut FlyoutApp) {
    let re_added = app.tray.as_mut().is_some_and(TrayIcon::re_add);
    if re_added {
        refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
        return;
    }
    app.tray = None;
    app.tray_retry_attempt = 0;
    handle_tray_retry_timer(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_doubles_per_attempt() {
        assert_eq!(retry_delay_ms(0, 1000, 30000), 1000);
        assert_eq!(retry_delay_ms(1, 1000, 30000), 2000);
        assert_eq!(retry_delay_ms(3, 1000, 30000), 8000);
    }

    #[test]
    fn delay_is_capped_and_never_overflows() {
        assert_eq!(retry_delay_ms(5, 1000, 30000), 30000);
        assert_eq!(retry_delay_ms(u32::MAX, u64::MAX, 30000), 30000);
    }

    #[test]
    fn unregistered_message_is_never_taskbar_created() {
        assert!(!is_taskbar_created(0));
    }
}
