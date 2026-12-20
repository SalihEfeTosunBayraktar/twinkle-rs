use std::mem::swap;

use crate::model::{ScheduleEntry, ScheduleTrigger};
use crate::ui::draft::{DraftField, ScheduleDraft};
use crate::ui::draft_geo::parse_offset_text;

// Düzenlenen giriş için saat, parlaklık ve güneş kaydırması metinleri / Time, brightness and sun-offset texts of the entry being edited
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditDraft {
    pub time: String,
    pub brightness: String,
    pub offset: String,
}

impl ScheduleDraft {
    // Düzenleme kutularını girişin değerleriyle doldurur / Fills the edit boxes with the entry's values
    pub fn begin_edit(&mut self, entry: &ScheduleEntry) {
        self.edit = EditDraft {
            time: format!("{:02}:{:02}", entry.hour, entry.minute),
            brightness: entry.brightness.value().to_string(),
            offset: match entry.trigger {
                ScheduleTrigger::Fixed => String::new(),
                ScheduleTrigger::Sunrise { offset_min } | ScheduleTrigger::Sunset { offset_min } => offset_min.to_string(),
            },
        };
        self.blur();
        self.invalid_input = false;
    }

    // Odak düzenlenen girişin kutularından birinde mi / Whether the focus is in a box of the entry being edited
    pub fn is_editing_entry(&self) -> bool {
        matches!(self.active_field, Some(DraftField::EditTime | DraftField::EditBrightness | DraftField::EditOffset))
    }

    // Ekleme kutularının yazım kurallarını düzenleme metinlerine uygular (metin geçici olarak takas edilir)
    // Applies the add boxes' typing rules to the edit texts (the texts are swapped in temporarily)
    pub(crate) fn push_edit_char(&mut self, field: DraftField, ch: char) -> bool {
        self.swap_edit_text(field);
        let accepted = match field {
            DraftField::EditTime => self.push_time_char(ch),
            DraftField::EditBrightness => self.push_brightness_char(ch),
            _ => self.push_geo_char(DraftField::Offset, ch),
        };
        self.swap_edit_text(field);
        accepted
    }

    fn swap_edit_text(&mut self, field: DraftField) {
        let edit = &mut self.edit;
        match field {
            DraftField::EditTime => swap(&mut self.time_text, &mut edit.time),
            DraftField::EditBrightness => swap(&mut self.brightness_text, &mut edit.brightness),
            _ => swap(&mut self.geo.offset, &mut edit.offset),
        }
    }

    // Saat ve parlaklık metinlerini doğrular; güneş girişinde saat değil kaydırma doğrulanır
    // Validates the texts; a sun entry validates its offset instead of a time
    pub fn parse_edit(&self, entry: &ScheduleEntry, min: u8, max: u8, max_offset: i16) -> Option<ScheduleEntry> {
        let brightness = crate::ui::draft::parse_brightness(&self.edit.brightness, min, max)?;
        let mut next = ScheduleEntry { brightness, ..entry.clone() };
        match entry.trigger {
            ScheduleTrigger::Fixed => (next.hour, next.minute) = crate::ui::draft::parse_time(&self.edit.time)?,
            ScheduleTrigger::Sunrise { .. } => next.trigger = ScheduleTrigger::Sunrise { offset_min: parse_offset_text(&self.edit.offset, max_offset)? },
            ScheduleTrigger::Sunset { .. } => next.trigger = ScheduleTrigger::Sunset { offset_min: parse_offset_text(&self.edit.offset, max_offset)? },
        }
        Some(next)
    }
}
