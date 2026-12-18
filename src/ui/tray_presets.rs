use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, HMENU, MF_CHECKED, MF_POPUP, MF_STRING, MF_UNCHECKED,
};

use crate::model::preset::is_active;
use crate::model::{MonitorInfo, Preset};

// Ön ayar menü komut kimliklerinin tabanı; sabit menü kimliklerinden büyüktür
// Base of the preset menu command ids; above the fixed menu ids
pub const CMD_PRESET_BASE: usize = 2000;

// Menüde gösterilecek ön ayar: ad ve etkin mi / One preset entry for the menu: name and active flag
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuPreset {
    pub name: String,
    pub active: bool,
}

pub fn menu_presets(presets: &[Preset], monitors: &[MonitorInfo]) -> Vec<MenuPreset> {
    presets
        .iter()
        .map(|p| MenuPreset { name: p.name.clone(), active: is_active(p, monitors) })
        .collect()
}

// Menü komut kimliğinden ön ayar dizini; menü dışı kimliklerde None / Preset index for a menu command id
pub fn preset_index(cmd: usize, count: usize) -> Option<usize> {
    cmd.checked_sub(CMD_PRESET_BASE).filter(|i| *i < count)
}

// "&" menüde hızlandırıcı sayılır; ad olduğu gibi görünsün diye ikilenir / "&" marks an accelerator, so names double it
pub fn menu_label(name: &str) -> String {
    name.replace('&', "&&")
}

// "Ön ayarlar" alt menüsünü ekler; ön ayar yoksa hiçbir şey eklemez
// Appends the Presets submenu; nothing is added when there are no presets
pub fn append_presets_submenu(menu: HMENU, title: &str, presets: &[MenuPreset]) {
    if presets.is_empty() {
        return;
    }
    let Ok(sub) = (unsafe { CreatePopupMenu() }) else { return };
    for (idx, preset) in presets.iter().enumerate() {
        let check = if preset.active { MF_CHECKED } else { MF_UNCHECKED };
        append(sub, MF_STRING | check, CMD_PRESET_BASE + idx, &menu_label(&preset.name));
    }
    // Alt menü, üst menü yok edilince birlikte serbest kalır / The submenu is freed together with its parent menu
    append(menu, MF_POPUP, sub.0 as usize, title);
}

fn append(menu: HMENU, flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS, id: usize, label: &str) {
    let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: label is NUL-terminated UTF-16 that outlives the call; the menu handle is live.
    unsafe {
        let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_ids_map_back_to_preset_indexes_within_range() {
        assert_eq!(preset_index(CMD_PRESET_BASE, 3), Some(0));
        assert_eq!(preset_index(CMD_PRESET_BASE + 2, 3), Some(2));
        assert_eq!(preset_index(CMD_PRESET_BASE + 3, 3), None);
        assert_eq!(preset_index(1005, 3), None);
    }

    #[test]
    fn ampersands_are_doubled_so_they_are_not_accelerators() {
        assert_eq!(menu_label("Tom & Jerry"), "Tom && Jerry");
        assert_eq!(menu_label("Night"), "Night");
    }
}
