use chrono::Local;

use crate::config::SchedulePageStrings;
use crate::model::{ScheduleEntry, ScheduleTrigger};
use crate::service::solar_entry::{resolve_entry, EntryTime};
use crate::ui::draft::{DraftField, TriggerKind};
use crate::ui::draft_geo::format_degrees;
use crate::ui::settings_window::page::{CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem};
use crate::ui::settings_window::pages::schedule::*;
use crate::ui::settings_window::pages::schedule_edit::edit_card;

pub(super) fn card(glyph: &'static str, title: &str, description: &str, controls: Vec<ControlSpec>) -> PageItem {
    PageItem::Card(CardSpec { glyph: Some(glyph), title: title.to_string(), description: description.to_string(), controls })
}

pub(super) fn control(id: ControlId, kind: ControlKind) -> ControlSpec {
    ControlSpec { id, kind }
}

fn with_value(template: &str, value: &str) -> String {
    template.replace("{n}", value)
}

// Boş taslak kayıtlı değeri gösterir; odaklı ve seçili değilken boş kalır / An empty draft shows the saved value; stays empty while focused and not selected
fn coord_text(ctx: &PageCtx<'_>, field: DraftField, draft_text: &str, saved: Option<f64>) -> String {
    let d = ctx.draft;
    let editing_fresh = d.active_field == Some(field) && !d.replace_on_type;
    if !draft_text.is_empty() || editing_fresh {
        return draft_text.to_string();
    }
    saved.map(format_degrees).unwrap_or_default()
}

// Odakta değilken parlaklık metnine yüzde işareti ekler / Appends the percent sign to a brightness text while it is not focused
pub(super) fn percent_text(ctx: &PageCtx<'_>, text: &str, focused: bool) -> String {
    if focused || text.is_empty() { text.to_string() } else { format!("{text}{}", ctx.locale.flyout.percent_suffix) }
}

// Ana anahtar: kapalıyken sayfada yalnız bu kart görünür / Master switch: the only card shown while off
pub(super) fn master_card(ctx: &PageCtx<'_>) -> PageItem {
    let p = &ctx.locale.schedule_page;
    let on = ctx.snapshot.settings.time_based_enabled;
    card(GLYPH_CLOCK, &p.master_title, &p.master_description, vec![control(MASTER_TOGGLE, ControlKind::Toggle { on })])
}

pub(super) fn location_cards(ctx: &PageCtx<'_>) -> Vec<PageItem> {
    let (p, d, saved) = (&ctx.locale.schedule_page, ctx.draft, ctx.snapshot.settings.location);
    let invalid = d.invalid_input && d.parse_location(saved).is_none();
    let input = |field, id, text: &str| control(id, ControlKind::TextInput { field, text: text.to_string(), invalid });
    let lat = coord_text(ctx, DraftField::Latitude, &d.geo.latitude, saved.map(|s| s.latitude()));
    let lon = coord_text(ctx, DraftField::Longitude, &d.geo.longitude, saved.map(|s| s.longitude()));
    let status = match saved {
        Some(point) => with_value(&p.location_saved, &format!("{}, {}", format_degrees(point.latitude()), format_degrees(point.longitude()))),
        None => p.location_none.clone(),
    };
    let ready = d.parse_location(saved).is_some();
    let actions = vec![
        control(SAVE_LOCATION, ControlKind::Button { label: p.location_save.clone(), enabled: ready }),
        control(DETECT_LOCATION, ControlKind::Button { label: p.location_detect.clone(), enabled: true }),
    ];
    vec![
        card(GLYPH_PIN, &p.latitude_title, &p.latitude_description, vec![input(DraftField::Latitude, LATITUDE_INPUT, &lat)]),
        card(GLYPH_PIN, &p.longitude_title, &p.longitude_description, vec![input(DraftField::Longitude, LONGITUDE_INPUT, &lon)]),
        card(GLYPH_PIN, &p.location_title, &status, actions),
    ]
}

// Geçiş süresi kaydırıcısı; 0 = anında / Transition duration slider; 0 means instant
pub(super) fn ramp_card(ctx: &PageCtx<'_>) -> PageItem {
    let (p, cfg) = (&ctx.locale.schedule_page, &ctx.app.transitions);
    let minutes = ctx.snapshot.settings.ramp_minutes.unwrap_or(cfg.default_ramp_minutes).min(cfg.max_ramp_minutes);
    let desc = if minutes == 0 { p.ramp_instant.clone() } else { with_value(&p.ramp_description, &minutes.to_string()) };
    let max = u8::try_from(cfg.max_ramp_minutes).unwrap_or(u8::MAX);
    let slider = ControlKind::Slider { value: u8::try_from(minutes).unwrap_or(max), min: 0, max };
    card(GLYPH_SUN, &p.ramp_title, &desc, vec![control(RAMP_SLIDER, slider)])
}

pub(super) fn trigger_card(ctx: &PageCtx<'_>) -> PageItem {
    let p = &ctx.locale.schedule_page;
    let labels = vec![p.trigger_fixed.clone(), p.trigger_sunrise.clone(), p.trigger_sunset.clone()];
    let selected = TRIGGER_KINDS.iter().position(|k| *k == ctx.draft.geo.kind);
    let kind = ControlKind::Segmented { labels, selected };
    card(GLYPH_CLOCK, &p.trigger_title, &p.trigger_description, vec![control(TRIGGER_SEGMENTS, kind)])
}

// Yeni giriş kartı: saat (sabit) veya güneş kaydırması, parlaklık ve Ekle / New entry: time (fixed) or sun offset, brightness and Add
pub(super) fn add_card(ctx: &PageCtx<'_>) -> PageItem {
    let (d, b, w, p) = (ctx.draft, &ctx.app.brightness, &ctx.locale.settings_window, &ctx.locale.schedule_page);
    let full = ctx.snapshot.settings.schedules.len() >= ctx.app.ui.max_schedules;
    let bright_text = percent_text(ctx, &d.brightness_text, d.active_field == Some(DraftField::Brightness));
    let solar = d.geo.kind != TriggerKind::Fixed;
    let when_ok = if solar { d.trigger(ctx.app.transitions.max_solar_offset_min).is_some() } else { d.is_time_valid() };
    let when = if solar {
        control(OFFSET_INPUT, ControlKind::TextInput { field: DraftField::Offset, text: d.geo.offset.clone(), invalid: d.invalid_input && !when_ok })
    } else {
        control(TIME_INPUT, ControlKind::TextInput { field: DraftField::Time, text: d.time_text.clone(), invalid: d.invalid_input && !when_ok })
    };
    let bright_ok = d.is_brightness_valid(b.min_brightness, b.max_brightness);
    let controls = vec![
        when,
        control(BRIGHTNESS_INPUT, ControlKind::TextInput { field: DraftField::Brightness, text: bright_text, invalid: d.invalid_input && !bright_ok }),
        control(ADD_BUTTON, ControlKind::Button { label: ctx.locale.settings.schedule_add.clone(), enabled: !full && when_ok && bright_ok }),
    ];
    let desc = if full { &w.schedule_full } else if solar { &p.add_solar_description } else { &w.schedule_add_description };
    card(GLYPH_ADD, &w.schedule_add_title, desc, controls)
}

pub(super) fn entry_cards(ctx: &PageCtx<'_>) -> Vec<PageItem> {
    let schedules = &ctx.snapshot.settings.schedules;
    let mut items = Vec::new();
    if schedules.is_empty() {
        let w = &ctx.locale.settings_window;
        items.push(card(GLYPH_CLOCK, &ctx.locale.settings.schedule_empty, &w.schedule_empty_hint, Vec::new()));
    }
    let visible = schedules.iter().take(ctx.app.ui.max_schedules).enumerate();
    items.extend(visible.map(|(idx, entry)| match ctx.selection {
        Some(id) if id == entry.id => edit_card(ctx, entry),
        _ => entry_card(ctx, idx, entry),
    }));
    items
}

fn entry_card(ctx: &PageCtx<'_>, idx: usize, entry: &ScheduleEntry) -> PageItem {
    let p = &ctx.locale.schedule_page;
    let when = match entry.trigger {
        ScheduleTrigger::Fixed => format!("{:02}:{:02}", entry.hour, entry.minute),
        ScheduleTrigger::Sunrise { offset_min } => sun_label(&p.sunrise_name, offset_min, &p.minutes_short),
        ScheduleTrigger::Sunset { offset_min } => sun_label(&p.sunset_name, offset_min, &p.minutes_short),
    };
    let title = format!("{when}  ·  {}{}", entry.brightness.value(), ctx.locale.flyout.percent_suffix);
    let offset = idx as u16;
    let controls = vec![
        control(ControlId(TOGGLE_BASE + offset), ControlKind::Toggle { on: entry.enabled }),
        control(ControlId(EDIT_BASE + offset), ControlKind::IconButton { glyph: GLYPH_EDIT, tooltip: p.edit_tooltip.clone() }),
        control(ControlId(DELETE_BASE + offset), ControlKind::IconButton { glyph: GLYPH_DELETE, tooltip: ctx.locale.settings.schedule_remove.clone() }),
    ];
    let glyph = match entry.trigger {
        ScheduleTrigger::Fixed => GLYPH_CLOCK,
        ScheduleTrigger::Sunrise { .. } => GLYPH_SUN,
        ScheduleTrigger::Sunset { .. } => GLYPH_MOON,
    };
    card(glyph, &title, &entry_description(ctx, entry), controls)
}

fn sun_label(name: &str, offset_min: i16, minutes_short: &str) -> String {
    if offset_min == 0 { name.to_string() } else { format!("{name} {offset_min:+} {minutes_short}") }
}

// Güneş kuralında bugünkü hesaplanan saati ya da sakin bir atlama notunu gösterir
// Shows today's computed time for a sun entry, or a calm note when it is skipped
fn entry_description(ctx: &PageCtx<'_>, entry: &ScheduleEntry) -> String {
    let (p, w) = (&ctx.locale.schedule_page, &ctx.locale.settings_window);
    if !entry.trigger.is_solar() {
        return w.schedule_entry_description.clone();
    }
    let now = Local::now();
    let tz = now.offset().local_minus_utc() / 60;
    solar_description(p, resolve_entry(entry, ctx.snapshot.settings.location, now.date_naive(), tz))
}

pub(super) fn solar_description(p: &SchedulePageStrings, time: EntryTime) -> String {
    match time {
        EntryTime::At(minute) => with_value(&p.entry_today, &format!("{:02}:{:02}", minute / 60, minute % 60)),
        EntryTime::NoLocation => p.entry_no_location.clone(),
        EntryTime::NoSun => p.entry_no_sun.clone(),
    }
}
