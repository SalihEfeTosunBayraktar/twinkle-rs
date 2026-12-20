use crate::model::{GeoPoint, ScheduleTrigger};
use crate::ui::draft::{DraftField, ScheduleDraft};

const MAX_COORD_LEN: usize = 10;
const MAX_OFFSET_LEN: usize = 4;
const DEFAULT_OFFSET_TEXT: &str = "0";

// Yeni kuralın tetikleyici türü (taslakta seçili segment) / Trigger kind of the new entry (selected segment in the draft)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TriggerKind {
    #[default]
    Fixed,
    Sunrise,
    Sunset,
}

// Konum ve güneş kaydırma metinleri; boş konum metni kayıtlı değeri kullanır
// Location and solar-offset texts; an empty location text means the saved value is used
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoDraft {
    pub latitude: String,
    pub longitude: String,
    pub offset: String,
    pub kind: TriggerKind,
}

impl Default for GeoDraft {
    fn default() -> Self {
        Self { latitude: String::new(), longitude: String::new(), offset: DEFAULT_OFFSET_TEXT.to_string(), kind: TriggerKind::Fixed }
    }
}

// Ondalık sayıyı biçimlendirir / Formats a coordinate for display
pub fn format_degrees(value: f64) -> String {
    format!("{value:.3}")
}

impl ScheduleDraft {
    pub(crate) fn geo_text_mut(&mut self, field: DraftField) -> Option<&mut String> {
        match field {
            DraftField::Latitude => Some(&mut self.geo.latitude),
            DraftField::Longitude => Some(&mut self.geo.longitude),
            DraftField::Offset => Some(&mut self.geo.offset),
            _ => None,
        }
    }

    // Koordinat: rakam, tek ondalık ayracı (',' → '.'), başta '-'; kaydırma: başta '+'/'-' ve rakam
    // Coordinate: digits, one decimal separator (',' becomes '.'), leading '-'; offset: leading '+'/'-' and digits
    pub(crate) fn push_geo_char(&mut self, field: DraftField, ch: char) -> bool {
        let replacing = self.replace_on_type;
        let Some(text) = self.geo_text_mut(field) else { return false };
        let base = if replacing { "" } else { text.as_str() };
        let ch = if ch == ',' { '.' } else { ch };
        let accepted = match field {
            DraftField::Offset => accepts_offset_char(base, ch),
            _ => accepts_coord_char(base, ch),
        };
        if !accepted {
            return false;
        }
        if replacing {
            text.clear();
        }
        text.push(ch);
        self.replace_on_type = false;
        self.invalid_input = false;
        true
    }

    // Boş alan kayıtlı değeri kullanır; ikisi de yoksa geçersiz / An empty field falls back to the saved value; invalid if neither exists
    pub fn parse_location(&self, saved: Option<GeoPoint>) -> Option<GeoPoint> {
        let pick = |text: &str, fallback: Option<f64>| -> Option<f64> {
            let t = text.trim();
            if t.is_empty() { fallback } else { t.parse::<f64>().ok() }
        };
        let lat = pick(&self.geo.latitude, saved.map(|p| p.latitude()))?;
        let lon = pick(&self.geo.longitude, saved.map(|p| p.longitude()))?;
        GeoPoint::from_degrees(lat, lon)
    }

    pub fn parse_offset(&self, max_abs: i16) -> Option<i16> {
        parse_offset_text(&self.geo.offset, max_abs)
    }

    // Seçili tür ve kaydırmadan tetikleyici üretir / Builds the trigger from the selected kind and offset
    pub fn trigger(&self, max_offset: i16) -> Option<ScheduleTrigger> {
        match self.geo.kind {
            TriggerKind::Fixed => Some(ScheduleTrigger::Fixed),
            TriggerKind::Sunrise => self.parse_offset(max_offset).map(|offset_min| ScheduleTrigger::Sunrise { offset_min }),
            TriggerKind::Sunset => self.parse_offset(max_offset).map(|offset_min| ScheduleTrigger::Sunset { offset_min }),
        }
    }
}

// "+30", "-15" veya "0" kaydırmasını sınır içinde ayrıştırır / Parses an offset such as "+30" within the bound
pub(crate) fn parse_offset_text(text: &str, max_abs: i16) -> Option<i16> {
    let value: i16 = text.trim().trim_start_matches('+').parse().ok()?;
    (value.abs() <= max_abs).then_some(value)
}

fn accepts_coord_char(current: &str, ch: char) -> bool {
    if current.chars().count() >= MAX_COORD_LEN {
        return false;
    }
    match ch {
        '-' => current.is_empty(),
        '.' => !current.contains('.') && current.chars().any(|c| c.is_ascii_digit()),
        c => c.is_ascii_digit(),
    }
}

fn accepts_offset_char(current: &str, ch: char) -> bool {
    if current.chars().count() >= MAX_OFFSET_LEN {
        return false;
    }
    match ch {
        '-' | '+' => current.is_empty(),
        c => c.is_ascii_digit(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(field: DraftField, text: &str) -> ScheduleDraft {
        let mut d = ScheduleDraft::default();
        d.focus_field(field);
        text.chars().for_each(|c| {
            d.push_char(c);
        });
        d
    }

    #[test]
    fn coordinates_accept_sign_digits_and_one_separator() {
        let d = typed(DraftField::Latitude, "-4a1,00.8x2");
        assert_eq!(d.geo.latitude, "-41.0082");
        assert!(!typed(DraftField::Longitude, "1-2").geo.longitude.contains('-'));
    }

    #[test]
    fn offset_accepts_one_leading_sign_and_three_digits() {
        assert_eq!(typed(DraftField::Offset, "+30").geo.offset, "+30");
        assert_eq!(typed(DraftField::Offset, "-1234").geo.offset, "-123");
        assert_eq!(typed(DraftField::Offset, "5+5").geo.offset, "55");
    }

    #[test]
    fn location_parses_with_saved_fallback_and_rejects_out_of_range() {
        let saved = GeoPoint::from_degrees(41.008, 28.978);
        let mut d = ScheduleDraft::default();
        assert_eq!(d.parse_location(saved), saved);
        assert_eq!(d.parse_location(None), None);
        d.geo.latitude = "48.857".into();
        d.geo.longitude = "2.352".into();
        assert_eq!(d.parse_location(None), GeoPoint::from_degrees(48.857, 2.352));
        d.geo.latitude = "95".into();
        assert_eq!(d.parse_location(saved), None);
    }

    #[test]
    fn trigger_uses_offset_only_for_solar_kinds() {
        let mut d = ScheduleDraft::default();
        d.geo.offset = "-20".into();
        assert_eq!(d.trigger(180), Some(ScheduleTrigger::Fixed));
        d.geo.kind = TriggerKind::Sunset;
        assert_eq!(d.trigger(180), Some(ScheduleTrigger::Sunset { offset_min: -20 }));
        d.geo.offset = "+200".into();
        assert_eq!(d.trigger(180), None);
    }
}
