use std::collections::HashSet;
use std::mem::size_of;

use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, WIN32_ERROR};

use crate::backend::instance_id::{normalize_instance_id, resolve_display_name};
use crate::model::AppError;

// Topoloji değişimi sırasında arabellek yeniden boyutlandırma deneme üst sınırı
// Upper bound for buffer-size retries during concurrent display topology changes
const MAX_QUERY_RETRIES: u32 = 4;

// Win32 DisplayConfig üzerinden okunan aktif hedef ekran özeti
// Active display target metadata retrieved from Win32 DisplayConfig
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTargetInfo {
    pub normalized_id: String,
    pub raw_device_path: String,
    pub friendly_name: String,
    pub gdi_device_name: String,
    pub is_internal: bool,
}

// Aktif tüm Windows ekran yollarını sorgular ve benzersiz hedef listesi döndürür
// Queries all active Windows display paths and returns deduplicated target entries
pub fn query_active_displays() -> Result<Vec<DisplayTargetInfo>, AppError> {
    let paths = fetch_active_paths()?;
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for path in &paths {
        if let Some(target) = build_target_info(path) {
            if seen.insert(target.normalized_id.clone()) {
                results.push(target);
            }
        }
    }

    Ok(results)
}

// Ekran topolojisi değişirken arabellek küçülmesi hatasını güvenle yeniden dener
// Retries QueryDisplayConfig safely if buffer sizes grow between the two Win32 calls
fn fetch_active_paths() -> Result<Vec<DISPLAYCONFIG_PATH_INFO>, AppError> {
    for _ in 0..MAX_QUERY_RETRIES {
        let (path_count, mode_count) = query_buffer_sizes()?;
        if let Some(paths) = query_paths_once(path_count, mode_count)? {
            return Ok(paths);
        }
    }

    Err(AppError::DisplayDiscovery(
        "QueryDisplayConfig exceeded buffer resize retries".to_string(),
    ))
}

fn query_buffer_sizes() -> Result<(u32, u32), AppError> {
    let mut path_count = 0u32;
    let mut mode_count = 0u32;
    // SAFETY: Output pointers are valid mutable references on the stack.
    let size_err =
        unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) };
    if size_err != ERROR_SUCCESS {
        return Err(AppError::DisplayDiscovery(format!(
            "GetDisplayConfigBufferSizes failed: {:?}",
            size_err
        )));
    }
    Ok((path_count, mode_count))
}

fn query_paths_once(
    mut path_count: u32,
    mut mode_count: u32,
) -> Result<Option<Vec<DISPLAYCONFIG_PATH_INFO>>, AppError> {
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];

    // SAFETY: Buffers are allocated to the exact lengths reported by Windows.
    let query_err = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
    };

    if query_err == ERROR_SUCCESS {
        paths.truncate(path_count as usize);
        return Ok(Some(paths));
    }
    if query_err == ERROR_INSUFFICIENT_BUFFER {
        return Ok(None);
    }
    Err(AppError::DisplayDiscovery(format!(
        "QueryDisplayConfig failed: {:?}",
        query_err
    )))
}

// Tek bir DisplayConfig yolundan hedef dost adı, GDI adı ve panel tipini çıkarır
// Extracts friendly name, GDI device name, and internal flag from a single path
fn build_target_info(path: &DISPLAYCONFIG_PATH_INFO) -> Option<DisplayTargetInfo> {
    let target = query_target_name(path)?;
    let source = query_source_name(path).unwrap_or_default();

    let raw_device_path = utf16_slice_to_string(&target.monitorDevicePath);
    let raw_friendly = utf16_slice_to_string(&target.monitorFriendlyDeviceName);
    let normalized_id = normalize_instance_id(&raw_device_path)
        .or_else(|| normalize_instance_id(&source))
        .unwrap_or_else(|| raw_device_path.to_ascii_uppercase());

    if normalized_id.trim().is_empty() {
        return None;
    }

    let friendly_name = resolve_display_name(&raw_friendly, &raw_device_path, &source);
    let is_internal = is_internal_technology(target.outputTechnology);

    Some(DisplayTargetInfo {
        normalized_id,
        raw_device_path,
        friendly_name,
        gdi_device_name: source,
        is_internal,
    })
}

// Hedef monitörün EDID dost adını ve cihaz arayüz yolunu sorgular
// Queries EDID friendly name and device interface path for a display target
fn query_target_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<DISPLAYCONFIG_TARGET_DEVICE_NAME> {
    let mut info = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..Default::default()
    };

    // SAFETY: Header size and type match the exact DISPLAYCONFIG_TARGET_DEVICE_NAME layout.
    let status = unsafe { DisplayConfigGetDeviceInfo(&mut info.header) };
    if WIN32_ERROR(status as u32) == ERROR_SUCCESS {
        Some(info)
    } else {
        None
    }
}

// Kaynak yolun GDI cihaz adını (örn. \\.\DISPLAY1) sorgular
// Queries the GDI device name (e.g. \\.\DISPLAY1) for a display source
fn query_source_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut info = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };

    // SAFETY: Header size and type match the exact DISPLAYCONFIG_SOURCE_DEVICE_NAME layout.
    let status = unsafe { DisplayConfigGetDeviceInfo(&mut info.header) };
    if WIN32_ERROR(status as u32) == ERROR_SUCCESS {
        Some(utf16_slice_to_string(&info.viewGdiDeviceName))
    } else {
        None
    }
}

// Dizüstü dahili panel çıkış teknolojilerini (eDP, LVDS, Internal) ayırt eder
// Identifies embedded laptop panel output technologies (eDP, LVDS, Internal)
fn is_internal_technology(tech: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> bool {
    matches!(
        tech,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
            | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
    )
}

// Null sonlandırmalı UTF-16 Win32 dizisini güvenli Rust String'e dönüştürür
// Converts a null-terminated Win32 UTF-16 buffer into a Rust String
pub(crate) fn utf16_slice_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&ch| ch == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}
