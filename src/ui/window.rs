use std::time::{Duration, Instant};

use tracing::warn;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::backend::fallback_names::set_fallback_names;
use crate::backend::DisplayWatcher;
use crate::config::{ConfigBundle, LocaleBundle};
use crate::model::Language;
use crate::ui::input::InputOutcome;
use crate::ui::layout::{compute_layout, FlyoutLayout};
use crate::ui::layout_strip_attach::attach_strip;
use crate::ui::osd::Osd;
use crate::ui::flyout_guard::within_toggle_guard;
use crate::ui::renderer::{FlyoutRenderer, RenderOutcome};
use crate::ui::settings_window::window::WM_APP_SETTINGS_REFRESH;
use crate::ui::state::{UiCommand, UiInteraction, UiSnapshot};
use crate::ui::theme_resolver::{resolve_theme, select_palette};
use crate::ui::tray::TrayIcon;
use crate::ui::tray_presets::MenuPreset;
use crate::ui::tray_wheel::TrayWheelHook;
use crate::ui::window_tray::sync_tray_tooltip;
use crate::ui::window_win32::{apply_dwm_dark_mode, window_dpi};
use crate::ui::worker::WorkerHandle;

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
    ShowContextMenu { locale: Box<LocaleBundle>, linked: bool, presets: Vec<MenuPreset> },
    // Paneli gizler ve ayarlar penceresini açar/öne getirir / Hides the flyout and opens or re-activates settings
    OpenSettings,
    DestroyWindow,
    // Önce ayarlar penceresi (konumunu kaydeder), sonra ana pencere / Settings first (saves its bounds), then the main window
    DestroyWithSettings(HWND),
}

pub struct FlyoutApp {
    pub hwnd: HWND,
    pub config: ConfigBundle,
    pub renderer: FlyoutRenderer,
    pub worker: WorkerHandle,
    // Kanca tepsi simgesinden önce düşürülmeli; alan sırası bırakma sırasını belirler
    // Hook must drop before TrayIcon so no callback queries a removed tray icon on teardown
    pub tray_wheel: Option<TrayWheelHook>,
    // Ön plan izleyici (uygulama profilleri) / Foreground watcher (app profiles)
    pub foreground_hook: Option<crate::ui::foreground::ForegroundHook>,
    pub tray: Option<TrayIcon>,
    pub(crate) _watcher: Option<DisplayWatcher>,
    pub interaction: UiInteraction,
    pub tray_scroll_target: Option<usize>,
    pub osd: Option<Osd>,
    pub apps_light: bool,
    pub size_px: (u32, u32),
    // Tepsi simgesi yeniden deneme sayacı (0 = simge kurulu) / Tray re-add attempt counter (0 = installed)
    pub tray_retry_attempt: u32,
    // Son etkinlik kaybı gizlemesinin zamanı; ardından gelen tepsi tıklaması paneli yeniden açmasın
    // When the flyout last hid on deactivate, so the tray click that caused it does not reopen it
    pub last_deactivate_hide: Option<Instant>,
    // Son uygulanan DWM karanlık mod değeri ve görev çubuğu açık-tema bilgisi
    // Last applied DWM dark-mode value and taskbar light flag, to skip redundant work
    pub dwm_dark: Option<bool>,
    pub sys_light: bool,
    // Üst üste başarısız çizim sayısı / Consecutive failed or recreated draws
    pub paint_failures: u32,
    // Son tekerlek adımı; seri başında canlı parlaklık yeniden okunur / Last wheel step, to re-read live levels per burst
    pub last_wheel_step: Option<Instant>,
    // Yedek monitör adlarının eşitlendiği dil / Language the fallback monitor names were last synced to
    pub language: Language,
    // Açık ayarlar penceresi (tek örnek) / The open settings window, if any (single instance)
    pub settings_window: Option<HWND>,
}

impl FlyoutApp {
    pub fn current_layout(&self) -> (FlyoutLayout, UiSnapshot) {
        let snap = self.worker.snapshot();
        let mut layout = compute_layout(
            &self.config.app.ui,
            &snap,
            &self.interaction.expanded_monitors,
        );
        attach_strip(&mut layout, &self.config.app.ui, &self.config.app.presets, snap.settings.presets.len(), self.interaction.strip_scroll);
        (layout, snap)
    }

    pub fn apply_resized(&mut self, w: u32, h: u32, dpi: f32) {
        self.size_px = (w, h);
        self.renderer.resize(w, h, dpi);
    }

    pub(crate) fn show_flyout(&mut self) -> DeferredWinAction {
        if let Some(osd) = &mut self.osd { osd.hide(); }
        self.interaction.visible = true;
        self.interaction.focused_target = None;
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
        DeferredWinAction::HideFlyout
    }

    pub(crate) fn toggle_flyout(&mut self) -> DeferredWinAction {
        if self.interaction.visible {
            return self.hide_flyout();
        }
        let guard_ms = self.config.app.shell.flyout_toggle_guard_ms;
        if within_toggle_guard(self.last_deactivate_hide, Instant::now(), guard_ms) {
            return DeferredWinAction::None;
        }
        self.show_flyout()
    }

    // Etkinlik kaybında paneli gizler ve zamanı kaydeder / Hides on deactivate and records the time
    pub(crate) fn hide_on_deactivate(&mut self) -> DeferredWinAction {
        self.last_deactivate_hide = Some(Instant::now());
        self.hide_flyout()
    }

    // Dil değiştiyse yedek monitör adlarını günceller ve yeniden etiketlemek için keşfi tetikler
    // On a language change, updates fallback monitor names and triggers a re-discovery to relabel
    fn sync_fallback_language(&mut self, lang: Language) {
        if self.language == lang {
            return;
        }
        self.language = lang;
        set_fallback_names(&self.config.locales.for_language(lang).status);
        self.worker.send(UiCommand::Refresh);
    }

    // DWM karanlık modunu yalnızca değiştiyse uygular / Applies DWM dark mode only when it changed
    pub(crate) fn sync_dwm_dark(&mut self, dark: bool) {
        if self.dwm_dark != Some(dark) {
            self.dwm_dark = Some(dark);
            apply_dwm_dark_mode(self.hwnd, dark);
        }
    }

    // Çizer; true dönerse çağıran yeniden boyatmalı (hedef düştü veya çizim başarısız, sınırlı)
    // Paints; true means the caller must invalidate again (target lost or draw failed, bounded)
    pub fn paint(&mut self) -> bool {
        let (layout, snap) = self.current_layout();
        let dpi = window_dpi(self.hwnd);
        let palette = select_palette(&self.config.theme, resolve_theme(snap.settings.theme, self.apps_light));
        let locale = self.config.locales.for_language(snap.settings.language);
        let result = self.renderer.render(
            self.hwnd, self.size_px, dpi, &layout, &snap,
            &self.interaction, &self.config.app, &self.config.theme, palette, locale,
        );
        match result {
            Ok(RenderOutcome::Done) => {
                self.paint_failures = 0;
                false
            }
            outcome => {
                if let Err(err) = outcome {
                    warn!(error = %err, "flyout paint failed");
                }
                self.paint_failures += 1;
                self.paint_failures <= self.config.app.shell.paint_retry_max
            }
        }
    }

    pub(crate) fn outcome_to_action(&mut self, outcome: InputOutcome) -> DeferredWinAction {
        if outcome.open_settings {
            self.hide_flyout();
            return DeferredWinAction::OpenSettings;
        }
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
        self.sync_fallback_language(snap.settings.language);
        sync_tray_tooltip(self, &snap);
        self.sync_dwm_dark(resolve_theme(snap.settings.theme, self.apps_light).is_dark());
        if let Some(settings) = self.settings_window {
            // SAFETY: Posts to our own settings window; a closed one just drops the message.
            let _ = unsafe { PostMessageW(settings, WM_APP_SETTINGS_REFRESH, WPARAM(0), LPARAM(0)) };
        }
        DeferredWinAction::Resize {
            width: layout.width, height: layout.height,
            show: self.interaction.visible, invalidate: true,
        }
    }
}
