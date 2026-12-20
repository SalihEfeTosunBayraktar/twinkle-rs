use std::fs;
use std::path::Path;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::config::{ConfigBundle, SettingsPalette, ThemePalette};
use crate::model::Language;
use crate::ui::osd_render::OsdBitmap;
use crate::ui::osd_render_tests::encode_png;
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::renderer_frame::{draw_settings_frame, SwRenderCtx};
use crate::ui::settings_window::resources::{SwBrushes, SwFormats};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::state::{Env, SwState};
use crate::ui::state::UiSnapshot;

const DPI: f32 = 192.0;
const SIZE: (f32, f32) = (980.0, 660.0);

pub(super) struct Shot<'a> {
    pub(super) state: SwState,
    pub(super) snap: UiSnapshot,
    pub(super) palettes: (&'a ThemePalette, &'a SettingsPalette),
    pub(super) language: Language,
    pub(super) size: (f32, f32),
}

// Gerçek ayarlar penceresi çizimini ekran dışı DIB'e yapar (opak/Mica'sız mod) ve BGRA pikselleri döner
// Draws the real settings window offscreen into a DIB (opaque, non-Mica mode); returns BGRA pixels
pub(super) fn render(bundle: &ConfigBundle, shot: &Shot<'_>) -> (u32, u32, Vec<u32>) {
    render_with_icons(bundle, shot, &RuleIcons::default())
}

// Aynısı, kural kartları için verilen uygulama simgeleriyle / The same, with the app icons given for the rule cards
pub(super) fn render_with_icons(bundle: &ConfigBundle, shot: &Shot<'_>, icons: &RuleIcons) -> (u32, u32, Vec<u32>) {
    let locale = bundle.locales.for_language(shot.language);
    let env = Env { snapshot: &shot.snap, app: &bundle.app, locale, size: shot.size };
    let frame = shot.state.build_frame(&env);
    let (w, h) = ((shot.size.0 * DPI / 96.0) as i32, (shot.size.1 * DPI / 96.0) as i32);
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
        dc.SetDpi(DPI, DPI);
    }
    let rt: ID2D1RenderTarget = windows::core::Interface::cast(&dc).unwrap();
    let brushes = SwBrushes::new(&rt, shot.palettes.0, shot.palettes.1).unwrap();
    let formats = SwFormats::new(&dwrite, &bundle.theme).unwrap();
    let ctx = SwRenderCtx {
        rt: &rt, dwrite: &dwrite, frame: &frame, state: &shot.state, cfg: &bundle.app.settings_window,
        locale, formats: &formats, brushes: &brushes, opaque: true,
        presets: &bundle.theme.presets, dark: std::ptr::eq(shot.palettes.0, &bundle.theme.dark),
        icons, app_icon_size: bundle.app.app_profiles.icon_size,
    };
    unsafe { rt.BeginDraw() };
    draw_settings_frame(&ctx);
    unsafe { rt.EndDraw(None, None) }.unwrap();
    (w as u32, h as u32, bitmap.pixels().to_vec())
}

pub(super) fn write_png(path: &Path, (w, h, px): &(u32, u32, Vec<u32>)) {
    let rgb: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    fs::write(path, encode_png(*w, *h, &rgb)).unwrap();
}

// Arka plan rengi tüm köşelerde; içerik (metin/kart) ortada farklı pikseller üretir
// Background color fills the corners; content (text and cards) produces differing pixels
#[test]
fn settings_frame_renders_background_and_content_for_every_page() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let pal = (&bundle.theme.dark, &bundle.theme.settings_window.dark);
    for page in 0..crate::ui::settings_window::pages::registry().len() {
        let shot = Shot { state: SwState { page, ..Default::default() }, snap: snapshot(2), palettes: pal, language: Language::En, size: SIZE };
        let (w, _, px) = render(&bundle, &shot);
        let corner = px[px.len() - 1] & 0x00FF_FFFF;
        assert_eq!(corner, 0x0020_2020, "page {page} background");
        let distinct = px.iter().filter(|p| (**p & 0x00FF_FFFF) != corner).count();
        assert!(distinct > (w as usize) * 10, "page {page} drew too little: {distinct}");
    }
}

fn shots<'a>(bundle: &'a ConfigBundle) -> Vec<(String, Shot<'a>)> {
    let t = &bundle.theme;
    let keys = ["general", "schedule", "presets", "app-profiles", "idle-dimming"];
    let mut out = Vec::new();
    for (mode, pal) in [("dark", (&t.dark, &t.settings_window.dark)), ("light", (&t.light, &t.settings_window.light))] {
        for (page, key) in keys.iter().enumerate() {
            let state = SwState { page, ..Default::default() };
            out.push((format!("q22-{key}-{mode}.png"), Shot { state, snap: snapshot(3), palettes: pal, language: Language::En, size: SIZE }));
        }
    }
    let focus = SwTarget::Control(ControlRef { item: 3, control: 0 });
    let hover = Hit { target: SwTarget::Control(ControlRef { item: 2, control: 1 }), option: 0 };
    let state = SwState { page: 1, focused: Some(focus), focus_visible: true, hovered: Some(hover), ..Default::default() };
    out.push(("q22-schedule-states-tr-dark.png".into(), Shot { state, snap: snapshot(3), palettes: (&t.dark, &t.settings_window.dark), language: Language::Tr, size: SIZE }));
    let state = SwState { page: 0, ..Default::default() };
    out.push(("q22-general-compact-tr-light.png".into(), Shot { state, snap: snapshot(0), palettes: (&t.light, &t.settings_window.light), language: Language::Tr, size: (640.0, 480.0) }));
    out
}

// SETTINGS_EVIDENCE_DIR ayarlıysa her kategori için koyu/açık PNG yazar
// Writes a dark and light PNG per category when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_settings_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    for (file, shot) in shots(&bundle) {
        write_png(&Path::new(&dir).join(file), &render(&bundle, &shot));
    }
}
