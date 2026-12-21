use std::cell::RefCell;
use std::sync::mpsc::Receiver;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::warn;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, GWLP_USERDATA, SW_SHOWNORMAL};

use crate::config::{AppPickerStrings, ConfigBundle};
use crate::model::AppError;
use crate::ui::app_picker::icon_cache::IconCache;
use crate::ui::app_picker::layout::PickerLayout;
use crate::ui::app_picker::loader::{spawn, LoadJob, LoaderMsg};
use crate::ui::app_picker::render::{draw_picker, PickerRenderCtx};
use crate::ui::app_picker::state::{profile_adds, PickerOutcome, PickerState};
use crate::ui::app_picker::window_create::create_picker_hwnd;
use crate::ui::renderer::RenderOutcome;
use crate::ui::settings_window::pages::app_profiles::default_target;
use crate::ui::settings_window::renderer::SwRenderer;
use crate::ui::settings_window::window_create::apply_mica;
use crate::ui::theme_resolver::resolve_theme;
use crate::ui::window_win32::{apply_dwm_dark_mode, dip_to_px, px_to_dip, window_dpi};
use crate::ui::worker::WorkerClient;

// Açılış girdileri / What opening the picker needs
pub struct PickerArgs<'a> {
    pub owner: HWND,
    pub config: &'a ConfigBundle,
    pub worker: WorkerClient,
    pub apps_light: bool,
}

pub struct PickerApp {
    pub hwnd: HWND,
    config: ConfigBundle,
    worker: WorkerClient,
    renderer: SwRenderer,
    pub state: PickerState,
    icons: IconCache,
    rx: Receiver<LoaderMsg>,
    apps_light: bool,
    size_px: (u32, u32),
}

// Kalıcı seçici penceresini açar; sahip (ayarlar) kapanana dek devre dışı kalır
// Opens the modal picker window; the owner (settings) stays disabled until it closes
pub fn open(args: PickerArgs<'_>) -> Option<HWND> {
    create(args).map_err(|err| warn!(error = %err, "app picker unavailable")).ok()
}

fn create(args: PickerArgs<'_>) -> Result<HWND, AppError> {
    let snap = args.worker.snapshot();
    let cfg = &args.config.app.app_picker;
    let strings = &args.config.locales.for_language(snap.settings.language).app_picker;
    let hwnd = create_picker_hwnd(args.owner, &strings.title, cfg)?;
    let mica = args.config.app.settings_window.mica && apply_mica(hwnd);
    let renderer = SwRenderer::new(&args.config.theme, mica, args.config.app.settings_window.gpu_rendering)?;
    apply_dwm_dark_mode(hwnd, resolve_theme(snap.settings.theme, args.apps_light).is_dark());
    let job = LoadJob { rules: snap.settings.app_profiles.clone(), limit: cfg.max_listed, icon_px: dip_to_px(cfg.icon_size, window_dpi(hwnd)) as u32, batch: cfg.icon_batch };
    let mut app = PickerApp {
        hwnd, config: args.config.clone(), worker: args.worker, renderer, state: PickerState::loading(), icons: IconCache::default(),
        rx: spawn(hwnd, job), apps_light: args.apps_light, size_px: (1, 1),
    };
    app.on_resized();
    let cell = Box::into_raw(Box::new(RefCell::new(app)));
    // SAFETY: Ownership moves to the window and is reclaimed in WM_NCDESTROY; the owner is re-enabled on close.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cell as isize);
        let _ = EnableWindow(args.owner, false);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(hwnd)
}

impl PickerApp {
    pub fn layout(&self) -> PickerLayout {
        let dpi = window_dpi(self.hwnd);
        let size = (px_to_dip(self.size_px.0 as i32, dpi), px_to_dip(self.size_px.1 as i32, dpi));
        PickerLayout::compute(&self.config.app.app_picker, size)
    }

    pub fn strings(&self) -> AppPickerStrings {
        self.config.locales.for_language(self.worker.snapshot().settings.language).app_picker.clone()
    }

    pub fn scroll_step(&self) -> f32 {
        self.config.app.app_picker.scroll_step
    }

    // Girdiyi işler; "Seçilenleri ekle" komutlarını işçiye gönderir / Runs input; sends "Add selected" commands to the worker
    pub fn handle(&mut self, f: impl FnOnce(&mut PickerState, &PickerLayout) -> PickerOutcome) -> PickerOutcome {
        let layout = self.layout();
        let out = f(&mut self.state, &layout);
        if !out.add.is_empty() {
            let target = default_target(&self.worker.snapshot(), &self.config.app);
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            profile_adds(&out.add, &target, stamp).into_iter().for_each(|c| self.worker.send(c));
        }
        out
    }

    // Gözat sonucu işaretli eklenir / A browsed exe is added checked
    pub fn add_browsed(&mut self, path: &str) {
        let rules = self.worker.snapshot().settings.app_profiles;
        let layout = self.layout();
        if self.state.add_browsed(path, &rules) {
            self.state.scroll = layout.reveal(self.state.cursor, self.state.scroll, self.state.visible().len());
        }
    }

    // Arka plan iletilerini alır / Drains background loader messages
    pub fn on_loaded(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                LoaderMsg::Entries(entries) => self.state.set_entries(entries),
                LoaderMsg::Icons(icons) => self.state.icons.extend(icons),
            }
        }
    }

    pub fn on_resized(&mut self) {
        let mut rc = RECT::default();
        // SAFETY: Client rect of our own window.
        unsafe { let _ = GetClientRect(self.hwnd, &mut rc); }
        self.size_px = ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32);
        self.renderer.resize(self.size_px, window_dpi(self.hwnd));
    }

    // true dönerse yeniden boyanmalı / Returns true when the caller must invalidate again
    pub fn paint(&mut self) -> bool {
        self.on_loaded();
        let snap = self.worker.snapshot();
        let theme = &self.config.theme;
        let dark = resolve_theme(snap.settings.theme, self.apps_light).is_dark();
        let palettes = if dark { (&theme.dark, &theme.settings_window.dark) } else { (&theme.light, &theme.settings_window.light) };
        let layout = self.layout();
        let strings = &self.config.locales.for_language(snap.settings.language).app_picker;
        let (cfg, radius, opaque) = (&self.config.app.app_picker, self.config.app.settings_window.corner_radius, !self.renderer.is_transparent());
        let (state, icons) = (&self.state, &mut self.icons);
        let result = self.renderer.render_with(self.hwnd, palettes, |rt, dwrite, formats, brushes| {
            let ctx = PickerRenderCtx { rt, dwrite, formats, brushes, cfg, radius, strings, state, layout: &layout, opaque };
            draw_picker(&ctx, icons);
        });
        match result {
            Ok(RenderOutcome::Done) => false,
            Ok(RenderOutcome::Redraw) => true,
            Err(err) => {
                warn!(error = %err, "app picker paint failed");
                false
            }
        }
    }
}
