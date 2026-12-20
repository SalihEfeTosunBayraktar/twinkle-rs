use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, ScreenToClient, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetWindowLongPtrW, IsWindow, SetForegroundWindow, PostMessageW, SetWindowLongPtrW, SetWindowPos,
    GWLP_USERDATA, HWND_TOP, MINMAXINFO, SWP_NOACTIVATE, SWP_NOZORDER, WHEEL_DELTA, WM_CHAR, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_SETTINGCHANGE, WM_SIZE,
};

use crate::ui::app_picker::window::PickerArgs;
use crate::ui::settings_window::input::{mouse_down, mouse_leave, mouse_move, mouse_up, mouse_wheel};
use crate::ui::settings_window::input_keyboard::{char_input, key_down};
use crate::ui::settings_window::menu::run_menu;
use crate::ui::settings_window::rule_icons_loader::WM_APP_RULE_ICONS;
use crate::ui::settings_window::state::{MenuRequest, Outcome};
use crate::ui::settings_window::window::{SettingsWindowApp, WM_APP_SETTINGS_CLOSED, WM_APP_SETTINGS_REFRESH};
use crate::ui::theme_resolver::read_windows_apps_light_theme;
use crate::ui::window_win32::{dip_to_px, px_to_dip, track_mouse_leave, window_dpi};

// WinUser.h WM_MOUSELEAVE / Standard WinUser.h WM_MOUSELEAVE message ID
const WM_MOUSELEAVE: u32 = 0x02A3;

// Ödünç bırakıldıktan sonra yürütülecek Win32 eylemleri / Win32 actions run after the RefCell borrow ends
enum After {
    Nothing,
    Repaint,
    Capture,
    Release,
    Close,
    OpenPicker,
    Menu(MenuRequest),
}

pub(crate) unsafe extern "system" fn settings_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RefCell<SettingsWindowApp>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            // SAFETY: Reclaims the Box leaked in `create`; no borrow can be alive during WM_NCDESTROY.
            let app = Box::from_raw(ptr).into_inner();
            let _ = PostMessageW(app.owner, WM_APP_SETTINGS_CLOSED, WPARAM(0), LPARAM(0));
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_PAINT => {
            paint(hwnd, &*ptr);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_DPICHANGED => {
            // SAFETY: For WM_DPICHANGED lParam points to the suggested window RECT.
            let r = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return LRESULT(0);
        }
        _ => {}
    }
    let Ok(mut app) = (*ptr).try_borrow_mut() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let Some(after) = dispatch(&mut app, hwnd, msg, wparam, lparam) else {
        drop(app);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    drop(app);
    run_after(hwnd, &*ptr, after);
    LRESULT(0)
}

// Tek seçici: açıksa öne getirilir; oluşturma ödünç bırakılmışken yapılır (sahip devre dışı bırakılırken ileti alır)
// Single picker: an open one is brought forward; creation runs with no borrow held (the owner gets messages while being disabled)
fn open_picker(hwnd: HWND, cell: &RefCell<SettingsWindowApp>) {
    let Ok(app) = cell.try_borrow() else { return };
    // SAFETY: IsWindow/SetForegroundWindow on a handle we created; a stale one fails IsWindow.
    if let Some(open) = app.picker.filter(|h| unsafe { IsWindow(*h) }.as_bool()) {
        unsafe { let _ = SetForegroundWindow(open); }
        return;
    }
    let (config, worker, apps_light) = (app.config.clone(), app.worker.clone(), app.apps_light);
    drop(app);
    let picker = crate::ui::app_picker::window::open(PickerArgs { owner: hwnd, config: &config, worker, apps_light });
    if let Ok(mut app) = cell.try_borrow_mut() {
        app.picker = picker;
    }
}

fn paint(hwnd: HWND, cell: &RefCell<SettingsWindowApp>) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: Standard paint bracket for our own window.
    unsafe { let _ = BeginPaint(hwnd, &mut ps); }
    let redraw = cell.try_borrow_mut().map_or(true, |mut app| app.paint());
    unsafe { let _ = EndPaint(hwnd, &ps); }
    if redraw {
        unsafe { let _ = InvalidateRect(hwnd, None, false); }
    }
}

fn dispatch(app: &mut SettingsWindowApp, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<After> {
    let after = match msg {
        WM_SIZE => {
            app.on_resized();
            After::Repaint
        }
        WM_GETMINMAXINFO => {
            set_min_track_size(app, lparam);
            After::Nothing
        }
        WM_APP_SETTINGS_REFRESH | WM_SETTINGCHANGE => {
            if msg == WM_SETTINGCHANGE {
                app.apps_light = read_windows_apps_light_theme();
            }
            let snap = app.worker.snapshot();
            app.sync_theme(&snap);
            After::Repaint
        }
        WM_DESTROY => {
            app.save_bounds();
            After::Nothing
        }
        WM_APP_RULE_ICONS => {
            app.on_rule_icons();
            After::Repaint
        }
        WM_MOUSELEAVE => to_after(app.handle(|s, _, _| mouse_leave(s)), After::Nothing),
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32)?;
            to_after(app.handle(|s, _, _| char_input(s, ch)), After::Nothing)
        }
        WM_KEYDOWN => {
            // SAFETY: Reads the keyboard state of this thread.
            let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            let vk = (wparam.0 & 0xFFFF) as u16;
            to_after(app.handle(|s, f, e| key_down(s, f, e, vk, shift)), After::Nothing)
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL => mouse(app, hwnd, msg, wparam, lparam),
        _ => return None,
    };
    Some(after)
}

fn mouse(app: &mut SettingsWindowApp, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> After {
    let (x, y) = client_dip(hwnd, msg, lparam);
    match msg {
        WM_MOUSEMOVE => {
            if !app.state.tracking_leave {
                app.state.tracking_leave = track_mouse_leave(hwnd);
            }
            to_after(app.handle(|s, f, e| mouse_move(s, f, e, x, y)), After::Nothing)
        }
        WM_LBUTTONDOWN => {
            let mut capture = false;
            let out = app.handle(|s, f, e| {
                let (out, cap) = mouse_down(s, f, e, x, y);
                capture = cap;
                out
            });
            to_after(out, if capture { After::Capture } else { After::Nothing })
        }
        WM_LBUTTONUP => to_after(app.handle(|s, f, e| mouse_up(s, f, e, x, y)), After::Release),
        _ => {
            let notches = f32::from(((wparam.0 >> 16) & 0xFFFF) as i16) / WHEEL_DELTA as f32;
            to_after(app.handle(|s, f, e| mouse_wheel(s, f, e, notches)), After::Nothing)
        }
    }
}

fn to_after(out: Outcome, otherwise: After) -> After {
    if out.close {
        return After::Close;
    }
    if let Some(menu) = out.menu {
        return After::Menu(menu);
    }
    match otherwise {
        _ if out.open_picker => After::OpenPicker,
        After::Nothing if out.repaint => After::Repaint,
        other => other,
    }
}

fn run_after(hwnd: HWND, cell: &RefCell<SettingsWindowApp>, after: After) {
    // SAFETY: Plain Win32 calls on our own window after the RefCell borrow was released.
    unsafe {
        match after {
            After::Nothing => {}
            After::Repaint => { let _ = InvalidateRect(hwnd, None, false); }
            After::Capture => { SetCapture(hwnd); let _ = InvalidateRect(hwnd, None, false); }
            After::Release => { let _ = ReleaseCapture(); let _ = InvalidateRect(hwnd, None, false); }
            After::Close => { let _ = DestroyWindow(hwnd); }
            After::OpenPicker => open_picker(hwnd, cell),
            After::Menu(request) => {
                let _ = ReleaseCapture();
                run_menu(hwnd, cell, &request);
            }
        }
    }
}

fn set_min_track_size(app: &SettingsWindowApp, lparam: LPARAM) {
    let dpi = window_dpi(app.hwnd);
    let cfg = &app.config.app.settings_window;
    // SAFETY: For WM_GETMINMAXINFO lParam points to a writable MINMAXINFO.
    let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
    info.ptMinTrackSize = POINT { x: dip_to_px(cfg.min_width, dpi), y: dip_to_px(cfg.min_height, dpi) };
}

fn client_dip(hwnd: HWND, msg: u32, lparam: LPARAM) -> (f32, f32) {
    let mut pt = POINT { x: (lparam.0 & 0xFFFF) as i16 as i32, y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 };
    if msg == WM_MOUSEWHEEL {
        // SAFETY: WM_MOUSEWHEEL carries screen coordinates; convert to our client area.
        unsafe { let _ = ScreenToClient(hwnd, &mut pt); }
    }
    let dpi = window_dpi(hwnd);
    (px_to_dip(pt.x, dpi), px_to_dip(pt.y, dpi))
}
