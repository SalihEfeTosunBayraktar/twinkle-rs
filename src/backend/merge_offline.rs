use std::collections::HashSet;

use crate::backend::display_config::DisplayTargetInfo;
use crate::backend::merge::DiscoveredMonitor;
use crate::model::MonitorStatus;

// Topolojide hala görünen ama bu turda yoklanamayan monitörleri son bilinen değerleriyle Offline tutar
// Keeps monitors still in the topology but missing from this probe as Offline with last known values
pub fn keep_offline_monitors(
    targets: &[DisplayTargetInfo],
    previous: &[DiscoveredMonitor],
    merged: &mut Vec<DiscoveredMonitor>,
) {
    let present: HashSet<String> = merged.iter().map(|m| m.info.id.to_string()).collect();
    for old in previous {
        let id = old.info.id.to_string();
        let in_topology = targets.iter().any(|t| t.normalized_id == id);
        if in_topology && !present.contains(&id) {
            let mut kept = old.clone();
            kept.info.status = MonitorStatus::Offline;
            merged.push(kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::merge::MonitorRoute;
    use crate::model::{BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo};

    fn target(id: &str) -> DisplayTargetInfo {
        DisplayTargetInfo {
            normalized_id: id.to_string(),
            raw_device_path: String::new(),
            friendly_name: id.to_string(),
            gdi_device_name: String::new(),
            is_internal: false,
        }
    }

    fn known(id: &str, brightness: u8) -> DiscoveredMonitor {
        DiscoveredMonitor {
            info: MonitorInfo {
                id: MonitorId::new(id.to_string()).unwrap(),
                name: id.to_string(),
                backend: MonitorBackend::DdcCi,
                status: MonitorStatus::Online,
                brightness: BrightnessLevel::clamped(brightness, 0, 100),
                contrast: None,
                is_internal: false,
            },
            route: MonitorRoute::DdcCi { gdi_device_name: r"\\.\DISPLAY2".to_string() },
        }
    }

    #[test]
    fn failed_probe_keeps_known_monitor_offline_with_last_values() {
        let mut merged = vec![known("A", 30)];
        keep_offline_monitors(&[target("A"), target("B")], &[known("A", 30), known("B", 77)], &mut merged);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[1].info.status, MonitorStatus::Offline);
        assert_eq!(merged[1].info.brightness.value(), 77);
        assert_eq!(merged[0].info.status, MonitorStatus::Online);
    }

    #[test]
    fn unplugged_monitor_is_dropped() {
        let mut merged = vec![known("A", 30)];
        keep_offline_monitors(&[target("A")], &[known("A", 30), known("B", 77)], &mut merged);
        assert_eq!(merged.len(), 1);
    }

    #[test]
    fn never_probed_monitor_is_not_invented() {
        let mut merged = Vec::new();
        keep_offline_monitors(&[target("B")], &[], &mut merged);
        assert!(merged.is_empty());
    }
}
