use crate::ui::draft::{DraftField, ScheduleDraft};

const MAX_TIME_LEN: usize = 5;
const MAX_BRIGHTNESS_LEN: usize = 3;
// Ön ayar adı yazım üst sınırı (kaydederken yapılandırmadaki sınıra kesilir) / Typing cap for preset names (cut to the configured limit on save)
const MAX_NAME_INPUT_LEN: usize = 48;

// Taslak alanlarına karakter ekleme kuralları / Per-field character entry rules of the draft
impl ScheduleDraft {
    pub(crate) fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active_field? {
            DraftField::Time => Some(&mut self.time_text),
            field @ (DraftField::Latitude | DraftField::Longitude | DraftField::Offset) => self.geo_text_mut(field),
            DraftField::Brightness => Some(&mut self.brightness_text),
            DraftField::Name => Some(&mut self.name_text),
            DraftField::Rename => Some(&mut self.rename_text),
            DraftField::EditTime => Some(&mut self.edit.time),
            DraftField::EditBrightness => Some(&mut self.edit.brightness),
            DraftField::EditOffset => Some(&mut self.edit.offset),
        }
    }

    pub(crate) fn push_name_char(&mut self, ch: char) -> bool {
        if ch.is_control() {
            return false;
        }
        let replace = std::mem::take(&mut self.replace_on_type);
        let Some(text) = self.active_text_mut() else { return false };
        if replace {
            text.clear();
        }
        if text.chars().count() >= MAX_NAME_INPUT_LEN {
            return false;
        }
        text.push(ch);
        self.invalid_input = false;
        true
    }

    pub(crate) fn push_time_char(&mut self, ch: char) -> bool {
        if ch == ':' {
            if self.replace_on_type
                || self.time_text.is_empty()
                || self.time_text.len() > 2
                || self.time_text.contains(':')
            {
                return false;
            }
            self.time_text.push(':');
            self.invalid_input = false;
            return true;
        }
        if !ch.is_ascii_digit() {
            return false;
        }
        if self.replace_on_type {
            self.time_text.clear();
            self.replace_on_type = false;
        }
        // İki rakam sonrası 3. rakam yazılırsa ':' otomatik eklenir / Auto-inserts ':' after 2 digits
        if self.time_text.len() == 2 && !self.time_text.contains(':') {
            self.time_text.push(':');
        }
        if let Some((_, mins)) = self.time_text.split_once(':') {
            if mins.len() >= 2 {
                return false;
            }
        }
        if self.time_text.len() >= MAX_TIME_LEN {
            return false;
        }
        self.time_text.push(ch);
        self.invalid_input = false;
        true
    }

    pub(crate) fn push_brightness_char(&mut self, ch: char) -> bool {
        if !ch.is_ascii_digit() {
            return false;
        }
        if self.replace_on_type {
            self.brightness_text.clear();
            self.replace_on_type = false;
        }
        if self.brightness_text.len() >= MAX_BRIGHTNESS_LEN {
            return false;
        }
        self.brightness_text.push(ch);
        self.invalid_input = false;
        true
    }
}
