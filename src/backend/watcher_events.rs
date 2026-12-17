use std::mem::size_of;
use std::sync::atomic::Ordering;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Power::POWERBROADCAST_SETTING;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, GWLP_USERDATA, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND,
    PBT_POWERSETTINGCHANGE,
};

use crate::backend::watcher_filter::{
    classify_device_change, display_state_needs_refresh, DeviceChangeAction,
};
use crate::backend::watcher_win32::{
    current_topology_hash, schedule_debounce, WatcherState, GUID_CONSOLE_DISPLAY_STATE,
};

// Uyanma her zaman, ekran durumu değişimi yalnızca "açık" olduğunda yeniden keşfi tetikler
// Resume always matters; a display-state change matters only when the display turns on
pub(crate) fn is_relevant_power_event(event: u32, lparam: LPARAM) -> bool {
    match event {
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => true,
        // SAFETY: For PBT_POWERSETTINGCHANGE, lparam points to a POWERBROADCAST_SETTING.
        PBT_POWERSETTINGCHANGE => unsafe { power_setting_turns_display_on(lparam) },
        _ => false,
    }
}

unsafe fn power_setting_turns_display_on(lparam: LPARAM) -> bool {
    let ptr = lparam.0 as *const POWERBROADCAST_SETTING;
    if ptr.is_null() || (*ptr).PowerSetting != GUID_CONSOLE_DISPLAY_STATE {
        return false;
    }
    let len = ((*ptr).DataLength as usize).min(size_of::<u32>());
    let data = std::slice::from_raw_parts((*ptr).Data.as_ptr(), len);
    display_state_needs_refresh(data)
}

pub(crate) unsafe fn on_device_change(hwnd: HWND, event: u32) {
    match classify_device_change(event) {
        DeviceChangeAction::Refresh => schedule_debounce(hwnd),
        DeviceChangeAction::CheckTopology if topology_changed(hwnd) => schedule_debounce(hwnd),
        _ => {}
    }
}

unsafe fn topology_changed(hwnd: HWND) -> bool {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WatcherState;
    match (ptr.as_ref(), current_topology_hash()) {
        (Some(state), Some(now)) => state.topology.load(Ordering::SeqCst) != now,
        _ => false,
    }
}
