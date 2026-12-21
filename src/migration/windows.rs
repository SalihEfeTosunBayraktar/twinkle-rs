use tracing::warn;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

use crate::migration::ports::LegacyInstance;

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

// Eski tek örnek mutex'i ve ana pencere sınıfı üzerinden çalışan eski örnek
// Old instance detected through its single-instance mutex and main window class
pub struct WinLegacyInstance {
    mutex_name: Vec<u16>,
    window_class: Vec<u16>,
}

impl WinLegacyInstance {
    pub fn new(mutex_name: &str, window_class: &str) -> Self {
        Self { mutex_name: to_wide_null(mutex_name), window_class: to_wide_null(window_class) }
    }
}

impl LegacyInstance for WinLegacyInstance {
    fn is_running(&self) -> bool {
        // SAFETY: mutex_name is NUL-terminated UTF-16; a returned handle is closed immediately.
        match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(self.mutex_name.as_ptr())) } {
            Ok(handle) => {
                // SAFETY: handle was just opened by this function.
                unsafe {
                    let _ = CloseHandle(handle);
                }
                true
            }
            Err(_) => false,
        }
    }

    fn request_exit(&self) {
        // SAFETY: window_class is NUL-terminated UTF-16; WM_CLOSE carries no pointers.
        unsafe {
            match FindWindowW(PCWSTR(self.window_class.as_ptr()), PCWSTR::null()) {
                Ok(hwnd) => {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                Err(err) => warn!(error = %err, "old instance window not found; cannot ask it to exit"),
            }
        }
    }

    fn pause(&self, millis: u64) {
        std::thread::sleep(std::time::Duration::from_millis(millis));
    }
}
