use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{BrightnessLevel, Language, ScheduleEntry, ThemeMode};
use crate::ui::input::{InputCtx, InputOutcome};
use crate::ui::layout::{x_to_brightness, RectF};
use crate::ui::state::{DraftField, HitTarget, UiCommand, UiInteraction, UiSnapshot, UiView};

// Ayarlar görünümündeki klavye odak sırasını üretir / Builds keyboard focus order for Settings
pub fn settings_focus_order(snapshot: &UiSnapshot, max_schedules: usize) -> Vec<HitTarget> {
    let mut order = vec![
        HitTarget::BackButton, HitTarget::AutostartToggle,
        HitTarget::ThemeOption(ThemeMode::System), HitTarget::ThemeOption(ThemeMode::Light),
        HitTarget::ThemeOption(ThemeMode::Dark),
        HitTarget::LanguageOption(Language::Tr), HitTarget::LanguageOption(Language::En),
    ];
    for idx in 0..snapshot.settings.schedules.len().min(max_schedules) {
        order.extend([HitTarget::ScheduleToggle(idx), HitTarget::ScheduleDelete(idx)]);
    }
    order.extend([HitTarget::DraftTimeInput, HitTarget::DraftBrightnessInput]);
    if snapshot.settings.schedules.len() < max_schedules {
        order.push(HitTarget::DraftAddButton);
    }
    order
}

pub fn activate_target(
    target: HitTarget,
    ctx: &InputCtx<'_>,
    interaction: &mut UiInteraction,
) -> InputOutcome {
    match target {
        HitTarget::LinkButton => {
            ctx.worker.send(UiCommand::ToggleLinked(!ctx.snapshot.settings.linked));
        }
        HitTarget::RefreshButton | HitTarget::EmptyRefreshButton => {
            ctx.worker.send(UiCommand::Refresh);
        }
        HitTarget::SettingsButton => {
            interaction.view = UiView::Settings;
            interaction.focused_target = None;
            return InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false };
        }
        HitTarget::BackButton => {
            interaction.view = UiView::Main;
            interaction.focused_target = None;
            interaction.draft.blur();
            return InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false };
        }
        HitTarget::MonitorSlider(_) | HitTarget::MonitorContrastSlider(_) => {}
        HitTarget::MonitorExpand(idx) => return toggle_monitor_expand(idx, ctx, interaction),
        other => return activate_settings_target(other, ctx, interaction),
    }
    InputOutcome { needs_repaint: true, ..Default::default() }
}

// Kontrast alt satırını açar/kapatır ve panel boyutu değişirken eski hover ipucunu temizler
// Toggles contrast sub-row and clears stale hover tooltip before flyout height resizes
fn toggle_monitor_expand(idx: usize, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if let Some(mon) = ctx.snapshot.monitors.get(idx) {
        if !interaction.expanded_monitors.remove(&mon.id) {
            interaction.expanded_monitors.insert(mon.id.clone());
        } else if interaction.focused_target == Some(HitTarget::MonitorContrastSlider(idx)) {
            interaction.focused_target = None;
        }
    }
    interaction.hovered = None;
    InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false }
}

fn activate_settings_target(
    target: HitTarget,
    ctx: &InputCtx<'_>,
    interaction: &mut UiInteraction,
) -> InputOutcome {
    match target {
        HitTarget::AutostartToggle => {
            ctx.worker.send(UiCommand::SetAutostart(!ctx.snapshot.settings.autostart));
        }
        HitTarget::ThemeOption(mode) => ctx.worker.send(UiCommand::SetTheme(mode)),
        HitTarget::LanguageOption(lang) => ctx.worker.send(UiCommand::SetLanguage(lang)),
        HitTarget::ScheduleToggle(idx) => {
            if let Some(entry) = ctx.snapshot.settings.schedules.get(idx) {
                ctx.worker.send(UiCommand::ToggleSchedule(entry.id.clone()));
            }
        }
        HitTarget::ScheduleDelete(idx) => {
            if let Some(entry) = ctx.snapshot.settings.schedules.get(idx) {
                ctx.worker.send(UiCommand::RemoveSchedule(entry.id.clone()));
            }
            return InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false };
        }
        other => return activate_draft_target(other, ctx, interaction),
    }
    InputOutcome { needs_repaint: true, ..Default::default() }
}

fn activate_draft_target(
    target: HitTarget,
    ctx: &InputCtx<'_>,
    interaction: &mut UiInteraction,
) -> InputOutcome {
    match target {
        HitTarget::DraftTimeInput => {
            interaction.draft.focus_field(DraftField::Time);
            interaction.focused_target = Some(HitTarget::DraftTimeInput);
        }
        HitTarget::DraftBrightnessInput => {
            interaction.draft.focus_field(DraftField::Brightness);
            interaction.focused_target = Some(HitTarget::DraftBrightnessInput);
        }
        HitTarget::DraftAddButton => return submit_draft_schedule(ctx, interaction),
        _ => return InputOutcome::default(),
    }
    InputOutcome { needs_repaint: true, ..Default::default() }
}

// Taslak zamanlama girdilerini doğrular ve geçerliyse arka plan işçisine gönderir
// Validates draft schedule inputs and submits a new schedule entry if valid
pub fn submit_draft_schedule(ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    // Kapasite dolduğunda gizli/yönetilemez zamanlama eklenmesini engeller
    // Prevents adding schedules beyond max_schedules so none are hidden
    if ctx.snapshot.settings.schedules.len() >= ctx.app.ui.max_schedules {
        return InputOutcome::default();
    }
    let b = &ctx.app.brightness;
    let Some((hour, minute, brightness)) =
        interaction.draft.parse_values(b.min_brightness, b.max_brightness)
    else {
        interaction.draft.invalid_input = true;
        return InputOutcome { needs_repaint: true, ..Default::default() };
    };
    interaction.draft.invalid_input = false;
    interaction.draft.blur();
    // Ekleme sonrası düğme veya metin kutusunda eski odak çerçevesi kalmamasını sağlar
    // Clears focus ring after successful submission so no stale thick border remains
    interaction.focused_target = None;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    ctx.worker.send(UiCommand::AddSchedule(ScheduleEntry {
        id: format!("sched_{stamp}"),
        hour,
        minute,
        brightness,
        enabled: true,
    }));
    InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false }
}

pub fn apply_active_drag(x: f32, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> bool {
    if let Some(drag_id) = interaction.dragging_monitor.clone() {
        if let Some(idx) = ctx.snapshot.monitors.iter().position(|m| m.id == drag_id) {
            if let Some(row) = ctx.layout.monitor_rows.get(idx) {
                apply_slider_x(x, row.slider_track, idx, ctx, interaction);
                return true;
            }
        }
    }
    if let Some(drag_id) = interaction.dragging_contrast.clone() {
        if let Some(idx) = ctx.snapshot.monitors.iter().position(|m| m.id == drag_id) {
            if let Some(sub) = ctx.layout.monitor_rows.get(idx).and_then(|r| r.contrast.as_ref()) {
                apply_contrast_x(x, sub.slider_track, idx, ctx, interaction);
                return true;
            }
        }
    }
    false
}

pub fn apply_slider_x(x: f32, track: RectF, idx: usize, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    let Some(mon) = ctx.snapshot.monitors.get(idx) else { return };
    let level = clamped_slider_level(x, track, ctx);
    if ctx.snapshot.settings.linked {
        for m in &ctx.snapshot.monitors {
            interaction.optimistic_levels.insert(m.id.clone(), level.value());
        }
    } else {
        interaction.optimistic_levels.insert(mon.id.clone(), level.value());
    }
    ctx.worker.send(UiCommand::SetBrightness { id: mon.id.clone(), level });
}

pub fn step_row_brightness(idx: usize, delta: i16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    let Some(mon) = ctx.snapshot.monitors.get(idx) else { return };
    let b = &ctx.app.brightness;
    let targets: Vec<_> = if ctx.snapshot.settings.linked {
        ctx.snapshot.monitors.iter().collect()
    } else {
        vec![mon]
    };
    for m in targets {
        let cur = BrightnessLevel::clamped(interaction.display_brightness(m), b.min_brightness, b.max_brightness);
        let next = cur.apply_delta(delta, b.min_brightness, b.max_brightness);
        interaction.optimistic_levels.insert(m.id.clone(), next.value());
    }
    ctx.worker.send(UiCommand::StepBrightness { id: mon.id.clone(), delta });
}

pub fn apply_contrast_x(x: f32, track: RectF, idx: usize, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    let Some(mon) = ctx.snapshot.monitors.get(idx) else { return };
    let level = clamped_slider_level(x, track, ctx);
    interaction.optimistic_contrast.insert(mon.id.clone(), level.value());
    ctx.worker.send(UiCommand::SetContrast { id: mon.id.clone(), level });
}

pub fn step_row_contrast(idx: usize, delta: i16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    let Some(mon) = ctx.snapshot.monitors.get(idx) else { return };
    let Some(cur_val) = interaction.display_contrast(mon) else { return };
    let b = &ctx.app.brightness;
    let next = BrightnessLevel::clamped(cur_val, b.min_brightness, b.max_brightness)
        .apply_delta(delta, b.min_brightness, b.max_brightness);
    interaction.optimistic_contrast.insert(mon.id.clone(), next.value());
    ctx.worker.send(UiCommand::SetContrast { id: mon.id.clone(), level: next });
}

fn clamped_slider_level(x: f32, track: RectF, ctx: &InputCtx<'_>) -> BrightnessLevel {
    let b = &ctx.app.brightness;
    BrightnessLevel::clamped(
        x_to_brightness(track, x, b.min_brightness, b.max_brightness),
        b.min_brightness,
        b.max_brightness,
    )
}
