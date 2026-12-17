use crate::model::BrightnessLevel;
use crate::ui::input::InputCtx;
use crate::ui::layout::{x_to_brightness, RectF};
use crate::ui::state::{UiCommand, UiInteraction};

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
