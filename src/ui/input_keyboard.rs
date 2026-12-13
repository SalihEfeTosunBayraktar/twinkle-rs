use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

use crate::ui::input::{InputCtx, InputOutcome};
use crate::ui::input_actions::{
    activate_target, settings_focus_order, step_row_brightness, step_row_contrast,
    submit_draft_schedule,
};
use crate::ui::state::{DraftField, HitTarget, UiCommand, UiInteraction, UiView};

// Klavye tuş basımlarını aktif görünüme yönlendirir / Dispatches key-down events to the active view
pub fn handle_key_down(vk: u16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if vk == VK_ESCAPE.0 {
        if interaction.view == UiView::Settings {
            if interaction.draft.active_field.is_some() {
                // Önce aktif metin alanından çıkar; Ayarlar'ı tek Esc ile kapatmaz
                // Blurs active text input first instead of immediately leaving Settings
                interaction.draft.blur();
                interaction.focused_target = None;
                return InputOutcome { needs_repaint: true, ..Default::default() };
            }
            interaction.view = UiView::Main;
            interaction.focused_target = None;
            interaction.draft.blur();
            return InputOutcome { needs_repaint: true, needs_resize: true, hide_flyout: false };
        }
        return InputOutcome { hide_flyout: true, ..Default::default() };
    }
    match interaction.view {
        UiView::Main => handle_main_key(vk, ctx, interaction),
        UiView::Settings => handle_settings_key(vk, ctx, interaction),
    }
}

// WM_CHAR mesajından gelen karakterleri aktif zamanlama taslak alanına iletir
// Forwards printable characters and Backspace from WM_CHAR into the active draft field
pub fn handle_char_input(ch: char, interaction: &mut UiInteraction) -> InputOutcome {
    if interaction.view != UiView::Settings || interaction.draft.active_field.is_none() {
        return InputOutcome::default();
    }
    if ch == '\r' || ch == '\n' {
        return InputOutcome::default();
    }
    let changed = interaction.draft.push_char(ch);
    InputOutcome { needs_repaint: changed, ..Default::default() }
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
    if ctx.layout.empty_refresh_btn.is_some() {
        order.push(HitTarget::EmptyRefreshButton);
    }
    let next = match interaction.focused_target.and_then(|t| order.iter().position(|o| *o == t)) {
        None => Some(order[0]),
        Some(idx) if idx + 1 < order.len() => Some(order[idx + 1]),
        Some(_) if !ctx.snapshot.monitors.is_empty() => {
            interaction.focused_row = Some(0);
            None
        }
        Some(_) => Some(order[0]),
    };
    interaction.focused_target = next;
    if next.is_some() {
        interaction.focused_row = None;
    }
}

fn handle_settings_key(vk: u16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if interaction.draft.active_field.is_some() {
        if vk == VK_DELETE.0 {
            let cleared = interaction.draft.clear_active_text();
            return InputOutcome { needs_repaint: cleared, ..Default::default() };
        }
        if vk == VK_RETURN.0 {
            return submit_draft_schedule(ctx, interaction);
        }
    }
    let order = settings_focus_order(ctx.snapshot, ctx.app.ui.max_schedules);
    if order.is_empty() {
        return InputOutcome::default();
    }
    let editing = interaction.draft.active_field.is_some();
    if vk == VK_TAB.0 || (!editing && (vk == VK_DOWN.0 || vk == VK_RIGHT.0)) {
        let idx = interaction.focused_target.and_then(|t| order.iter().position(|o| *o == t));
        let next = order[idx.map_or(0, |i| (i + 1) % order.len())];
        apply_settings_focus(next, interaction);
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    if !editing && (vk == VK_UP.0 || vk == VK_LEFT.0) {
        let idx = interaction.focused_target.and_then(|t| order.iter().position(|o| *o == t));
        let prev = order[idx.map_or(order.len() - 1, |i| (i + order.len() - 1) % order.len())];
        apply_settings_focus(prev, interaction);
        return InputOutcome { needs_repaint: true, ..Default::default() };
    }
    if !editing && (vk == VK_SPACE.0 || vk == VK_RETURN.0) {
        if let Some(target) = interaction.focused_target {
            return activate_target(target, ctx, interaction);
        }
    }
    InputOutcome::default()
}

fn apply_settings_focus(target: HitTarget, interaction: &mut UiInteraction) {
    interaction.focused_target = Some(target);
    match target {
        HitTarget::DraftTimeInput => interaction.draft.focus_field(DraftField::Time),
        HitTarget::DraftBrightnessInput => interaction.draft.focus_field(DraftField::Brightness),
        _ => interaction.draft.blur(),
    }
}
