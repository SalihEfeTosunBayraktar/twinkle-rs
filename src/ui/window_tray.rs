use std::time::Instant;

use tracing::warn;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
};

use crate::model::PresetCommand;
use crate::ui::state::{UiCommand, UiSnapshot};
use crate::ui::tray::{
    CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH, CMD_SETTINGS, CMD_TOGGLE_LINK, TRAY_ICON_UID,
};
use crate::config::ConfigBundle;
use crate::ui::osd::Osd;
use crate::ui::tray_presets::{menu_presets, preset_index};
use crate::ui::osd_logic::{bar_fraction, osd_content, osd_value_text};
use crate::ui::theme_resolver::{resolve_theme, select_palette};
use crate::ui::tray_wheel::{
    cycle_tray_target, format_tray_tooltip, is_wheel_burst_start, load_cached_tray_rect, refresh_cached_tray_rect,
    resolve_tray_wheel_command, unpack_tray_wheel, TrayWheelHook,
};
use crate::ui::window::{DeferredWinAction, FlyoutApp};

// Tepsi tekerlek kancasını kurar; OS izin vermezse uygulama geri kalanıyla çalışmayı sürdürür
// Installs the tray wheel hook, degrading gracefully with a warning if the OS denies the hook
pub(crate) fn install_tray_wheel_hook(hwnd: HWND) -> Option<TrayWheelHook> {
    refresh_cached_tray_rect(hwnd, TRAY_ICON_UID);
    match TrayWheelHook::install(hwnd) {
        Ok(hook) => Some(hook),
        Err(err) => {
            warn!(error = %err, "tray wheel hook unavailable; continuing without tray wheel scroll");
            None
        }
    }
}

// Tepsi ipucunu aktif hedef ve güncel parlaklıkla yerelleştirilmiş olarak günceller
// Refreshes the system tray tooltip with the active target and live brightness value
pub(crate) fn sync_tray_tooltip(app: &mut FlyoutApp, snap: &UiSnapshot) {
    if !snap.loading
        && app
            .tray_scroll_target
            .is_some_and(|idx| idx >= snap.monitors.len())
    {
        // Monitör bağlantısı koptuğunda sınır dışı hedefi Tüm Ekranlar'a döndürür
        // Resets out-of-range target back to All Displays after a monitor disconnects
        app.tray_scroll_target = None;
    }
    let locale = app.config.locales.for_language(snap.settings.language);
    let tip = format_tray_tooltip(locale, &snap.monitors, app.tray_scroll_target);
    if let Some(tray) = &mut app.tray {
        tray.update_tooltip(&tip);
    }
}

// Sistem tepsisi tıklama olaylarını (sol: panel, orta: hedef döngüsü, sağ: menü) işler
// Dispatches tray icon clicks (left: toggle flyout, middle: cycle target, right: context menu)
pub(crate) fn handle_tray_msg(app: &mut FlyoutApp, event: u32) -> DeferredWinAction {
    match event {
        WM_MOUSEMOVE => {
            // İmleç tepsi simgesi üzerindeyken UI iş parçacığında önbelleği günceller
            // Refreshes cached tray icon bounds on the UI thread while cursor hovers the icon
            refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
            DeferredWinAction::None
        }
        WM_LBUTTONUP => app.toggle_flyout(),
        WM_MBUTTONUP => {
            cycle_tray_scroll_target(app);
            DeferredWinAction::None
        }
        WM_RBUTTONUP => {
            let snap = app.worker.snapshot();
            let locale = Box::new(app.config.locales.for_language(snap.settings.language).clone());
            let presets = menu_presets(&snap.settings.presets, &snap.monitors);
            DeferredWinAction::ShowContextMenu {
                locale,
                linked: snap.settings.linked,
                presets,
            }
        }
        _ => DeferredWinAction::None,
    }
}

fn cycle_tray_scroll_target(app: &mut FlyoutApp) {
    let snap = app.worker.snapshot();
    app.tray_scroll_target = cycle_tray_target(app.tray_scroll_target, snap.monitors.len());
    sync_tray_tooltip(app, &snap);
}

// Kancadan gelen WM_APP_TRAY_WHEEL mesajını ilgili parlaklık adım komutuna dönüştürür
// Translates posted WM_APP_TRAY_WHEEL hook messages into worker brightness step commands
pub(crate) fn handle_tray_wheel(
    app: &mut FlyoutApp,
    wparam: WPARAM,
    lparam: LPARAM,
) -> DeferredWinAction {
    // İkon kayması olmuşsa bir sonraki olay doğru dikdörtgeni görsün diye önbellek tazelenir
    // Re-reads the icon rect so the next hook event sees the true position if icons shifted
    refresh_cached_tray_rect(app.hwnd, TRAY_ICON_UID);
    let (notches, explicit_index) = unpack_tray_wheel(wparam, lparam);
    if notches == 0 {
        return DeferredWinAction::None;
    }
    let clamped = notches.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let delta = i16::from(app.config.app.brightness.default_step).saturating_mul(clamped);
    refresh_levels_at_burst_start(app);
    let snap = app.worker.snapshot();
    let prev_target = app.tray_scroll_target;
    if let Some(cmd) = resolve_tray_wheel_command(
        &snap.monitors,
        &mut app.tray_scroll_target,
        explicit_index,
        delta,
    ) {
        app.worker.send(cmd);
        show_wheel_osd(app, &snap, explicit_index.or(app.tray_scroll_target), delta);
    }
    if app.tray_scroll_target != prev_target {
        sync_tray_tooltip(app, &snap);
    }
    DeferredWinAction::None
}

// Seri başında parlaklığı donanımdan yeniden okutur (işçi sırası Refresh -> adım); önbellek bayatsa sıçrama olmaz
// At the start of a burst, asks the worker to re-read live levels first (queue order Refresh -> steps)
fn refresh_levels_at_burst_start(app: &mut FlyoutApp) {
    let now = Instant::now();
    let idle_ms = app.config.app.shell.wheel_refresh_idle_ms;
    if is_wheel_burst_start(app.last_wheel_step, now, idle_ms) {
        app.worker.send(UiCommand::Refresh);
    }
    app.last_wheel_step = Some(now);
}

// OSD penceresini kurar; başarısızsa uygulama OSD'siz sürer
// Builds the OSD window; the app keeps running without it on failure
pub(crate) fn create_osd(hwnd: HWND, config: &ConfigBundle) -> Option<Osd> {
    Osd::new(hwnd, config.app.osd.clone(), &config.theme)
        .map_err(|err| warn!(error = %err, "wheel OSD unavailable"))
        .ok()
}

// WM_TIMER: OSD boşta/sönme zamanlayıcısını ilerletir / Advances the OSD idle/fade timer
pub(crate) fn handle_osd_timer(app: &mut FlyoutApp) -> DeferredWinAction {
    if let Some(osd) = &mut app.osd {
        osd.on_timer();
    }
    DeferredWinAction::None
}

// Tekerlek adımından sonra hedef adı ve değeri tepsi üstünde OSD ile gösterir
// Shows the target name and value in the tray OSD after a wheel step (hook only posts; UI thread draws)
fn show_wheel_osd(app: &mut FlyoutApp, snap: &UiSnapshot, target: Option<usize>, delta: i16) {
    let Some(osd) = app.osd.as_mut() else { return };
    if app.interaction.visible {
        // Açık panel zaten değeri gösterir; OSD çakışmasın diye gizlenir
        // The open flyout already shows the value, so the OSD stays hidden to avoid overlap
        osd.hide();
        return;
    }
    let Some(tray) = load_cached_tray_rect() else { return };
    let locale = app.config.locales.for_language(snap.settings.language);
    let b = &app.config.app.brightness;
    let bounds = (b.min_brightness, b.max_brightness);
    let content = osd_content(locale, &snap.monitors, target, delta, osd.live_value(), bounds);
    let palette = select_palette(&app.config.theme, resolve_theme(snap.settings.theme, app.apps_light));
    let fraction = bar_fraction(content.value, bounds.0, bounds.1);
    osd.show(&content, &osd_value_text(content.value, locale), fraction, palette, tray);
}

// Menüden seçilen ön ayarı işçiye iletir / Sends the preset picked from the menu to the worker
fn apply_menu_preset(app: &mut FlyoutApp, cmd_id: usize) -> DeferredWinAction {
    let snap = app.worker.snapshot();
    let preset = preset_index(cmd_id, snap.settings.presets.len()).and_then(|i| snap.settings.presets.get(i));
    if let Some(preset) = preset {
        app.worker.send(UiCommand::Preset(PresetCommand::Apply(preset.id.clone())));
    }
    DeferredWinAction::None
}

// Yerel tepsi bağlam menüsü komutlarını yürütür
// Executes commands selected from the native Win32 tray context menu
pub(crate) fn handle_tray_command(app: &mut FlyoutApp, cmd_id: usize) -> DeferredWinAction {
    match cmd_id {
        CMD_OPEN_PANEL => app.toggle_flyout(),
        CMD_REFRESH => {
            app.worker.send(UiCommand::Refresh);
            DeferredWinAction::None
        }
        CMD_TOGGLE_LINK => {
            let next = !app.worker.snapshot().settings.linked;
            app.worker.send(UiCommand::ToggleLinked(next));
            DeferredWinAction::None
        }
        CMD_SETTINGS => DeferredWinAction::OpenSettings,
        id if preset_index(id, app.worker.snapshot().settings.presets.len()).is_some() => apply_menu_preset(app, id),
        CMD_EXIT => {
            // Pencere yıkılmadan önce kanca ve tepsi simgesini deterministik olarak kaldırır
            // Deterministically unhooks wheel listener and removes tray icon before DestroyWindow
            app.tray_wheel.take();
            app.foreground_hook.take();
            app.tray.take();
            if let Some(settings) = app.settings_window.take() {
                return DeferredWinAction::DestroyWithSettings(settings);
            }
            DeferredWinAction::DestroyWindow
        }
        _ => DeferredWinAction::None,
    }
}
