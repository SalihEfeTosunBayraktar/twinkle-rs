use std::ffi::c_void;
use std::ptr::null_mut;

use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};

use crate::config::{OsdConfig, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::{
    create_text_format, draw_rounded_rect, draw_text, fill_rounded_rect,
    resolve_icon_font_family, target_type,
};
use crate::ui::icons::draw_brightness;
use crate::ui::layout::RectF;
use crate::ui::osd_logic::osd_layout;
use crate::ui::renderer::PaletteBrushes;

const BASE_DPI: f32 = 96.0;

// Çizilecek tek OSD karesinin girdileri / Inputs describing one OSD frame to draw
pub struct OsdFrame<'a> {
    pub label: &'a str,
    pub value_text: &'a str,
    pub fraction: f32,
    pub dpi: f32,
    pub palette: &'a ThemePalette,
}

// Bellek DC'sindeki ön-çarpılmış BGRA DIB; UpdateLayeredWindow kaynağı olarak kullanılır
// Premultiplied BGRA DIB selected into a memory DC, used as the UpdateLayeredWindow source
pub struct OsdBitmap {
    hdc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *const u32,
    pub width: i32,
    pub height: i32,
}

impl OsdBitmap {
    pub fn hdc(&self) -> HDC {
        self.hdc
    }

    pub fn pixels(&self) -> &[u32] {
        // SAFETY: bits points at width*height u32s owned by the DIB section alive as long as self.
        unsafe { std::slice::from_raw_parts(self.bits, (self.width * self.height) as usize) }
    }

    pub(crate) fn create(width: i32, height: i32) -> Result<Self, AppError> {
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits: *mut c_void = null_mut();
        // SAFETY: Valid BITMAPINFO and out-pointer; the memory DC is released in Drop.
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0)
                .map_err(|err| {
                    let _ = DeleteDC(hdc);
                    AppError::Ui(format!("CreateDIBSection failed: {err}"))
                })?;
            let previous = SelectObject(hdc, bitmap);
            Ok(Self { hdc, bitmap, previous, bits: bits as *const u32, width, height })
        }
    }
}

impl Drop for OsdBitmap {
    fn drop(&mut self) {
        // SAFETY: Restores the original bitmap, then frees the DIB and memory DC we created.
        unsafe {
            SelectObject(self.hdc, self.previous);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.hdc);
        }
    }
}

struct OsdFormats {
    name: IDWriteTextFormat,
    value: IDWriteTextFormat,
    icon: IDWriteTextFormat,
}

// Katmanlı OSD penceresi için Direct2D DC render hedefiyle çizim yapan çizici
// Renderer drawing the OSD with a Direct2D DC render target for per-pixel-alpha layered windows
pub struct OsdRenderer {
    d2d: ID2D1Factory,
    formats: OsdFormats,
    cfg: OsdConfig,
    border_width: f32,
}

impl OsdRenderer {
    pub fn new(theme: &ThemeConfig, cfg: OsdConfig) -> Result<Self, AppError> {
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
            .map_err(|err| AppError::Ui(format!("D2D1CreateFactory failed: {err}")))?;
        let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(|err| AppError::Ui(format!("DWriteCreateFactory failed: {err}")))?;
        let family = &theme.font_family;
        let icons = resolve_icon_font_family(&dw, &theme.icon_font_family, &theme.icon_font_fallback);
        let formats = OsdFormats {
            name: create_text_format(&dw, family, theme.font_sizes.body, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            value: create_text_format(&dw, family, theme.osd.value_font_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            icon: create_text_format(&dw, icons, theme.osd.icon_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?,
        };
        trim_with_ellipsis(&dw, &formats.name);
        Ok(Self { d2d, formats, cfg, border_width: theme.osd.border_width })
    }

    // Karenin piksel boyutu (DPI ölçekli) / Pixel size of the card at the given DPI
    pub fn size_px(&self, dpi: f32) -> (i32, i32) {
        let scale = dpi / BASE_DPI;
        ((self.cfg.width * scale).round() as i32, (self.cfg.height * scale).round() as i32)
    }

    pub fn render(&self, frame: &OsdFrame<'_>) -> Result<OsdBitmap, AppError> {
        let (w, h) = self.size_px(frame.dpi);
        let bitmap = OsdBitmap::create(w.max(1), h.max(1))?;
        let rt = self.bind_target(&bitmap, frame.dpi)?;
        let brushes = PaletteBrushes::new(&rt, frame.palette)?;
        // SAFETY: BeginDraw/EndDraw bracket all drawing on the freshly bound DC target.
        unsafe {
            rt.BeginDraw();
            rt.Clear(None);
        }
        self.draw_card(&rt, &brushes, frame);
        unsafe { rt.EndDraw(None, None) }
            .map_err(|err| AppError::Ui(format!("OSD EndDraw failed: {err}")))?;
        Ok(bitmap)
    }

    fn bind_target(&self, bitmap: &OsdBitmap, dpi: f32) -> Result<ID2D1DCRenderTarget, AppError> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: target_type(self.cfg.gpu_rendering),
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            ..Default::default()
        };
        let rt = unsafe { self.d2d.CreateDCRenderTarget(&props) }
            .map_err(|err| AppError::Ui(format!("CreateDCRenderTarget failed: {err}")))?;
        let area = RECT { left: 0, top: 0, right: bitmap.width, bottom: bitmap.height };
        // SAFETY: The DC and its selected DIB outlive the render target within render().
        unsafe {
            rt.BindDC(bitmap.hdc(), &area)
                .map_err(|err| AppError::Ui(format!("BindDC failed: {err}")))?;
            rt.SetDpi(dpi, dpi);
        }
        Ok(rt)
    }

    fn draw_card(&self, rt: &ID2D1RenderTarget, b: &PaletteBrushes, frame: &OsdFrame<'_>) {
        let cfg = &self.cfg;
        let half = self.border_width * 0.5;
        let card = RectF::from_xywh(half, half, cfg.width - self.border_width, cfg.height - self.border_width);
        fill_rounded_rect(rt, card, cfg.corner_radius, &b.elevated);
        draw_rounded_rect(rt, card, cfg.corner_radius, self.border_width, &b.border);
        let lay = osd_layout(cfg);
        draw_brightness(rt, &self.formats.icon, lay.icon, &b.accent);
        draw_text(rt, frame.label, &self.formats.name, lay.name, &b.text_sec);
        draw_text(rt, frame.value_text, &self.formats.value, lay.value, &b.text_pri);
        let radius = lay.bar.height() * 0.5;
        fill_rounded_rect(rt, lay.bar, radius, &b.track);
        let fill_w = lay.bar.width() * frame.fraction.clamp(0.0, 1.0);
        if fill_w > 0.5 {
            let fill = RectF::from_xywh(lay.bar.left, lay.bar.top, fill_w.max(lay.bar.height()), lay.bar.height());
            fill_rounded_rect(rt, fill, radius, &b.fill);
        }
    }
}

// Uzun monitör adlarını sert kırpmak yerine üç nokta ile keser
// Trims long monitor names with an ellipsis instead of a hard clip
fn trim_with_ellipsis(dw: &IDWriteFactory, format: &IDWriteTextFormat) {
    let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
    // SAFETY: Valid factory and format; the sign object is consumed by SetTrimming.
    unsafe {
        if let Ok(sign) = dw.CreateEllipsisTrimmingSign(format) {
            let _ = format.SetTrimming(&trimming, &sign);
        }
    }
}
