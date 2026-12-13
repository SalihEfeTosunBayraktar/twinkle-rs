use tracing::warn;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
};

use crate::ui::state::{UiCommand, UiSnapshot, UiView};
use crate::ui::tray::{
    CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH, CMD_SETTINGS, CMD_TOGGLE_LINK, TRAY_ICON_UID,
};
use crate::ui::tray_wheel::{
    cycle_tray_target, format_tray_tooltip, refresh_cached_tray_rect, resolve_tray_wheel_command,
    unpack_tray_wheel, TrayWheelHook,
};
use crate::ui::window::{DeferredWinAction, FlyoutApp};

// Tepsi tekerlek kancasını kurar; OS izin vermezse uygulama geri kalanıyla çalışmayı sürdürür
// Installs the tray wheel hook, degrading gracefully with a warning if the OS denies the hook
pub(crate) fn install_tray_wheel_hook(hwnd: HWND) -> Option<TrayWheelHook> {
    refresh_cached_tray_rect(hwnd, TRAY_ICON_UID);
    match TrayWheelHook::install(hwnd) {
        Ok(hook) => Some(hook),
        Err(err) => {
            warn!(error = %err, "tray wheel hook unavailable; continuing without tray wheel scroll");
            None
        }
    }
}

// Tepsi ipucunu aktif hedef ve güncel parlaklıkla yerelleştirilmiş olarak günceller
// Refreshes the system tray tooltip with the active target and live brightness value
pub(crate) fn sync_tray_tooltip(app: &mut FlyoutApp, snap: &UiSnapshot) {
    if !snap.loading
        && app
            .tray_scroll_target
            .is_some_and(|idx| idx >= snap.monitors.len())
    {
        // Monitör bağlantısı koptuğunda sınır dışı hedefi Tüm Ekranlar'a döndürür
        // Resets out-of-range target back to All Displays after a monitor disconnects
        app.tray_scroll_target = None;
    }
    let locale = app.config.locales.for_language(snap.settings.language);
    let tip = format_tray_tooltip(locale, &snap.monitors, app.tray_scroll_target);
    if let Some(tray) = &mut app.tray {
        tray.update_tooltip(&tip);
    }
}

// Sistem tepsisi tıklama olaylarını (sol: panel, orta: hedef döngüsü, sağ: menü) işler
// Dispatches tray icon clicks (left: toggle flyout, middle: cycle target, right: context menu)
pub(crate) fn handle_tray_msg(app: &mut FlyoutApp, event: u32) -> DeferredWinAction {
    match event {
        WM_MOUSEMOVE => {
            // İmleç tepsi simgesi üzerindeyken UI iş parçacığında önbelleği günceller
            // Refreshes cached tray icon bounds on the UI thread while cursor hovers the icon
            refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
            DeferredWinAction::None
        }
        WM_LBUTTONUP => app.toggle_flyout(),
        WM_MBUTTONUP => {
            cycle_tray_scroll_target(app);
            DeferredWinAction::None
        }
        WM_RBUTTONUP => {
            let snap = app.worker.snapshot();
            let locale = Box::new(app.config.locales.for_language(snap.settings.language).clone());
            DeferredWinAction::ShowContextMenu {
                locale,
                linked: snap.settings.linked,
            }
        }
        _ => DeferredWinAction::None,
    }
}

fn cycle_tray_scroll_target(app: &mut FlyoutApp) {
    let snap = app.worker.snapshot();
    app.tray_scroll_target = cycle_tray_target(app.tray_scroll_target, snap.monitors.len());
    sync_tray_tooltip(app, &snap);
}

// Kancadan gelen WM_APP_TRAY_WHEEL mesajını ilgili parlaklık adım komutuna dönüştürür
// Translates posted WM_APP_TRAY_WHEEL hook messages into worker brightness step commands
pub(crate) fn handle_tray_wheel(
    app: &mut FlyoutApp,
    wparam: WPARAM,
    lparam: LPARAM,
) -> DeferredWinAction {
    let (notches, explicit_index) = unpack_tray_wheel(wparam, lparam);
    if notches == 0 {
        return DeferredWinAction::None;
    }
    let clamped = notches.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let delta = i16::from(app.config.app.brightness.default_step).saturating_mul(clamped);
    let snap = app.worker.snapshot();
    let prev_target = app.tray_scroll_target;
    if let Some(cmd) = resolve_tray_wheel_command(
        &snap.monitors,
        &mut app.tray_scroll_target,
        explicit_index,
        delta,
    ) {
        app.worker.send(cmd);
    }
    if app.tray_scroll_target != prev_target {
        sync_tray_tooltip(app, &snap);
    }
    DeferredWinAction::None
}

// Yerel tepsi bağlam menüsü komutlarını yürütür
// Executes commands selected from the native Win32 tray context menu
pub(crate) fn handle_tray_command(app: &mut FlyoutApp, cmd_id: usize) -> DeferredWinAction {
    match cmd_id {
        CMD_OPEN_PANEL => app.toggle_flyout(),
        CMD_REFRESH => {
            app.worker.send(UiCommand::Refresh);
            DeferredWinAction::None
        }
        CMD_TOGGLE_LINK => {
            let next = !app.worker.snapshot().settings.linked;
            app.worker.send(UiCommand::ToggleLinked(next));
            DeferredWinAction::None
        }
        CMD_SETTINGS => app.show_flyout(UiView::Settings),
        CMD_EXIT => {
            // Pencere yıkılmadan önce kanca ve tepsi simgesini deterministik olarak kaldırır
            // Deterministically unhooks wheel listener and removes tray icon before DestroyWindow
            app.tray_wheel.take();
            app.tray.take();
            DeferredWinAction::DestroyWindow
        }
        _ => DeferredWinAction::None,
    }
}
