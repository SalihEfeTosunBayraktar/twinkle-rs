use std::collections::HashMap;

use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::backend::app_icons::IconPixels;

// Simge bit eşlemleri hedefe bağlıdır; hedef değişince önbellek boşalır
// Icon bitmaps belong to one render target; the cache empties when the target changes
#[derive(Default)]
pub struct IconCache {
    target: usize,
    bitmaps: HashMap<String, ID2D1Bitmap>,
}

impl IconCache {
    pub fn bitmap(&mut self, rt: &ID2D1RenderTarget, key: &str, pixels: Option<&IconPixels>) -> Option<ID2D1Bitmap> {
        let owner = rt.as_raw() as usize;
        if owner != self.target {
            (self.target, self.bitmaps) = (owner, HashMap::new());
        }
        if let Some(found) = self.bitmaps.get(key) {
            return Some(found.clone());
        }
        let created = create(rt, pixels?)?;
        self.bitmaps.insert(key.to_string(), created.clone());
        Some(created)
    }
}

fn create(rt: &ID2D1RenderTarget, px: &IconPixels) -> Option<ID2D1Bitmap> {
    if px.width == 0 || px.bgra.len() < (px.width * px.height * 4) as usize {
        return None;
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: px.width, height: px.height };
    // SAFETY: The pixel buffer holds width*height premultiplied BGRA pixels with the given pitch.
    unsafe { rt.CreateBitmap(size, Some(px.bgra.as_ptr().cast()), px.width * 4, &props) }.ok()
}
