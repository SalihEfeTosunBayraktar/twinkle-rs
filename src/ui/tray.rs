use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, SetForegroundWindow,
    TrackPopupMenuEx, HICON, HMENU, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_RIGHTALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_NULL, PostMessageW,
};

use crate::config::{LocaleBundle, RgbaColor, ThemeConfig};
use crate::model::AppError;
use crate::ui::tray_presets::{append_presets_submenu, MenuPreset};
use crate::ui::tray_icon_art::{create_sun_icon, tray_icon_size_px};
use crate::ui::tray_wheel::{clamp_utf16, TRAY_TIP_MAX_UTF16};

// Tepsi simgesi geri çağırım iletisi ve menü komut kimlikleri
// Tray callback message ID and native context menu command IDs
pub const WM_APP_TRAY: u32 = WM_APP + 1;
pub const CMD_OPEN_PANEL: usize = 1001;
pub const CMD_REFRESH: usize = 1002;
pub const CMD_TOGGLE_LINK: usize = 1003;
pub const CMD_SETTINGS: usize = 1004;
pub const CMD_EXIT: usize = 1005;

pub const TRAY_ICON_UID: u32 = 1;

// Windows sistem tepsisi simgesini RAII ile yöneten yapı
// RAII wrapper owning the Windows system tray icon and its programmatic HICON
pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    tooltip: String,
    light_fg: RgbaColor,
    dark_fg: RgbaColor,
    installed: bool,
}

impl TrayIcon {
    pub fn install(
        hwnd: HWND,
        tooltip: &str,
        light_taskbar: bool,
        theme: &ThemeConfig,
    ) -> Result<Self, AppError> {
        let light_fg = theme.light.text_primary;
        let dark_fg = theme.dark.text_primary;
        let hicon = create_sun_icon(if light_taskbar { light_fg } else { dark_fg }, tray_icon_size_px())?;
        let clamped_tip = clamp_utf16(tooltip, TRAY_TIP_MAX_UTF16);
        let data = build_notify_data(hwnd, hicon, &clamped_tip);
        // SAFETY: data is properly initialized with cbSize and valid HWND/HICON.
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool();
        if !ok {
            unsafe {
                let _ = DestroyIcon(hicon);
            }
            return Err(AppError::Ui("Shell_NotifyIconW(NIM_ADD) failed".into()));
        }
        Ok(Self {
            hwnd,
            hicon,
            tooltip: clamped_tip,
            light_fg,
            dark_fg,
            installed: true,
        })
    }

    // Aktif tepsi hedefi veya parlaklık değiştiğinde sistem tepsisi ipucunu günceller
    // Updates the live system tray tooltip when target monitor or brightness changes
    pub fn update_tooltip(&mut self, tooltip: &str) {
        let clamped = clamp_utf16(tooltip, TRAY_TIP_MAX_UTF16);
        if !self.installed || self.tooltip == clamped {
            return;
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_UID,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        write_tooltip_units(&mut data.szTip, &clamped);
        // SAFETY: Updates NIF_TIP on our registered tray icon with NUL-terminated UTF-16 text.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
            self.tooltip = clamped;
        }
    }

    // Explorer yeniden başladıktan sonra simgeyi kabuğa yeniden ekler; zaten varsa değiştirir
    // Re-registers the icon with a restarted shell; falls back to modify if it still exists
    pub fn re_add(&mut self) -> bool {
        let data = build_notify_data(self.hwnd, self.hicon, &self.tooltip);
        // SAFETY: data is fully initialized with our own HWND/HICON.
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool()
            || unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool();
        self.installed = ok;
        ok
    }

    // Görev çubuğu teması veya DPI değiştiğinde simgeyi güncel renk ve boyutta yeniden üretir
    // Rebuilds the sun HICON at the current color and DPI-correct size (theme or DPI change)
    pub fn rebuild_icon(&mut self, light_taskbar: bool) {
        let fg = if light_taskbar { self.light_fg } else { self.dark_fg };
        let Ok(next_icon) = create_sun_icon(fg, tray_icon_size_px()) else {
            return;
        };
        let data = build_notify_data(self.hwnd, next_icon, &self.tooltip);
        // SAFETY: Updates existing tray icon with newly created HICON.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
            let old = std::mem::replace(&mut self.hicon, next_icon);
            unsafe {
                let _ = DestroyIcon(old);
            }
        } else {
            unsafe {
                let _ = DestroyIcon(next_icon);
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.installed {
            let data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_ICON_UID,
                ..Default::default()
            };
            // SAFETY: Removes our own tray icon on shutdown so no ghost icon lingers.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            self.installed = false;
        }
        if !self.hicon.is_invalid() {
            unsafe {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

// Sağ tıklamada yerelleştirilmiş yerel Win32 bağlam menüsünü açar
// Displays localized native Win32 context menu at the current cursor position
pub fn show_context_menu(hwnd: HWND, locale: &LocaleBundle, linked: bool, presets: &[MenuPreset]) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    let link_text = if linked {
        &locale.tray.unlink_displays
    } else {
        &locale.tray.link_displays
    };
    append_item(menu, CMD_OPEN_PANEL, &locale.tray.open_panel);
    append_item(menu, CMD_REFRESH, &locale.tray.refresh_monitors);
    append_item(menu, CMD_TOGGLE_LINK, link_text);
    append_presets_submenu(menu, &locale.presets.tray_submenu, presets);
    append_item(menu, CMD_SETTINGS, &locale.tray.settings);
    unsafe {
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    }
    append_item(menu, CMD_EXIT, &locale.tray.exit);

    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenuEx(
            menu,
            (TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        // Menü dışı tıklamada menünün kapanmasını güvenceye alır (TrackPopupMenu belgesi)
        // Ensures the menu dismisses on an outside click (documented TrackPopupMenu requirement)
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

fn append_item(menu: HMENU, id: usize, label: &str) {
    let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(wide.as_ptr()));
    }
}

fn build_notify_data(hwnd: HWND, hicon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_UID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: hicon,
        ..Default::default()
    };
    write_tooltip_units(&mut data.szTip, tooltip);
    data
}

fn write_tooltip_units(buf: &mut [u16; 128], tooltip: &str) {
    let clamped = clamp_utf16(tooltip, TRAY_TIP_MAX_UTF16);
    for (slot, ch) in buf.iter_mut().zip(clamped.encode_utf16()) {
        *slot = ch;
    }
}
