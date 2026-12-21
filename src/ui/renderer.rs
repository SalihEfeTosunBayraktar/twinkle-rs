use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::config::{AppConfig, LocaleBundle, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::{draw_rounded_rect, target_type, to_d2d_color, TextFormats};
pub use crate::ui::renderer_brushes::PaletteBrushes;
use crate::ui::layout::{FlyoutLayout, RectF};
use crate::ui::renderer_main::{
    draw_empty_or_loading, draw_error_banner, draw_header, draw_monitor_row,
};
use crate::ui::renderer_strip::draw_strip;
use crate::ui::renderer_tooltip::draw_tooltip;
use crate::ui::state::{UiInteraction, UiSnapshot};

// Çizim alt modüllerine iletilen ortak kare bağlamı / Shared per-frame rendering context
pub struct RenderCtx<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub dwrite: &'a IDWriteFactory,
    pub layout: &'a FlyoutLayout,
    pub snapshot: &'a UiSnapshot,
    pub interaction: &'a UiInteraction,
    pub app: &'a AppConfig,
    pub theme: &'a ThemeConfig,
    pub locale: &'a LocaleBundle,
    pub formats: &'a TextFormats,
    pub brushes: &'a PaletteBrushes,
    // Koyu tema mı (ön ayar renk tonu seçimi) / Whether the theme is dark (preset tone selection)
    pub dark: bool,
}

// Direct2D1 + DirectWrite donanım hızlandırmalı açılır panel çizicisi
// Hardware-accelerated Direct2D1 + DirectWrite flyout renderer
pub struct FlyoutRenderer {
    d2d_factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    formats: TextFormats,
    target: Option<ID2D1HwndRenderTarget>,
    // Hedefin son boyutu/DPI'ı; değişmediyse Resize atlanır / Last target size and DPI to skip no-op resizes
    size: (u32, u32),
    dpi: f32,
    // Palet kimliğine (adres) göre önbelleğe alınmış fırçalar; hedef yenilenince düşer
    // Brushes cached per palette identity (address); dropped whenever the target is recreated
    brushes: Option<(usize, PaletteBrushes)>,
    // GPU hedefi mi ([ui] gpu_rendering) / Whether the target uses the GPU ([ui] gpu_rendering)
    gpu: bool,
}

// Bir çizimin sonucu: hedef düştüyse çağıran yeniden boyatmalı / Result of one draw: Redraw means invalidate again
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderOutcome {
    Done,
    Redraw,
}

impl FlyoutRenderer {
    pub fn new(theme: &ThemeConfig, gpu: bool) -> Result<Self, AppError> {
        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .map_err(|err| AppError::Ui(format!("D2D1CreateFactory failed: {err}")))?;
        let dwrite: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .map_err(|err| AppError::Ui(format!("DWriteCreateFactory failed: {err}")))?;
        let formats = TextFormats::new(&dwrite, theme)?;
        Ok(Self { d2d_factory, dwrite, formats, target: None, size: (0, 0), dpi: 0.0, brushes: None, gpu })
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) {
        if self.size == (width_px, height_px) && self.dpi == dpi {
            return;
        }
        self.size = (width_px, height_px);
        self.dpi = dpi;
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
    ) -> Result<RenderOutcome, AppError> {
        let rt = self.ensure_target(hwnd, size_px.0, size_px.1, dpi)?.clone();
        let brushes = self.take_brushes(&rt, palette)?;
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&to_d2d_color(palette.surface)));
        }

        let ctx = RenderCtx {
            rt: &rt, dwrite: &self.dwrite, layout, snapshot, interaction, app, theme, locale,
            formats: &self.formats, brushes: &brushes,
            dark: std::ptr::eq(palette, &theme.dark),
        };
        draw_frame(&ctx);
        self.brushes = Some((palette as *const ThemePalette as usize, brushes));
        self.finish_draw(&rt)
    }

    fn take_brushes(
        &mut self,
        rt: &ID2D1HwndRenderTarget,
        palette: &ThemePalette,
    ) -> Result<PaletteBrushes, AppError> {
        let key = palette as *const ThemePalette as usize;
        match self.brushes.take() {
            Some((cached, brushes)) if cached == key => Ok(brushes),
            _ => PaletteBrushes::new(rt, palette),
        }
    }

    fn finish_draw(&mut self, rt: &ID2D1HwndRenderTarget) -> Result<RenderOutcome, AppError> {
        if let Err(err) = unsafe { rt.EndDraw(None, None) } {
            self.target = None;
            self.brushes = None;
            if err.code() == D2DERR_RECREATE_TARGET {
                return Ok(RenderOutcome::Redraw);
            }
            return Err(AppError::Ui(format!("Direct2D EndDraw failed: {err}")));
        }
        Ok(RenderOutcome::Done)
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
                r#type: target_type(self.gpu),
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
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
            self.brushes = None;
            self.size = (width_px, height_px);
            self.dpi = dpi;
        }
        Ok(self.target.as_ref().expect("target initialized above"))
    }
}

pub(crate) fn draw_frame(ctx: &RenderCtx<'_>) {
    let frame = RectF::from_xywh(0.5, 0.5, ctx.layout.width - 1.0, ctx.layout.height - 1.0);
    draw_rounded_rect(ctx.rt, frame, ctx.app.ui.corner_radius as f32, 1.0, &ctx.brushes.border);
    draw_header(ctx);

    if let (Some(banner), Some(err_msg)) = (ctx.layout.error_banner, &ctx.snapshot.error) {
        draw_error_banner(ctx, banner, err_msg);
    }

    if let Some(empty_rect) = ctx.layout.empty_state_rect {
        draw_empty_or_loading(ctx, empty_rect);
    } else {
        for (idx, row) in ctx.layout.monitor_rows.iter().enumerate() {
            if let Some(mon) = ctx.snapshot.monitors.get(idx) {
                draw_monitor_row(ctx, idx, row, mon, ctx.interaction.ring_row(idx));
            }
        }
    }
    draw_strip(ctx);
    draw_tooltip(ctx);
}
