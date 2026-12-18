use std::collections::HashSet;
use std::fs;
use std::path::Path;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::config::{ConfigBundle, ThemePalette};
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, ThemeMode,
    UserSettings,
};
use crate::ui::d2d_helpers::{to_d2d_color, TextFormats};
use crate::ui::layout::compute_layout;
use crate::ui::osd_render::OsdBitmap;
use crate::ui::osd_render_tests::encode_png;
use crate::ui::renderer::{draw_frame, PaletteBrushes, RenderCtx};
use crate::ui::state::{UiInteraction, UiSnapshot};

const DPI: f32 = 192.0;
const CHROMA_THRESHOLD: i32 = 24;

fn snapshot() -> UiSnapshot {
    let monitors = [("BOE0B9E (Internal)", 70u8, true), ("H25T7", 55, false)]
        .iter()
        .map(|(name, level, internal)| MonitorInfo {
            id: MonitorId::new(*name).unwrap(),
            name: (*name).to_string(),
            backend: MonitorBackend::DdcCi,
            status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(*level, 0, 100),
            contrast: None,
            is_internal: *internal,
        })
        .collect();
    UiSnapshot {
        monitors,
        settings: UserSettings::with_defaults(ThemeMode::System, Language::En),
        loading: false,
        error: None,
    }
}

// Gerçek D2D ile ekran dışı DIB'e çizer; BGRA piksel ve boyut döner
// Draws the real flyout offscreen with D2D into a DIB; returns BGRA pixels and size
fn render(bundle: &ConfigBundle, palette: &ThemePalette, mode: D2D1_ALPHA_MODE) -> (u32, u32, Vec<u32>) {
    let snap = snapshot();
    let layout = compute_layout(&bundle.app.ui, &snap, &HashSet::new());
    let (w, h) = ((layout.width * DPI / 96.0) as i32, (layout.height * DPI / 96.0) as i32);
    let bitmap = OsdBitmap::create(w, h).unwrap();
    let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.unwrap();
    let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: mode },
        ..Default::default()
    };
    let dc = unsafe { d2d.CreateDCRenderTarget(&props) }.unwrap();
    let area = RECT { left: 0, top: 0, right: w, bottom: h };
    unsafe {
        dc.BindDC(bitmap.hdc(), &area).unwrap();
        dc.SetDpi(DPI, DPI);
    }
    let rt: ID2D1RenderTarget = windows::core::Interface::cast(&dc).unwrap();
    let brushes = PaletteBrushes::new(&rt, palette).unwrap();
    let formats = TextFormats::new(&dwrite, &bundle.theme).unwrap();
    let locale = bundle.locales.for_language(Language::En);
    let interaction = UiInteraction::default();
    unsafe {
        rt.BeginDraw();
        rt.Clear(Some(&to_d2d_color(palette.surface)));
    }
    let ctx = RenderCtx {
        rt: &rt, dwrite: &dwrite, layout: &layout, snapshot: &snap, interaction: &interaction,
        app: &bundle.app, theme: &bundle.theme, locale, formats: &formats, brushes: &brushes,
        dark: std::ptr::eq(palette, &bundle.theme.dark),
    };
    draw_frame(&ctx);
    unsafe { rt.EndDraw(None, None) }.unwrap();
    (w as u32, h as u32, bitmap.pixels().to_vec())
}

fn chroma_pixels(pixels: &[u32]) -> usize {
    pixels
        .iter()
        .filter(|p| {
            let c = [((**p >> 16) & 0xFF) as i32, ((**p >> 8) & 0xFF) as i32, (**p & 0xFF) as i32];
            c.iter().max().unwrap() - c.iter().min().unwrap() > CHROMA_THRESHOLD
        })
        .count()
}

fn write_png(path: &Path, (w, h, px): &(u32, u32, Vec<u32>)) {
    let rgb: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    fs::write(path, encode_png(*w, *h, &rgb)).unwrap();
}

// Opak hedefte ClearType (renkli kenar pikselleri) çalışmalı; premultiplied modda gri tonlamaya düşer
// ClearType (colored fringe pixels) must work on the opaque target; premultiplied falls back to grayscale
#[test]
fn opaque_alpha_mode_enables_cleartype_text() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let palette = &bundle.theme.dark;
    let ignore = chroma_pixels(&render(&bundle, palette, D2D1_ALPHA_MODE_IGNORE).2);
    let premul = chroma_pixels(&render(&bundle, palette, D2D1_ALPHA_MODE_PREMULTIPLIED).2);
    assert!(ignore > premul + 50, "ClearType fringes: ignore={ignore} premultiplied={premul}");
}

// FLYOUT_EVIDENCE_DIR ayarlıysa gerçek D2D çıktısını PNG olarak yazar
// Writes the real offscreen D2D flyout as PNG when FLYOUT_EVIDENCE_DIR is set
#[test]
fn write_flyout_evidence_when_requested() {
    let Ok(dir) = std::env::var("FLYOUT_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    for (file, palette) in [("q18-flyout-dark.png", &bundle.theme.dark), ("q18-flyout-light.png", &bundle.theme.light)] {
        write_png(&Path::new(&dir).join(file), &render(&bundle, palette, D2D1_ALPHA_MODE_IGNORE));
    }
    let before = render(&bundle, &bundle.theme.dark, D2D1_ALPHA_MODE_PREMULTIPLIED);
    write_png(&Path::new(&dir).join("q18-flyout-dark-before-premultiplied.png"), &before);
}
