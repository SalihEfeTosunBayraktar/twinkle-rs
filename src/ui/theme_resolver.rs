use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    REG_DWORD, REG_VALUE_TYPE,
};

use crate::config::{ThemeConfig, ThemePalette};
use crate::model::ThemeMode;

// Windows kişiselleştirme kayıt defteri yol ve değer adları
// Windows Personalize registry path and value names
const PERSONALIZE_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const APPS_LIGHT_VALUE: &str = "AppsUseLightTheme";
const SYSTEM_LIGHT_VALUE: &str = "SystemUsesLightTheme";

// Çözümlenmiş somut tema / Resolved concrete theme
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ResolvedTheme {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

// Kullanıcı tercihini ve sistem ayarını tek bir somut temaya indirger
// Resolves user theme preference and OS setting into a single concrete theme
pub fn resolve_theme(mode: ThemeMode, system_apps_light: bool) -> ResolvedTheme {
    match mode {
        ThemeMode::Light => ResolvedTheme::Light,
        ThemeMode::Dark => ResolvedTheme::Dark,
        ThemeMode::System => {
            if system_apps_light {
                ResolvedTheme::Light
            } else {
                ResolvedTheme::Dark
            }
        }
    }
}

pub fn select_palette(theme: &ThemeConfig, resolved: ResolvedTheme) -> &ThemePalette {
    match resolved {
        ResolvedTheme::Light => &theme.light,
        ResolvedTheme::Dark => &theme.dark,
    }
}

// Windows uygulama temasının açık olup olmadığını okur (okunamazsa koyu varsayar)
// Reads whether Windows apps use light theme (defaults to dark if unavailable)
pub fn read_windows_apps_light_theme() -> bool {
    read_personalize_dword(APPS_LIGHT_VALUE).is_some_and(|val| val != 0)
}

// Görev çubuğu kontrastı için Windows sistem temasının açık olup olmadığını okur
// Reads whether Windows taskbar/system uses light theme for tray icon contrast
pub fn read_windows_system_light_theme() -> bool {
    read_personalize_dword(SYSTEM_LIGHT_VALUE).is_some_and(|val| val != 0)
}

fn read_personalize_dword(value_name: &str) -> Option<u32> {
    let subkey = to_wide_null(PERSONALIZE_SUBKEY);
    let mut handle = HKEY::default();
    // SAFETY: subkey is NUL-terminated UTF-16 and handle is a valid out-pointer.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut handle,
        )
    };
    if open_status != ERROR_SUCCESS {
        return None;
    }

    let result = query_dword_value(handle, value_name);
    // SAFETY: handle was successfully opened by RegOpenKeyExW above.
    unsafe {
        let _ = RegCloseKey(handle);
    }
    result
}

fn query_dword_value(handle: HKEY, value_name: &str) -> Option<u32> {
    let wide_name = to_wide_null(value_name);
    let mut data: u32 = 0;
    let mut data_size = std::mem::size_of::<u32>() as u32;
    let mut reg_type = REG_VALUE_TYPE::default();
    // SAFETY: Buffers are valid for data_size bytes and wide_name is NUL-terminated UTF-16.
    let status = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut data_size),
        )
    };
    if status == ERROR_SUCCESS && reg_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMBEDDED_THEME_TOML: &str = include_str!("../../config/theme.toml");

    #[test]
    fn resolve_theme_respects_explicit_and_system_modes() {
        assert_eq!(resolve_theme(ThemeMode::Light, false), ResolvedTheme::Light);
        assert_eq!(resolve_theme(ThemeMode::Dark, true), ResolvedTheme::Dark);
        assert_eq!(resolve_theme(ThemeMode::System, true), ResolvedTheme::Light);
        assert_eq!(resolve_theme(ThemeMode::System, false), ResolvedTheme::Dark);
    }

    #[test]
    fn select_palette_picks_matching_theme_palette() {
        let theme = ThemeConfig::from_toml_str(EMBEDDED_THEME_TOML).unwrap();
        assert_eq!(
            select_palette(&theme, ResolvedTheme::Light).surface,
            theme.light.surface
        );
        assert_eq!(
            select_palette(&theme, ResolvedTheme::Dark).surface,
            theme.dark.surface
        );
    }
}
