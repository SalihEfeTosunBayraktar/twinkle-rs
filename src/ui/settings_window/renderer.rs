use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::config::{LocaleBundle, PresetsTheme, SettingsPalette, SettingsWindowConfig, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::target_type;
use crate::ui::renderer::RenderOutcome;
use crate::ui::settings_window::renderer_frame::{draw_settings_frame, SwRenderCtx};
use crate::ui::settings_window::resources::{SwBrushes, SwFormats};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::state::{Frame, SwState};

// Bir kare için tema girdileri / Theme inputs for one frame
pub struct SwTheme<'a> {
    pub palette: &'a ThemePalette,
    pub surfaces: &'a SettingsPalette,
    pub locale: &'a LocaleBundle,
    pub cfg: &'a SettingsWindowConfig,
    pub presets: &'a PresetsTheme,
    pub dark: bool,
    pub icons: &'a RuleIcons,
    pub app_icon_size: f32,
}

// Ayarlar penceresi HWND hedefi; Mica açıkken saydam (premultiplied) çizer
// Settings window HWND target; draws transparent (premultiplied) while Mica is active
pub struct SwRenderer {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    formats: SwFormats,
    target: Option<ID2D1HwndRenderTarget>,
    size: (u32, u32),
    dpi: f32,
    brushes: Option<(usize, SwBrushes)>,
    transparent: bool,
    gpu: bool,
}

impl SwRenderer {
    pub fn new(theme: &ThemeConfig, transparent: bool, gpu: bool) -> Result<Self, AppError> {
        // SAFETY: Plain factory creation calls.
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
            .map_err(|err| AppError::Ui(format!("D2D1CreateFactory failed: {err}")))?;
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(|err| AppError::Ui(format!("DWriteCreateFactory failed: {err}")))?;
        let formats = SwFormats::new(&dwrite, theme)?;
        Ok(Self { d2d, dwrite, formats, target: None, size: (0, 0), dpi: 0.0, brushes: None, transparent, gpu })
    }

    pub fn resize(&mut self, size: (u32, u32), dpi: f32) {
        if self.size == size && self.dpi == dpi {
            return;
        }
        (self.size, self.dpi) = (size, dpi);
        if let Some(rt) = &self.target {
            // SAFETY: Resizes our own live render target.
            unsafe {
                let _ = rt.Resize(&D2D_SIZE_U { width: size.0.max(1), height: size.1.max(1) });
                rt.SetDpi(dpi, dpi);
            }
        }
    }

    pub fn render(&mut self, hwnd: HWND, frame: &Frame, state: &SwState, theme: &SwTheme<'_>) -> Result<RenderOutcome, AppError> {
        let opaque = !self.transparent;
        self.render_with(hwnd, (theme.palette, theme.surfaces), |rt, dwrite, formats, brushes| {
            let ctx = SwRenderCtx {
                rt, dwrite, frame, state, cfg: theme.cfg, locale: theme.locale, formats, brushes, opaque,
                presets: theme.presets, dark: theme.dark, icons: theme.icons, app_icon_size: theme.app_icon_size,
            };
            draw_settings_frame(&ctx);
        })
    }

    // Saydam mı (Mica); çizim arka planı temizlerken kullanır / Whether the target is transparent (Mica)
    pub fn is_transparent(&self) -> bool {
        self.transparent
    }

    // Ortak hedef, biçim ve fırçalarla bir kare çizer (uygulama seçici de kullanır)
    // Draws one frame with the shared target, formats and brushes (also used by the app picker)
    pub fn render_with(
        &mut self,
        hwnd: HWND,
        (palette, surfaces): (&ThemePalette, &SettingsPalette),
        draw: impl FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &SwFormats, &SwBrushes),
    ) -> Result<RenderOutcome, AppError> {
        let rt = self.ensure_target(hwnd)?.clone();
        let key = surfaces as *const SettingsPalette as usize;
        let brushes = match self.brushes.take() {
            Some((k, b)) if k == key => b,
            _ => SwBrushes::new(&rt, palette, surfaces)?,
        };
        // SAFETY: BeginDraw/EndDraw bracket all drawing on this target.
        unsafe { rt.BeginDraw() };
        draw(&rt, &self.dwrite, &self.formats, &brushes);
        self.brushes = Some((key, brushes));
        if let Err(err) = unsafe { rt.EndDraw(None, None) } {
            (self.target, self.brushes) = (None, None);
            if err.code() == D2DERR_RECREATE_TARGET {
                return Ok(RenderOutcome::Redraw);
            }
            return Err(AppError::Ui(format!("settings EndDraw failed: {err}")));
        }
        Ok(RenderOutcome::Done)
    }

    fn ensure_target(&mut self, hwnd: HWND) -> Result<&ID2D1HwndRenderTarget, AppError> {
        if self.target.is_none() {
            let alpha = if self.transparent { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE };
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: target_type(self.gpu),
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
                dpiX: self.dpi,
                dpiY: self.dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width: self.size.0.max(1), height: self.size.1.max(1) },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            // SAFETY: Valid factory and HWND owned by this window.
            let rt = unsafe { self.d2d.CreateHwndRenderTarget(&props, &hwnd_props) }
                .map_err(|err| AppError::Ui(format!("CreateHwndRenderTarget failed: {err}")))?;
            if self.transparent {
                // Saydam yüzeyde ClearType renk saçağı bırakır / ClearType fringes on a transparent surface
                let base: &ID2D1RenderTarget = &rt;
                unsafe { base.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
            }
            (self.target, self.brushes) = (Some(rt), None);
        }
        Ok(self.target.as_ref().expect("target initialized above"))
    }
}
