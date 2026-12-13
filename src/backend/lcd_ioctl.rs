use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::mem::size_of;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows::Win32::System::IO::DeviceIoControl;

use crate::model::{AppError, PERCENT_MAX};

// Windows ntddvdeo.h parlaklık IOCTL kodları / Windows ntddvdeo.h display brightness IOCTL codes
const IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
const IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: u32 = 0x0023_049C;
const LCD_DEVICE_PATH: &str = r"\\.\LCD";

// AC ve DC güç profillerini birlikte güncelleyen politika bayrakları
// Power policy flags for reading/writing AC and DC brightness levels
const DISPLAY_POLICY_DC: u8 = 0x02;
const DISPLAY_POLICY_BOTH: u8 = 0x03;

// Win32 DISPLAY_BRIGHTNESS çekirdek yapısı / Kernel DISPLAY_BRIGHTNESS structure
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct DisplayBrightness {
    uc_display_policy: u8,
    uc_ac_brightness: u8,
    uc_dc_brightness: u8,
}

// WMI erişilemediğinde \\.\LCD sürücüsü üzerinden dahili panel parlaklığını okur
// Reads internal panel brightness via \\.\LCD IOCTL as a fallback when WMI fails
pub fn read_lcd_brightness() -> Result<u8, AppError> {
    let file = open_lcd_device(false)?;
    let mut brightness = DisplayBrightness::default();
    let mut returned = 0u32;

    // SAFETY: Output buffer matches DISPLAY_BRIGHTNESS size; File keeps the HANDLE alive.
    unsafe {
        DeviceIoControl(
            HANDLE(file.as_raw_handle()),
            IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
            None,
            0,
            Some((&mut brightness as *mut DisplayBrightness).cast::<c_void>()),
            size_of::<DisplayBrightness>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .map_err(|err| AppError::BrightnessRead {
        monitor: "LCD".to_string(),
        reason: format!("IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS failed: {err}"),
    })?;

    let raw = if brightness.uc_display_policy == DISPLAY_POLICY_DC {
        brightness.uc_dc_brightness
    } else {
        brightness.uc_ac_brightness
    };
    Ok(raw.min(PERCENT_MAX))
}

// WMI başarısız olursa \\.\LCD üzerinden dahili panel parlaklığını yazar
// Writes internal panel brightness via \\.\LCD IOCTL as a fallback when WMI fails
pub fn write_lcd_brightness(level: u8) -> Result<(), AppError> {
    let clamped = level.min(PERCENT_MAX);
    let file = open_lcd_device(true)?;
    let payload = DisplayBrightness {
        uc_display_policy: DISPLAY_POLICY_BOTH,
        uc_ac_brightness: clamped,
        uc_dc_brightness: clamped,
    };
    let mut returned = 0u32;

    // SAFETY: Input buffer points to a valid DISPLAY_BRIGHTNESS struct; File owns the HANDLE.
    unsafe {
        DeviceIoControl(
            HANDLE(file.as_raw_handle()),
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            Some((&payload as *const DisplayBrightness).cast::<c_void>()),
            size_of::<DisplayBrightness>() as u32,
            None,
            0,
            Some(&mut returned),
            None,
        )
    }
    .map_err(|err| AppError::BrightnessWrite {
        monitor: "LCD".to_string(),
        reason: format!("IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS failed: {err}"),
    })
}

// \\.\LCD cihaz arayüzünü RAII File tanıtıcısı olarak paylaşımlı modda açar
// Opens the \\.\LCD device interface as an RAII File handle with shared read/write access
fn open_lcd_device(writable: bool) -> Result<File, AppError> {
    OpenOptions::new()
        .read(true)
        .write(writable)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(LCD_DEVICE_PATH)
        .map_err(|err| AppError::DisplayDiscovery(format!("failed to open {LCD_DEVICE_PATH}: {err}")))
}
