use std::cell::RefCell;

use tracing::warn;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, IsIconic, IsWindow, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    GWLP_USERDATA, SW_RESTORE, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, WM_APP,
};

use crate::config::ConfigBundle;
use crate::model::{AppError, Language};
use crate::ui::renderer::RenderOutcome;
use crate::ui::settings_window::placement::{initial_bounds, read_bounds};
use crate::ui::settings_window::renderer::{SwRenderer, SwTheme};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::rule_icons_loader::RuleIconLoader;
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::settings_window::window_create::{apply_mica, create_settings_hwnd};
use crate::ui::settings_window::window_proc::settings_wnd_proc;
use crate::ui::state::{UiCommand, UiSnapshot};
use crate::ui::theme_resolver::{read_windows_apps_light_theme, resolve_theme};
use crate::ui::window_win32::{apply_dwm_dark_mode, dip_to_px, px_to_dip, to_wide_null, window_dpi};
use crate::ui::worker::WorkerClient;

// Panel penceresi -> ayarlar: durum değişti / Flyout -> settings: state changed
pub const WM_APP_SETTINGS_REFRESH: u32 = WM_APP + 10;
// Ayarlar -> panel penceresi: pencere kapandı / Settings -> flyout: the window was destroyed
pub const WM_APP_SETTINGS_CLOSED: u32 = WM_APP + 11;

pub struct SettingsWindowApp {
    pub hwnd: HWND,
    pub owner: HWND,
    pub config: ConfigBundle,
    pub worker: WorkerClient,
    pub renderer: SwRenderer,
    pub state: SwState,
    pub apps_light: bool,
    pub size_px: (u32, u32),
    // Açık "Uygulama ekle" seçicisi (tek örnek) / The open "Add app" picker (single instance)
    pub picker: Option<HWND>,
    // Kural kartlarının uygulama simgeleri ve arka plan yükleyicisi / App icons of the rule cards and their background loader
    pub rule_icons: RuleIcons,
    rule_loader: RuleIconLoader,
    dark: Option<bool>,
    language: Option<Language>,
}

// Açıksa öne getirir, değilse oluşturur (tek örnek) / Re-activates when open, otherwise creates it (single instance)
pub fn open_or_activate(existing: Option<HWND>, owner: HWND, config: &ConfigBundle, worker: WorkerClient) -> Option<HWND> {
    // SAFETY: IsWindow/ShowWindow on a handle we created; a stale handle simply fails IsWindow.
    if let Some(hwnd) = existing.filter(|h| unsafe { IsWindow(*h) }.as_bool()) {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        return Some(hwnd);
    }
    create(owner, config, worker).map_err(|err| warn!(error = %err, "settings window unavailable")).ok()
}

fn create(owner: HWND, config: &ConfigBundle, worker: WorkerClient) -> Result<HWND, AppError> {
    let snap = worker.snapshot();
    let cfg = &config.app.settings_window;
    let bounds = initial_bounds(snap.settings.settings_window, cfg);
    let title = &config.locales.for_language(snap.settings.language).settings_window.window_title;
    let hwnd = create_settings_hwnd(title, bounds, Some(settings_wnd_proc))?;
    let mica = cfg.mica && apply_mica(hwnd);
    let renderer = SwRenderer::new(&config.theme, mica, cfg.gpu_rendering)?;
    let mut app = SettingsWindowApp {
        hwnd, owner, config: config.clone(), worker, renderer, state: SwState::default(),
        apps_light: read_windows_apps_light_theme(), size_px: (1, 1), picker: None, rule_icons: RuleIcons::default(), rule_loader: RuleIconLoader::default(), dark: None, language: Some(snap.settings.language),
    };
    app.sync_theme(&snap);
    app.on_resized();
    let cell = Box::into_raw(Box::new(RefCell::new(app)));
    // SAFETY: Ownership moves to the window; reclaimed in WM_NCDESTROY.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cell as isize);
        let _ = ShowWindow(hwnd, if bounds.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(hwnd)
}

impl SettingsWindowApp {
    fn dip_size(&self) -> (f32, f32) {
        let dpi = window_dpi(self.hwnd);
        (px_to_dip(self.size_px.0 as i32, dpi), px_to_dip(self.size_px.1 as i32, dpi))
    }

    // Girdiyi güncel kare ile işler ve üretilen komutları işçiye iletir
    // Runs an input handler against a fresh frame and forwards produced commands to the worker
    pub fn handle(&mut self, f: impl FnOnce(&mut SwState, &crate::ui::settings_window::state::Frame, &Env<'_>) -> Outcome) -> Outcome {
        let snap = self.worker.snapshot();
        let env = Env { snapshot: &snap, app: &self.config.app, locale: self.config.locales.for_language(snap.settings.language), size: self.dip_size() };
        let frame = self.state.build_frame(&env);
        let mut out = f(&mut self.state, &frame, &env);
        let timeout = std::time::Duration::from_secs(self.config.app.transitions.locate_timeout_secs);
        out.commands.drain(..).for_each(|c| crate::ui::settings_window::location_detect::forward(&self.worker, c, timeout));
        out
    }

    pub fn on_resized(&mut self) {
        let mut rc = RECT::default();
        // SAFETY: Client rect of our own window.
        unsafe { let _ = GetClientRect(self.hwnd, &mut rc); }
        self.size_px = ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32);
        self.renderer.resize(self.size_px, window_dpi(self.hwnd));
    }

    // Koyu/açık başlık çubuğu ve pencere başlığını ayarlarla eşitler / Syncs dark title bar and window title
    pub fn sync_theme(&mut self, snap: &UiSnapshot) {
        let dark = resolve_theme(snap.settings.theme, self.apps_light).is_dark();
        if self.dark != Some(dark) {
            self.dark = Some(dark);
            apply_dwm_dark_mode(self.hwnd, dark);
        }
        if self.language != Some(snap.settings.language) {
            self.language = Some(snap.settings.language);
            let title = to_wide_null(&self.config.locales.for_language(snap.settings.language).settings_window.window_title);
            // SAFETY: NUL-terminated title for our own window.
            unsafe { let _ = SetWindowTextW(self.hwnd, windows::core::PCWSTR(title.as_ptr())); }
        }
    }

    // true dönerse yeniden boyanmalı / Returns true when the caller must invalidate again
    pub fn paint(&mut self) -> bool {
        let snap = self.worker.snapshot();
        let resolved = resolve_theme(snap.settings.theme, self.apps_light);
        let theme = &self.config.theme;
        let (palette, surfaces) = if resolved.is_dark() { (&theme.dark, &theme.settings_window.dark) } else { (&theme.light, &theme.settings_window.light) };
        let locale = self.config.locales.for_language(snap.settings.language);
        let env = Env { snapshot: &snap, app: &self.config.app, locale, size: self.dip_size() };
        let frame = self.state.build_frame(&env);
        self.state.sanitize(&frame);
        let icon_size = self.config.app.app_profiles.icon_size;
        let icon_px = dip_to_px(icon_size, window_dpi(self.hwnd)) as u32;
        self.rule_loader.request(self.hwnd, &snap.settings.app_profiles, icon_px);
        let sw_theme = SwTheme {
            palette, surfaces, locale, cfg: &self.config.app.settings_window, presets: &theme.presets, dark: resolved.is_dark(),
            icons: &self.rule_icons, app_icon_size: icon_size,
        };
        match self.renderer.render(self.hwnd, &frame, &self.state, &sw_theme) {
            Ok(RenderOutcome::Done) => false,
            Ok(RenderOutcome::Redraw) => true,
            Err(err) => {
                warn!(error = %err, "settings window paint failed");
                false
            }
        }
    }

    // Arka plandan gelen simgeleri alır; öğrenilen yol/adı kurala yazar / Takes icons from the background; saves a learned path/name onto the rule
    pub fn on_rule_icons(&mut self) {
        for loaded in self.rule_loader.drain() {
            if let Some(pixels) = loaded.pixels {
                self.rule_icons.insert(&loaded.exe, pixels);
            }
            if let Some(save) = loaded.save {
                self.worker.send(UiCommand::Profile(save));
            }
        }
    }

    // Kapanırken son konumu ayarlara yazar / Persists the last bounds when the window closes
    pub fn save_bounds(&self) {
        if let Some(bounds) = read_bounds(self.hwnd) {
            self.worker.send(UiCommand::SaveSettingsWindowBounds(bounds));
        }
    }
}
