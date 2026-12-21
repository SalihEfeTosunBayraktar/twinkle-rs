use std::cell::RefCell;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, MSG,
};

use crate::backend::fallback_names::set_fallback_names;
use crate::backend::{DisplayEvent, DisplayWatcher};
use crate::config::ConfigBundle;
use crate::model::AppError;
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::renderer::FlyoutRenderer;
use crate::ui::state::UiInteraction;
use crate::ui::theme_resolver::{
    read_windows_apps_light_theme, read_windows_system_light_theme, resolve_theme,
};
use crate::ui::tray_recovery::{install_tray_tolerant, register_taskbar_created, schedule_tray_retry};
use crate::ui::tray_wheel::format_tray_tooltip;
use crate::ui::window::FlyoutApp;
use crate::ui::window_proc::wnd_proc;
use crate::ui::window_tray::{create_osd, install_tray_wheel_hook};
use crate::ui::window_position::position_flyout;
use crate::ui::window_win32::{apply_dwm_dark_mode, create_flyout_hwnd, HwndGuard};
use crate::ui::worker::{HwndNotifier, WorkerHandle};

const WINDOW_CLASS: &str = "RustyTwinklesFlyoutWindow";
const INITIAL_HEIGHT_PX: u32 = 200;

// Pencereyi, tepsi simgesini ve arka plan işçisini kurup Win32 mesaj döngüsünü çalıştırır
// Builds flyout window, tray icon, and worker thread, then runs the Win32 message loop
pub fn run_flyout_loop(
    config: ConfigBundle,
    coordinator: BrightnessCoordinator,
    scheduler: TimeOfDayScheduler,
    watcher: Option<DisplayWatcher>,
    display_rx: Option<Receiver<DisplayEvent>>,
) -> Result<(), AppError> {
    register_taskbar_created();
    let (hwnd, mut guard, mut app) =
        init_flyout_app(config, coordinator, scheduler, watcher, display_rx)?;
    if app.tray.is_none() {
        schedule_tray_retry(&mut app);
    }
    let (layout, _) = app.current_layout();
    let (w, h, dpi) = position_flyout(hwnd, layout.width, layout.height, false);
    app.apply_resized(w, h, dpi);

    let cell_ptr = Box::into_raw(Box::new(RefCell::new(app)));
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, cell_ptr as isize) };
    guard.disarm();
    run_message_loop();

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(cell_ptr));
    }
    Ok(())
}

fn init_flyout_app(
    config: ConfigBundle,
    coordinator: BrightnessCoordinator,
    scheduler: TimeOfDayScheduler,
    watcher: Option<DisplayWatcher>,
    display_rx: Option<Receiver<DisplayEvent>>,
) -> Result<(HWND, HwndGuard, FlyoutApp), AppError> {
    let initial_w = config.app.ui.flyout_width;
    let language = coordinator.settings().language;
    let locale = config.locales.for_language(language);
    set_fallback_names(&locale.status);
    let title = locale.app.title.clone();
    let initial_tip = format_tray_tooltip(locale, &[], None);
    let hwnd = create_flyout_hwnd(WINDOW_CLASS, &title, Some(wnd_proc), initial_w as i32, INITIAL_HEIGHT_PX as i32)?;
    let guard = HwndGuard::new(hwnd);

    let apps_light = read_windows_apps_light_theme();
    let sys_light = read_windows_system_light_theme();
    let dark = resolve_theme(coordinator.settings().theme, apps_light).is_dark();
    apply_dwm_dark_mode(hwnd, dark);

    let renderer = FlyoutRenderer::new(&config.theme, config.app.ui.gpu_rendering)?;
    let tray = install_tray_tolerant(hwnd, &initial_tip, sys_light, &config.theme);
    let tray_wheel = install_tray_wheel_hook(hwnd);
    let foreground_hook = crate::ui::foreground::ForegroundHook::install(hwnd).inspect_err(|e| tracing::warn!(error = %e, "foreground hook unavailable; app profiles disabled")).ok();
    let osd = create_osd(hwnd, &config);
    let worker = WorkerHandle::spawn(coordinator, scheduler, display_rx, Arc::new(HwndNotifier::new(hwnd)))?;

    let app = FlyoutApp {
        hwnd, config, renderer, worker, tray_wheel, foreground_hook, tray, _watcher: watcher,
        interaction: UiInteraction::default(), tray_scroll_target: None,
        osd, apps_light, size_px: (initial_w, INITIAL_HEIGHT_PX),
        tray_retry_attempt: 0, last_deactivate_hide: None,
        dwm_dark: Some(dark), sys_light, paint_failures: 0, last_wheel_step: None,
        language, settings_window: None,
    };
    Ok((hwnd, guard, app))
}

fn run_message_loop() {
    let mut msg = MSG::default();
    // GetMessageW hata durumunda -1 döner; > 0 kontrolü sonsuz döngüyü önler
    // GetMessageW returns -1 on error; checking > 0 prevents an infinite loop
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

