use windows::core::PCWSTR;
use windows::Win32::Foundation::LPARAM;

use crate::ui::flyout_guard::is_theme_setting;
use crate::ui::theme_resolver::{read_windows_apps_light_theme, read_windows_system_light_theme};
use crate::ui::tray::TRAY_ICON_UID;
use crate::ui::tray_wheel::refresh_cached_tray_rect;
use crate::ui::window::{DeferredWinAction, FlyoutApp};

pub(crate) fn handle_mouse_leave(app: &mut FlyoutApp) -> DeferredWinAction {
    app.interaction.tracking_mouse_leave = false;
    if app.interaction.hovered.take().is_some() {
        DeferredWinAction::Invalidate
    } else {
        DeferredWinAction::None
    }
}

// Yalnızca "ImmersiveColorSet" tema değişimidir; açık/koyu gerçekten değiştiyse yeniden kurar
// Only "ImmersiveColorSet" is a theme change; rebuilds only when light/dark really changed
pub(crate) fn handle_setting_change(app: &mut FlyoutApp, lparam: LPARAM) -> DeferredWinAction {
    refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
    if !is_theme_setting(setting_name(lparam).as_deref()) {
        return DeferredWinAction::None;
    }
    let apps_light = read_windows_apps_light_theme();
    let sys_light = read_windows_system_light_theme();
    if apps_light == app.apps_light && sys_light == app.sys_light {
        return DeferredWinAction::None;
    }
    app.apps_light = apps_light;
    if sys_light != app.sys_light {
        app.sys_light = sys_light;
        if let Some(tray) = &mut app.tray {
            tray.rebuild_icon(sys_light);
        }
    }
    app.handle_state_updated()
}

fn setting_name(lparam: LPARAM) -> Option<String> {
    if lparam.0 == 0 {
        return None;
    }
    // SAFETY: For WM_SETTINGCHANGE a non-zero lParam is a NUL-terminated wide string owned by the sender.
    unsafe { PCWSTR(lparam.0 as *const u16).to_string().ok() }
}

// Ekran düzeni/çözünürlük değişti: tepsi dikdörtgenini ve DPI'a bağlı simge boyutunu tazeler
// Display layout changed: refreshes the tray rect and the DPI-dependent icon size
pub(crate) fn handle_display_change(app: &mut FlyoutApp) -> DeferredWinAction {
    refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
    if let Some(tray) = &mut app.tray {
        tray.rebuild_icon(app.sys_light);
    }
    DeferredWinAction::None
}

// Monitör DPI'ı değişti: yeniden yerleştir, hedefi ve tepsi simgesini yeni DPI'a göre yenile
// Monitor DPI changed: reposition and refresh the render target at the new DPI
pub(crate) fn handle_dpi_changed(app: &mut FlyoutApp) -> DeferredWinAction {
    refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
    if let Some(tray) = &mut app.tray {
        tray.rebuild_icon(app.sys_light);
    }
    let (layout, _) = app.current_layout();
    DeferredWinAction::Resize {
        width: layout.width, height: layout.height,
        show: app.interaction.visible, invalidate: true,
    }
}
