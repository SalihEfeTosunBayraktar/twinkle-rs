use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC,
    MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, RegisterClassW, SetTimer,
    SetWindowPos, ShowWindow, UpdateLayeredWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::config::{OsdConfig, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::osd_logic::{compute_osd_origin, osd_alpha, OsdContent, OSD_OPAQUE_ALPHA};
use crate::ui::osd_render::{OsdBitmap, OsdFrame, OsdRenderer};
use crate::ui::window_win32::to_wide_null;

const OSD_CLASS: &str = "RustyTwinklesOsdWindow";
const DEFAULT_DPI: f32 = 96.0;

// OSD bekleme/sönme zamanlayıcısı; ana pencerede (UI iş parçacığı) WM_TIMER olarak gelir
// OSD idle/fade timer id, delivered as WM_TIMER on the main UI window (UI thread only)
pub const OSD_TIMER_ID: usize = 0x7D12;

// Tepsi simgesi üstünde beliren, odak çalmayan, tıklama geçiren parlaklık OSD'si
// Non-activating click-through brightness OSD shown above the tray icon
pub struct Osd {
    hwnd: HWND,
    owner: HWND,
    renderer: OsdRenderer,
    cfg: OsdConfig,
    frame: Option<OsdBitmap>,
    origin: POINT,
    last_activity: Option<Instant>,
    live: Option<(Option<usize>, u8)>,
}

impl Osd {
    pub fn new(owner: HWND, cfg: OsdConfig, theme: &ThemeConfig) -> Result<Self, AppError> {
        let hwnd = create_osd_hwnd()?;
        let renderer = OsdRenderer::new(theme, cfg.clone())?;
        Ok(Self { hwnd, owner, renderer, cfg, frame: None, origin: POINT::default(), last_activity: None, live: None })
    }

    // Görünürken hedef ve değeri döndürür; gizliyken None / Live target and value, None while hidden
    pub fn live_value(&self) -> Option<(Option<usize>, u8)> {
        self.last_activity.and(self.live)
    }

    // İçeriği çizer, her adımda tam saydamlığa döndürür ve boşta zamanlayıcısını yeniden başlatır
    // Draws content, resets alpha to full on every step and restarts the idle timer
    pub fn show(&mut self, content: &OsdContent, value_text: &str, fraction: f32, palette: &ThemePalette, tray: RECT) {
        let (work, dpi) = monitor_work_and_dpi(tray);
        let frame = OsdFrame { label: &content.label, value_text, fraction, dpi, palette };
        let Ok(bitmap) = self.renderer.render(&frame) else {
            return;
        };
        let size = (bitmap.width, bitmap.height);
        let scale = dpi / DEFAULT_DPI;
        let (gap, margin) = ((self.cfg.anchor_gap * scale).round() as i32, (self.cfg.screen_margin * scale).round() as i32);
        let (x, y) = compute_osd_origin(tray, work, size, gap, margin);
        self.origin = POINT { x, y };
        self.frame = Some(bitmap);
        self.live = Some((content.target, content.value));
        self.last_activity = Some(Instant::now());
        self.present(OSD_OPAQUE_ALPHA, true);
        // SAFETY: SetTimer on our own live main window; same id replaces the pending timer.
        unsafe { SetTimer(self.owner, OSD_TIMER_ID, self.cfg.idle_ms as u32, None) };
    }

    // WM_TIMER: boşta süresi dolunca sönmeyi sürer, bitince pencereyi gizler
    // WM_TIMER: advances the fade after idle and hides the window when it completes
    pub fn on_timer(&mut self) {
        let Some(start) = self.last_activity else {
            self.hide();
            return;
        };
        let elapsed = start.elapsed().as_millis() as u64;
        match osd_alpha(elapsed, self.cfg.idle_ms, self.cfg.fade_ms) {
            None => self.hide(),
            Some(OSD_OPAQUE_ALPHA) => {
                let remaining = self.cfg.idle_ms.saturating_sub(elapsed).max(1) as u32;
                unsafe { SetTimer(self.owner, OSD_TIMER_ID, remaining, None) };
            }
            Some(alpha) => {
                self.present(alpha, false);
                unsafe { SetTimer(self.owner, OSD_TIMER_ID, self.cfg.fade_tick_ms, None) };
            }
        }
    }

    pub fn hide(&mut self) {
        // SAFETY: Valid owner/OSD handles; KillTimer is harmless when no timer is pending.
        unsafe {
            let _ = KillTimer(self.owner, OSD_TIMER_ID);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.frame = None;
        self.live = None;
        self.last_activity = None;
    }

    fn present(&self, alpha: u8, reveal: bool) {
        let Some(frame) = &self.frame else {
            return;
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let size = SIZE { cx: frame.width, cy: frame.height };
        let src = POINT::default();
        // SAFETY: Valid layered window and a memory DC holding a premultiplied 32bpp DIB.
        unsafe {
            let _ = UpdateLayeredWindow(
                self.hwnd, HDC::default(), Some(&self.origin), Some(&size), frame.hdc(),
                Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA,
            );
            if reveal {
                let _ = SetWindowPos(
                    self.hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}

impl Drop for Osd {
    fn drop(&mut self) {
        // SAFETY: Releases the timer and destroys the OSD window we created.
        unsafe {
            let _ = KillTimer(self.owner, OSD_TIMER_ID);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

// Tepsi simgesinin bulunduğu monitörün çalışma alanı ve etkin DPI değeri
// Work area and effective DPI of the monitor that hosts the tray icon
pub(crate) fn monitor_work_and_dpi(tray: RECT) -> (RECT, f32) {
    // SAFETY: Plain monitor queries with valid out-pointers.
    unsafe {
        let monitor = MonitorFromRect(&tray, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let work = if GetMonitorInfoW(monitor, &mut info).as_bool() { info.rcWork } else { tray };
        let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
        let dpi = match GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) {
            Ok(()) if dpi_x > 0 => dpi_x as f32,
            _ => DEFAULT_DPI,
        };
        (work, dpi)
    }
}

// OSD penceresi hiçbir girdiyi işlemez; her şey varsayılan işleyiciye gider
// The OSD window handles no input itself; everything goes to the default procedure
unsafe extern "system" fn osd_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn create_osd_hwnd() -> Result<HWND, AppError> {
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map_err(|err| AppError::Ui(format!("GetModuleHandleW failed: {err}")))?;
    let class = to_wide_null(OSD_CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(osd_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    // SAFETY: Class registration is idempotent for our process; a repeat call simply fails.
    unsafe { RegisterClassW(&wc) };
    let styles = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
    // SAFETY: Creates a hidden, never-activating popup owned by this process.
    unsafe {
        CreateWindowExW(styles, PCWSTR(class.as_ptr()), PCWSTR(class.as_ptr()), WS_POPUP, 0, 0, 1, 1, None, None, hinstance, None)
    }
    .map_err(|err| AppError::Ui(format!("OSD CreateWindowExW failed: {err}")))
}
