use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use windows::core::GUID;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Shell::{Shell_NotifyIconGetRect, NOTIFYICONIDENTIFIER};

// Tepsi simgesi dikdörtgeninin kilit-siz önbelleği (kanca sıfır-IPC okur, UI iş parçacığı yazar)
// Lock-free cache of the tray icon rect (the hook reads it with zero IPC, the UI thread writes it)
static TRAY_RECT_LEFT: AtomicI32 = AtomicI32::new(0);
static TRAY_RECT_TOP: AtomicI32 = AtomicI32::new(0);
static TRAY_RECT_RIGHT: AtomicI32 = AtomicI32::new(0);
static TRAY_RECT_BOTTOM: AtomicI32 = AtomicI32::new(0);
static TRAY_RECT_VALID: AtomicBool = AtomicBool::new(false);

// Yalnızca UI iş parçacığından çağrılır; tepsi simgesi dikdörtgenini kilit-siz önbelleğe yazar
// Called exclusively on the UI thread to cache tray icon screen bounds for zero-IPC hook checks
pub fn refresh_cached_tray_rect(hwnd: HWND, tray_uid: u32) -> bool {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: tray_uid,
        guidItem: GUID::zeroed(),
    };
    // SAFETY: Valid cbSize identifying our registered tray icon; invoked only on UI thread.
    let rect = unsafe { Shell_NotifyIconGetRect(&id) }.ok();
    store_cached_tray_rect(rect)
}

// Önbellek değiştiyse true döner / Returns true when the cached rect changed
fn store_cached_tray_rect(rect: Option<RECT>) -> bool {
    let Some(r) = rect else {
        return TRAY_RECT_VALID.swap(false, Ordering::AcqRel);
    };
    if TRAY_RECT_VALID.load(Ordering::Relaxed)
        && TRAY_RECT_LEFT.load(Ordering::Relaxed) == r.left
        && TRAY_RECT_TOP.load(Ordering::Relaxed) == r.top
        && TRAY_RECT_RIGHT.load(Ordering::Relaxed) == r.right
        && TRAY_RECT_BOTTOM.load(Ordering::Relaxed) == r.bottom
    {
        return false;
    }
    TRAY_RECT_VALID.store(false, Ordering::Release);
    TRAY_RECT_LEFT.store(r.left, Ordering::Relaxed);
    TRAY_RECT_TOP.store(r.top, Ordering::Relaxed);
    TRAY_RECT_RIGHT.store(r.right, Ordering::Relaxed);
    TRAY_RECT_BOTTOM.store(r.bottom, Ordering::Relaxed);
    TRAY_RECT_VALID.store(true, Ordering::Release);
    true
}

pub fn invalidate_cached_tray_rect() {
    TRAY_RECT_VALID.store(false, Ordering::Release);
}

pub fn load_cached_tray_rect() -> Option<RECT> {
    if !TRAY_RECT_VALID.load(Ordering::Acquire) {
        return None;
    }
    Some(RECT {
        left: TRAY_RECT_LEFT.load(Ordering::Relaxed),
        top: TRAY_RECT_TOP.load(Ordering::Relaxed),
        right: TRAY_RECT_RIGHT.load(Ordering::Relaxed),
        bottom: TRAY_RECT_BOTTOM.load(Ordering::Relaxed),
    })
}

// Win32 PtInRect yarı açık aralığı [left, right) x [top, bottom) kullanır
// Uses standard Win32 half-open rectangle containment [left, right) x [top, bottom)
pub fn point_in_rect(pt: POINT, rect: RECT) -> bool {
    pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom
}


#[cfg(test)]
mod tests {
    use super::*;

    // Statik önbellek paylaşıldığı için tek test içinde sıralı doğrulanır
    // The cache is a process-wide static, so the sequence is verified inside one test
    #[test]
    fn store_reports_change_only_when_rect_differs() {
        let a = RECT { left: 10, top: 20, right: 30, bottom: 40 };
        let b = RECT { left: 11, ..a };
        assert!(store_cached_tray_rect(Some(a)));
        assert!(!store_cached_tray_rect(Some(a)));
        assert!(store_cached_tray_rect(Some(b)));
        assert!(load_cached_tray_rect().is_some_and(|r| r.left == 11));
        assert!(store_cached_tray_rect(None));
        assert!(load_cached_tray_rect().is_none());
        assert!(!store_cached_tray_rect(None));
    }
}
