use crate::config::SettingsWindowStrings;
use crate::ui::draft::TriggerKind;
use crate::ui::settings_window::page::{ActionCtx, ControlId, PageCtx, PageItem, SettingsPage};
use crate::ui::settings_window::pages::collapse::header;
use crate::ui::settings_window::pages::schedule_actions::{save_location, submit_draft};
use crate::ui::settings_window::pages::schedule_cards as cards;
use crate::ui::settings_window::pages::schedule_edit::{cancel_edit, save_edit, toggle_edit};
use crate::ui::state::{SettingChange, UiCommand};

pub(super) const GLYPH_CLOCK: &str = "\u{E823}";
pub(super) const GLYPH_ADD: &str = "\u{E710}";
pub(super) const GLYPH_DELETE: &str = "\u{E74D}";
pub(super) const GLYPH_PIN: &str = "\u{E707}";
pub(super) const GLYPH_SUN: &str = "\u{E706}";
pub(super) const GLYPH_MOON: &str = "\u{E708}";
pub(super) const GLYPH_EDIT: &str = "\u{E70F}";
pub(super) const GLYPH_CANCEL: &str = "\u{E711}";

const ENTRIES_KEY: &str = "schedule_entries";
pub(super) const TIME_INPUT: ControlId = ControlId(1);
pub(super) const BRIGHTNESS_INPUT: ControlId = ControlId(2);
pub(super) const ADD_BUTTON: ControlId = ControlId(3);
pub(super) const LATITUDE_INPUT: ControlId = ControlId(4);
pub(super) const LONGITUDE_INPUT: ControlId = ControlId(5);
pub(super) const SAVE_LOCATION: ControlId = ControlId(6);
pub(super) const DETECT_LOCATION: ControlId = ControlId(7);
pub(super) const RAMP_SLIDER: ControlId = ControlId(8);
pub(super) const TRIGGER_SEGMENTS: ControlId = ControlId(9);
pub(super) const OFFSET_INPUT: ControlId = ControlId(10);
pub(super) const MASTER_TOGGLE: ControlId = ControlId(11);
pub(super) const EDIT_WHEN: ControlId = ControlId(12);
pub(super) const EDIT_BRIGHTNESS: ControlId = ControlId(13);
pub(super) const EDIT_SAVE: ControlId = ControlId(14);
pub(super) const EDIT_CANCEL: ControlId = ControlId(15);
// Giriş başına kimlik tabanları (dizin eklenir) / Per-entry id bases (entry index is added)
pub(super) const TOGGLE_BASE: u16 = 1000;
pub(super) const DELETE_BASE: u16 = 2000;
pub(super) const EDIT_BASE: u16 = 3000;

// Segment sırası düzen ve eylemde ortaktır / Segment order shared by layout and actions
pub(super) const TRIGGER_KINDS: [TriggerKind; 3] = [TriggerKind::Fixed, TriggerKind::Sunrise, TriggerKind::Sunset];

// Zamanlama: konum, yumuşak geçiş, sabit saat veya gün doğumu/batımı girişleri
// Schedule: location, smooth transition, and fixed-time or sunrise/sunset entries
pub struct SchedulePage;

impl SettingsPage for SchedulePage {
    fn key(&self) -> &'static str {
        "schedule"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_CLOCK
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_schedule
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        let p = &ctx.locale.schedule_page;
        let master = cards::master_card(ctx);
        if !ctx.snapshot.settings.time_based_enabled {
            return vec![master];
        }
        let mut items = vec![master, PageItem::Section(p.section_location.clone())];
        items.extend(cards::location_cards(ctx));
        items.push(PageItem::Section(p.section_transition.clone()));
        items.push(cards::ramp_card(ctx));
        items.push(header(ctx, ENTRIES_KEY, &ctx.locale.settings.schedules_title));
        items.push(cards::trigger_card(ctx));
        items.push(cards::add_card(ctx));
        if !ctx.draft.is_collapsed(ENTRIES_KEY) {
            items.extend(cards::entry_cards(ctx));
        }
        items
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        match id {
            MASTER_TOGGLE => {
                let on = ctx.snapshot.settings.time_based_enabled;
                ctx.commands.push(UiCommand::Setting(SettingChange::TimeBased(!on)));
            }
            TRIGGER_SEGMENTS => {
                if let Some(kind) = TRIGGER_KINDS.get(option) {
                    ctx.draft.geo.kind = *kind;
                    ctx.draft.blur();
                }
            }
            LATITUDE_INPUT | LONGITUDE_INPUT | SAVE_LOCATION => save_location(ctx),
            DETECT_LOCATION => ctx.commands.push(UiCommand::DetectLocation),
            TIME_INPUT | BRIGHTNESS_INPUT | OFFSET_INPUT | ADD_BUTTON => submit_draft(ctx),
            EDIT_WHEN | EDIT_BRIGHTNESS | EDIT_SAVE => save_edit(ctx),
            EDIT_CANCEL => cancel_edit(ctx),
            other => entry_action(other, ctx),
        }
    }

    fn set_value(&self, id: ControlId, value: u8, ctx: &mut ActionCtx<'_>) {
        if id == RAMP_SLIDER {
            ctx.commands.push(UiCommand::Setting(SettingChange::RampMinutes(u16::from(value))));
        }
    }
}

// Giriş kartının anahtarı, kalem ya da silme düğmesi / Toggle, edit or delete button of an entry card
fn entry_action(id: ControlId, ctx: &mut ActionCtx<'_>) {
    let base = [EDIT_BASE, DELETE_BASE, TOGGLE_BASE].into_iter().find(|b| id.0 >= *b).unwrap_or(TOGGLE_BASE);
    let Some(entry) = id.0.checked_sub(base).and_then(|i| ctx.snapshot.settings.schedules.get(usize::from(i))) else {
        return;
    };
    match base {
        EDIT_BASE => toggle_edit(ctx, entry),
        DELETE_BASE => {
            if ctx.selection.as_deref() == Some(entry.id.as_str()) {
                cancel_edit(ctx);
            }
            ctx.commands.push(UiCommand::RemoveSchedule(entry.id.clone()));
        }
        _ => ctx.commands.push(UiCommand::ToggleSchedule(entry.id.clone())),
    }
}
