use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::backend::display_config::DisplayTargetInfo;

// WM_DEVICECHANGE olayının ne yapılacağını belirleyen karar
// Decision for a WM_DEVICECHANGE event
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceChangeAction {
    Refresh,
    CheckTopology,
    Ignore,
}

const DBT_DEVNODES_CHANGED: u32 = 0x0007;
const DBT_DEVICEARRIVAL: u32 = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: u32 = 0x8004;

// Yalnızca monitör arayüzü gelişi/kaldırılışı yeniden keşfi tetikler; DEVNODES topoloji özetiyle doğrulanır
// Only monitor-interface arrival/removal refreshes; DEVNODES is verified against a topology hash
pub fn classify_device_change(event: u32) -> DeviceChangeAction {
    match event {
        DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE => DeviceChangeAction::Refresh,
        DBT_DEVNODES_CHANGED => DeviceChangeAction::CheckTopology,
        _ => DeviceChangeAction::Ignore,
    }
}

// Konsol ekran durumu: 0 kapalı, 1 açık, 2 loş; yalnızca "açık" yeniden keşfe değer
// Console display state: 0 off, 1 on, 2 dimmed; only "on" warrants a refresh
pub fn display_state_needs_refresh(data: &[u8]) -> bool {
    data.first().is_some_and(|state| *state == 1)
}

// Sıralı kimlik/GDI adlarından ucuz bir topoloji özeti üretir
// Cheap order-independent hash of the active display topology
pub fn topology_hash(targets: &[DisplayTargetInfo]) -> u64 {
    let mut keys: Vec<(&str, String)> = targets
        .iter()
        .map(|t| (t.normalized_id.as_str(), t.gdi_device_name.to_ascii_uppercase()))
        .collect();
    keys.sort();
    let mut hasher = DefaultHasher::new();
    keys.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: &str, gdi: &str) -> DisplayTargetInfo {
        DisplayTargetInfo {
            normalized_id: id.to_string(),
            raw_device_path: String::new(),
            friendly_name: String::new(),
            gdi_device_name: gdi.to_string(),
            is_internal: false,
        }
    }

    #[test]
    fn only_monitor_arrival_and_removal_refresh_directly() {
        assert_eq!(classify_device_change(0x8000), DeviceChangeAction::Refresh);
        assert_eq!(classify_device_change(0x8004), DeviceChangeAction::Refresh);
        assert_eq!(classify_device_change(0x0007), DeviceChangeAction::CheckTopology);
        assert_eq!(classify_device_change(0x8001), DeviceChangeAction::Ignore);
        assert_eq!(classify_device_change(0x0018), DeviceChangeAction::Ignore);
    }

    #[test]
    fn display_off_and_dim_are_ignored_but_on_refreshes() {
        assert!(!display_state_needs_refresh(&[0]));
        assert!(!display_state_needs_refresh(&[2]));
        assert!(display_state_needs_refresh(&[1, 0, 0, 0]));
        assert!(!display_state_needs_refresh(&[]));
    }

    #[test]
    fn topology_hash_ignores_order_and_detects_changes() {
        let a = [target("A", r"\\.\DISPLAY1"), target("B", r"\\.\DISPLAY2")];
        let b = [target("B", r"\\.\display2"), target("A", r"\\.\DISPLAY1")];
        assert_eq!(topology_hash(&a), topology_hash(&b));
        assert_ne!(topology_hash(&a), topology_hash(&a[..1]));
    }
}
