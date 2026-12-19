use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, ScreenToClient, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetKeyState, ReleaseCapture, SetCapture, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetWindow, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWLP_USERDATA, GW_OWNER,
    HWND_TOP, SWP_NOACTIVATE, SWP_NOZORDER, WHEEL_DELTA, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_SIZE,
};

use crate::ui::app_picker::browse::choose_exe;
use crate::ui::app_picker::input::{char_input, key_down, mouse_down, mouse_leave, mouse_move, mouse_up, mouse_wheel};
use crate::ui::app_picker::loader::WM_APP_PICKER_LOADED;
use crate::ui::app_picker::state::PickerOutcome;
use crate::ui::app_picker::window::PickerApp;
use crate::ui::window_win32::{px_to_dip, track_mouse_leave, window_dpi};

const WM_MOUSELEAVE: u32 = 0x02A3;

// Ödünç bırakıldıktan sonra yürütülecek Win32 eylemleri / Win32 actions run after the RefCell borrow ends
enum After {
    Nothing,
    Repaint,
    Capture,
    Release,
    Close,
    Browse,
}

pub(crate) unsafe extern "system" fn picker_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RefCell<PickerApp>;
    match msg {
        // Sahip kapanırken de buraya gelinir; sahibi yeniden etkinleştir / Also reached when the owner closes; re-enable the owner
        WM_DESTROY => { let _ = EnableWindow(GetWindow(hwnd, GW_OWNER).unwrap_or_default(), true); }
        WM_CLOSE => {
            close(hwnd);
            return LRESULT(0);
        }
        WM_NCDESTROY if !ptr.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            // SAFETY: Reclaims the Box leaked in `create`; no borrow is alive during WM_NCDESTROY.
            drop(Box::from_raw(ptr));
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_PAINT if !ptr.is_null() => {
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
    let Some(after) = (!ptr.is_null()).then(|| (*ptr).try_borrow_mut().ok().and_then(|mut app| dispatch(&mut app, hwnd, msg, wparam, lparam))).flatten() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    run_after(hwnd, &*ptr, after);
    LRESULT(0)
}

fn paint(hwnd: HWND, cell: &RefCell<PickerApp>) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: Standard paint bracket for our own window.
    unsafe { let _ = BeginPaint(hwnd, &mut ps); }
    let redraw = cell.try_borrow_mut().map_or(true, |mut app| app.paint());
    unsafe { let _ = EndPaint(hwnd, &ps); }
    if redraw {
        unsafe { let _ = InvalidateRect(hwnd, None, false); }
    }
}

fn dispatch(app: &mut PickerApp, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<After> {
    let after = match msg {
        WM_SIZE => {
            app.on_resized();
            After::Repaint
        }
        WM_APP_PICKER_LOADED => {
            app.on_loaded();
            After::Repaint
        }
        WM_MOUSELEAVE => to_after(app.handle(|s, _| mouse_leave(s)), After::Nothing),
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32)?;
            to_after(app.handle(|s, _| char_input(s, ch)), After::Nothing)
        }
        WM_KEYDOWN => {
            // SAFETY: Reads the keyboard state of this thread.
            let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            let vk = (wparam.0 & 0xFFFF) as u16;
            to_after(app.handle(|s, l| key_down(s, l, vk, shift)), After::Nothing)
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL => mouse(app, hwnd, msg, wparam, lparam),
        _ => return None,
    };
    Some(after)
}

fn mouse(app: &mut PickerApp, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> After {
    let (x, y) = client_dip(hwnd, msg, lparam);
    match msg {
        WM_MOUSEMOVE => {
            track_mouse_leave(hwnd);
            to_after(app.handle(|s, l| mouse_move(s, l, x, y)), After::Nothing)
        }
        WM_LBUTTONDOWN => to_after(app.handle(|s, l| mouse_down(s, l, x, y)), After::Capture),
        WM_LBUTTONUP => to_after(app.handle(|s, l| mouse_up(s, l, x, y)), After::Release),
        _ => {
            let notches = f32::from(((wparam.0 >> 16) & 0xFFFF) as i16) / WHEEL_DELTA as f32;
            let step = app.scroll_step();
            to_after(app.handle(|s, l| mouse_wheel(s, l, notches, step)), After::Nothing)
        }
    }
}

fn to_after(out: PickerOutcome, otherwise: After) -> After {
    match (out.close, out.browse, otherwise) {
        (true, _, _) => After::Close,
        (_, true, _) => After::Browse,
        (_, _, After::Nothing) if out.repaint => After::Repaint,
        (_, _, other) => other,
    }
}

fn run_after(hwnd: HWND, cell: &RefCell<PickerApp>, after: After) {
    // SAFETY: Plain Win32 calls on our own window after the RefCell borrow was released.
    unsafe {
        match after {
            After::Nothing => {}
            After::Repaint => { let _ = InvalidateRect(hwnd, None, false); }
            After::Capture => { SetCapture(hwnd); let _ = InvalidateRect(hwnd, None, false); }
            After::Release => { let _ = ReleaseCapture(); let _ = InvalidateRect(hwnd, None, false); }
            After::Close => close(hwnd),
            After::Browse => browse(hwnd, cell),
        }
    }
}

// Önce sahip etkinleşir ki odak ona dönsün, sonra pencere yok edilir / Re-enable the owner first so focus returns to it, then destroy
fn close(hwnd: HWND) {
    // SAFETY: Our own window and its owner.
    unsafe {
        let _ = ReleaseCapture();
        let _ = EnableWindow(GetWindow(hwnd, GW_OWNER).unwrap_or_default(), true);
        let _ = DestroyWindow(hwnd);
    }
}

// İletişim kutusu kendi döngüsünü çalıştırır; ödünç o sırada tutulmaz / The dialog runs its own loop; no borrow is held meanwhile
fn browse(hwnd: HWND, cell: &RefCell<PickerApp>) {
    let Some(strings) = cell.try_borrow().ok().map(|app| app.strings()) else { return };
    let chosen = choose_exe(hwnd, &strings);
    if let (Some(path), Ok(mut app)) = (chosen, cell.try_borrow_mut()) {
        app.add_browsed(&path);
    }
    // SAFETY: Repaints our own window.
    unsafe { let _ = InvalidateRect(hwnd, None, false); }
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
