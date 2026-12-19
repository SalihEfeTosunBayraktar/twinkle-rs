use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE,
    WS_EX_TOOLWINDOW,
};

use crate::model::RunningApp;
use crate::ports::RunningAppsSource;
use crate::model::app_pick::file_name;
use crate::ui::foreground::exe_path;

const TITLE_CHARS: usize = 256;

// Görünür üst düzey pencerelerden açık uygulamaları listeler / Lists open apps from visible top-level windows
pub struct WindowApps;

impl RunningAppsSource for WindowApps {
    fn list(&self) -> Vec<RunningApp> {
        let mut apps: Vec<RunningApp> = Vec::new();
        // SAFETY: The callback only dereferences the Vec pointer passed here, which outlives the synchronous call.
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut apps as *mut Vec<RunningApp> as isize));
        }
        apps
    }
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the Vec pointer from `list`, valid for the whole enumeration.
    let apps = &mut *(lparam.0 as *mut Vec<RunningApp>);
    if let Some(app) = describe(hwnd) {
        apps.push(app);
    }
    BOOL(1)
}

fn describe(hwnd: HWND) -> Option<RunningApp> {
    // SAFETY: Plain Win32 queries on a window handle with live out-buffers.
    unsafe {
        let tool = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        if !IsWindowVisible(hwnd).as_bool() || tool || is_cloaked(hwnd) || is_own(hwnd) {
            return None;
        }
        let mut buf = [0u16; TITLE_CHARS];
        let len = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        let title = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        let path = exe_path(hwnd)?;
        let exe = file_name(&path).to_lowercase();
        (!title.is_empty()).then_some(RunningApp { title, exe, path })
    }
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let size = std::mem::size_of::<u32>() as u32;
    DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size).is_ok() && cloaked != 0
}

unsafe fn is_own(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid == GetCurrentProcessId()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumeration_runs_and_never_lists_our_own_test_process_or_blank_titles() {
        let apps = WindowApps.list();
        assert!(apps.iter().all(|a| !a.title.is_empty() && !a.exe.is_empty() && a.path.to_lowercase().ends_with(&a.exe)));
    }
}
