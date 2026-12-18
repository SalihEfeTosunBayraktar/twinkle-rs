use crate::ui::input::{InputCtx, InputOutcome};
use crate::ui::input_actions::activate_target;
use crate::ui::layout_strip::{drag_scroll, hit_tile, scroll_to_show, wheel_scroll};
use crate::model::PresetCommand;
use crate::ui::state::{HitTarget, UiCommand, UiInteraction};

// Basılı fare düğmesiyle başlayan şerit etkileşimi / A strip interaction started by a pressed mouse button
#[derive(Debug, Clone, Copy)]
pub struct StripPress {
    pub start_x: f32,
    pub start_scroll: f32,
    pub tile: Option<usize>,
    pub moved: bool,
}

fn repaint() -> InputOutcome {
    InputOutcome { needs_repaint: true, ..Default::default() }
}

// Şerit alanına basılırsa sürükleme başlar; tıklama bırakılınca uygulanır
// Pressing inside the strip starts a drag; a click applies on release
pub fn strip_down(x: f32, y: f32, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> Option<InputOutcome> {
    let strip = ctx.layout.strip.as_ref().filter(|s| s.viewport.contains(x, y))?;
    interaction.strip_press = Some(StripPress { start_x: x, start_scroll: strip.scroll, tile: hit_tile(strip, x, y), moved: false });
    Some(repaint())
}

pub fn strip_drag(x: f32, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> bool {
    let (Some(press), Some(strip)) = (interaction.strip_press.as_mut(), ctx.layout.strip.as_ref()) else { return false };
    let threshold = ctx.app.presets.drag_threshold;
    if let Some(scroll) = drag_scroll(press.start_scroll, press.start_x, x, threshold, strip.max_scroll, press.moved) {
        press.moved = true;
        interaction.strip_scroll = scroll;
    }
    true
}

// Sürüklenmeden bırakılan karo ön ayarı uygular / A tile released without dragging applies its preset
pub fn strip_up(ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> Option<InputOutcome> {
    let press = interaction.strip_press.take()?;
    let tile = press.tile.filter(|_| !press.moved)?;
    interaction.focused_target = Some(HitTarget::PresetTile(tile));
    Some(activate_target(HitTarget::PresetTile(tile), ctx, interaction))
}

// Tekerlek şeridin üstündeyse yatay kaydırır (Shift ile ya da onsuz) / The wheel over the strip scrolls it sideways
pub fn strip_wheel(x: f32, y: f32, delta: i16, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> Option<InputOutcome> {
    let strip = ctx.layout.strip.as_ref().filter(|s| s.viewport.contains(x, y))?;
    interaction.strip_scroll = wheel_scroll(strip.scroll, delta, ctx.app.presets.scroll_step, strip.max_scroll);
    interaction.hovered = None;
    Some(repaint())
}

// Odaklı karoyu bir adım kaydırır ve görünür kılar / Moves the focused tile by one and reveals it
pub fn strip_step_focus(index: usize, forward: bool, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    let count = ctx.snapshot.settings.presets.len();
    let next = if forward { (index + 1).min(count.saturating_sub(1)) } else { index.saturating_sub(1) };
    focus_tile(next, ctx, interaction);
    repaint()
}

pub fn focus_tile(index: usize, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) {
    interaction.focused_target = Some(HitTarget::PresetTile(index));
    if let Some(strip) = ctx.layout.strip.as_ref() {
        let count = ctx.snapshot.settings.presets.len();
        interaction.strip_scroll = scroll_to_show(strip.scroll, index, &ctx.app.presets, strip.viewport.width(), count);
    }
}

pub fn apply_tile(index: usize, ctx: &InputCtx<'_>) {
    if let Some(preset) = ctx.snapshot.settings.presets.get(index) {
        ctx.worker.send(UiCommand::Preset(PresetCommand::Apply(preset.id.clone())));
    }
}
