use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::config::{AppConfig, LocaleBundle, RgbaColor, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::{create_brush, draw_rounded_rect, to_d2d_color, TextFormats};
use crate::ui::layout::{FlyoutLayout, RectF};
use crate::ui::renderer_main::{
    draw_empty_or_loading, draw_error_banner, draw_header, draw_monitor_row,
};
use crate::ui::renderer_settings::draw_settings_view;
use crate::ui::renderer_tooltip::draw_tooltip;
use crate::ui::state::{UiInteraction, UiSnapshot};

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
}

impl PaletteBrushes {
    fn new(rt: &ID2D1HwndRenderTarget, p: &ThemePalette) -> Result<Self, AppError> {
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
        })
    }
}

// Çizim alt modüllerine iletilen ortak kare bağlamı / Shared per-frame rendering context
pub struct RenderCtx<'a> {
    pub rt: &'a ID2D1HwndRenderTarget,
    pub dwrite: &'a IDWriteFactory,
    pub layout: &'a FlyoutLayout,
    pub snapshot: &'a UiSnapshot,
    pub interaction: &'a UiInteraction,
    pub app: &'a AppConfig,
    pub theme: &'a ThemeConfig,
    pub locale: &'a LocaleBundle,
    pub formats: &'a TextFormats,
    pub brushes: &'a PaletteBrushes,
}

// Direct2D1 + DirectWrite donanım hızlandırmalı açılır panel çizicisi
// Hardware-accelerated Direct2D1 + DirectWrite flyout renderer
pub struct FlyoutRenderer {
    d2d_factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    formats: TextFormats,
    target: Option<ID2D1HwndRenderTarget>,
}

impl FlyoutRenderer {
    pub fn new(theme: &ThemeConfig) -> Result<Self, AppError> {
        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .map_err(|err| AppError::Ui(format!("D2D1CreateFactory failed: {err}")))?;
        let dwrite: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .map_err(|err| AppError::Ui(format!("DWriteCreateFactory failed: {err}")))?;
        let formats = TextFormats::new(&dwrite, theme)?;
        Ok(Self { d2d_factory, dwrite, formats, target: None })
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) {
        if let Some(rt) = &self.target {
            let size = D2D_SIZE_U { width: width_px.max(1), height: height_px.max(1) };
            unsafe {
                let _ = rt.Resize(&size);
                rt.SetDpi(dpi, dpi);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        hwnd: HWND,
        size_px: (u32, u32),
        dpi: f32,
        layout: &FlyoutLayout,
        snapshot: &UiSnapshot,
        interaction: &UiInteraction,
        app: &AppConfig,
        theme: &ThemeConfig,
        palette: &ThemePalette,
        locale: &LocaleBundle,
    ) -> Result<(), AppError> {
        let rt = self.ensure_target(hwnd, size_px.0, size_px.1, dpi)?.clone();
        let brushes = PaletteBrushes::new(&rt, palette)?;
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&to_d2d_color(palette.surface)));
        }

        let ctx = RenderCtx {
            rt: &rt, dwrite: &self.dwrite, layout, snapshot, interaction, app, theme, locale,
            formats: &self.formats, brushes: &brushes,
        };
        draw_frame(&ctx);
        self.finish_draw(&rt)
    }

    fn finish_draw(&mut self, rt: &ID2D1HwndRenderTarget) -> Result<(), AppError> {
        if let Err(err) = unsafe { rt.EndDraw(None, None) } {
            if err.code() == D2DERR_RECREATE_TARGET {
                self.target = None;
                return Ok(());
            }
            return Err(AppError::Ui(format!("Direct2D EndDraw failed: {err}")));
        }
        Ok(())
    }

    fn ensure_target(
        &mut self,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: f32,
    ) -> Result<&ID2D1HwndRenderTarget, AppError> {
        if self.target.is_none() {
            let render_props = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width: width_px.max(1), height: height_px.max(1) },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = unsafe { self.d2d_factory.CreateHwndRenderTarget(&render_props, &hwnd_props) }
                .map_err(|err| AppError::Ui(format!("CreateHwndRenderTarget failed: {err}")))?;
            self.target = Some(rt);
        }
        Ok(self.target.as_ref().expect("target initialized above"))
    }
}

fn draw_frame(ctx: &RenderCtx<'_>) {
    let frame = RectF::from_xywh(0.5, 0.5, ctx.layout.width - 1.0, ctx.layout.height - 1.0);
    draw_rounded_rect(ctx.rt, frame, ctx.app.ui.corner_radius as f32, 1.0, &ctx.brushes.border);
    draw_header(ctx);

    if let (Some(banner), Some(err_msg)) = (ctx.layout.error_banner, &ctx.snapshot.error) {
        draw_error_banner(ctx, banner, err_msg);
    }

    if let Some(settings_layout) = &ctx.layout.settings {
        draw_settings_view(ctx, settings_layout);
    } else if let Some(empty_rect) = ctx.layout.empty_state_rect {
        draw_empty_or_loading(ctx, empty_rect);
    } else {
        for (idx, row) in ctx.layout.monitor_rows.iter().enumerate() {
            if let Some(mon) = ctx.snapshot.monitors.get(idx) {
                let row_focused = ctx.interaction.focused_row == Some(idx)
                    && ctx.interaction.focused_target != Some(crate::ui::state::HitTarget::MonitorContrastSlider(idx));
                draw_monitor_row(ctx, idx, row, mon, row_focused);
            }
        }
    }
    draw_tooltip(ctx);
}
