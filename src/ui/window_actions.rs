use std::cell::RefCell;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW};

use crate::ui::settings_window::window::open_or_activate;
use crate::ui::tray::show_context_menu;
use crate::ui::window::{DeferredWinAction, FlyoutApp};
use crate::ui::window_position::position_flyout;

// RefCell ödüncü bırakıldıktan sonra ertelenmiş Win32 eylemlerini yürütür
// Runs deferred Win32 actions after the RefCell<FlyoutApp> borrow was released
pub(crate) fn execute_deferred_action(hwnd: HWND, cell: &RefCell<FlyoutApp>, action: DeferredWinAction) {
    match action {
        DeferredWinAction::None => {}
        DeferredWinAction::Invalidate => invalidate_hwnd(hwnd),
        DeferredWinAction::SetCapture { invalidate } => {
            unsafe { SetCapture(hwnd) };
            if invalidate { invalidate_hwnd(hwnd); }
        }
        DeferredWinAction::ReleaseCapture { invalidate } => {
            unsafe { let _ = ReleaseCapture(); }
            if invalidate { invalidate_hwnd(hwnd); }
        }
        DeferredWinAction::Resize { width, height, show, invalidate } => {
            resize_and_sync(hwnd, cell, width, height, show);
            if invalidate { invalidate_hwnd(hwnd); }
        }
        DeferredWinAction::ShowFlyout { width, height } => {
            resize_and_sync(hwnd, cell, width, height, true);
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); let _ = SetForegroundWindow(hwnd); }
            invalidate_hwnd(hwnd);
        }
        DeferredWinAction::HideFlyout => unsafe {
            let _ = ReleaseCapture();
            let _ = ShowWindow(hwnd, SW_HIDE);
        },
        DeferredWinAction::ShowContextMenu { locale, linked, presets } => show_context_menu(hwnd, &locale, linked, &presets),
        DeferredWinAction::DestroyWindow => unsafe { let _ = DestroyWindow(hwnd); },
        DeferredWinAction::DestroyWithSettings(settings) => unsafe {
            let _ = DestroyWindow(settings);
            let _ = DestroyWindow(hwnd);
        },
        DeferredWinAction::OpenSettings => open_settings(hwnd, cell),
    }
}

// Ödünç dışında oluşturur: yeni pencere panele WM_ACTIVATE gönderebilir
// Creates outside the borrow: the new window may send WM_ACTIVATE back to the flyout
fn open_settings(hwnd: HWND, cell: &RefCell<FlyoutApp>) {
    unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
    let Ok((existing, config, worker)) = cell
        .try_borrow()
        .map(|app| (app.settings_window, app.config.clone(), app.worker.client()))
    else {
        return;
    };
    let opened = open_or_activate(existing, hwnd, &config, worker);
    if let Ok(mut app) = cell.try_borrow_mut() {
        app.settings_window = opened;
    }
}

fn resize_and_sync(hwnd: HWND, cell: &RefCell<FlyoutApp>, width: f32, height: f32, show: bool) {
    let (w, h, dpi) = position_flyout(hwnd, width, height, show);
    if let Ok(mut app) = cell.try_borrow_mut() {
        app.apply_resized(w, h, dpi);
    }
}

pub(crate) fn invalidate_hwnd(hwnd: HWND) {
    unsafe { let _ = InvalidateRect(hwnd, None, false); }
}
