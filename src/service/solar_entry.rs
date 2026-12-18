use chrono::NaiveDate;

use crate::model::{GeoPoint, ScheduleEntry, ScheduleTrigger};
use crate::service::solar::{sun_day, SunDay};

const MINUTES_PER_DAY: i32 = 1440;

// Bir kuralın bugünkü tetik anı / When an entry fires today
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryTime {
    // Gece yarısından itibaren dakika / Minutes since midnight
    At(u16),
    // Güneş kuralı ama konum yok / Solar entry without a location
    NoLocation,
    // Bugün gün doğumu/batımı yok (kutup günü veya gecesi) / No sunrise or sunset today (polar day or night)
    NoSun,
}

// Sabit saat ya da güneş saatine kaydırma uygulanmış dakika; kutup durumunda NoSun döner
// Fixed time or sun time plus offset; polar day/night yields NoSun
pub fn resolve_entry(entry: &ScheduleEntry, location: Option<GeoPoint>, date: NaiveDate, utc_offset_min: i32) -> EntryTime {
    let (is_sunrise, offset) = match entry.trigger {
        ScheduleTrigger::Fixed => return EntryTime::At(entry.minutes_since_midnight()),
        ScheduleTrigger::Sunrise { offset_min } => (true, offset_min),
        ScheduleTrigger::Sunset { offset_min } => (false, offset_min),
    };
    let Some(point) = location else { return EntryTime::NoLocation };
    match sun_day(date, point.latitude(), point.longitude(), utc_offset_min) {
        SunDay::Times { sunrise_min, sunset_min } => {
            let base = i32::from(if is_sunrise { sunrise_min } else { sunset_min });
            EntryTime::At((base + i32::from(offset)).rem_euclid(MINUTES_PER_DAY) as u16)
        }
        SunDay::PolarDay | SunDay::PolarNight => EntryTime::NoSun,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BrightnessLevel;

    fn entry(trigger: ScheduleTrigger) -> ScheduleEntry {
        ScheduleEntry { id: "e".into(), hour: 9, minute: 5, brightness: BrightnessLevel::clamped(50, 0, 100), enabled: true, trigger }
    }

    fn date(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    #[test]
    fn fixed_entry_ignores_location_and_date() {
        assert_eq!(resolve_entry(&entry(ScheduleTrigger::Fixed), None, date(6, 21), 180), EntryTime::At(545));
    }

    #[test]
    fn solar_entry_applies_the_offset_to_the_sun_time() {
        let istanbul = GeoPoint::from_degrees(41.0082, 28.9784);
        let sunrise = resolve_entry(&entry(ScheduleTrigger::Sunrise { offset_min: 0 }), istanbul, date(6, 21), 180);
        let later = resolve_entry(&entry(ScheduleTrigger::Sunrise { offset_min: 45 }), istanbul, date(6, 21), 180);
        let (EntryTime::At(a), EntryTime::At(b)) = (sunrise, later) else { panic!("expected times") };
        assert_eq!(b, a + 45);
        let before = resolve_entry(&entry(ScheduleTrigger::Sunset { offset_min: -30 }), istanbul, date(6, 21), 180);
        let sunset = resolve_entry(&entry(ScheduleTrigger::Sunset { offset_min: 0 }), istanbul, date(6, 21), 180);
        let (EntryTime::At(s), EntryTime::At(sb)) = (sunset, before) else { panic!("expected times") };
        assert_eq!(sb, s - 30);
    }

    #[test]
    fn solar_entry_without_location_or_in_polar_night_is_skipped() {
        let sunrise = entry(ScheduleTrigger::Sunrise { offset_min: 0 });
        assert_eq!(resolve_entry(&sunrise, None, date(6, 21), 180), EntryTime::NoLocation);
        let tromso = GeoPoint::from_degrees(69.6492, 18.9553);
        assert_eq!(resolve_entry(&sunrise, tromso, date(12, 21), 60), EntryTime::NoSun);
    }
}
