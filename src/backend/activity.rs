use std::ffi::c_void;
use std::time::Duration;

use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};

use crate::ports::ActivityProbe;

// Gerçek Windows etkinlik yoklayıcısı: son girdi zamanı ve tam ekran/sunum/ekran-gerekli durumu
// Real Windows activity probe: last input time plus fullscreen, presentation and display-required state
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsActivityProbe;

impl ActivityProbe for WindowsActivityProbe {
    fn idle_for(&self) -> Option<Duration> {
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: `info` is a valid LASTINPUTINFO with cbSize set; GetTickCount has no preconditions.
        let read = unsafe { GetLastInputInfo(&mut info) };
        if !read.as_bool() {
            return None;
        }
        // 32 bit tik sayacı sarar; wrapping_sub doğru farkı verir / The 32-bit tick counter wraps; wrapping_sub keeps the delta right
        let idle_ms = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        Some(Duration::from_millis(u64::from(idle_ms)))
    }

    fn display_busy(&self) -> bool {
        fullscreen_or_presentation() || display_required()
    }
}

fn fullscreen_or_presentation() -> bool {
    // SAFETY: Plain query with no arguments.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE,
        Err(_) => false,
    }
}

// Bir uygulama (video oynatıcı vb.) ekranın açık kalmasını istiyorsa true / True when an app (video player etc.) keeps the display awake
fn display_required() -> bool {
    let mut state: u32 = 0;
    // SAFETY: Output buffer is a live u32 and its exact size is passed; no input buffer is used.
    let status = unsafe {
        CallNtPowerInformation(SystemExecutionState, None, 0, Some((&mut state as *mut u32).cast::<c_void>()), 4)
    };
    status.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    // Salt okunur sorgular: panik olmamalı, boşta süresi okunabilmeli / Read-only queries: must not panic, idle time must be readable
    #[test]
    fn probe_reads_idle_time_and_busy_state_without_side_effects() {
        let probe = WindowsActivityProbe;
        assert!(probe.idle_for().is_some());
        let _ = probe.display_busy();
    }
}
