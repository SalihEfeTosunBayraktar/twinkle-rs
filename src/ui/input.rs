use tracing::debug;

use crate::config::AppConfig;
use crate::ui::input_strip::{strip_down, strip_drag, strip_up, strip_wheel};
use crate::ui::input_actions::{
    activate_target, apply_active_drag, apply_contrast_x, apply_slider_x, step_row_brightness,
    step_row_contrast,
};
pub use crate::ui::input_keyboard::handle_key_down;
use crate::ui::layout::{hit_test, FlyoutLayout};
use crate::ui::state::{HitTarget, UiInteraction, UiSnapshot};
use crate::ui::worker::WorkerHandle;

// Girdi işleyicileri için ortak bağlam / Shared context for mouse and keyboard handlers
pub struct InputCtx<'a> {
    pub layout: &'a FlyoutLayout,
    pub snapshot: &'a UiSnapshot,
    pub app: &'a AppConfig,
    pub worker: &'a WorkerHandle,
}

// Girdi olayı sonrası pencerenin yapması gereken eylemler
// Actions requested by input handlers after processing a mouse or keyboard event
#[derive(Debug, Default, Clone, Copy)]
pub struct InputOutcome {
    pub needs_repaint: bool,
    pub needs_resize: bool,
    pub hide_flyout: bool,
    // Panel gizlenip ayarlar penceresi açılmalı / Hide the flyout and open the settings window
    pub open_settings: bool,
}

// Düğme basılı değilse süren sürükleme biter (WM_LBUTTONUP kaybolmuş olabilir); imleç asla yazmaz
// Without the button down any running drag ends (WM_LBUTTONUP may have been lost); hovering never writes
pub fn handle_mouse_move(x: f32, y: f32, left_down: bool, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    let ended = !left_down && interaction.end_pointer_interaction();
    if ended {
        debug!("drag ended by a move without the left button (WM_LBUTTONUP lost)");
    }
    if left_down && (strip_drag(x, ctx, interaction) || apply_active_drag(x, ctx, interaction)) {
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    let next_hover = hit_test(ctx.layout, x, y);
    if next_hover != interaction.hovered {
        interaction.hovered = next_hover;
        interaction.note_pointer();
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    InputOutcome { needs_repaint: ended, ..Default::default() }
}

pub fn handle_left_down(x: f32, y: f32, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> (InputOutcome, bool) {
    interaction.focused_target = None;
    interaction.note_pointer();
    // Yeni basış eski, bitmemiş bir sürüklemeyi devralmaz / A new press never inherits an unfinished drag
    interaction.end_pointer_interaction();
    if let Some(outcome) = strip_down(x, y, ctx, interaction) {
        return (outcome, true);
    }
    let Some(target) = hit_test(ctx.layout, x, y) else {
        return (InputOutcome::default(), false);
    };
    if let Some(outcome) = try_start_slider_drag(target, x, ctx, interaction) {
        return (outcome, true);
    }
    (activate_target(target, ctx, interaction), false)
}

fn try_start_slider_drag(target: HitTarget, x: f32, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> Option<InputOutcome> {
    match target {
        HitTarget::MonitorSlider(idx) => {
            interaction.focused_row = Some(idx);
            let (mon, row) = (ctx.snapshot.monitors.get(idx)?, ctx.layout.monitor_rows.get(idx)?);
            interaction.dragging_monitor = Some(mon.id.clone());
            apply_slider_x(x, row.slider_track, idx, ctx, interaction);
            Some(InputOutcome { needs_repaint: true, ..Default::default() })
        }
        HitTarget::MonitorContrastSlider(idx) => {
            interaction.focused_row = Some(idx);
            interaction.focused_target = Some(target);
            let mon = ctx.snapshot.monitors.get(idx)?;
            let sub = ctx.layout.monitor_rows.get(idx)?.contrast.as_ref()?;
            interaction.dragging_contrast = Some(mon.id.clone());
            apply_contrast_x(x, sub.slider_track, idx, ctx, interaction);
            Some(InputOutcome { needs_repaint: true, ..Default::default() })
        }
        _ => None,
    }
}

pub fn handle_left_up(ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if let Some(outcome) = strip_up(ctx, interaction) {
        return outcome;
    }
    let dragged = interaction.dragging_monitor.take().is_some() | interaction.dragging_contrast.take().is_some();
    InputOutcome { needs_repaint: dragged, ..Default::default() }
}

// Yakalama kaybında sürükleme yazım yapmadan biter; ön ayar uygulanmaz
// On capture loss the drag ends without a write and no preset is applied
pub fn handle_capture_lost(interaction: &mut UiInteraction) -> InputOutcome {
    let ended = interaction.end_pointer_interaction();
    if ended {
        debug!("mouse capture lost; drag cancelled");
    }
    InputOutcome { needs_repaint: ended, ..Default::default() }
}

pub fn handle_mouse_wheel(x: f32, y: f32, wheel_delta: i16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if let Some(outcome) = strip_wheel(x, y, wheel_delta, ctx, interaction) {
        return outcome;
    }
    if ctx.snapshot.monitors.is_empty() {
        return InputOutcome::default();
    }
    let step = i16::from(ctx.app.brightness.default_step) * if wheel_delta >= 0 { 1 } else { -1 };
    match (hit_test(ctx.layout, x, y), interaction.focused_target) {
        (Some(HitTarget::MonitorContrastSlider(i)), _) => step_row_contrast(i, step, ctx, interaction),
        (Some(HitTarget::MonitorSlider(i)), _) => step_row_brightness(i, step, ctx, interaction),
        (_, Some(HitTarget::MonitorContrastSlider(i))) => step_row_contrast(i, step, ctx, interaction),
        _ => step_row_brightness(interaction.focused_row.unwrap_or(0), step, ctx, interaction),
    }
    InputOutcome { needs_repaint: true, ..Default::default() }
}

#[cfg(test)]
#[path = "input_drag_tests.rs"]
mod drag_tests;
