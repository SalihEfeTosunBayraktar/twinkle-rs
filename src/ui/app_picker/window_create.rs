use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowRect, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU,
};

use crate::config::AppPickerConfig;
use crate::model::AppError;
use crate::ui::app_picker::window_proc::picker_wnd_proc;
use crate::ui::settings_window::window_create::register_class;
use crate::ui::window_win32::{dip_to_px, to_wide_null, window_dpi};

const WINDOW_CLASS: &str = "RustyTwinklesAppPicker";

// Sahip pencerenin üstünde ortalanmış, sabit boyutlu iletişim penceresi oluşturur (sahip yok olunca o da yok olur)
// Creates a fixed-size dialog window centered over its owner (destroyed together with the owner)
pub fn create_picker_hwnd(owner: HWND, title: &str, cfg: &AppPickerConfig) -> Result<HWND, AppError> {
    // SAFETY: Module handle of our own process.
    let hinstance = unsafe { GetModuleHandleW(None) }.map_err(|err| AppError::Ui(format!("GetModuleHandleW failed: {err}")))?;
    let class = to_wide_null(WINDOW_CLASS);
    register_class(hinstance, Some(picker_wnd_proc), &class);
    let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let dpi = window_dpi(owner);
    let mut rc = RECT { left: 0, top: 0, right: dip_to_px(cfg.width, dpi), bottom: dip_to_px(cfg.height, dpi) };
    let mut owner_rc = RECT::default();
    // SAFETY: Out-pointers refer to live stack values; the owner handle is our settings window.
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, style, false, ex, dpi as u32);
        let _ = GetWindowRect(owner, &mut owner_rc);
    }
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    let x = owner_rc.left + ((owner_rc.right - owner_rc.left) - w) / 2;
    let y = owner_rc.top + ((owner_rc.bottom - owner_rc.top) - h) / 2;
    let wide_title = to_wide_null(title);
    // SAFETY: Class registered above; strings are NUL-terminated and outlive the call.
    unsafe {
        CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(wide_title.as_ptr()), style, x, y, w, h, owner, None, hinstance, None)
    }
    .map_err(|err| AppError::Ui(format!("CreateWindowExW (app picker) failed: {err}")))
}
