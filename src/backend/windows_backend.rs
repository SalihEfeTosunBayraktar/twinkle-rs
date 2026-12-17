use std::collections::HashMap;
use std::sync::RwLock;

use tracing::warn;

use crate::backend::ddc_ci::{
    probe_ddc_monitors, read_ddc_brightness, read_ddc_contrast, write_ddc_brightness,
    write_ddc_contrast,
};
use crate::backend::ddc_helpers::MonitorRateLimiter;
use crate::backend::display_config::query_active_displays;
use crate::backend::instance_id::instance_ids_match;
use crate::backend::lcd_ioctl::{read_lcd_brightness, write_lcd_brightness};
use crate::backend::merge::{
    internal_gdi_names, merge_discovered_monitors, DiscoveredMonitor, MonitorRoute,
};
use crate::backend::merge_offline::keep_offline_monitors;
use crate::backend::wmi_brightness::{query_wmi_brightness, set_wmi_brightness};
use crate::config::TimingConfig;
use crate::model::{
    AppError, BrightnessLevel, MonitorId, MonitorInfo, PERCENT_MAX, PERCENT_MIN,
};
use crate::ports::DisplayBackend;

// DisplayConfig, WMI/LCD ve DDC/CI katmanlarını birleştiren Windows arka ucu
// Composite Windows display backend coordinating DisplayConfig, WMI/LCD, and DDC/CI
pub struct WindowsDisplayBackend {
    timing: TimingConfig,
    limiter: MonitorRateLimiter,
    routes: RwLock<HashMap<MonitorId, MonitorRoute>>,
    last_known: RwLock<Vec<DiscoveredMonitor>>,
}

impl WindowsDisplayBackend {
    pub fn new(timing: TimingConfig) -> Self {
        let limiter = MonitorRateLimiter::new(timing.ddc_min_interval_ms);
        Self {
            timing,
            limiter,
            routes: RwLock::new(HashMap::new()),
            last_known: RwLock::new(Vec::new()),
        }
    }

    // Aktif ekran topolojisini yeniden tarar ve iç yönlendirme tablosunu günceller
    // Re-scans active display topology and updates the internal monitor route table
    pub fn refresh(&self) -> Result<Vec<MonitorInfo>, AppError> {
        self.discover_monitors()
    }

    fn resolve_route(&self, id: &MonitorId) -> Result<MonitorRoute, AppError> {
        if let Some(route) = self.lookup_cached_route(id) {
            return Ok(route);
        }
        let _ = self.discover_monitors()?;
        self.lookup_cached_route(id).ok_or_else(|| {
            AppError::DisplayDiscovery(format!("monitor route not found for '{}'", id))
        })
    }

    fn lookup_cached_route(&self, id: &MonitorId) -> Option<MonitorRoute> {
        let guard = self.routes.read().ok()?;
        guard.get(id).cloned()
    }

    // Son listeyi saklar; Offline kayıtlar son bilinen değerlerini sonraki turlara taşır
    // Stores the latest list; Offline entries carry their last known values forward
    fn store_last_known(&self, merged: &[DiscoveredMonitor]) {
        if let Ok(mut guard) = self.last_known.write() {
            *guard = merged.to_vec();
        }
    }

    fn store_routes(&self, next_routes: HashMap<MonitorId, MonitorRoute>) {
        if let Ok(mut guard) = self.routes.write() {
            *guard = next_routes;
        }
    }
}

impl DisplayBackend for WindowsDisplayBackend {
    fn discover_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
        let targets = match query_active_displays() {
            Ok(list) => list,
            Err(err) => {
                warn!("DisplayConfig query failed, continuing with direct probes: {err}");
                Vec::new()
            }
        };

        let wmi_samples = match query_wmi_brightness(self.timing.wmi_timeout_ms) {
            Ok(list) => list,
            Err(err) => {
                warn!("WMI brightness query failed, will try LCD IOCTL fallback: {err}");
                Vec::new()
            }
        };

        let lcd_fallback = if wmi_samples.is_empty() {
            read_lcd_brightness().ok()
        } else {
            None
        };

        let skip_gdi = internal_gdi_names(&targets);
        let ddc_samples = probe_ddc_monitors(&skip_gdi, &self.timing, &self.limiter);
        let mut merged = merge_discovered_monitors(&targets, &wmi_samples, lcd_fallback, &ddc_samples);
        let previous = self.last_known.read().map(|g| g.clone()).unwrap_or_default();
        keep_offline_monitors(&targets, &previous, &mut merged);
        self.store_last_known(&merged);

        let mut next_routes = HashMap::with_capacity(merged.len());
        let mut infos = Vec::with_capacity(merged.len());
        for entry in merged {
            next_routes.insert(entry.info.id.clone(), entry.route);
            infos.push(entry.info);
        }
        self.store_routes(next_routes);
        Ok(infos)
    }

    fn get_brightness(&self, id: &MonitorId) -> Result<BrightnessLevel, AppError> {
        let route = self.resolve_route(id)?;
        let raw = match route {
            MonitorRoute::Wmi { instance_name } => read_wmi_or_lcd(&instance_name, self.timing.wmi_timeout_ms)?,
            MonitorRoute::LcdIoctl => read_lcd_brightness()?,
            MonitorRoute::DdcCi { gdi_device_name } => {
                read_ddc_brightness(&gdi_device_name, &self.timing, &self.limiter)?
            }
        };
        Ok(BrightnessLevel::clamped(raw, PERCENT_MIN, PERCENT_MAX))
    }

    fn set_brightness(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        let route = self.resolve_route(id)?;
        let value = level.value();
        match route {
            MonitorRoute::Wmi { instance_name } => {
                if let Err(wmi_err) = set_wmi_brightness(&instance_name, value, self.timing.wmi_timeout_ms) {
                    warn!("WMI write failed for '{instance_name}', trying LCD IOCTL: {wmi_err}");
                    write_lcd_brightness(value).map_err(|_| wmi_err)?;
                }
                Ok(())
            }
            MonitorRoute::LcdIoctl => write_lcd_brightness(value),
            MonitorRoute::DdcCi { gdi_device_name } => {
                write_ddc_brightness(&gdi_device_name, value, &self.timing, &self.limiter)
            }
        }
    }

    fn get_contrast(&self, id: &MonitorId) -> Result<Option<BrightnessLevel>, AppError> {
        let route = self.resolve_route(id)?;
        match route {
            MonitorRoute::DdcCi { gdi_device_name } => Ok(
                read_ddc_contrast(&gdi_device_name, &self.timing, &self.limiter)?
                    .map(|raw| BrightnessLevel::clamped(raw, PERCENT_MIN, PERCENT_MAX)),
            ),
            MonitorRoute::Wmi { .. } | MonitorRoute::LcdIoctl => Ok(None),
        }
    }

    fn set_contrast(&self, id: &MonitorId, level: BrightnessLevel) -> Result<(), AppError> {
        let route = self.resolve_route(id)?;
        match route {
            MonitorRoute::DdcCi { gdi_device_name } => {
                write_ddc_contrast(&gdi_device_name, level.value(), &self.timing, &self.limiter)
            }
            MonitorRoute::Wmi { .. } | MonitorRoute::LcdIoctl => Err(AppError::BrightnessWrite {
                monitor: id.to_string(),
                reason: "contrast adjustment is not supported on internal display".to_string(),
            }),
        }
    }
}

fn read_wmi_or_lcd(instance_name: &str, timeout_ms: u32) -> Result<u8, AppError> {
    if let Ok(samples) = query_wmi_brightness(timeout_ms) {
        if let Some(found) = samples.into_iter().find(|s| {
            s.instance_name.eq_ignore_ascii_case(instance_name)
                || instance_ids_match(&s.instance_name, instance_name)
        }) {
            return Ok(found.brightness);
        }
    }
    read_lcd_brightness()
}

#[cfg(test)]
#[path = "windows_backend_tests.rs"]
mod tests;
