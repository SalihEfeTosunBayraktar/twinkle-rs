use std::sync::Arc;

use chrono::{Duration, Local, NaiveDate, Timelike};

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

    fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }
}

// Saat bazlı parlaklık kurallarını değerlendiren ve manuel ayarla çakışmayan zamanlayıcı
// Time-of-day scheduler that triggers once per slot transition without fighting manual overrides
pub struct TimeOfDayScheduler {
    clock: Arc<dyn Clock>,
    last_applied: Option<AppliedSlot>,
}

// Uygulanmış dilimin kimliği: kural, dakika ve dilimin başladığı yerel tarih
// Identity of an applied slot: entry id, minute, and the local date the slot started
#[derive(Debug, Clone, PartialEq, Eq)]
struct AppliedSlot {
    id: String,
    minute: u16,
    date: NaiveDate,
}

impl TimeOfDayScheduler {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            last_applied: None,
        }
    }

    // Kullanıcı takvimi düzenlediğinde aktif kuralın yeniden uygulanmasını sağlar
    // Clears transition memory so edited schedules take effect on next evaluation
    pub fn reset(&mut self) {
        self.last_applied = None;
    }

    // Şu anki saate karşılık gelen aktif kuralı bulur; yalnız henüz uygulanmamış dilim için döndürür
    // Resolves the active entry; returns Some only for a slot not yet marked applied (never commits)
    pub fn evaluate(&self, schedules: &[ScheduleEntry]) -> Option<ScheduleEntry> {
        let (active, slot) = self.current_slot(schedules)?;
        (self.last_applied.as_ref() != Some(&slot)).then(|| active.clone())
    }

    // Uygulama başarıyla bittikten sonra çağrılır; başarısız yazımlar sonraki yoklamada yeniden denenir
    // Call only after a successful write so failed applies retry on the next poll
    pub fn mark_applied(&mut self, schedules: &[ScheduleEntry]) {
        if let Some((_, slot)) = self.current_slot(schedules) {
            self.last_applied = Some(slot);
        }
    }

    // Aktif kuralı ve dilimin başladığı tarihi hesaplar; gece yarısı saran dilim dünün tarihini taşır
    // Computes the active entry and slot start date; a midnight-wrapped slot belongs to yesterday
    fn current_slot<'a>(&self, schedules: &'a [ScheduleEntry]) -> Option<(&'a ScheduleEntry, AppliedSlot)> {
        let (hour, minute) = self.clock.now_hm();
        let now_minutes = u16::from(hour) * MINUTES_PER_HOUR + u16::from(minute);
        let active = select_active_entry(schedules, now_minutes)?;
        let slot_minute = active.minutes_since_midnight();
        let today = self.clock.today();
        let date = if slot_minute > now_minutes {
            today - Duration::days(1)
        } else {
            today
        };
        Some((active, AppliedSlot { id: active.id.clone(), minute: slot_minute, date }))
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
