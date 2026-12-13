use std::sync::Arc;

use chrono::{Local, Timelike};

use crate::model::ScheduleEntry;
use crate::ports::Clock;

// Saat/dakika dönüşümü için dakika sabiti / Minutes per hour for clock math
const MINUTES_PER_HOUR: u16 = 60;

// Yerel sistem saatini sağlayan gerçek Clock uygulaması
// Production Clock implementation backed by chrono::Local
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_hm(&self) -> (u8, u8) {
        let now = Local::now();
        (now.hour() as u8, now.minute() as u8)
    }
}

// Saat bazlı parlaklık kurallarını değerlendiren ve manuel ayarla çakışmayan zamanlayıcı
// Time-of-day scheduler that triggers once per slot transition without fighting manual overrides
pub struct TimeOfDayScheduler {
    clock: Arc<dyn Clock>,
    last_applied_entry_id: Option<String>,
    last_applied_minute: Option<u16>,
}

impl TimeOfDayScheduler {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            last_applied_entry_id: None,
            last_applied_minute: None,
        }
    }

    // Kullanıcı takvimi düzenlediğinde aktif kuralın yeniden uygulanmasını sağlar
    // Clears transition memory so edited schedules take effect on next evaluation
    pub fn reset(&mut self) {
        self.last_applied_entry_id = None;
        self.last_applied_minute = None;
    }

    // Şu anki saate karşılık gelen aktif kuralı bulur; yalnız yeni geçişte döndürür
    // Resolves active schedule entry for current time; returns Some only on a new slot transition
    pub fn evaluate(&mut self, schedules: &[ScheduleEntry]) -> Option<ScheduleEntry> {
        let (hour, minute) = self.clock.now_hm();
        let now_minutes = u16::from(hour) * MINUTES_PER_HOUR + u16::from(minute);
        let active = select_active_entry(schedules, now_minutes)?;
        let active_minute = active.minutes_since_midnight();

        let already_applied = self.last_applied_entry_id.as_deref() == Some(active.id.as_str())
            && self.last_applied_minute == Some(active_minute);
        if already_applied {
            return None;
        }

        self.last_applied_entry_id = Some(active.id.clone());
        self.last_applied_minute = Some(active_minute);
        Some(active.clone())
    }
}

// Günün şu ana kadar geçmiş en son kuralını, yoksa gece yarısı saran önceki gün son kuralını seçer
// Picks latest enabled entry <= now, or wraps around midnight to previous day's latest entry
fn select_active_entry(schedules: &[ScheduleEntry], now_minutes: u16) -> Option<&ScheduleEntry> {
    let mut valid_enabled = schedules
        .iter()
        .filter(|entry| entry.enabled && entry.is_valid_time())
        .peekable();
    valid_enabled.peek()?;

    let mut latest_past: Option<&ScheduleEntry> = None;
    let mut latest_overall: Option<&ScheduleEntry> = None;

    for entry in valid_enabled {
        let mins = entry.minutes_since_midnight();
        if latest_overall.is_none_or(|best| mins >= best.minutes_since_midnight()) {
            latest_overall = Some(entry);
        }
        if mins <= now_minutes && latest_past.is_none_or(|best| mins >= best.minutes_since_midnight())
        {
            latest_past = Some(entry);
        }
    }

    latest_past.or(latest_overall)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::model::BrightnessLevel;

    use super::*;

    struct MockClock(Mutex<(u8, u8)>);

    impl MockClock {
        fn new(hour: u8, minute: u8) -> Arc<Self> {
            Arc::new(Self(Mutex::new((hour, minute))))
        }

        fn set(&self, hour: u8, minute: u8) {
            *self.0.lock().unwrap() = (hour, minute);
        }
    }

    impl Clock for MockClock {
        fn now_hm(&self) -> (u8, u8) {
            *self.0.lock().unwrap()
        }
    }

    fn entry(id: &str, hour: u8, minute: u8, level: u8, enabled: bool) -> ScheduleEntry {
        ScheduleEntry {
            id: id.to_string(),
            hour,
            minute,
            brightness: BrightnessLevel::clamped(level, 0, 100),
            enabled,
        }
    }

    #[test]
    fn exact_match_and_between_slots_select_expected_entry() {
        let clock = MockClock::new(7, 0);
        let mut scheduler = TimeOfDayScheduler::new(clock.clone());
        let schedules = vec![
            entry("morning", 7, 0, 80, true),
            entry("evening", 21, 0, 30, true),
        ];

        assert_eq!(scheduler.evaluate(&schedules).unwrap().id, "morning");
        clock.set(14, 30);
        // Manuel ayarla çakışmamak için aynı dilimde tekrar tetiklenmemeli
        // Must not re-trigger within the same slot so manual adjustments stick
        assert!(scheduler.evaluate(&schedules).is_none());

        clock.set(21, 0);
        assert_eq!(scheduler.evaluate(&schedules).unwrap().id, "evening");
    }

    #[test]
    fn midnight_wrap_around_picks_previous_day_latest_entry() {
        let clock = MockClock::new(2, 15);
        let mut scheduler = TimeOfDayScheduler::new(clock);
        let schedules = vec![
            entry("morning", 7, 30, 85, true),
            entry("night", 22, 0, 20, true),
        ];

        let active = scheduler.evaluate(&schedules).unwrap();
        assert_eq!(active.id, "night");
        assert_eq!(active.brightness.value(), 20);
    }

    #[test]
    fn disabled_entries_are_ignored_and_reset_re_enables_firing() {
        let clock = MockClock::new(22, 30);
        let mut scheduler = TimeOfDayScheduler::new(clock);
        let schedules = vec![
            entry("morning", 8, 0, 80, true),
            entry("night", 22, 0, 20, false),
        ];

        assert_eq!(scheduler.evaluate(&schedules).unwrap().id, "morning");
        assert!(scheduler.evaluate(&schedules).is_none());

        scheduler.reset();
        assert_eq!(scheduler.evaluate(&schedules).unwrap().id, "morning");
    }
}
