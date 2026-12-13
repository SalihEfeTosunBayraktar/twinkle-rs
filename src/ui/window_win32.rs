use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, LoadCursorW, RegisterClassW, SetWindowPos,
    SystemParametersInfoW, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, SPI_GETWORKAREA,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WNDCLASSW, WNDPROC,
    WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::model::AppError;
use crate::ui::layout::{compute_flyout_origin, RectF};

const BASE_DPI: f32 = 96.0;
const WORKAREA_MARGIN_DIP: f32 = 12.0;

// Başlatma hatasında HWND sızıntısını önleyen RAII koruyucusu
// RAII guard preventing HWND leaks if early initialization returns an error
pub struct HwndGuard {
    hwnd: HWND,
    armed: bool,
}

impl HwndGuard {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd, armed: true }
    }

    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for HwndGuard {
    fn drop(&mut self) {
        if self.armed && !self.hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

// Açılır panel için kenarlıksız üst pencere oluşturur / Creates borderless topmost flyout HWND
pub fn create_flyout_hwnd(
    class_name: &str,
    title: &str,
    wnd_proc: WNDPROC,
    width_px: i32,
    height_px: i32,
) -> Result<HWND, AppError> {
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map_err(|err| AppError::Ui(format!("GetModuleHandleW failed: {err}")))?;
    let wide_class = to_wide_null(class_name);
    let wide_title = to_wide_null(title);
    register_window_class(hinstance, wnd_proc, &wide_class);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(wide_class.as_ptr()),
            PCWSTR(wide_title.as_ptr()),
            WS_POPUP | WS_CLIPSIBLINGS,
            0,
            0,
            width_px.max(1),
            height_px.max(1),
            None,
            None,
            hinstance,
            None,
        )
    }
    .map_err(|err| AppError::Ui(format!("CreateWindowExW failed: {err}")))?;

    apply_dwm_rounded_corners(hwnd);
    Ok(hwnd)
}

fn register_window_class(
    hinstance: windows::Win32::Foundation::HMODULE,
    wnd_proc: WNDPROC,
    wide_class: &[u16],
) {
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default();
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: wnd_proc,
        hInstance: hinstance.into(),
        hCursor: cursor,
        lpszClassName: PCWSTR(wide_class.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }
}

// Windows 11 yerel yuvarlatılmış köşe stilini uygular / Applies Windows 11 native rounded corners
pub fn apply_dwm_rounded_corners(hwnd: HWND) {
    let pref = DWMWCP_ROUND;
    // SAFETY: Valid HWND and pointer to DWM_WINDOW_CORNER_PREFERENCE.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&pref).cast::<c_void>(),
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

// DWM karanlık mod özniteliğini aktif temayla eşitler / Syncs DWM dark mode with active theme
pub fn apply_dwm_dark_mode(hwnd: HWND, dark: bool) {
    let val = BOOL::from(dark);
    // SAFETY: Valid HWND and pointer to BOOL.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&val as *const BOOL).cast::<c_void>(),
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

pub fn window_dpi(hwnd: HWND) -> f32 {
    // SAFETY: Valid HWND; falls back to 96 DPI if zero is returned.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        BASE_DPI
    } else {
        dpi as f32
    }
}

pub fn dip_to_px(dip: f32, dpi: f32) -> i32 {
    (dip * (dpi / BASE_DPI)).round() as i32
}

pub fn px_to_dip(px: i32, dpi: f32) -> f32 {
    (px as f32) * (BASE_DPI / dpi)
}

// Görev çubuğu üstüne sağ alt köşeye yerleştirir ve boyutlandırır
// Positions and resizes the flyout cleanly above the bottom-right taskbar
pub fn position_flyout(hwnd: HWND, width_dip: f32, height_dip: f32, show: bool) -> (u32, u32, f32) {
    let dpi = window_dpi(hwnd);
    let w_px = dip_to_px(width_dip, dpi).max(1);
    let h_px = dip_to_px(height_dip, dpi).max(1);
    let margin_px = dip_to_px(WORKAREA_MARGIN_DIP, dpi);

    let mut work = RECT::default();
    // SAFETY: Standard SystemParametersInfoW(SPI_GETWORKAREA) call with valid RECT out-ptr.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work as *mut RECT).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok();

    let area = if ok {
        RectF {
            left: work.left as f32,
            top: work.top as f32,
            right: work.right as f32,
            bottom: work.bottom as f32,
        }
    } else {
        RectF::from_xywh(0.0, 0.0, 1920.0, 1040.0)
    };
    let (x, y) = compute_flyout_origin(area, w_px, h_px, margin_px);
    let flags = if show { SWP_SHOWWINDOW } else { SWP_NOACTIVATE };
    // SAFETY: Positions our own flyout window.
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w_px, h_px, flags);
    }
    (w_px as u32, h_px as u32, dpi)
}

// İmleç pencereden çıktığında WM_MOUSELEAVE üretilmesi için izlemeyi başlatır
// Registers TME_LEAVE tracking so Windows posts WM_MOUSELEAVE when cursor exits the flyout
pub fn track_mouse_leave(hwnd: HWND) -> bool {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: Valid HWND and properly sized TRACKMOUSEEVENT struct.
    unsafe { TrackMouseEvent(&mut tme) }.is_ok()
}

pub fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
