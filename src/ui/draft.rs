use crate::model::BrightnessLevel;
pub use crate::ui::draft_edit::EditDraft;
pub use crate::ui::draft_geo::{GeoDraft, TriggerKind};

// Zamanlama taslağı için varsayılan metin değerleri / Default text values for schedule draft
pub const DEFAULT_DRAFT_TIME: &str = "21:00";
pub const DEFAULT_DRAFT_BRIGHTNESS: &str = "50";

const MAX_HOUR: u8 = 23;
const MAX_MINUTE: u8 = 59;
const CTRL_A_CHAR: char = '\u{1}';
const BACKSPACE_CHAR: char = '\u{8}';

// Zamanlama ekleme satırındaki düzenlenebilir alanlar / Editable fields in the schedule draft row
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftField {
    Time,
    Brightness,
    // Konum ve güneş kaydırması (Q23) / Location and solar offset (Q23)
    Latitude,
    Longitude,
    Offset,
    // Ön ayar adı (serbest metin) / Preset name (free text)
    Name,
    // Seçili ön ayarın yeniden adlandırma kutusu / Rename box of the selected preset
    Rename,
    // Düzenlenen zamanlama girişinin saat, parlaklık ve kaydırma kutuları / Time, brightness and offset boxes of the schedule entry being edited
    EditTime,
    EditBrightness,
    EditOffset,
}

// Ayarlar görünümündeki yeni zamanlama ekleme satırı metin durumu
// Text-input draft state for adding a schedule entry in Settings
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDraft {
    pub time_text: String,
    pub brightness_text: String,
    pub name_text: String,
    pub rename_text: String,
    pub geo: GeoDraft,
    pub edit: EditDraft,
    pub active_field: Option<DraftField>,
    pub replace_on_type: bool,
    pub invalid_input: bool,
    // Ön ayar düzenlemede simge/renk ızgarasının açık olup olmadığı / Whether the preset icon/color grids are expanded
    pub icons_expanded: bool,
    pub colors_expanded: bool,
    // Oturum boyunca daraltılmış bölüm ve ön ayar anahtarları / Keys of sections and presets collapsed during this session
    pub collapsed: std::collections::BTreeSet<String>,
}

impl Default for ScheduleDraft {
    fn default() -> Self {
        Self {
            time_text: DEFAULT_DRAFT_TIME.to_string(),
            brightness_text: DEFAULT_DRAFT_BRIGHTNESS.to_string(),
            name_text: String::new(),
            rename_text: String::new(),
            geo: GeoDraft::default(),
            edit: EditDraft::default(),
            active_field: None,
            replace_on_type: false,
            invalid_input: false,
            icons_expanded: false,
            colors_expanded: false,
            collapsed: Default::default(),
        }
    }
}

impl ScheduleDraft {
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed.contains(key)
    }

    // Anahtarı daraltılmış/açık arasında çevirir / Flips a key between collapsed and expanded
    pub fn toggle_collapsed(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_string());
        }
    }

    // Mevcut saat ve parlaklık metinlerini doğrular / Validates both time and brightness texts
    pub fn parse_values(&self, min: u8, max: u8) -> Option<(u8, u8, BrightnessLevel)> {
        let (hour, minute) = parse_time(&self.time_text)?;
        let brightness = parse_brightness(&self.brightness_text, min, max)?;
        Some((hour, minute, brightness))
    }

    pub fn is_valid(&self, min: u8, max: u8) -> bool {
        self.parse_values(min, max).is_some()
    }

    pub fn is_time_valid(&self) -> bool {
        parse_time(&self.time_text).is_some()
    }

    pub fn is_brightness_valid(&self, min: u8, max: u8) -> bool {
        parse_brightness(&self.brightness_text, min, max).is_some()
    }

    // Alanı odaklar ve ilk geçerli tuşta tüm metni değiştirme modunu etkinleştirir
    // Focuses a field and arms select-all replace-on-type for immediate overwriting
    pub fn focus_field(&mut self, field: DraftField) {
        self.active_field = Some(field);
        self.replace_on_type = true;
        self.invalid_input = false;
    }

    // Aktif alan odağını ve üzerine yazma seçim durumunu temizler
    // Blurs active field editing and clears select-all replace-on-type state
    pub fn blur(&mut self) {
        self.active_field = None;
        self.replace_on_type = false;
    }

    // Aktif alana tek karakter, Ctrl+A veya silme tuşu uygular
    // Applies one typed char, Ctrl+A select-all, or backspace to the active field
    pub fn push_char(&mut self, ch: char) -> bool {
        if ch == CTRL_A_CHAR {
            if self.active_field.is_some() {
                self.replace_on_type = true;
                return true;
            }
            return false;
        }
        if ch == BACKSPACE_CHAR {
            return self.backspace();
        }
        match self.active_field {
            Some(DraftField::Time) => self.push_time_char(ch),
            Some(DraftField::Brightness) => self.push_brightness_char(ch),
            Some(DraftField::Name | DraftField::Rename) => self.push_name_char(ch),
            Some(field @ (DraftField::Latitude | DraftField::Longitude | DraftField::Offset)) => self.push_geo_char(field, ch),
            Some(field @ (DraftField::EditTime | DraftField::EditBrightness | DraftField::EditOffset)) => self.push_edit_char(field, ch),
            None => false,
        }
    }

    pub fn backspace(&mut self) -> bool {
        if self.replace_on_type {
            return self.clear_active_text();
        }
        let popped = self.active_text_mut().is_some_and(|text| text.pop().is_some());
        if popped {
            self.invalid_input = false;
        }
        popped
    }

    // Delete tuşuyla veya seçili durumda Backspace ile aktif alandaki metni temizler
    // Clears text in the active field on Delete or Backspace while replace_on_type is armed
    pub fn clear_active_text(&mut self) -> bool {
        let had_selection = self.replace_on_type;
        self.replace_on_type = false;
        let Some(target) = self.active_text_mut() else { return false };
        if target.is_empty() {
            return had_selection;
        }
        target.clear();
        self.invalid_input = false;
        true
    }
}

// "HH:MM", "H:MM" veya 4 basamaklı "HHMM" saat biçimlerini ayrıştırır
// Parses "HH:MM", "H:MM", or 4-digit "HHMM" time formats within 00:00..=23:59
pub fn parse_time(text: &str) -> Option<(u8, u8)> {
    let trimmed = text.trim();
    let (h_str, m_str) = if let Some((h, m)) = trimmed.split_once(':') {
        if h.is_empty() || h.len() > 2 || m.len() != 2 {
            return None;
        }
        (h, m)
    } else if trimmed.len() == 4 {
        (&trimmed[..2], &trimmed[2..])
    } else {
        return None;
    };
    if !h_str.bytes().all(|b| b.is_ascii_digit()) || !m_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hour: u8 = h_str.parse().ok()?;
    let minute: u8 = m_str.parse().ok()?;
    (hour <= MAX_HOUR && minute <= MAX_MINUTE).then_some((hour, minute))
}

// Parlaklık tam sayısını ayrıştırır ve [min, max] aralığında doğrular
// Parses a brightness integer and validates it lies within min..=max
pub fn parse_brightness(text: &str, min: u8, max: u8) -> Option<BrightnessLevel> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u8 = trimmed.parse().ok()?;
    if value < min || value > max {
        return None;
    }
    Some(BrightnessLevel::clamped(value, min, max))
}
