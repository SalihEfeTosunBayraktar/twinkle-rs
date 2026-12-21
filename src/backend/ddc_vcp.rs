use windows::Win32::Devices::Display::{
    GetMonitorBrightness, GetMonitorContrast, GetVCPFeatureAndVCPFeatureReply,
    SetMonitorBrightness, SetMonitorContrast, SetVCPFeature,
};
use windows::Win32::Foundation::HANDLE;

use crate::backend::ddc_helpers::{scale_percent_to_range, scale_range_to_percent};
use crate::model::AppError;

// Standart MCCS VCP kodları: parlaklık (0x10) ve kontrast (0x12)
// Standard MCCS VCP feature codes: Luminance (0x10) and Contrast (0x12)
const VCP_CODE_LUMINANCE: u8 = 0x10;
const VCP_CODE_CONTRAST: u8 = 0x12;
const DEFAULT_VCP_MAX: u32 = 100;

#[derive(Debug, Clone, Copy)]
pub(crate) enum DdcFeature {
    Brightness,
    Contrast,
}

impl DdcFeature {
    fn vcp_code(self) -> u8 {
        match self {
            Self::Brightness => VCP_CODE_LUMINANCE,
            Self::Contrast => VCP_CODE_CONTRAST,
        }
    }

    fn read_high_level(self, handle: HANDLE) -> Option<u8> {
        let (mut min_v, mut cur_v, mut max_v) = (0u32, 0u32, 0u32);
        // SAFETY: High-level DXVA2 call on a live physical monitor handle from PhysicalMonitorsGuard.
        let ok = unsafe {
            match self {
                Self::Brightness => GetMonitorBrightness(handle, &mut min_v, &mut cur_v, &mut max_v),
                Self::Contrast => GetMonitorContrast(handle, &mut min_v, &mut cur_v, &mut max_v),
            }
        };
        (ok != 0).then(|| scale_range_to_percent(cur_v, min_v, max_v))
    }

    fn write_high_level(self, handle: HANDLE, percent: u8) -> bool {
        let (mut min_v, mut cur_v, mut max_v) = (0u32, 0u32, DEFAULT_VCP_MAX);
        // SAFETY: Query range and write via high-level DXVA2 on the same live handle.
        unsafe {
            let read_ok = match self {
                Self::Brightness => GetMonitorBrightness(handle, &mut min_v, &mut cur_v, &mut max_v),
                Self::Contrast => GetMonitorContrast(handle, &mut min_v, &mut cur_v, &mut max_v),
            };
            let Some(target) = high_level_target(read_ok != 0, percent, min_v, max_v) else {
                return false;
            };
            match self {
                Self::Brightness => SetMonitorBrightness(handle, target) != 0,
                Self::Contrast => SetMonitorContrast(handle, target) != 0,
            }
        }
    }
}

// Yüksek seviye yazım hedefi; okunan aralık bozuksa (max <= min) 'min' (çoğu zaman 0) yazmak yerine yazım yapılmaz
// High-level write target; a degenerate range read (max <= min) skips the write instead of writing min (often 0)
fn high_level_target(read_ok: bool, percent: u8, min: u32, max: u32) -> Option<u32> {
    if !read_ok {
        return Some(u32::from(percent));
    }
    (max > min).then(|| scale_percent_to_range(percent, min, max))
}

// Önce VCP kodu ile okur; başarısız olursa yüksek seviye DXVA2 çağrısına düşer
// Reads via VCP feature code first, falling back to high-level DXVA2 on failure
pub(crate) fn read_handle_feature(
    handle: HANDLE,
    feature: DdcFeature,
    label: &str,
) -> Result<u8, AppError> {
    let (mut current, mut max) = (0u32, 0u32);
    // SAFETY: Handle is owned by PhysicalMonitorsGuard for the duration of this call.
    let vcp_ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(handle, feature.vcp_code(), None, &mut current, Some(&mut max))
    };
    if vcp_ok != 0 && max > 0 {
        return Ok(scale_range_to_percent(current, 0, max));
    }
    if let Some(hl) = feature.read_high_level(handle) {
        return Ok(hl);
    }
    Err(AppError::BrightnessRead {
        monitor: label.to_string(),
        reason: format!("both VCP 0x{:02X} and high-level read failed", feature.vcp_code()),
    })
}

// Önce VCP kodu ile yazar; başarısız olursa yüksek seviye DXVA2 çağrısına düşer
// Writes via VCP feature code first, falling back to high-level DXVA2 on failure
pub(crate) fn write_handle_feature(
    handle: HANDLE,
    feature: DdcFeature,
    percent: u8,
    label: &str,
) -> Result<(), AppError> {
    if write_vcp_feature(handle, feature.vcp_code(), percent) || feature.write_high_level(handle, percent) {
        return Ok(());
    }
    Err(AppError::BrightnessWrite {
        monitor: label.to_string(),
        reason: format!("both VCP 0x{:02X} and high-level write failed", feature.vcp_code()),
    })
}

fn write_vcp_feature(handle: HANDLE, vcp_code: u8, percent: u8) -> bool {
    let (mut current, mut max) = (0u32, DEFAULT_VCP_MAX);
    // SAFETY: Query max VCP value so percentage scales accurately for monitors with max != 100.
    let read_ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(handle, vcp_code, None, &mut current, Some(&mut max))
    };
    let effective_max = if read_ok != 0 && max > 0 { max } else { DEFAULT_VCP_MAX };
    let target = scale_percent_to_range(percent, 0, effective_max);
    // SAFETY: Live physical monitor handle from PhysicalMonitorsGuard.
    unsafe { SetVCPFeature(handle, vcp_code, target) != 0 }
}

#[cfg(test)]
mod tests {
    use super::high_level_target;

    #[test]
    fn degenerate_range_never_writes_the_minimum() {
        assert_eq!(high_level_target(true, 30, 0, 0), None, "a 0..0 range must not turn 30% into 0");
        assert_eq!(high_level_target(true, 30, 5, 5), None);
        assert_eq!(high_level_target(true, 30, 0, 100), Some(30));
        assert_eq!(high_level_target(false, 30, 0, 0), Some(30));
    }
}
