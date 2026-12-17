use std::f32::consts::TAU;
use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO, SM_CXSMICON};

use crate::config::RgbaColor;
use crate::model::AppError;
use crate::ui::osd::monitor_work_and_dpi;
use crate::ui::tray_rect::load_cached_tray_rect;

// Çizim parametreleri bu referans boyutta tanımlıdır ve istenen boyuta ölçeklenir
// Sun geometry is authored at this reference size and scaled to the requested size
const REFERENCE_SIZE: f32 = 32.0;
const RING_RADIUS: f32 = 5.8;
// 1.45 + 0.5 AA keeps the 1.95 ring weight of the original icon
const RING_HALF_WIDTH: f32 = 1.45;
const RAY_INNER: f32 = 9.2;
const RAY_OUTER: f32 = 13.4;
const RAY_HALF_WIDTH: f32 = 1.25;
const RAY_COUNT: u32 = 8;

// Verilen DPI için sistem küçük simge boyutu (SM_CXSMICON) / System small-icon size at the given DPI
pub fn small_icon_size(dpi: u32) -> i32 {
    // SAFETY: Plain metrics query.
    let px = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    if px > 0 { px } else { REFERENCE_SIZE as i32 }
}

// Tepsi simgesinin bulunduğu monitörün DPI'ına göre simge boyutu; simge bilinmiyorsa sistem DPI'ı
// Icon size for the DPI of the monitor hosting the tray icon; system DPI when the icon rect is unknown
pub fn tray_icon_size_px() -> i32 {
    let dpi = match load_cached_tray_rect() {
        Some(rect) => monitor_work_and_dpi(rect).1 as u32,
        // SAFETY: Plain DPI query.
        None => unsafe { GetDpiForSystem() },
    };
    tray_raster_size(dpi)
}

// Küçük boyutta doğrudan çizim ince çizgileri silikleştirir; en az referans boyutta çizilip
// kabuğun küçültmesine bırakılır, yüksek DPI'da daha büyük çizilir
// Rasterizing straight at 16-24 px leaves thin, faint strokes; draw at least at the reference
// size and let the shell downsample, growing only on high-DPI trays
fn tray_raster_size(dpi: u32) -> i32 {
    small_icon_size(dpi).max(REFERENCE_SIZE as i32)
}

// `size` x `size` ARGB güneş simgesi üretir (ön plan rengi tema yapılandırmasından gelir)
// Rasterizes a crisp `size` x `size` ARGB vector sun HICON using the configured theme foreground color
pub fn create_sun_icon(fg_color: RgbaColor, size: i32) -> Result<HICON, AppError> {
    let bmi = build_dib_header(size);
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

    let pixel_count = (size * size) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u32>(), pixel_count) };
    let (r, g, b, _) = fg_color.to_u8_tuple();
    rasterize_sun_pixels(pixels, size, (r, g, b));
    create_icon_from_dib(color_bmp, size)
}

fn build_dib_header(size: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn create_icon_from_dib(color_bmp: HBITMAP, size: i32) -> Result<HICON, AppError> {
    let mask_bmp = unsafe { CreateBitmap(size, size, 1, 1, None) };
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

fn rasterize_sun_pixels(pixels: &mut [u32], size: i32, (r, g, b): (u8, u8, u8)) {
    let scale = size as f32 / REFERENCE_SIZE;
    let center = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - center) / scale;
            let dy = (y as f32 - center) / scale;
            let mut alpha = ring_coverage(dx.hypot(dy), RING_RADIUS, RING_HALF_WIDTH, scale);
            for ray in 0..RAY_COUNT {
                let angle = TAU * (ray as f32 / RAY_COUNT as f32);
                let ray_a = segment_coverage(dx, dy, angle.cos(), angle.sin(), scale);
                alpha = alpha.max(ray_a);
            }
            pixels[(y * size + x) as usize] = pack_premultiplied_bgra(r, g, b, alpha);
        }
    }
}

// Kapsama, referans birimlerinde hesaplanır; kenar yumuşatma piksel başına sabit kalır
// Coverage is computed in reference units; the anti-alias edge stays about one output pixel wide
fn ring_coverage(dist: f32, radius: f32, half_width: f32, scale: f32) -> f32 {
    ((half_width - (dist - radius).abs()) * scale + 0.5).clamp(0.0, 1.0)
}

fn segment_coverage(dx: f32, dy: f32, ux: f32, uy: f32, scale: f32) -> f32 {
    let clamped = (dx * ux + dy * uy).clamp(RAY_INNER, RAY_OUTER);
    let px = dx - clamped * ux;
    let py = dy - clamped * uy;
    ((RAY_HALF_WIDTH - px.hypot(py)) * scale + 0.5).clamp(0.0, 1.0)
}

fn pack_premultiplied_bgra(r: u8, g: u8, b: u8, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pr = (u32::from(r) * a) / 255;
    let pg = (u32::from(g) * a) / 255;
    let pb = (u32::from(b) * a) / 255;
    (a << 24) | (pr << 16) | (pg << 8) | pb
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(size: i32) -> Vec<u32> {
        let mut px = vec![0u32; (size * size) as usize];
        rasterize_sun_pixels(&mut px, size, (255, 255, 255));
        px
    }

    fn covered(px: &[u32]) -> usize {
        px.iter().filter(|p| (**p >> 24) > 0).count()
    }

    #[test]
    fn every_dpi_size_produces_a_sun_that_fits_inside_the_bitmap() {
        for size in [16, 20, 24, 32, 40, 48] {
            let px = render(size);
            assert_eq!(px.len(), (size * size) as usize);
            assert!(covered(&px) > (size * size / 10) as usize, "size {size} too empty");
            let edge: Vec<u32> = (0..size).map(|i| px[i as usize]).collect();
            assert!(edge.iter().all(|p| (p >> 24) < 0x80), "size {size} clipped at top edge");
        }
    }

    #[test]
    fn covered_area_scales_with_the_square_of_the_size() {
        let (small, big) = (covered(&render(16)) as f32, covered(&render(32)) as f32);
        assert!((big / small - 4.0).abs() < 1.0, "ratio {}", big / small);
    }

    // 12c5163 formula: fixed 32 px raster that the shell downsampled; it is the look users know
    fn legacy_32() -> Vec<u32> {
        let c = 15.5_f32;
        (0..32 * 32)
            .map(|i| {
                let (dx, dy) = ((i % 32) as f32 - c, (i / 32) as f32 - c);
                let mut a = (1.35 + 0.6 - (dx.hypot(dy) - 5.8).abs()).clamp(0.0, 1.0);
                for ray in 0..8 {
                    let ang = TAU * (ray as f32 / 8.0);
                    let t = (dx * ang.cos() + dy * ang.sin()).clamp(9.2, 13.4);
                    let d = (dx - t * ang.cos()).hypot(dy - t * ang.sin());
                    a = a.max((1.25 + 0.5 - d).clamp(0.0, 1.0));
                }
                pack_premultiplied_bgra(255, 255, 255, a)
            })
            .collect()
    }

    #[test]
    fn reference_size_matches_the_legacy_icon_pixel_for_pixel() {
        assert_eq!(render(32), legacy_32());
    }

    #[test]
    fn tray_raster_never_goes_below_the_reference_size() {
        for dpi in [96, 120, 144, 192, 288] {
            assert!(tray_raster_size(dpi) >= REFERENCE_SIZE as i32);
        }
        assert!(tray_raster_size(288) > REFERENCE_SIZE as i32);
    }

    #[test]
    fn small_icon_size_is_positive_and_grows_with_dpi() {
        assert!(small_icon_size(96) >= 16);
        assert!(small_icon_size(192) > small_icon_size(96));
    }
}
