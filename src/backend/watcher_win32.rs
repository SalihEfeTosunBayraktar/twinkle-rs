use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification, HPOWERNOTIFY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, KillTimer, PostQuitMessage,
    RegisterClassExW, RegisterDeviceNotificationW, SetTimer, SetWindowLongPtrW,
    UnregisterDeviceNotification, CREATESTRUCTW, DBT_DEVTYP_DEVICEINTERFACE,
    DEVICE_NOTIFY_WINDOW_HANDLE, DEV_BROADCAST_DEVICEINTERFACE_W, GWLP_USERDATA, HDEVNOTIFY,
    REGISTER_NOTIFICATION_FLAGS, WINDOW_EX_STYLE, WM_CLOSE, WM_CREATE, WM_DESTROY,
    WM_DEVICECHANGE, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WM_TIMER, WNDCLASSEXW, WS_OVERLAPPED,
};

use crate::backend::display_config::query_active_displays;
use crate::backend::watcher::DisplayEvent;
use crate::backend::watcher_events::{is_relevant_power_event, on_device_change};
use crate::backend::watcher_filter::topology_hash;
use crate::model::AppError;

// Standart Windows monitör ve konsol ekran güç durumu GUID sabitleri
// Standard Windows GUID_DEVINTERFACE_MONITOR and GUID_CONSOLE_DISPLAY_STATE constants
const GUID_DEVINTERFACE_MONITOR: GUID = GUID::from_u128(0xe6f0_7b5f_ee97_4a90_b076_33f5_7bf4_eaa7);
pub(crate) const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe6_9556_704a_47a0_8f24_c28d_936f_da47);
const DEBOUNCE_TIMER_ID: usize = 1;
const WATCHER_CLASS_NAME: PCWSTR = w!("RustyTwinklesDisplayWatcherWindow");

pub(crate) struct WatcherState {
    pub(crate) sender: Sender<DisplayEvent>,
    pub(crate) debounce_ms: u32,
    pub(crate) topology: AtomicU64,
}

// Etkin ekran topolojisinin güncel özetini döndürür (sorgu başarısızsa None)
// Returns the current active-topology hash, or None when the query fails
pub(crate) fn current_topology_hash() -> Option<u64> {
    query_active_displays().ok().map(|t| topology_hash(&t))
}

// Cihaz ve güç bildirim kayıtlarını pencere kapanırken serbest bırakan RAII koruyucu
// RAII guard unregistering Win32 device and power notifications on thread exit
pub(crate) struct NotificationGuards {
    device: Option<HDEVNOTIFY>,
    power: Option<HPOWERNOTIFY>,
}

impl Drop for NotificationGuards {
    fn drop(&mut self) {
        if let Some(handle) = self.device.take() {
            // SAFETY: Handle returned by RegisterDeviceNotificationW.
            let _ = unsafe { UnregisterDeviceNotification(handle) };
        }
        if let Some(handle) = self.power.take() {
            // SAFETY: Handle returned by RegisterPowerSettingNotification.
            let _ = unsafe { UnregisterPowerSettingNotification(handle) };
        }
    }
}

// Yayın mesajlarını (WM_DISPLAYCHANGE, WM_POWERBROADCAST) alabilen gizli üst düzey pencere açar
// Creates a hidden top-level window (not HWND_MESSAGE) so broadcast display/power events arrive
pub(crate) fn create_hidden_window(state_ptr: *mut WatcherState) -> Result<HWND, AppError> {
    // SAFETY: Queries current executable module handle for window class registration.
    let hmodule = unsafe { GetModuleHandleW(None) }
        .map_err(|err| AppError::DisplayDiscovery(format!("GetModuleHandleW failed: {err}")))?;
    let hinstance = HINSTANCE(hmodule.0);

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(watcher_wnd_proc),
        hInstance: hinstance,
        lpszClassName: WATCHER_CLASS_NAME,
        ..Default::default()
    };
    // SAFETY: RegisterClassExW is idempotent if class already exists in this process.
    unsafe { RegisterClassExW(&wc) };

    // SAFETY: state_ptr stays valid until after GetMessageW loop terminates.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            WATCHER_CLASS_NAME,
            w!("RustyTwinkles-watcher"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            Some(state_ptr.cast::<c_void>()),
        )
    }
    .map_err(|err| AppError::DisplayDiscovery(format!("CreateWindowExW failed: {err}")))?;

    Ok(hwnd)
}

pub(crate) fn register_notifications(hwnd: HWND) -> NotificationGuards {
    let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
        dbcc_size: size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
        dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE.0,
        dbcc_classguid: GUID_DEVINTERFACE_MONITOR,
        ..Default::default()
    };

    // SAFETY: Filter struct matches DEV_BROADCAST_DEVICEINTERFACE_W layout.
    let device = unsafe {
        RegisterDeviceNotificationW(
            HANDLE(hwnd.0),
            (&filter as *const DEV_BROADCAST_DEVICEINTERFACE_W).cast::<c_void>(),
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    }
    .ok();

    // SAFETY: Registers console display power state notifications for our hidden HWND.
    let power = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_CONSOLE_DISPLAY_STATE,
            REGISTER_NOTIFICATION_FLAGS(DEVICE_NOTIFY_WINDOW_HANDLE.0),
        )
    }
    .ok();

    NotificationGuards { device, power }
}

unsafe extern "system" fn watcher_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            schedule_debounce(hwnd);
            LRESULT(0)
        }
        WM_DEVICECHANGE => {
            on_device_change(hwnd, wparam.0 as u32);
            LRESULT(1)
        }
        WM_POWERBROADCAST if is_relevant_power_event(wparam.0 as u32, lparam) => {
            schedule_debounce(hwnd);
            LRESULT(1)
        }
        WM_TIMER if wparam.0 == DEBOUNCE_TIMER_ID => {
            let _ = KillTimer(hwnd, DEBOUNCE_TIMER_ID);
            emit_topology_changed(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub(crate) unsafe fn schedule_debounce(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WatcherState;
    if !ptr.is_null() {
        let state = &*ptr;
        let _ = SetTimer(hwnd, DEBOUNCE_TIMER_ID, state.debounce_ms, None);
    }
}

unsafe fn emit_topology_changed(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WatcherState;
    if !ptr.is_null() {
        let state = &*ptr;
        if let Some(now) = current_topology_hash() {
            state.topology.store(now, Ordering::SeqCst);
        }
        let _ = state.sender.send(DisplayEvent::TopologyChanged);
    }
}
