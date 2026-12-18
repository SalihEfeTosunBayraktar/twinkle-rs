use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::ScheduleEntry;
use crate::ui::draft::TriggerKind;
use crate::ui::settings_window::page::ActionCtx;
use crate::ui::state::{SettingChange, UiCommand};

// Konumu doğrular ve kaydeder; boş alan kayıtlı değeri korur, geçersizse alanları işaretler
// Validates and saves the location; an empty field keeps the saved value, an invalid one is flagged
pub(super) fn save_location(ctx: &mut ActionCtx<'_>) {
    let Some(point) = ctx.draft.parse_location(ctx.snapshot.settings.location) else {
        ctx.draft.invalid_input = true;
        return;
    };
    ctx.draft.invalid_input = false;
    ctx.draft.blur();
    ctx.draft.geo.latitude.clear();
    ctx.draft.geo.longitude.clear();
    ctx.commands.push(UiCommand::Setting(SettingChange::Location(Some(point))));
}

// Taslağı doğrular; geçerliyse yeni giriş komutu üretir, değilse geçersiz işaretler
// Validates the draft; emits an AddSchedule command when valid, otherwise flags it invalid
pub(super) fn submit_draft(ctx: &mut ActionCtx<'_>) {
    if ctx.snapshot.settings.schedules.len() >= ctx.app.ui.max_schedules {
        return;
    }
    let (b, t) = (&ctx.app.brightness, &ctx.app.transitions);
    let brightness = crate::ui::state::parse_brightness(&ctx.draft.brightness_text, b.min_brightness, b.max_brightness);
    let trigger = ctx.draft.trigger(t.max_solar_offset_min);
    let time = (ctx.draft.geo.kind != TriggerKind::Fixed).then_some((0, 0)).or_else(|| crate::ui::state::parse_time(&ctx.draft.time_text));
    let (Some(brightness), Some(trigger), Some((hour, minute))) = (brightness, trigger, time) else {
        ctx.draft.invalid_input = true;
        return;
    };
    ctx.draft.invalid_input = false;
    ctx.draft.blur();
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let entry = ScheduleEntry { id: format!("sched_{stamp}"), hour, minute, brightness, enabled: true, trigger };
    ctx.commands.push(UiCommand::AddSchedule(entry));
}
