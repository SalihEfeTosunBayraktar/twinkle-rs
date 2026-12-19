use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeCustom,
};
use windows::Win32::UI::Shell::{SHDefExtractIconW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

use crate::ui::window_win32::to_wide_null;

// Önceden çarpılmış BGRA simge pikselleri (UI iş parçacığında D2D bit eşlemine çevrilir)
// Premultiplied BGRA icon pixels (turned into a D2D bitmap on the UI thread)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPixels {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

// Exe simgesini istenen piksel boyutunda çıkarır; HICON her durumda serbest bırakılır
// Extracts the exe icon at the requested pixel size; the HICON is always destroyed
pub fn icon_pixels(path: &str, size_px: u32) -> Option<IconPixels> {
    let icon = extract(path, size_px)?;
    let pixels = to_pixels(icon);
    // SAFETY: The icon came from SHDefExtractIconW/SHGetFileInfoW and is owned by us.
    unsafe { let _ = DestroyIcon(icon); }
    pixels
}

fn extract(path: &str, size_px: u32) -> Option<HICON> {
    let wide = to_wide_null(path);
    let mut large = HICON::default();
    // SAFETY: NUL-terminated path and a live out-pointer; the caller destroys the icon.
    let hr = unsafe { SHDefExtractIconW(PCWSTR(wide.as_ptr()), 0, 0, Some(&mut large), None, size_px & 0xFFFF) };
    if hr.0 == 0 && !large.is_invalid() {
        return Some(large);
    }
    let mut info = SHFILEINFOW::default();
    // SAFETY: Live SHFILEINFOW of the declared size; the returned icon is owned by the caller.
    let ok = unsafe {
        SHGetFileInfoW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON)
    };
    (ok != 0 && !info.hIcon.is_invalid()).then_some(info.hIcon)
}

// HICON -> 32bpp önceden çarpılmış BGRA (WIC, alfa kanalı korunur) / HICON -> 32bpp premultiplied BGRA (WIC keeps alpha)
fn to_pixels(icon: HICON) -> Option<IconPixels> {
    // SAFETY: In-process WIC objects used on this thread only; buffers sized from GetSize.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bitmap = factory.CreateBitmapFromHICON(icon).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter.Initialize(&bitmap, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut width, mut height) = (0u32, 0u32);
        converter.GetSize(&mut width, &mut height).ok()?;
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        converter.CopyPixels(std::ptr::null(), width * 4, &mut bgra).ok()?;
        Some(IconPixels { width, height, bgra })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::com_apartment::ComApartment;

    #[test]
    fn system_exe_icons_come_back_as_sized_pixels_with_alpha() {
        let _com = ComApartment::enter();
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        let px = icon_pixels(&format!(r"{windir}\explorer.exe"), 48).expect("explorer icon");
        assert_eq!((px.width, px.height), (48, 48));
        assert_eq!(px.bgra.len(), 48 * 48 * 4);
        assert!(px.bgra.chunks(4).any(|p| p[3] == 0) && px.bgra.chunks(4).any(|p| p[3] == 255), "transparent corners and an opaque body");
    }

    #[test]
    fn a_missing_file_gives_no_icon_or_a_generic_one_without_panicking() {
        let _com = ComApartment::enter();
        let _ = icon_pixels(r"C:\does\not\exist.exe", 32);
    }
}
