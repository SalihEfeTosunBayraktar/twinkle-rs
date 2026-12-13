use std::collections::HashSet;

use windows::Win32::Devices::Display::PHYSICAL_MONITOR;

use crate::backend::ddc_handles::{
    enumerate_hmonitors, find_hmonitor_by_gdi, PhysicalMonitorsGuard,
};
use crate::backend::ddc_helpers::{retry_with_backoff, MonitorRateLimiter};
use crate::backend::ddc_vcp::{read_handle_feature, write_handle_feature, DdcFeature};
use crate::backend::display_config::utf16_slice_to_string;
use crate::config::TimingConfig;
use crate::model::{AppError, PERCENT_MAX};

// Keşfedilen bir DDC/CI harici monitör örneği / Discovered external DDC/CI monitor sample
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdcMonitorSample {
    pub gdi_device_name: String,
    pub description: String,
    pub brightness: u8,
    pub contrast: Option<u8>,
}

// Dahili panelleri atlayarak tüm DDC/CI destekli harici monitörleri yoklar
// Probes all DDC/CI-capable external monitors while skipping known internal GDI devices
pub fn probe_ddc_monitors(
    skip_gdi_names: &HashSet<String>,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Vec<DdcMonitorSample> {
    let mut results = Vec::new();
    for entry in enumerate_hmonitors() {
        let gdi_upper = entry.gdi_device_name.to_ascii_uppercase();
        if skip_gdi_names.contains(&gdi_upper) {
            continue;
        }
        if let Ok((description, brightness, contrast)) =
            probe_hmonitor_with_retry(&entry.gdi_device_name, timing, limiter)
        {
            results.push(DdcMonitorSample {
                gdi_device_name: entry.gdi_device_name,
                description,
                brightness,
                contrast,
            });
        }
    }
    results
}

pub fn read_ddc_brightness(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<u8, AppError> {
    read_ddc_feature(gdi_device_name, DdcFeature::Brightness, timing, limiter)
}

pub fn write_ddc_brightness(
    gdi_device_name: &str,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<(), AppError> {
    write_ddc_feature(gdi_device_name, DdcFeature::Brightness, percent, timing, limiter)
}

pub fn read_ddc_contrast(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<Option<u8>, AppError> {
    Ok(read_ddc_feature(gdi_device_name, DdcFeature::Contrast, timing, limiter).ok())
}

pub fn write_ddc_contrast(
    gdi_device_name: &str,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<(), AppError> {
    write_ddc_feature(gdi_device_name, DdcFeature::Contrast, percent, timing, limiter)
}

fn probe_hmonitor_with_retry(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<(String, u8, Option<u8>), AppError> {
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, false, |phys| {
            let desc_buf = phys.szPhysicalMonitorDescription;
            let desc = utf16_slice_to_string(&desc_buf);
            let brightness =
                read_handle_feature(phys.hPhysicalMonitor, DdcFeature::Brightness, gdi_device_name)?;
            // Kontrast desteği opsiyoneldir; başarısız olursa keşfi asla bozmaz
            // Contrast support is optional and must never fail monitor discovery
            limiter.wait_turn(gdi_device_name);
            let contrast =
                read_handle_feature(phys.hPhysicalMonitor, DdcFeature::Contrast, gdi_device_name).ok();
            Ok((desc, brightness, contrast))
        })
    })
}

fn read_ddc_feature(
    gdi_device_name: &str,
    feature: DdcFeature,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<u8, AppError> {
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, false, |phys| {
            read_handle_feature(phys.hPhysicalMonitor, feature, gdi_device_name)
        })
    })
}

fn write_ddc_feature(
    gdi_device_name: &str,
    feature: DdcFeature,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<(), AppError> {
    let clamped = percent.min(PERCENT_MAX);
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, true, |phys| {
            write_handle_feature(phys.hPhysicalMonitor, feature, clamped, gdi_device_name)
        })
    })
}

fn with_physical_handle<T>(
    gdi_device_name: &str,
    limiter: &MonitorRateLimiter,
    is_write: bool,
    f: impl FnOnce(&PHYSICAL_MONITOR) -> Result<T, AppError>,
) -> Result<T, AppError> {
    limiter.wait_turn(gdi_device_name);
    let make_err = |reason: &str| {
        if is_write {
            AppError::BrightnessWrite { monitor: gdi_device_name.to_string(), reason: reason.to_string() }
        } else {
            AppError::BrightnessRead { monitor: gdi_device_name.to_string(), reason: reason.to_string() }
        }
    };
    let hmonitor = find_hmonitor_by_gdi(gdi_device_name).ok_or_else(|| make_err("matching HMONITOR not found"))?;
    let guard = PhysicalMonitorsGuard::open(hmonitor)?;
    let phys = guard.first().ok_or_else(|| make_err("no physical monitor handle available"))?;
    f(phys)
}
