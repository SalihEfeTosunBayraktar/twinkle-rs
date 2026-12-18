use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};

use crate::config::{RgbaColor, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::create_brush;

// Etkin vurgu düğmesi arka plan saydamlığı / Subtle accent tint opacity for active icon buttons
const ACCENT_SUBTLE_ALPHA_FACTOR: f32 = 0.16;

// Kare başına bir kez oluşturulan tema fırçaları / Theme palette brushes created once per frame
pub struct PaletteBrushes {
    pub elevated: ID2D1SolidColorBrush,
    pub border: ID2D1SolidColorBrush,
    pub text_pri: ID2D1SolidColorBrush,
    pub text_sec: ID2D1SolidColorBrush,
    pub accent: ID2D1SolidColorBrush,
    pub accent_subtle: ID2D1SolidColorBrush,
    pub track: ID2D1SolidColorBrush,
    pub fill: ID2D1SolidColorBrush,
    pub thumb: ID2D1SolidColorBrush,
    pub recovering: ID2D1SolidColorBrush,
    pub offline: ID2D1SolidColorBrush,
    pub focus: ID2D1SolidColorBrush,
    // Panel yüzey rengi; kenar solmaları bu renge karışır / Panel surface color the edge fades blend into
    pub surface: RgbaColor,
}

impl PaletteBrushes {
    pub(crate) fn new(rt: &ID2D1RenderTarget, p: &ThemePalette) -> Result<Self, AppError> {
        let subtle_accent = RgbaColor { a: p.accent.a * ACCENT_SUBTLE_ALPHA_FACTOR, ..p.accent };
        Ok(Self {
            elevated: create_brush(rt, p.surface_elevated)?,
            border: create_brush(rt, p.border)?,
            text_pri: create_brush(rt, p.text_primary)?,
            text_sec: create_brush(rt, p.text_secondary)?,
            accent: create_brush(rt, p.accent)?,
            accent_subtle: create_brush(rt, subtle_accent)?,
            track: create_brush(rt, p.slider_track)?,
            fill: create_brush(rt, p.slider_fill)?,
            thumb: create_brush(rt, p.thumb_fill)?,
            recovering: create_brush(rt, p.status_recovering)?,
            offline: create_brush(rt, p.status_offline)?,
            focus: create_brush(rt, p.focus_ring)?,
            surface: p.surface,
        })
    }
}
