use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, HMODULE};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetSystemMetrics, LoadCursorW, LoadImageW, RegisterClassExW, CS_HREDRAW,
    CS_VREDRAW, HICON, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, WNDCLASSEXW,
    WNDPROC, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW,
};

use crate::model::{AppError, WindowBounds};
use crate::ui::window_win32::to_wide_null;

const WINDOW_CLASS: &str = "RustyTwinklesSettingsWindow";
// winresource exe simgesini kaynak kimliği 1 ile gömer / winresource embeds the exe icon with resource id 1
const APP_ICON_RESOURCE_ID: usize = 1;

// Alt-Tab ve görev çubuğunda görünen, yeniden boyutlanabilir üst düzey pencere oluşturur
// Creates a resizable top-level window that shows in Alt-Tab and the taskbar
pub fn create_settings_hwnd(title: &str, bounds: WindowBounds, wnd_proc: WNDPROC) -> Result<HWND, AppError> {
    // SAFETY: Module handle of our own process.
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map_err(|err| AppError::Ui(format!("GetModuleHandleW failed: {err}")))?;
    let class = to_wide_null(WINDOW_CLASS);
    let wide_title = to_wide_null(title);
    register_class(hinstance, wnd_proc, &class);
    // SAFETY: Class registered above; strings are NUL-terminated and outlive the call.
    unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            PCWSTR(class.as_ptr()),
            PCWSTR(wide_title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            bounds.x,
            bounds.y,
            bounds.width.max(1),
            bounds.height.max(1),
            None,
            None,
            hinstance,
            None,
        )
    }
    .map_err(|err| AppError::Ui(format!("CreateWindowExW (settings) failed: {err}")))
}

pub(crate) fn register_class(hinstance: HMODULE, wnd_proc: WNDPROC, class: &[u16]) {
    // SAFETY: Standard class registration; a repeat registration fails harmlessly with ERROR_CLASS_ALREADY_EXISTS.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wnd_proc,
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: load_app_icon(hinstance, GetSystemMetrics(SM_CXICON)),
            hIconSm: load_app_icon(hinstance, GetSystemMetrics(SM_CXSMICON)),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

fn load_app_icon(hinstance: HMODULE, size: i32) -> HICON {
    // SAFETY: Loads the embedded icon resource; a missing resource yields a null icon (system default).
    unsafe {
        LoadImageW(hinstance, PCWSTR(APP_ICON_RESOURCE_ID as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR)
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}

// Windows 11 22H2+ Mica arka planını açar; desteklenmiyorsa false döner ve düz arka plan kullanılır
// Enables the Windows 11 22H2+ Mica backdrop; returns false (solid background) where unsupported
pub fn apply_mica(hwnd: HWND) -> bool {
    let kind = DWMSBT_MAINWINDOW;
    // SAFETY: Valid HWND and pointer to a DWM_SYSTEMBACKDROP_TYPE value.
    let ok = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            std::ptr::from_ref(&kind).cast::<c_void>(),
            std::mem::size_of_val(&kind) as u32,
        )
    }
    .is_ok();
    if !ok {
        return false;
    }
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    // SAFETY: Extends the DWM frame over the whole client area so the backdrop shows through.
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) }.is_ok()
}
