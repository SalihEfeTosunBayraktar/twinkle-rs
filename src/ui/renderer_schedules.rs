use crate::ui::d2d_helpers::{
    draw_line, draw_rounded_rect, draw_text, fill_rounded_rect, measure_text_width,
};
use crate::ui::icons::draw_trash;
use crate::ui::layout::RectF;
use crate::ui::layout_settings::{DraftRowLayout, SettingsLayout};
use crate::ui::renderer::RenderCtx;
use crate::ui::renderer_settings::{
    draw_toggle_pill, expand_rect, BUTTON_RADIUS, FOCUS_RING_STROKE,
};
use crate::ui::state::{DraftField, HitTarget};

const CARET_HALF_HEIGHT: f32 = 7.0;
const CARET_STROKE: f32 = 1.4;
const SELECTION_HALF_HEIGHT: f32 = 8.5;
const SELECTION_PAD_X: f32 = 3.0;

// Ayarlar görünümündeki zamanlama listesini ve taslak giriş satırını çizer
// Renders the scheduled brightness list and draft schedule input row in Settings
pub(crate) fn draw_schedules(ctx: &RenderCtx<'_>, layout: &SettingsLayout) {
    let b = ctx.brushes;
    draw_text(ctx.rt, &ctx.locale.settings.schedules_title, &ctx.formats.caption_left, layout.schedules_label, &b.text_sec);
    if let Some(empty_rect) = layout.schedule_empty_rect {
        draw_text(ctx.rt, &ctx.locale.settings.schedule_empty, &ctx.formats.caption_left, empty_rect, &b.text_sec);
    }
    for (idx, row) in layout.schedule_rows.iter().enumerate() {
        let Some(entry) = ctx.snapshot.settings.schedules.get(idx) else {
            continue;
        };
        fill_rounded_rect(ctx.rt, row.bounds, BUTTON_RADIUS, &b.elevated);
        draw_rounded_rect(ctx.rt, row.bounds, BUTTON_RADIUS, 1.0, &b.border);
        let text = format!(
            "{:02}:{:02}  ·  {}{}",
            entry.hour,
            entry.minute,
            entry.brightness.value(),
            ctx.locale.flyout.percent_suffix
        );
        let label_brush = if entry.enabled { &b.text_pri } else { &b.text_sec };
        draw_text(ctx.rt, &text, &ctx.formats.body_left, row.label_rect, label_brush);
        draw_toggle_pill(
            ctx,
            row.toggle_rect,
            entry.enabled,
            ctx.interaction.focused_target == Some(HitTarget::ScheduleToggle(idx)),
        );
        draw_delete_btn(ctx, row.delete_rect, idx);
    }
    draw_draft_row(ctx, &layout.draft_row);
}

fn draw_delete_btn(ctx: &RenderCtx<'_>, rect: RectF, idx: usize) {
    let target = HitTarget::ScheduleDelete(idx);
    if ctx.interaction.focused_target == Some(target) {
        draw_rounded_rect(ctx.rt, rect, 4.0, FOCUS_RING_STROKE, &ctx.brushes.focus);
    } else if ctx.interaction.hovered == Some(target) {
        draw_rounded_rect(ctx.rt, rect, 4.0, 1.0, &ctx.brushes.border);
    }
    draw_trash(ctx.rt, &ctx.formats.icon, rect, &ctx.brushes.text_sec);
}

fn draw_draft_row(ctx: &RenderCtx<'_>, d: &DraftRowLayout) {
    let draft = &ctx.interaction.draft;
    let b_cfg = &ctx.app.brightness;
    let time_invalid = draft.invalid_input && !draft.is_time_valid();
    draw_text_input(ctx, d.time_input, &draft.time_text, DraftField::Time, HitTarget::DraftTimeInput, time_invalid);

    let bright_active = draft.active_field == Some(DraftField::Brightness);
    let bright_display = if bright_active || draft.brightness_text.is_empty() {
        draft.brightness_text.clone()
    } else {
        format!("{}{}", draft.brightness_text, ctx.locale.flyout.percent_suffix)
    };
    let bright_invalid = draft.invalid_input && !draft.is_brightness_valid(b_cfg.min_brightness, b_cfg.max_brightness);
    draw_text_input(ctx, d.brightness_input, &bright_display, DraftField::Brightness, HitTarget::DraftBrightnessInput, bright_invalid);

    let at_capacity = ctx.snapshot.settings.schedules.len() >= ctx.app.ui.max_schedules;
    let disabled = at_capacity || !draft.is_valid(b_cfg.min_brightness, b_cfg.max_brightness);
    draw_add_button(ctx, d.add_btn, disabled);
}

fn draw_text_input(
    ctx: &RenderCtx<'_>,
    rect: RectF,
    text: &str,
    field: DraftField,
    target: HitTarget,
    invalid: bool,
) {
    let b = ctx.brushes;
    let active = ctx.interaction.draft.active_field == Some(field);
    let focused = ctx.interaction.focused_target == Some(target);
    let hovered = ctx.interaction.hovered == Some(target);
    fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &b.elevated);
    let (stroke, width) = if invalid {
        (&b.offline, FOCUS_RING_STROKE)
    } else if active || focused {
        (&b.accent, 1.8)
    } else if hovered {
        (&b.border, 1.4)
    } else {
        (&b.border, 1.0)
    };
    draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, width, stroke);
    let measured_w = active.then(|| measure_text_width(ctx.dwrite, text, &ctx.formats.body_center));
    if let Some(text_w) = measured_w {
        if ctx.interaction.draft.replace_on_type && !text.is_empty() {
            draw_selection_highlight(ctx, rect, text_w);
        }
    }
    draw_text(ctx.rt, text, &ctx.formats.body_center, rect, &b.text_pri);
    if let Some(text_w) = measured_w {
        if !ctx.interaction.draft.replace_on_type || text.is_empty() {
            draw_input_caret(ctx, rect, text_w, text.is_empty());
        }
    }
}

// İlk tuşta üzerine yazılacak seçili metin için vurgu arka planı çizer
// Draws subtle accent highlight signaling that typing will replace the whole field
fn draw_selection_highlight(ctx: &RenderCtx<'_>, rect: RectF, text_w: f32) {
    let sel_w = (text_w + SELECTION_PAD_X * 2.0).min(rect.width() - 6.0).max(0.0);
    let sel = RectF::from_xywh(
        rect.center_x() - sel_w * 0.5,
        rect.center_y() - SELECTION_HALF_HEIGHT,
        sel_w,
        SELECTION_HALF_HEIGHT * 2.0,
    );
    fill_rounded_rect(ctx.rt, sel, 3.0, &ctx.brushes.accent_subtle);
}

// DirectWrite ölçümüyle tam metin ucuna ince dikey imleç çizer
// Places the vertical caret accurately at measured DirectWrite text end
fn draw_input_caret(ctx: &RenderCtx<'_>, rect: RectF, text_w: f32, empty: bool) {
    let pad = if empty { 0.0 } else { 1.5 };
    let cx = (rect.center_x() + text_w * 0.5 + pad).min(rect.right - 6.0);
    let cy = rect.center_y();
    draw_line(ctx.rt, cx, cy - CARET_HALF_HEIGHT, cx, cy + CARET_HALF_HEIGHT, CARET_STROKE, &ctx.brushes.accent);
}

fn draw_add_button(ctx: &RenderCtx<'_>, rect: RectF, disabled: bool) {
    let b = ctx.brushes;
    let label = &ctx.locale.settings.schedule_add;
    if disabled {
        fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &b.elevated);
        draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, 1.0, &b.border);
        draw_text(ctx.rt, label, &ctx.formats.body_center, rect, &b.text_sec);
    } else {
        fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &b.accent);
        draw_text(ctx.rt, label, &ctx.formats.body_center, rect, &b.elevated);
        if ctx.interaction.focused_target == Some(HitTarget::DraftAddButton) {
            let ring = expand_rect(rect, 2.0);
            draw_rounded_rect(ctx.rt, ring, BUTTON_RADIUS + 1.0, FOCUS_RING_STROKE, &b.focus);
        }
    }
}
