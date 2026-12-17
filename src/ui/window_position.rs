use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsWindowVisible, SetWindowPos, SystemParametersInfoW, HWND_TOPMOST,
    SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::ui::geometry::{compute_flyout_origin_at, taskbar_edge, RectF, TaskbarEdge};
use crate::ui::osd::monitor_work_and_dpi;
use crate::ui::tray_rect::load_cached_tray_rect;
use crate::ui::window_win32::{dip_to_px, window_dpi};

const WORKAREA_MARGIN_DIP: f32 = 12.0;

// Çalışma alanı, hedef DPI ve görev çubuğu kenarı / Work area, target DPI and taskbar edge
struct Anchor {
    work: RectF,
    dpi: f32,
    edge: TaskbarEdge,
}

fn rect_to_f(r: RECT) -> RectF {
    RectF { left: r.left as f32, top: r.top as f32, right: r.right as f32, bottom: r.bottom as f32 }
}

// Tepsi simgesinin monitörüne göre; simge bilinmiyorsa birincil çalışma alanına döner
// Anchors on the tray icon's monitor; falls back to the primary work area when unknown
fn resolve_anchor(hwnd: HWND) -> Anchor {
    if let Some(tray) = load_cached_tray_rect() {
        let (work, dpi) = monitor_work_and_dpi(tray);
        let work = rect_to_f(work);
        return Anchor { work, dpi, edge: taskbar_edge(rect_to_f(tray), work) };
    }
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
    let area = if ok { rect_to_f(work) } else { RectF::from_xywh(0.0, 0.0, 1920.0, 1040.0) };
    Anchor { work: area, dpi: window_dpi(hwnd), edge: TaskbarEdge::Bottom }
}

// Görev çubuğunun yanına konumlandırır; konum/boyut/görünürlük değişmediyse SetWindowPos atlanır
// Positions beside the taskbar; skips SetWindowPos when geometry and visibility are unchanged
pub fn position_flyout(hwnd: HWND, width_dip: f32, height_dip: f32, show: bool) -> (u32, u32, f32) {
    let anchor = resolve_anchor(hwnd);
    let w_px = dip_to_px(width_dip, anchor.dpi).max(1);
    let h_px = dip_to_px(height_dip, anchor.dpi).max(1);
    let margin_px = dip_to_px(WORKAREA_MARGIN_DIP, anchor.dpi);
    let (x, y) = compute_flyout_origin_at(anchor.edge, anchor.work, w_px, h_px, margin_px);

    // SAFETY: Queries/positions our own flyout window; activation is never taken here.
    unsafe {
        let mut cur = RECT::default();
        let have = GetWindowRect(hwnd, &mut cur).is_ok();
        let visible = IsWindowVisible(hwnd).as_bool();
        let same = have
            && (cur.left, cur.top, cur.right - cur.left, cur.bottom - cur.top) == (x, y, w_px, h_px);
        let needs_show = show && !visible;
        if !same || needs_show {
            let flags = if needs_show { SWP_SHOWWINDOW | SWP_NOACTIVATE } else { SWP_NOACTIVATE };
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w_px, h_px, flags);
        }
    }
    (w_px as u32, h_px as u32, anchor.dpi)
}
