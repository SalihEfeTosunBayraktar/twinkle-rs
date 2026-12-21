use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostMessageW, TranslateMessage, MSG, WM_CLOSE,
};

use crate::backend::watcher_win32::{
    create_hidden_window, current_topology_hash, register_notifications, WatcherState,
};
use crate::model::AppError;

// Ekran tak-çıkar veya uyku/uyanma sonrası yayılan topoloji olayı
// Topology event emitted after display hotplug, mode change, or sleep/wake resume
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayEvent {
    TopologyChanged,
}

// Arka planda gizli Win32 penceresiyle ekran/güç olaylarını izleyen yönetici
// Background Win32 hidden-window watcher monitoring display hotplug and power resume events
pub struct DisplayWatcher {
    hwnd_raw: Arc<AtomicIsize>,
    thread: Option<JoinHandle<()>>,
}

impl DisplayWatcher {
    pub fn start(debounce_ms: u64) -> Result<(Self, Receiver<DisplayEvent>), AppError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AppError>>();
        let hwnd_raw = Arc::new(AtomicIsize::new(0));
        let hwnd_slot = Arc::clone(&hwnd_raw);
        let clamped_debounce = debounce_ms.clamp(1, u64::from(u32::MAX)) as u32;

        let handle = thread::Builder::new()
            .name("rustytwinkles-display-watcher".to_string())
            .spawn(move || {
                run_watcher_loop(tx, clamped_debounce, hwnd_slot, ready_tx);
            })
            .map_err(|err| AppError::DisplayDiscovery(format!("watcher thread failed: {err}")))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok((
                Self {
                    hwnd_raw,
                    thread: Some(handle),
                },
                rx,
            )),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err(AppError::DisplayDiscovery(
                    "watcher thread exited before initialization".to_string(),
                ))
            }
        }
    }

    pub fn stop(&mut self) {
        let raw = self.hwnd_raw.swap(0, Ordering::SeqCst);
        if raw != 0 {
            let hwnd = HWND(raw as *mut c_void);
            // SAFETY: Posts WM_CLOSE to our own hidden watcher window on its message loop thread.
            let _ = unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for DisplayWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_watcher_loop(
    sender: Sender<DisplayEvent>,
    debounce_ms: u32,
    hwnd_slot: Arc<AtomicIsize>,
    ready_tx: Sender<Result<(), AppError>>,
) {
    let state = Box::new(WatcherState {
        sender,
        debounce_ms,
        topology: AtomicU64::new(current_topology_hash().unwrap_or_default()),
    });
    let state_ptr = Box::into_raw(state);

    let hwnd = match create_hidden_window(state_ptr) {
        Ok(hwnd) => hwnd,
        Err(err) => {
            // SAFETY: Window creation failed before WM_CREATE could take ownership.
            unsafe { drop(Box::from_raw(state_ptr)) };
            let _ = ready_tx.send(Err(err));
            return;
        }
    };

    hwnd_slot.store(hwnd.0 as isize, Ordering::SeqCst);
    let _guards = register_notifications(hwnd);
    let _ = ready_tx.send(Ok(()));

    pump_messages();

    hwnd_slot.store(0, Ordering::SeqCst);
    // SAFETY: Message loop has ended and window is destroyed; reclaim WatcherState.
    unsafe { drop(Box::from_raw(state_ptr)) };
}

// GetMessageW hata durumunda -1 döndürür; .0 > 0 kontrolü sonsuz döngüyü önler
// GetMessageW returns -1 on error; checking .0 > 0 prevents an infinite loop
fn pump_messages() {
    let mut msg = MSG::default();
    // SAFETY: Standard Win32 message pump for the thread's hidden window.
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watcher_starts_and_stops_cleanly() {
        let (mut watcher, _rx) = DisplayWatcher::start(50).expect("watcher should start");
        watcher.stop();
    }
}
