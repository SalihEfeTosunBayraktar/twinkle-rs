use std::mem::size_of;

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};

use crate::backend::display_config::utf16_slice_to_string;
use crate::model::AppError;

// HMONITOR numaralandırmasından gelen geçici eşleştirme / Transient HMONITOR enumeration entry
#[derive(Debug, Clone)]
pub(crate) struct EnumeratedMonitor {
    pub(crate) hmonitor: HMONITOR,
    pub(crate) gdi_device_name: String,
}

// Fiziksel monitör tanıtıcılarını kapsam sonunda mutlaka kapatan RAII koruyucu
// RAII guard guaranteeing DestroyPhysicalMonitors is always called on scope exit
pub(crate) struct PhysicalMonitorsGuard(Vec<PHYSICAL_MONITOR>);

impl PhysicalMonitorsGuard {
    pub(crate) fn open(hmonitor: HMONITOR) -> Result<Self, AppError> {
        let mut count = 0u32;
        // SAFETY: Valid HMONITOR from EnumDisplayMonitors and mutable output count.
        unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count) }.map_err(
            |err| {
                AppError::DisplayDiscovery(format!(
                    "GetNumberOfPhysicalMonitorsFromHMONITOR failed: {err}"
                ))
            },
        )?;

        if count == 0 {
            return Err(AppError::DisplayDiscovery(
                "HMONITOR reported zero physical monitors".to_string(),
            ));
        }

        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        // SAFETY: Slice length equals the count returned by Windows.
        unsafe { GetPhysicalMonitorsFromHMONITOR(hmonitor, &mut monitors) }.map_err(|err| {
            AppError::DisplayDiscovery(format!("GetPhysicalMonitorsFromHMONITOR failed: {err}"))
        })?;

        Ok(Self(monitors))
    }

    pub(crate) fn first(&self) -> Option<&PHYSICAL_MONITOR> {
        self.0.first()
    }
}

impl Drop for PhysicalMonitorsGuard {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            // SAFETY: Handles were created by GetPhysicalMonitorsFromHMONITOR and owned here.
            let _ = unsafe { DestroyPhysicalMonitors(&self.0) };
        }
    }
}

// GDI cihaz adına karşılık gelen güncel HMONITOR tanıtıcısını taze olarak bulur
// Resolves a fresh HMONITOR handle matching the given GDI device name
pub(crate) fn find_hmonitor_by_gdi(gdi_device_name: &str) -> Option<HMONITOR> {
    enumerate_hmonitors()
        .into_iter()
        .find(|m| m.gdi_device_name.eq_ignore_ascii_case(gdi_device_name))
        .map(|m| m.hmonitor)
}

// Tüm aktif HMONITOR örneklerini ve GDI cihaz adlarını listeler
// Enumerates all active HMONITOR handles along with their GDI device names
pub(crate) fn enumerate_hmonitors() -> Vec<EnumeratedMonitor> {
    let mut list: Vec<EnumeratedMonitor> = Vec::new();
    let ptr = (&mut list as *mut Vec<EnumeratedMonitor>) as isize;
    // SAFETY: EnumDisplayMonitors invokes callback synchronously before returning.
    let _ = unsafe {
        EnumDisplayMonitors(HDC::default(), None, Some(enum_monitor_proc), LPARAM(ptr))
    };
    list
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<EnumeratedMonitor>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo).as_bool() {
        let gdi_device_name = utf16_slice_to_string(&info.szDevice);
        if !gdi_device_name.is_empty() {
            list.push(EnumeratedMonitor {
                hmonitor,
                gdi_device_name,
            });
        }
    }
    TRUE
}
