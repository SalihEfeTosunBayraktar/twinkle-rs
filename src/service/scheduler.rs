use std::sync::Arc;

use chrono::{Duration, Local, NaiveDate, Timelike};

use std::time::Duration as StdDuration;

use crate::model::{GeoPoint, ScheduleEntry};
use crate::ports::Clock;
use crate::service::solar_entry::{resolve_entry, EntryTime};

// Saat/dakika dönüşümü için dakika sabiti / Minutes per hour for clock math
const MINUTES_PER_HOUR: u16 = 60;
const MINUTES_IN_DAY: u16 = 1440;
const SECONDS_PER_MINUTE: u64 = 60;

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
    // Güneş kuralları için konum; koordinatör her uygulamada eşitler / Location for solar entries; the coordinator syncs it on every apply
    location: Option<GeoPoint>,
}

// Uygulanmış dilimin kimliği: kural, dakika, dilimin başladığı yerel tarih ve parlaklık; düzenleme yalnız bunlardan birini değiştirirse yeniden uygulanır
// Identity of an applied slot: entry id, minute, local start date and level; an edit re-applies only when one of them changes
#[derive(Debug, Clone, PartialEq, Eq)]
struct AppliedSlot {
    id: String,
    minute: u16,
    date: NaiveDate,
    brightness: u8,
}

impl TimeOfDayScheduler {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            last_applied: None,
            location: None,
        }
    }

    // Konum güneş saatlerini değiştirir; dilim dakikası değişirse evaluate onu yeni dilim olarak görür
    // A location moves sun times; when the slot minute changes, evaluate sees it as a new slot
    pub fn set_location(&mut self, location: Option<GeoPoint>) {
        self.location = location;
    }

    // Aktif dilimin başlangıcından bu yana geçen süre (dakika duyarlığı); geçişin kalan süresini hesaplamak içindir
    // Time since the active slot started (minute resolution); used to size the remaining ramp
    pub fn slot_age(&self, schedules: &[ScheduleEntry]) -> Option<StdDuration> {
        let (_, slot) = self.current_slot(schedules)?;
        let (hour, minute) = self.clock.now_hm();
        let now_minutes = u16::from(hour) * MINUTES_PER_HOUR + u16::from(minute);
        let age = if slot.minute > now_minutes { now_minutes + MINUTES_IN_DAY - slot.minute } else { now_minutes - slot.minute };
        Some(StdDuration::from_secs(u64::from(age) * SECONDS_PER_MINUTE))
    }

    // Geçmişi temizler; etkin dilim aynı olsa da yeniden uygulanır (ana anahtar açılınca)
    // Clears transition memory so even an unchanged slot is re-applied (master switch turned on)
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
        let today = self.clock.today();
        let tz = self.clock.utc_offset_min();
        let resolved = resolve_enabled(schedules, self.location, today, tz);
        let (active, slot_minute) = select_active_entry(&resolved, now_minutes)?;
        let date = if slot_minute > now_minutes {
            today - Duration::days(1)
        } else {
            today
        };
        Some((active, AppliedSlot { id: active.id.clone(), minute: slot_minute, date, brightness: active.brightness.value() }))
    }
}

// Etkin ve geçerli kuralları bugünkü tetik dakikalarıyla çözer; konumsuz/kutup güneş kuralları atlanır
// Resolves enabled, valid entries to today's trigger minutes; solar entries without location or sun are skipped
fn resolve_enabled(
    schedules: &[ScheduleEntry],
    location: Option<GeoPoint>,
    today: NaiveDate,
    utc_offset_min: i32,
) -> Vec<(&ScheduleEntry, u16)> {
    let valid = schedules.iter().filter(|entry| entry.enabled && entry.is_valid_time());
    valid
        .filter_map(|entry| match resolve_entry(entry, location, today, utc_offset_min) {
            EntryTime::At(minute) => Some((entry, minute)),
            EntryTime::NoLocation | EntryTime::NoSun => None,
        })
        .collect()
}

// Günün şu ana kadar geçmiş en son kuralını, yoksa gece yarısı saran önceki gün son kuralını seçer
// Picks latest entry <= now, or wraps around midnight to previous day's latest entry
fn select_active_entry<'a>(resolved: &[(&'a ScheduleEntry, u16)], now_minutes: u16) -> Option<(&'a ScheduleEntry, u16)> {
    let latest = |items: Vec<(&'a ScheduleEntry, u16)>| items.into_iter().reduce(|best, cur| if cur.1 >= best.1 { cur } else { best });
    latest(resolved.iter().copied().filter(|(_, minute)| *minute <= now_minutes).collect()).or_else(|| latest(resolved.to_vec()))
}
