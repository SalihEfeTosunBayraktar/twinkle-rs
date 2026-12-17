use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, MSLLHOOKSTRUCT,
    WH_MOUSE_LL, WM_APP, WM_MOUSEWHEEL,
};

use crate::model::AppError;
use crate::ui::tray_rect::invalidate_cached_tray_rect;
pub use crate::ui::tray_rect::{load_cached_tray_rect, point_in_rect, refresh_cached_tray_rect};
use crate::ui::tray_window_class::is_tray_window_at;
pub use crate::ui::tray_wheel_logic::{
    clamp_utf16, cycle_tray_target, format_tray_tooltip, is_wheel_burst_start,
    resolve_tray_wheel_command,
    TRAY_TIP_MAX_UTF16,
};

// Tepsi tekerlek olayını UI iş parçacığına asenkron ileten özel Win32 mesajı
// Custom Win32 message posting tray wheel input asynchronously to the UI thread
pub const WM_APP_TRAY_WHEEL: u32 = WM_APP + 3;

// Standart Win32 fare tekerleği çentik birimi / Standard Win32 mouse wheel detent unit
pub const WHEEL_DELTA: i32 = 120;

// İki tekerlek olayı arasında bu süre aşılırsa alt-çentik birikimi sıfırlanır
// Idle gap after which sub-notch wheel remainder resets to avoid stale jumps
const WHEEL_IDLE_RESET_MS: u32 = 500;

// Rakam tuşları için sanal tuş başlangıç kodları ('1'..'9' ve Numpad 1..9)
// Virtual-key base codes for digit overrides ('1'..'9' and Numpad 1..9)
const VK_DIGIT_1: i32 = 0x31;
const VK_NUMPAD_1: i32 = 0x61;
const MAX_DIGIT_OVERRIDE: usize = 9;
const NO_EXPLICIT_INDEX: isize = -1;

// Kanca geri çağırımında sıfır-IPC kontrol için pencere, dikdörtgen ve tekerlek atomikleri
// Lock-free atomics for zero-IPC hit testing and wheel accumulation inside WH_MOUSE_LL
static HOOK_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static WHEEL_ACCUMULATOR: AtomicI32 = AtomicI32::new(0);
static WHEEL_LAST_TIME: AtomicU32 = AtomicU32::new(0);

// Tepsi simgesi üzerinde fare tekerleğini dinleyen RAII düşük seviye fare kancası
// RAII low-level mouse hook capturing wheel events solely over the tray icon rectangle
pub struct TrayWheelHook {
    hook: HHOOK,
}

impl TrayWheelHook {
    pub fn install(hwnd: HWND) -> Result<Self, AppError> {
        HOOK_TARGET_HWND.store(hwnd.0 as isize, Ordering::Release);
        WHEEL_ACCUMULATOR.store(0, Ordering::Release);
        WHEEL_LAST_TIME.store(0, Ordering::Release);
        // SAFETY: WH_MOUSE_LL with hmod=None is valid for local hook procs on Windows.
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), None, 0) }
            .map_err(|err| {
                clear_hook_state();
                AppError::Ui(format!("SetWindowsHookExW(WH_MOUSE_LL) failed: {err}"))
            })?;
        Ok(Self { hook })
    }
}

impl Drop for TrayWheelHook {
    fn drop(&mut self) {
        clear_hook_state();
        if !self.hook.is_invalid() {
            // SAFETY: Releases our own WH_MOUSE_LL hook handle on teardown.
            unsafe {
                let _ = UnhookWindowsHookEx(self.hook);
            }
        }
    }
}

fn clear_hook_state() {
    HOOK_TARGET_HWND.store(0, Ordering::Release);
    invalidate_cached_tray_rect();
    WHEEL_ACCUMULATOR.store(0, Ordering::Release);
    WHEEL_LAST_TIME.store(0, Ordering::Release);
}

// Yüksek çözünürlüklü tekerlek alt-çentiklerini 120 birimlik tam adımlara biriktirir
// Accumulates high-resolution sub-notches into whole WHEEL_DELTA steps, resetting on reversal
pub fn accumulate_wheel_delta(acc: &AtomicI32, raw_delta: i32) -> i32 {
    if raw_delta == 0 {
        return 0;
    }
    let mut current = acc.load(Ordering::Acquire);
    loop {
        let base = if (current > 0 && raw_delta < 0) || (current < 0 && raw_delta > 0) {
            0
        } else {
            current
        };
        let total = base.saturating_add(raw_delta);
        let notches = total / WHEEL_DELTA;
        let remainder = total % WHEEL_DELTA;
        match acc.compare_exchange_weak(current, remainder, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return notches,
            Err(actual) => current = actual,
        }
    }
}

// Yalnızca WM_MOUSEWHEEL olaylarını sıfır-IPC atomik okuma ile inceler; masaüstü kaydırmayı bloklamaz
// Inspects only WM_MOUSEWHEEL via lock-free atomics so global desktop scrolling never blocks on IPC
unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 || wparam.0 as u32 != WM_MOUSEWHEEL || lparam.0 == 0 {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }
    let hwnd_raw = HOOK_TARGET_HWND.load(Ordering::Acquire);
    let Some(rect) = load_cached_tray_rect() else {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    };
    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
    if hwnd_raw == 0 || !point_in_rect(info.pt, rect) {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }
    // Yalnızca tepsi dikdörtgeni içindeyken pencere sınıfı denetlenir; tam ekran uygulama/oyun
    // simgenin üstünü kaplıyorsa olay ona gitmeli
    // Class is checked only inside the cached rect; a fullscreen app covering it keeps its scroll
    if !is_tray_window_at(info.pt) {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }
    let wheel_delta = (info.mouseData >> 16) as i16 as i32;
    if wheel_delta == 0 {
        return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
    }
    let prev_time = WHEEL_LAST_TIME.swap(info.time, Ordering::AcqRel);
    if prev_time != 0 && info.time.wrapping_sub(prev_time) > WHEEL_IDLE_RESET_MS {
        WHEEL_ACCUMULATOR.store(0, Ordering::Release);
    }
    let notches = accumulate_wheel_delta(&WHEEL_ACCUMULATOR, wheel_delta);
    if notches != 0 {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let (post_w, post_l) = pack_tray_wheel(notches, detect_ctrl_digit_override());
        let _ = PostMessageW(hwnd, WM_APP_TRAY_WHEEL, post_w, post_l);
    }
    // Görev çubuğunun tekerlek olayını ayrıca işlemesini engellemek için tüketir
    // Consume the wheel event over the tray icon so the taskbar does not scroll simultaneously
    LRESULT(1)
}

// Ctrl+1..9 (veya Numpad 1..9) basılıysa 0-tabanlı monitör dizinini döndürür
// Returns 0-based monitor index override when Ctrl+1..9 (or Numpad 1..9) is held
fn detect_ctrl_digit_override() -> Option<usize> {
    if unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } >= 0 {
        return None;
    }
    for offset in 0..MAX_DIGIT_OVERRIDE {
        let top_down = unsafe { GetAsyncKeyState(VK_DIGIT_1 + offset as i32) } < 0;
        let pad_down = unsafe { GetAsyncKeyState(VK_NUMPAD_1 + offset as i32) } < 0;
        if top_down || pad_down {
            return Some(offset);
        }
    }
    None
}

// Tekerlek çentik sayısını ve isteğe bağlı monitör dizinini PostMessageW parametrelerine paketler
// Packs wheel notch count and optional monitor index into WPARAM/LPARAM
pub fn pack_tray_wheel(notch: i32, explicit_index: Option<usize>) -> (WPARAM, LPARAM) {
    let w = WPARAM(notch as isize as usize);
    let l = LPARAM(explicit_index.map_or(NO_EXPLICIT_INDEX, |idx| idx as isize));
    (w, l)
}

pub fn unpack_tray_wheel(wparam: WPARAM, lparam: LPARAM) -> (i32, Option<usize>) {
    let notch = wparam.0 as isize as i32;
    let explicit_index = if lparam.0 < 0 {
        None
    } else {
        Some(lparam.0 as usize)
    };
    (notch, explicit_index)
}
