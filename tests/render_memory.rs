// Q44: D2D çizim kaynaklarının bellek/tutamaç sayaçlarını gizli pencerede kilitler (kendi sürecinde tek test)
// Q44: locks process memory/handle counters of the D2D renderers on a hidden window (one test, own process)
use std::collections::HashSet;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GetProcessHandleCount, GR_GDIOBJECTS, GR_USEROBJECTS};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, DestroyWindow};

use rusty_twinkles::config::ConfigBundle;
use rusty_twinkles::model::{Language, ThemeMode, UserSettings};
use rusty_twinkles::ui::layout::compute_layout;
use rusty_twinkles::ui::osd_render::{OsdFrame, OsdRenderer};
use rusty_twinkles::ui::renderer::FlyoutRenderer;
use rusty_twinkles::ui::settings_window::renderer::SwRenderer;
use rusty_twinkles::ui::state::{UiInteraction, UiSnapshot};
use rusty_twinkles::ui::window_win32::create_flyout_hwnd;

const MB: f64 = 1024.0 * 1024.0;
const DPI: f32 = 144.0;
const CYCLES: usize = 30;
const WARMUP: usize = 5;
// A GPU target measured +605 handles / +32 MB private on the first draw (AMD driver); software measured +53 / +4 MB
const FIRST_DRAW_MAX_HANDLES: i64 = 200;
const FIRST_DRAW_MAX_PRIVATE_MB: f64 = 16.0;
// After warm-up, repeated open/draw/close cycles must stay flat
const CYCLE_MAX_HANDLES: i64 = 10;
const CYCLE_MAX_GDI_USER: i64 = 2;
const CYCLE_MAX_PRIVATE_MB: f64 = 3.0;

#[derive(Debug, Clone, Copy)]
struct Counters {
    private_mb: f64,
    handles: i64,
    gdi_user: i64,
}

fn counters() -> Counters {
    // SAFETY: Queries on the current process pseudo-handle with a correctly sized struct.
    unsafe {
        let p = GetCurrentProcess();
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = K32GetProcessMemoryInfo(p, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
        let mut handles = 0u32;
        let _ = GetProcessHandleCount(p, &mut handles);
        let gdi_user = GetGuiResources(p, GR_GDIOBJECTS) + GetGuiResources(p, GR_USEROBJECTS);
        Counters { private_mb: m.PrivateUsage as f64 / MB, handles: handles as i64, gdi_user: gdi_user as i64 }
    }
}

unsafe extern "system" fn def_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

fn snapshot() -> UiSnapshot {
    UiSnapshot { monitors: Vec::new(), settings: UserSettings::with_defaults(ThemeMode::Dark, Language::En), loading: false, error: None }
}

fn draw_flyout(r: &mut FlyoutRenderer, hwnd: HWND, b: &ConfigBundle, snap: &UiSnapshot) {
    let layout = compute_layout(&b.app.ui, snap, &HashSet::new());
    let size = ((layout.width * DPI / 96.0) as u32, (layout.height * DPI / 96.0) as u32);
    let locale = b.locales.for_language(Language::En);
    r.render(hwnd, size, DPI, &layout, snap, &UiInteraction::default(), &b.app, &b.theme, &b.theme.dark, locale).unwrap();
}

fn draw_settings(b: &ConfigBundle, hwnd: HWND) {
    let cfg = &b.app.settings_window;
    let mut r = SwRenderer::new(&b.theme, false, cfg.gpu_rendering).unwrap();
    r.resize(((cfg.default_width * DPI / 96.0) as u32, (cfg.default_height * DPI / 96.0) as u32), DPI);
    r.render_with(hwnd, (&b.theme.dark, &b.theme.settings_window.dark), |_, _, _, _| {}).unwrap();
}

fn draw_osd(r: &OsdRenderer, b: &ConfigBundle) {
    r.render(&OsdFrame { label: "H25T7", value_text: "55%", fraction: 0.55, dpi: DPI, palette: &b.theme.dark }).unwrap();
}

fn assert_first_draw(label: &str, before: Counters, first: Counters) {
    println!("{label} first draw: {before:?} -> {first:?}");
    assert!(first.handles - before.handles <= FIRST_DRAW_MAX_HANDLES, "{label} first draw opened a GPU device: {before:?} -> {first:?}");
    assert!(first.private_mb - before.private_mb <= FIRST_DRAW_MAX_PRIVATE_MB, "{label} first draw: {before:?} -> {first:?}");
}

fn assert_flat(label: &str, warm: Counters, end: Counters) {
    println!("{label}: warm {warm:?} -> end {end:?}");
    assert!(end.handles - warm.handles <= CYCLE_MAX_HANDLES, "{label}: handles grew {warm:?} -> {end:?}");
    assert!(end.gdi_user - warm.gdi_user <= CYCLE_MAX_GDI_USER, "{label}: GDI/USER grew {warm:?} -> {end:?}");
    assert!(end.private_mb - warm.private_mb <= CYCLE_MAX_PRIVATE_MB, "{label}: private grew {warm:?} -> {end:?}");
}

fn cycle(label: &str, mut step: impl FnMut()) {
    let mut warm = counters();
    for i in 0..CYCLES {
        step();
        if i + 1 == WARMUP {
            warm = counters();
        }
    }
    assert_flat(label, warm, counters());
}

#[test]
fn renderers_keep_no_gpu_device_alive_and_stay_flat_over_open_close_cycles() {
    let b = ConfigBundle::load_embedded().unwrap();
    assert!(!b.app.ui.gpu_rendering && !b.app.osd.gpu_rendering, "always-alive surfaces must draw in software");
    let hwnd = create_flyout_hwnd("RustyTwinklesQ44Probe", "q44", Some(def_proc), 1, 1).unwrap();
    let snap = snapshot();
    let osd = OsdRenderer::new(&b.theme, b.app.osd.clone()).unwrap();
    let before = counters();
    draw_osd(&osd, &b);
    assert_first_draw("osd", before, counters());
    let mut flyout = FlyoutRenderer::new(&b.theme, b.app.ui.gpu_rendering).unwrap();
    let before = counters();
    draw_flyout(&mut flyout, hwnd, &b, &snap);
    assert_first_draw("flyout", before, counters());
    cycle("osd redraw", || draw_osd(&osd, &b));
    cycle("flyout redraw", || draw_flyout(&mut flyout, hwnd, &b, &snap));
    cycle("flyout renderer recreate", || {
        let mut r = FlyoutRenderer::new(&b.theme, b.app.ui.gpu_rendering).unwrap();
        draw_flyout(&mut r, hwnd, &b, &snap);
    });
    cycle("settings renderer open/close", || draw_settings(&b, hwnd));
    // SAFETY: Destroys the hidden probe window created above.
    unsafe { let _ = DestroyWindow(hwnd); }
}
