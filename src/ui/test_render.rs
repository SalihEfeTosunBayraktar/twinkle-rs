// Gerçek D2D çizimini ekran dışı DIB'e yapan ve PNG yazan ortak test yardımcıları
// Shared test helpers that run real D2D drawing into an offscreen DIB and write PNGs
use std::fs;
use std::path::Path;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::ui::osd_render::OsdBitmap;
use crate::ui::osd_render_tests::encode_png;

pub const EVIDENCE_DPI: f32 = 192.0;

// Çizilen kare: genişlik, yükseklik (piksel) ve BGRA pikseller / A drawn frame: pixel size and BGRA pixels
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u32>,
}

// size_dip boyutunda opak bir hedef kurar, draw'ı BeginDraw/EndDraw içinde çalıştırır
// Builds an opaque target of size_dip and runs `draw` between BeginDraw and EndDraw
pub fn render_offscreen(size_dip: (f32, f32), draw: impl FnOnce(&ID2D1RenderTarget, &IDWriteFactory)) -> Pixels {
    let (w, h) = ((size_dip.0 * EVIDENCE_DPI / 96.0) as i32, (size_dip.1 * EVIDENCE_DPI / 96.0) as i32);
    let bitmap = OsdBitmap::create(w, h).unwrap();
    let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
    let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        ..Default::default()
    };
    let dc = unsafe { d2d.CreateDCRenderTarget(&props) }.unwrap();
    unsafe {
        dc.BindDC(bitmap.hdc(), &RECT { left: 0, top: 0, right: w, bottom: h }).unwrap();
        dc.SetDpi(EVIDENCE_DPI, EVIDENCE_DPI);
    }
    let rt: ID2D1RenderTarget = windows::core::Interface::cast(&dc).unwrap();
    unsafe { rt.BeginDraw() };
    draw(&rt, &dwrite);
    unsafe { rt.EndDraw(None, None) }.unwrap();
    Pixels { width: w as u32, height: h as u32, data: bitmap.pixels().to_vec() }
}

pub fn write_png(path: &Path, px: &Pixels) {
    let rgb: Vec<u8> = px.data.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    fs::write(path, encode_png(px.width, px.height, &rgb)).unwrap();
}
