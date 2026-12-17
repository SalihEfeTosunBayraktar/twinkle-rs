use std::collections::HashSet;

use crate::backend::ddc_ci::DdcMonitorSample;
use crate::backend::display_config::DisplayTargetInfo;
use crate::backend::fallback_names::internal_display_name;
use crate::backend::instance_id::{instance_ids_match, resolve_display_name};
use crate::backend::wmi_brightness::WmiBrightnessSample;
use crate::model::{
    BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, PERCENT_MAX,
    PERCENT_MIN,
};

// Monitör kimliğini doğru donanım yoluna yönlendiren iç rota türü
// Internal dispatch route binding a MonitorId to its hardware brightness transport
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorRoute {
    Wmi { instance_name: String },
    LcdIoctl,
    DdcCi { gdi_device_name: String },
}

// Keşif sonucu oluşan alan modeli ve yönlendirme çifti
// Paired domain MonitorInfo snapshot and its hardware routing descriptor
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredMonitor {
    pub info: MonitorInfo,
    pub route: MonitorRoute,
}

// DisplayConfig, WMI, LCD IOCTL ve DDC/CI sonuçlarını tekilleştirerek birleştirir
// Merges and deduplicates DisplayConfig, WMI, LCD IOCTL, and DDC/CI discoveries
pub fn merge_discovered_monitors(
    targets: &[DisplayTargetInfo],
    wmi_samples: &[WmiBrightnessSample],
    lcd_fallback: Option<u8>,
    ddc_samples: &[DdcMonitorSample],
) -> Vec<DiscoveredMonitor> {
    let mut seen_ids = HashSet::new();
    let mut seen_gdi = HashSet::new();
    let mut output = Vec::new();

    append_wmi_monitors(targets, wmi_samples, &mut seen_ids, &mut seen_gdi, &mut output);

    if wmi_samples.is_empty() {
        if let Some(level) = lcd_fallback {
            append_lcd_fallback(targets, level, &mut seen_ids, &mut seen_gdi, &mut output);
        }
    }

    append_ddc_monitors(targets, ddc_samples, &mut seen_ids, &mut seen_gdi, &mut output);
    output
}

// Dahili panellerin GDI adlarını toplayarak gereksiz DDC/CI yoklamalarını engeller
// Collects uppercase GDI device names of internal panels to skip futile I2C probes
pub fn internal_gdi_names(targets: &[DisplayTargetInfo]) -> HashSet<String> {
    targets
        .iter()
        .filter(|t| t.is_internal && !t.gdi_device_name.is_empty())
        .map(|t| t.gdi_device_name.to_ascii_uppercase())
        .collect()
}

fn append_wmi_monitors(
    targets: &[DisplayTargetInfo],
    wmi_samples: &[WmiBrightnessSample],
    seen_ids: &mut HashSet<String>,
    seen_gdi: &mut HashSet<String>,
    output: &mut Vec<DiscoveredMonitor>,
) {
    for sample in wmi_samples {
        let (id_str, name) = resolve_wmi_identity(targets, sample, seen_gdi);
        if !seen_ids.insert(id_str.clone()) {
            continue;
        }
        let route = MonitorRoute::Wmi {
            instance_name: sample.instance_name.clone(),
        };
        if let Some(entry) =
            build_discovered_monitor(id_str, name, MonitorBackend::Wmi, sample.brightness, None, true, route)
        {
            output.push(entry);
        }
    }
}

fn resolve_wmi_identity(
    targets: &[DisplayTargetInfo],
    sample: &WmiBrightnessSample,
    seen_gdi: &mut HashSet<String>,
) -> (String, String) {
    let matched = targets.iter().find(|t| {
        t.normalized_id == sample.normalized_id
            || instance_ids_match(&t.raw_device_path, &sample.instance_name)
    });
    match matched {
        Some(target) => {
            if !target.gdi_device_name.is_empty() {
                seen_gdi.insert(target.gdi_device_name.to_ascii_uppercase());
            }
            (target.normalized_id.clone(), target.friendly_name.clone())
        }
        // DisplayConfig eşleşmese bile aktif WMI panelini sessizce düşürme
        // Never silently drop an active WMI panel even if DisplayConfig matching fails
        None => (
            sample.normalized_id.clone(),
            resolve_display_name("", &sample.instance_name, ""),
        ),
    }
}

fn append_lcd_fallback(
    targets: &[DisplayTargetInfo],
    level: u8,
    seen_ids: &mut HashSet<String>,
    seen_gdi: &mut HashSet<String>,
    output: &mut Vec<DiscoveredMonitor>,
) {
    let (id_str, name) = match targets.iter().find(|t| t.is_internal) {
        Some(target) => {
            if !target.gdi_device_name.is_empty() {
                seen_gdi.insert(target.gdi_device_name.to_ascii_uppercase());
            }
            (target.normalized_id.clone(), target.friendly_name.clone())
        }
        None => ("INTERNAL\\LCD".to_string(), internal_display_name()),
    };

    if !seen_ids.insert(id_str.clone()) {
        return;
    }
    if let Some(entry) =
        build_discovered_monitor(id_str, name, MonitorBackend::Wmi, level, None, true, MonitorRoute::LcdIoctl)
    {
        output.push(entry);
    }
}

fn append_ddc_monitors(
    targets: &[DisplayTargetInfo],
    ddc_samples: &[DdcMonitorSample],
    seen_ids: &mut HashSet<String>,
    seen_gdi: &mut HashSet<String>,
    output: &mut Vec<DiscoveredMonitor>,
) {
    for sample in ddc_samples {
        let gdi_upper = sample.gdi_device_name.to_ascii_uppercase();
        if !gdi_upper.is_empty() && !seen_gdi.insert(gdi_upper.clone()) {
            continue;
        }
        let (id_str, name) = resolve_ddc_identity(targets, sample, &gdi_upper);
        if !seen_ids.insert(id_str.clone()) {
            continue;
        }
        let route = MonitorRoute::DdcCi {
            gdi_device_name: sample.gdi_device_name.clone(),
        };
        if let Some(entry) = build_discovered_monitor(
            id_str, name, MonitorBackend::DdcCi, sample.brightness, sample.contrast, false, route,
        ) {
            output.push(entry);
        }
    }
}

fn resolve_ddc_identity(
    targets: &[DisplayTargetInfo],
    sample: &DdcMonitorSample,
    gdi_upper: &str,
) -> (String, String) {
    let matched = targets
        .iter()
        .find(|t| t.gdi_device_name.eq_ignore_ascii_case(&sample.gdi_device_name));
    match matched {
        Some(target) => (target.normalized_id.clone(), target.friendly_name.clone()),
        None => {
            let fallback_id = format!("GDI\\{}", gdi_upper.trim_start_matches("\\\\.\\"));
            let fallback_name = if sample.description.trim().is_empty() {
                resolve_display_name("", "", &sample.gdi_device_name)
            } else {
                sample.description.trim().to_string()
            };
            (fallback_id, fallback_name)
        }
    }
}

fn build_discovered_monitor(
    id_str: String,
    name: String,
    backend: MonitorBackend,
    brightness: u8,
    contrast: Option<u8>,
    is_internal: bool,
    route: MonitorRoute,
) -> Option<DiscoveredMonitor> {
    let id = MonitorId::new(id_str).ok()?;
    Some(DiscoveredMonitor {
        info: MonitorInfo {
            id,
            name,
            backend,
            status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(brightness, PERCENT_MIN, PERCENT_MAX),
            contrast: contrast.map(|c| BrightnessLevel::clamped(c, PERCENT_MIN, PERCENT_MAX)),
            is_internal,
        },
        route,
    })
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
