use std::f32::consts::TAU;
use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::config::RgbaColor;
use crate::model::AppError;

const ICON_SIZE: i32 = 32;

// 32x32 ARGB güneş simgesi üretir (ön plan rengi tema yapılandırmasından gelir)
// Rasterizes a crisp 32x32 ARGB vector sun HICON using the configured theme foreground color
pub fn create_sun_icon(fg_color: RgbaColor) -> Result<HICON, AppError> {
    let bmi = build_dib_header();
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: Creates a top-down 32bpp DIB section and fills it with premultiplied BGRA pixels.
    let color_bmp: HBITMAP = unsafe {
        CreateDIBSection(HDC::default(), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|err| AppError::Ui(format!("CreateDIBSection failed: {err}")))?
    };
    if bits.is_null() {
        unsafe {
            let _ = DeleteObject(color_bmp);
        }
        return Err(AppError::Ui("CreateDIBSection returned null pixel buffer".into()));
    }

    let pixel_count = (ICON_SIZE * ICON_SIZE) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u32>(), pixel_count) };
    let (r, g, b, _) = fg_color.to_u8_tuple();
    rasterize_sun_pixels(pixels, (r, g, b));
    create_icon_from_dib(color_bmp)
}

fn build_dib_header() -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ICON_SIZE,
            biHeight: -ICON_SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn create_icon_from_dib(color_bmp: HBITMAP) -> Result<HICON, AppError> {
    let mask_bmp = unsafe { CreateBitmap(ICON_SIZE, ICON_SIZE, 1, 1, None) };
    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let hicon = unsafe { CreateIconIndirect(&info) }
        .map_err(|err| AppError::Ui(format!("CreateIconIndirect failed: {err}")));
    unsafe {
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
    }
    hicon
}

fn rasterize_sun_pixels(pixels: &mut [u32], (r, g, b): (u8, u8, u8)) {
    let center = (ICON_SIZE as f32 - 1.0) * 0.5;
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let mut alpha = ring_coverage(dx.hypot(dy), 5.8, 1.35);
            for ray in 0..8 {
                let angle = TAU * (ray as f32 / 8.0);
                let ray_a = segment_coverage(dx, dy, angle.cos(), angle.sin(), 9.2, 13.4, 1.25);
                alpha = alpha.max(ray_a);
            }
            pixels[(y * ICON_SIZE + x) as usize] = pack_premultiplied_bgra(r, g, b, alpha);
        }
    }
}

fn ring_coverage(dist: f32, radius: f32, half_width: f32) -> f32 {
    (half_width + 0.6 - (dist - radius).abs()).clamp(0.0, 1.0)
}

fn segment_coverage(
    dx: f32,
    dy: f32,
    ux: f32,
    uy: f32,
    t_min: f32,
    t_max: f32,
    half_w: f32,
) -> f32 {
    let clamped = (dx * ux + dy * uy).clamp(t_min, t_max);
    let px = dx - clamped * ux;
    let py = dy - clamped * uy;
    (half_w + 0.5 - px.hypot(py)).clamp(0.0, 1.0)
}

fn pack_premultiplied_bgra(r: u8, g: u8, b: u8, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pr = (u32::from(r) * a) / 255;
    let pg = (u32::from(g) * a) / 255;
    let pb = (u32::from(b) * a) / 255;
    (a << 24) | (pr << 16) | (pg << 8) | pb
}
