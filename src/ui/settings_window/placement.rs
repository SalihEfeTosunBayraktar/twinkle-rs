use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed, WINDOWPLACEMENT,
};

use crate::config::SettingsWindowConfig;
use crate::model::WindowBounds;
use crate::ui::osd::monitor_work_and_dpi;
use crate::ui::window_win32::dip_to_px;

// Çalışma alanı (sol, üst, sağ, alt; fiziksel piksel) / Work area as (left, top, right, bottom) in physical pixels
pub type WorkArea = (i32, i32, i32, i32);

// Kayıtlı konumu çalışma alanına sığdırır: boyut sınırlanır, pencere ekranın içine taşınır
// Fits saved bounds into the work area: size is clamped, the window is moved fully on screen
pub fn fit_bounds(saved: WindowBounds, work: WorkArea, min: (i32, i32)) -> WindowBounds {
    let (work_w, work_h) = ((work.2 - work.0).max(1), (work.3 - work.1).max(1));
    let width = saved.width.max(min.0).min(work_w);
    let height = saved.height.max(min.1).min(work_h);
    WindowBounds {
        x: saved.x.clamp(work.0, work.2 - width),
        y: saved.y.clamp(work.1, work.3 - height),
        width,
        height,
        maximized: saved.maximized,
    }
}

// Varsayılan boyutta çalışma alanının ortasında / Default size centered in the work area
pub fn centered_bounds(work: WorkArea, size: (i32, i32)) -> WindowBounds {
    let (work_w, work_h) = (work.2 - work.0, work.3 - work.1);
    let (width, height) = (size.0.min(work_w), size.1.min(work_h));
    WindowBounds { x: work.0 + (work_w - width) / 2, y: work.1 + (work_h - height) / 2, width, height, maximized: false }
}

// Açılış konumu: kayıtlıysa onun monitörüne sığdırılır, yoksa imlecin monitöründe ortalanır
// Opening bounds: saved bounds fitted to their monitor, otherwise centered on the cursor's monitor
pub fn initial_bounds(saved: Option<WindowBounds>, cfg: &SettingsWindowConfig) -> WindowBounds {
    let probe = match saved {
        Some(b) => RECT { left: b.x, top: b.y, right: b.x + b.width, bottom: b.y + b.height },
        None => {
            let mut pt = POINT::default();
            // SAFETY: Valid out-pointer; a failure leaves (0,0) which maps to the primary monitor.
            unsafe { let _ = GetCursorPos(&mut pt); }
            RECT { left: pt.x, top: pt.y, right: pt.x + 1, bottom: pt.y + 1 }
        }
    };
    let (w, dpi) = monitor_work_and_dpi(probe);
    let work = (w.left, w.top, w.right, w.bottom);
    let min = (dip_to_px(cfg.min_width, dpi), dip_to_px(cfg.min_height, dpi));
    match saved {
        Some(b) => fit_bounds(b, work, min),
        None => centered_bounds(work, (dip_to_px(cfg.default_width, dpi), dip_to_px(cfg.default_height, dpi))),
    }
}

// Kaydedilecek konum: büyütülmüş/simge durumundaysa normal konum + büyütülmüş bayrağı
// Bounds to persist: the normal position plus the maximized flag when maximized or minimized
pub fn read_bounds(hwnd: HWND) -> Option<WindowBounds> {
    // SAFETY: Queries our own live window.
    unsafe {
        let maximized = IsZoomed(hwnd).as_bool();
        let mut r = RECT::default();
        if maximized || IsIconic(hwnd).as_bool() {
            let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            GetWindowPlacement(hwnd, &mut wp).ok()?;
            r = wp.rcNormalPosition;
        } else {
            GetWindowRect(hwnd, &mut r).ok()?;
        }
        Some(WindowBounds { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top, maximized })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: WorkArea = (0, 0, 1920, 1040);

    #[test]
    fn saved_bounds_on_a_missing_monitor_move_back_on_screen() {
        let off = WindowBounds { x: -2500, y: 3000, width: 980, height: 700, maximized: true };
        let fit = fit_bounds(off, WORK, (640, 480));
        assert_eq!((fit.x, fit.y, fit.width, fit.height, fit.maximized), (0, 340, 980, 700, true));
    }

    #[test]
    fn oversized_bounds_shrink_to_work_area_and_tiny_ones_grow_to_min() {
        let huge = fit_bounds(WindowBounds { x: 10, y: 10, width: 5000, height: 4000, maximized: false }, WORK, (640, 480));
        assert_eq!((huge.x, huge.y, huge.width, huge.height), (0, 0, 1920, 1040));
        let tiny = fit_bounds(WindowBounds { x: 100, y: 100, width: 50, height: 50, maximized: false }, WORK, (640, 480));
        assert_eq!((tiny.width, tiny.height), (640, 480));
    }

    #[test]
    fn default_bounds_are_centered_on_the_work_area() {
        let c = centered_bounds((1920, 0, 3840, 1080), (1960, 1400));
        assert_eq!((c.x, c.y, c.width, c.height), (1920, 0, 1920, 1080));
        let d = centered_bounds(WORK, (980, 700));
        assert_eq!((d.x, d.y), (470, 170));
    }
}
