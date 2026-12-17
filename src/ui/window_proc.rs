use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, ScreenToClient, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetWindowLongPtrW, PostQuitMessage, SetForegroundWindow,
    ShowWindow, GWLP_USERDATA, SW_HIDE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_COMMAND,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_SETTINGCHANGE, WM_TIMER,
};

use crate::ui::input::{
    handle_key_down, handle_left_down, handle_left_up, handle_mouse_move, handle_mouse_wheel,
    InputCtx,
};
use crate::ui::osd::OSD_TIMER_ID;
use crate::ui::tray_recovery::{
    handle_taskbar_created, handle_tray_retry_timer, is_taskbar_created, TRAY_RETRY_TIMER_ID,
};
use crate::ui::tray::{show_context_menu, WM_APP_TRAY};
use crate::ui::tray_wheel::WM_APP_TRAY_WHEEL;
use crate::ui::window::{DeferredWinAction, FlyoutApp};
use crate::ui::window_events::{handle_display_change, handle_dpi_changed, handle_mouse_leave, handle_setting_change};
use crate::ui::window_tray::{handle_osd_timer, handle_tray_command, handle_tray_msg, handle_tray_wheel};
use crate::ui::window_position::position_flyout;
use crate::ui::window_win32::{px_to_dip, track_mouse_leave, window_dpi};
use crate::ui::worker::WM_APP_STATE_UPDATED;

// WinUser.h WM_MOUSELEAVE mesaj kimliği / Standard WinUser.h WM_MOUSELEAVE message ID
const WM_MOUSELEAVE: u32 = 0x02A3;

enum DispatchResult {
    Unhandled,
    Handled(DeferredWinAction),
}

// Win32 pencere mesajlarını RefCell korumasıyla FlyoutApp'e yönlendiren ana geri çağırım
// Primary Win32 window procedure safely dispatching messages via RefCell without re-entrant UB
pub(crate) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<FlyoutApp>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let cell = &*ptr;
    if is_taskbar_created(msg) {
        if let Ok(mut app) = cell.try_borrow_mut() {
            handle_taskbar_created(&mut app);
        }
        return LRESULT(0);
    }
    if msg == WM_PAINT {
        handle_paint(hwnd, cell);
        return LRESULT(0);
    }
    match dispatch_app_message(cell, hwnd, msg, wparam, lparam) {
        DispatchResult::Handled(action) => {
            execute_deferred_action(hwnd, cell, action);
            LRESULT(0)
        }
        DispatchResult::Unhandled => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_paint(hwnd: HWND, cell: &RefCell<FlyoutApp>) {
    let mut ps = PAINTSTRUCT::default();
    unsafe { let _ = BeginPaint(hwnd, &mut ps); }
    // EndPaint bölgeyi doğrular; boyama atlandıysa/yarım kaldıysa yeniden geçersiz kılınır
    // EndPaint validates the region, so a skipped or lost paint must invalidate again
    let redraw = match cell.try_borrow_mut() {
        Ok(mut app) => app.paint(),
        Err(_) => true,
    };
    unsafe { let _ = EndPaint(hwnd, &ps); }
    if redraw {
        invalidate_hwnd(hwnd);
    }
}

fn dispatch_app_message(
    cell: &RefCell<FlyoutApp>,
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> DispatchResult {
    let Ok(mut app) = cell.try_borrow_mut() else {
        return DispatchResult::Unhandled;
    };
    let action = match msg {
        WM_APP_STATE_UPDATED => app.handle_state_updated(),
        WM_APP_TRAY => handle_tray_msg(&mut app, (lparam.0 & 0xFFFF) as u32),
        WM_APP_TRAY_WHEEL => handle_tray_wheel(&mut app, wparam, lparam),
        WM_COMMAND => handle_tray_command(&mut app, wparam.0 & 0xFFFF),
        WM_TIMER if wparam.0 == OSD_TIMER_ID => handle_osd_timer(&mut app),
        WM_TIMER if wparam.0 == TRAY_RETRY_TIMER_ID => {
            handle_tray_retry_timer(&mut app);
            DeferredWinAction::None
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE && app.interaction.visible => {
            app.hide_on_deactivate()
        }
        WM_DPICHANGED => handle_dpi_changed(&mut app),
        WM_ACTIVATE => DeferredWinAction::None,
        WM_SETTINGCHANGE => handle_setting_change(&mut app, lparam),
        WM_DISPLAYCHANGE => handle_display_change(&mut app),
        WM_CHAR => char::from_u32(wparam.0 as u32)
            .map_or(DeferredWinAction::None, |ch| app.handle_char(ch)),
        WM_MOUSELEAVE => handle_mouse_leave(&mut app),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN => {
            dispatch_input(&mut app, hwnd, msg, wparam, lparam)
        }
        _ => return DispatchResult::Unhandled,
    };
    DispatchResult::Handled(action)
}

fn execute_deferred_action(hwnd: HWND, cell: &RefCell<FlyoutApp>, action: DeferredWinAction) {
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
        DeferredWinAction::ShowContextMenu { locale, linked } => show_context_menu(hwnd, &locale, linked),
        DeferredWinAction::DestroyWindow => unsafe { let _ = DestroyWindow(hwnd); },
    }
}

fn resize_and_sync(hwnd: HWND, cell: &RefCell<FlyoutApp>, width: f32, height: f32, show: bool) {
    let (w, h, dpi) = position_flyout(hwnd, width, height, show);
    if let Ok(mut app) = cell.try_borrow_mut() {
        app.apply_resized(w, h, dpi);
    }
}

fn invalidate_hwnd(hwnd: HWND) {
    unsafe { let _ = InvalidateRect(hwnd, None, false); }
}

fn dispatch_input(
    app: &mut FlyoutApp,
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> DeferredWinAction {
    let (x, y) = unpack_client_dip(hwnd, msg, lparam);
    let (layout, snap) = app.current_layout();
    let ctx = InputCtx { layout: &layout, snapshot: &snap, app: &app.config.app, worker: &app.worker };

    if msg == WM_LBUTTONDOWN {
        let (out, capture) = handle_left_down(x, y, &ctx, &mut app.interaction);
        return if capture {
            DeferredWinAction::SetCapture { invalidate: out.needs_repaint }
        } else {
            app.outcome_to_action(out)
        };
    }
    if msg == WM_LBUTTONUP {
        let out = handle_left_up(&mut app.interaction);
        return DeferredWinAction::ReleaseCapture { invalidate: out.needs_repaint };
    }
    let out = match msg {
        WM_MOUSEMOVE => {
            if !app.interaction.tracking_mouse_leave {
                app.interaction.tracking_mouse_leave = track_mouse_leave(hwnd);
            }
            handle_mouse_move(x, y, &ctx, &mut app.interaction)
        }
        WM_MOUSEWHEEL => handle_mouse_wheel(x, y, ((wparam.0 >> 16) & 0xFFFF) as i16, &ctx, &mut app.interaction),
        WM_KEYDOWN => handle_key_down((wparam.0 & 0xFFFF) as u16, &ctx, &mut app.interaction),
        _ => Default::default(),
    };
    app.outcome_to_action(out)
}

fn unpack_client_dip(hwnd: HWND, msg: u32, lparam: LPARAM) -> (f32, f32) {
    let mut pt = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    // WM_MOUSEWHEEL ekran koordinatları taşır; istemci koordinatına çevrilmelidir
    // WM_MOUSEWHEEL carries screen coordinates and must be converted to client coordinates
    if msg == WM_MOUSEWHEEL {
        unsafe { let _ = ScreenToClient(hwnd, &mut pt); }
    }
    let dpi = window_dpi(hwnd);
    (px_to_dip(pt.x, dpi), px_to_dip(pt.y, dpi))
}
