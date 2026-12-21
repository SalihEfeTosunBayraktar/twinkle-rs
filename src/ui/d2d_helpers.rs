use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_RENDER_TARGET_TYPE, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL};

use crate::config::RgbaColor;
use crate::model::AppError;
pub use crate::ui::dwrite_helpers::{
    create_text_format, measure_text_width, resolve_icon_font_family, TextFormats,
};
use crate::ui::layout::RectF;

// Hedef türü: GPU yalnız istenirse; yazılım hedefi D3D cihazı açmaz (sürücü yığınları ve tutamaçları yüklenmez)
// Render target type: GPU only when asked; a software target never opens a D3D device (no driver heaps or handles)
pub fn target_type(gpu: bool) -> D2D1_RENDER_TARGET_TYPE {
    if gpu { D2D1_RENDER_TARGET_TYPE_DEFAULT } else { D2D1_RENDER_TARGET_TYPE_SOFTWARE }
}

pub fn to_d2d_color(c: RgbaColor) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

pub fn to_d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

pub fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

pub fn create_brush(
    rt: &ID2D1RenderTarget,
    color: RgbaColor,
) -> Result<ID2D1SolidColorBrush, AppError> {
    let d2d_color = to_d2d_color(color);
    // SAFETY: Valid COM render target pointer and stack-allocated color struct.
    unsafe { rt.CreateSolidColorBrush(&d2d_color, None) }
        .map_err(|err| AppError::Ui(format!("CreateSolidColorBrush failed: {err}")))
}

pub fn draw_text(
    rt: &ID2D1RenderTarget,
    text: &str,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let bounds = to_d2d_rect(rect);
    // SAFETY: All COM interfaces are valid for the duration of DrawText.
    unsafe {
        rt.DrawText(
            &wide,
            format,
            &bounds,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

pub fn fill_rounded_rect(
    rt: &ID2D1RenderTarget,
    rect: RectF,
    radius: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let rr = D2D1_ROUNDED_RECT {
        rect: to_d2d_rect(rect),
        radiusX: radius,
        radiusY: radius,
    };
    // SAFETY: Valid render target and brush within BeginDraw/EndDraw.
    unsafe { rt.FillRoundedRectangle(&rr, brush) };
}

pub fn draw_rounded_rect(
    rt: &ID2D1RenderTarget,
    rect: RectF,
    radius: f32,
    stroke: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let rr = D2D1_ROUNDED_RECT {
        rect: to_d2d_rect(rect),
        radiusX: radius,
        radiusY: radius,
    };
    // SAFETY: Valid render target and brush within BeginDraw/EndDraw.
    unsafe { rt.DrawRoundedRectangle(&rr, brush, stroke, None) };
}

pub fn fill_circle(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    radius: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let ellipse = D2D1_ELLIPSE {
        point: point(cx, cy),
        radiusX: radius,
        radiusY: radius,
    };
    // SAFETY: Valid render target and brush within BeginDraw/EndDraw.
    unsafe { rt.FillEllipse(&ellipse, brush) };
}

pub fn draw_line(
    rt: &ID2D1RenderTarget,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stroke: f32,
    brush: &ID2D1SolidColorBrush,
) {
    // SAFETY: Valid render target and brush within BeginDraw/EndDraw.
    unsafe { rt.DrawLine(point(x0, y0), point(x1, y1), brush, stroke, None) };
}
