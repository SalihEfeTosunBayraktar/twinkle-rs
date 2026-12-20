use std::cell::RefCell;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, TrackPopupMenu, MF_CHECKED, MF_STRING, TPM_LEFTALIGN, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TPM_TOPALIGN,
};

use crate::ui::settings_window::page::MenuEntry;
use crate::ui::settings_window::state::MenuRequest;
use crate::ui::settings_window::window::SettingsWindowApp;
use crate::ui::state::UiCommand;
use crate::ui::window_win32::{dip_to_px, to_wide_null, window_dpi};

// Denetimin hemen altında yerel açılır menü gösterir ve seçilen satırın komutunu döner (iptalde None)
// Shows a native popup menu right under the control and returns the picked row's command (None when dismissed)
pub fn show_menu(hwnd: HWND, request: &MenuRequest) -> Option<UiCommand> {
    let dpi = window_dpi(hwnd);
    let mut at = POINT { x: dip_to_px(request.anchor.left, dpi), y: dip_to_px(request.anchor.bottom, dpi) };
    // SAFETY: Plain Win32 menu calls on our own window; the menu is destroyed before returning.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, entry) in request.entries.iter().enumerate() {
            let label = to_wide_null(&entry.label);
            let flags = if entry.checked { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(menu, flags, i + 1, PCWSTR(label.as_ptr()));
        }
        let _ = ClientToScreen(hwnd, &mut at);
        let picked = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
        pick(&request.entries, picked.0 as usize)
    }
}

// Menüyü gösterir, seçilen komutu işçiye yollar ve pencereyi yeniden boyatır (ödünç bırakılmış durumda çağrılır)
// Shows the menu, sends the picked command to the worker and repaints (called with no borrow held)
pub fn run_menu(hwnd: HWND, cell: &RefCell<SettingsWindowApp>, request: &MenuRequest) {
    if let (Some(command), Ok(app)) = (show_menu(hwnd, request), cell.try_borrow()) {
        app.worker.send(command);
    }
    // SAFETY: Invalidates our own window.
    unsafe { let _ = InvalidateRect(hwnd, None, false); }
}

// Menü kimliğinden (1 tabanlı) komut; 0 = iptal / The command for a menu id (1-based); 0 means dismissed
fn pick(entries: &[MenuEntry], id: usize) -> Option<UiCommand> {
    id.checked_sub(1).and_then(|i| entries.get(i)).map(|e| e.command.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ProfileCommand, ProfileTarget};

    #[test]
    fn menu_ids_map_back_to_their_rows_and_zero_dismisses() {
        let entry = |label: &str| MenuEntry {
            label: label.into(), checked: false,
            command: UiCommand::Profile(ProfileCommand::SetTarget { id: label.into(), target: ProfileTarget::Brightness(1) }),
        };
        let rows = [entry("a"), entry("b")];
        assert!(pick(&rows, 0).is_none() && pick(&rows, 3).is_none());
        assert!(matches!(pick(&rows, 2), Some(UiCommand::Profile(ProfileCommand::SetTarget { id, .. })) if id == "b"));
    }
}
