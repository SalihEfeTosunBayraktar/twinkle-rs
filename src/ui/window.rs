use std::cell::RefCell;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, MSG,
};

use crate::backend::{DisplayEvent, DisplayWatcher};
use crate::config::{ConfigBundle, LocaleBundle};
use crate::model::AppError;
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::input::{handle_char_input, InputOutcome};
use crate::ui::layout::{compute_layout, FlyoutLayout};
use crate::ui::renderer::FlyoutRenderer;
use crate::ui::state::{UiCommand, UiInteraction, UiSnapshot, UiView};
use crate::ui::theme_resolver::{
    read_windows_apps_light_theme, read_windows_system_light_theme, resolve_theme, select_palette,
};
use crate::ui::tray::TrayIcon;
use crate::ui::tray_wheel::{format_tray_tooltip, TrayWheelHook};
use crate::ui::window_proc::wnd_proc;
use crate::ui::window_tray::{install_tray_wheel_hook, sync_tray_tooltip};
use crate::ui::window_win32::{
    apply_dwm_dark_mode, create_flyout_hwnd, position_flyout, window_dpi, HwndGuard,
};
use crate::ui::worker::{HwndNotifier, WorkerHandle};

const WINDOW_CLASS: &str = "TwinkleRsFlyoutWindow";
const INITIAL_HEIGHT_PX: u32 = 200;

// RefCell ödüncü bırakıldıktan sonra çalıştırılacak yeniden girişli Win32 eylemleri
// Re-entrant Win32 actions executed only after the RefCell<FlyoutApp> borrow is dropped
pub(crate) enum DeferredWinAction {
    None,
    Invalidate,
    SetCapture { invalidate: bool },
    ReleaseCapture { invalidate: bool },
    Resize { width: f32, height: f32, show: bool, invalidate: bool },
    ShowFlyout { width: f32, height: f32 },
    HideFlyout,
    ShowContextMenu { locale: Box<LocaleBundle>, linked: bool },
    DestroyWindow,
}

pub struct FlyoutApp {
    pub hwnd: HWND,
    pub config: ConfigBundle,
    pub renderer: FlyoutRenderer,
    pub worker: WorkerHandle,
    // Kanca tepsi simgesinden önce düşürülmeli; alan sırası bırakma sırasını belirler
    // Hook must drop before TrayIcon so no callback queries a removed tray icon on teardown
    pub tray_wheel: Option<TrayWheelHook>,
    pub tray: Option<TrayIcon>,
    _watcher: Option<DisplayWatcher>,
    pub interaction: UiInteraction,
    pub tray_scroll_target: Option<usize>,
    pub apps_light: bool,
    pub size_px: (u32, u32),
}

// Pencereyi, tepsi simgesini ve arka plan işçisini kurup Win32 mesaj döngüsünü çalıştırır
// Builds flyout window, tray icon, and worker thread, then runs the Win32 message loop
pub fn run_flyout_loop(
    config: ConfigBundle,
    coordinator: BrightnessCoordinator,
    scheduler: TimeOfDayScheduler,
    watcher: Option<DisplayWatcher>,
    display_rx: Option<Receiver<DisplayEvent>>,
) -> Result<(), AppError> {
    let (hwnd, mut guard, mut app) =
        init_flyout_app(config, coordinator, scheduler, watcher, display_rx)?;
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
    let locale = config.locales.for_language(coordinator.settings().language);
    let title = locale.app.title.clone();
    let initial_tip = format_tray_tooltip(locale, &[], None);
    let hwnd = create_flyout_hwnd(WINDOW_CLASS, &title, Some(wnd_proc), initial_w as i32, INITIAL_HEIGHT_PX as i32)?;
    let guard = HwndGuard::new(hwnd);

    let apps_light = read_windows_apps_light_theme();
    let sys_light = read_windows_system_light_theme();
    apply_dwm_dark_mode(hwnd, resolve_theme(coordinator.settings().theme, apps_light).is_dark());

    let renderer = FlyoutRenderer::new(&config.theme)?;
    let tray = TrayIcon::install(hwnd, &initial_tip, sys_light, &config.theme)?;
    let tray_wheel = install_tray_wheel_hook(hwnd);
    let worker = WorkerHandle::spawn(coordinator, scheduler, display_rx, Arc::new(HwndNotifier::new(hwnd)))?;

    let app = FlyoutApp {
        hwnd, config, renderer, worker, tray_wheel, tray: Some(tray), _watcher: watcher,
        interaction: UiInteraction::default(), tray_scroll_target: None,
        apps_light, size_px: (initial_w, INITIAL_HEIGHT_PX),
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

impl FlyoutApp {
    pub fn current_layout(&self) -> (FlyoutLayout, UiSnapshot) {
        let snap = self.worker.snapshot();
        let layout = compute_layout(
            &self.config.app.ui,
            self.interaction.view,
            &snap,
            &self.interaction.expanded_monitors,
        );
        (layout, snap)
    }

    pub fn apply_resized(&mut self, w: u32, h: u32, dpi: f32) {
        self.size_px = (w, h);
        self.renderer.resize(w, h, dpi);
    }

    pub(crate) fn show_flyout(&mut self, view: UiView) -> DeferredWinAction {
        self.interaction.view = view;
        self.interaction.visible = true;
        self.interaction.focused_target = None;
        self.interaction.draft.blur();
        let stale_secs = self.config.app.timing.stale_refresh_secs;
        if self.interaction.last_refresh.elapsed() >= Duration::from_secs(stale_secs) {
            self.interaction.last_refresh = Instant::now();
            self.worker.send(UiCommand::Refresh);
        }
        let (layout, _) = self.current_layout();
        DeferredWinAction::ShowFlyout { width: layout.width, height: layout.height }
    }

    pub(crate) fn hide_flyout(&mut self) -> DeferredWinAction {
        self.interaction.visible = false;
        self.interaction.dragging_monitor = None;
        self.interaction.dragging_contrast = None;
        self.interaction.hovered = None;
        self.interaction.tracking_mouse_leave = false;
        self.interaction.focused_target = None;
        self.interaction.draft.blur();
        DeferredWinAction::HideFlyout
    }

    pub(crate) fn toggle_flyout(&mut self) -> DeferredWinAction {
        if self.interaction.visible { self.hide_flyout() } else { self.show_flyout(UiView::Main) }
    }

    pub fn paint(&mut self) {
        let (layout, snap) = self.current_layout();
        let dpi = window_dpi(self.hwnd);
        let palette = select_palette(&self.config.theme, resolve_theme(snap.settings.theme, self.apps_light));
        let locale = self.config.locales.for_language(snap.settings.language);
        let _ = self.renderer.render(
            self.hwnd, self.size_px, dpi, &layout, &snap,
            &self.interaction, &self.config.app, &self.config.theme, palette, locale,
        );
    }

    pub(crate) fn handle_char(&mut self, ch: char) -> DeferredWinAction {
        let out = handle_char_input(ch, &mut self.interaction);
        self.outcome_to_action(out)
    }

    pub(crate) fn outcome_to_action(&mut self, outcome: InputOutcome) -> DeferredWinAction {
        if outcome.hide_flyout { return self.hide_flyout(); }
        if outcome.needs_resize {
            let (layout, _) = self.current_layout();
            return DeferredWinAction::Resize {
                width: layout.width, height: layout.height,
                show: self.interaction.visible, invalidate: outcome.needs_repaint,
            };
        }
        if outcome.needs_repaint { DeferredWinAction::Invalidate } else { DeferredWinAction::None }
    }

    pub(crate) fn handle_state_updated(&mut self) -> DeferredWinAction {
        if self.interaction.dragging_monitor.is_none() {
            self.interaction.optimistic_levels.clear();
        }
        if self.interaction.dragging_contrast.is_none() {
            self.interaction.optimistic_contrast.clear();
        }
        let (layout, snap) = self.current_layout();
        sync_tray_tooltip(self, &snap);
        apply_dwm_dark_mode(self.hwnd, resolve_theme(snap.settings.theme, self.apps_light).is_dark());
        DeferredWinAction::Resize {
            width: layout.width, height: layout.height,
            show: self.interaction.visible, invalidate: true,
        }
    }
}
