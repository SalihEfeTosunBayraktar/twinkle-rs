use crate::model::{ScheduleEntry, ScheduleTrigger};
use crate::ui::draft::DraftField;
use crate::ui::settings_window::page::{ActionCtx, ControlKind, PageCtx, PageItem};
use crate::ui::settings_window::pages::schedule::*;
use crate::ui::settings_window::pages::schedule_cards::{card, control, percent_text};
use crate::ui::state::UiCommand;

// Giriş kartının yerini alan düzenleme kartı: saat (ya da güneş kaydırması), parlaklık, Kaydet, İptal
// Edit card that replaces the entry card: time (or sun offset), brightness, Save, Cancel
pub(super) fn edit_card(ctx: &PageCtx<'_>, entry: &ScheduleEntry) -> PageItem {
    let (d, b, p) = (ctx.draft, &ctx.app.brightness, &ctx.locale.schedule_page);
    let parsed = d.parse_edit(entry, b.min_brightness, b.max_brightness, ctx.app.transitions.max_solar_offset_min);
    let (field, text) = match entry.trigger {
        ScheduleTrigger::Fixed => (DraftField::EditTime, d.edit.time.clone()),
        _ => (DraftField::EditOffset, d.edit.offset.clone()),
    };
    let invalid = d.invalid_input && parsed.is_none();
    let bright = percent_text(ctx, &d.edit.brightness, d.active_field == Some(DraftField::EditBrightness));
    let controls = vec![
        control(EDIT_WHEN, ControlKind::TextInput { field, text, invalid }),
        control(EDIT_BRIGHTNESS, ControlKind::TextInput { field: DraftField::EditBrightness, text: bright, invalid }),
        control(EDIT_SAVE, ControlKind::Button { label: p.edit_save.clone(), enabled: parsed.is_some() }),
        control(EDIT_CANCEL, ControlKind::IconButton { glyph: GLYPH_CANCEL, tooltip: p.edit_cancel_tooltip.clone() }),
    ];
    card(GLYPH_EDIT, &p.edit_title, &p.edit_description, controls)
}

// Kalem düğmesi: düzenlemeyi açar, açıksa kapatır / Pencil button: opens editing, closes it when already open
pub(super) fn toggle_edit(ctx: &mut ActionCtx<'_>, entry: &ScheduleEntry) {
    if ctx.selection.as_deref() == Some(entry.id.as_str()) {
        return cancel_edit(ctx);
    }
    ctx.draft.begin_edit(entry);
    *ctx.selection = Some(entry.id.clone());
}

pub(super) fn cancel_edit(ctx: &mut ActionCtx<'_>) {
    ctx.draft.blur();
    ctx.draft.invalid_input = false;
    *ctx.selection = None;
}

// Doğrular; geçerliyse girişi yerinde günceller, değilse geçersiz işaretler / Validates; updates the entry in place when valid, otherwise flags it
pub(super) fn save_edit(ctx: &mut ActionCtx<'_>) {
    let Some(entry) = ctx.selection.as_deref().and_then(|id| ctx.snapshot.settings.schedules.iter().find(|s| s.id == id)) else { return };
    let b = &ctx.app.brightness;
    let Some(next) = ctx.draft.parse_edit(entry, b.min_brightness, b.max_brightness, ctx.app.transitions.max_solar_offset_min) else {
        ctx.draft.invalid_input = true;
        return;
    };
    ctx.commands.push(UiCommand::UpdateSchedule(next));
    cancel_edit(ctx);
}
