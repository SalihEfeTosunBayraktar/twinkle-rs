use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

use crate::ui::input::{InputCtx, InputOutcome};
use crate::ui::input_actions::{activate_target, step_row_brightness, step_row_contrast};
use crate::ui::input_strip::{focus_tile, strip_step_focus};
use crate::ui::state::{HitTarget, UiCommand, UiInteraction};

// Klavye tuş basımlarını ana panele yönlendirir; Esc paneli kapatır
// Dispatches key-down events to the main flyout view; Esc hides the flyout
pub fn handle_key_down(vk: u16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if vk == VK_ESCAPE.0 {
        return InputOutcome { hide_flyout: true, ..Default::default() };
    }
    interaction.note_key();
    handle_main_key(vk, ctx, interaction)
}

fn handle_main_key(vk: u16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if vk == VK_TAB.0 {
        cycle_main_header_focus(ctx, interaction);
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    if (vk == VK_SPACE.0 || vk == VK_RETURN.0) && interaction.focused_target.is_some() {
        if let Some(target) = interaction.focused_target {
            return activate_target(target, ctx, interaction);
        }
    }
    if ctx.snapshot.monitors.is_empty() {
        return InputOutcome::default();
    }
    handle_monitor_row_key(vk, ctx, interaction)
}

fn handle_monitor_row_key(
    vk: u16,
    ctx: &InputCtx<'_>,
    interaction: &mut UiInteraction,
) -> InputOutcome {
    let count = ctx.snapshot.monitors.len();
    let cur = interaction.focused_row.unwrap_or(0).min(count - 1);
    let step = i16::from(ctx.app.brightness.default_step);
    if vk == VK_UP.0 || vk == VK_DOWN.0 {
        interaction.focused_target = None;
        let next = if vk == VK_UP.0 { (cur + count - 1) % count } else { (cur + 1) % count };
        interaction.focused_row = Some(next);
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    if vk == VK_LEFT.0 || vk == VK_RIGHT.0 {
        if let Some(HitTarget::PresetTile(idx)) = interaction.focused_target {
            return strip_step_focus(idx, vk == VK_RIGHT.0, ctx, interaction);
        }
        let delta = if vk == VK_RIGHT.0 { step } else { -step };
        if let Some(HitTarget::MonitorContrastSlider(idx)) = interaction.focused_target {
            step_row_contrast(idx, delta, ctx, interaction);
            return InputOutcome { needs_repaint: true, ..Default::default() };
        }
        interaction.focused_target = None;
        interaction.focused_row = Some(cur);
        step_row_brightness(cur, delta, ctx, interaction);
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    if vk == VK_SPACE.0 || vk == VK_RETURN.0 {
        ctx.worker.send(UiCommand::ToggleLinked(!ctx.snapshot.settings.linked));
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    InputOutcome::default()
}

fn cycle_main_header_focus(ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    let mut order = vec![HitTarget::LinkButton, HitTarget::RefreshButton, HitTarget::SettingsButton];
    for (idx, row) in ctx.layout.monitor_rows.iter().enumerate() {
        if row.expand_btn.is_some() {
            order.push(HitTarget::MonitorExpand(idx));
        }
        if row.contrast.is_some() {
            order.push(HitTarget::MonitorContrastSlider(idx));
        }
    }
    if ctx.layout.strip.is_some() {
        order.push(HitTarget::PresetTile(0));
    }
    if ctx.layout.empty_refresh_btn.is_some() {
        order.push(HitTarget::EmptyRefreshButton);
    }
    let same_stop = |a: HitTarget, b: HitTarget| a == b || matches!((a, b), (HitTarget::PresetTile(_), HitTarget::PresetTile(_)));
    let next = match interaction.focused_target.and_then(|t| order.iter().position(|o| same_stop(*o, t))) {
        None => Some(order[0]),
        Some(idx) if idx + 1 < order.len() => Some(order[idx + 1]),
        Some(_) if !ctx.snapshot.monitors.is_empty() => {
            interaction.focused_row = Some(0);
            None
        }
        Some(_) => Some(order[0]),
    };
    interaction.focused_target = next;
    if let Some(HitTarget::PresetTile(_)) = next {
        focus_tile(0, ctx, interaction);
    }
    if next.is_some() {
        interaction.focused_row = None;
    }
}
