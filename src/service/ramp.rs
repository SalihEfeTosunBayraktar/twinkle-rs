use std::time::{Duration, Instant};

use crate::model::MonitorId;

// Bir monitörün başlangıç/hedef parlaklığı ve en son yazılan değeri
// One monitor's start/target brightness and the last value written to it
#[derive(Debug, Clone)]
pub struct RampLeg {
    pub id: MonitorId,
    pub from: u8,
    pub to: u8,
    written: u8,
}

// Doğrusal parlaklık geçişi; saat dışarıdan verildiği için deterministik test edilir
// Linear brightness ramp; the clock is passed in so it stays deterministic under test
#[derive(Debug, Clone)]
pub struct Ramp {
    started: Instant,
    duration: Duration,
    legs: Vec<RampLeg>,
    retries_left: u8,
}

// Geçişin `elapsed` anındaki değeri; süre sıfırsa doğrudan hedef
// Ramp value at `elapsed`; a zero duration jumps to the target
pub fn lerp_level(from: u8, to: u8, elapsed: Duration, duration: Duration) -> u8 {
    if duration.is_zero() || elapsed >= duration {
        return to;
    }
    let t = elapsed.as_secs_f64() / duration.as_secs_f64();
    let value = f64::from(from) + (f64::from(to) - f64::from(from)) * t;
    value.round().clamp(0.0, 255.0) as u8
}

impl Ramp {
    // legs: (monitör, başlangıç, hedef); final_retry_max süre bitince son yazım denemesi sayısıdır
    // legs: (monitor, from, to); final_retry_max bounds the extra attempts at the final write
    pub fn new(started: Instant, duration: Duration, legs: Vec<(MonitorId, u8, u8)>, final_retry_max: u8) -> Self {
        let legs = legs.into_iter().map(|(id, from, to)| RampLeg { id, from, to, written: from }).collect();
        Self { started, duration, legs, retries_left: final_retry_max }
    }

    // Şu an yazılması gereken (değeri değişmiş) monitörler / Monitors whose value changed and must be written now
    pub fn due(&self, now: Instant) -> Vec<(MonitorId, u8)> {
        let elapsed = now.saturating_duration_since(self.started);
        let wanted = |leg: &RampLeg| lerp_level(leg.from, leg.to, elapsed, self.duration);
        self.legs.iter().filter(|l| wanted(l) != l.written).map(|l| (l.id.clone(), wanted(l))).collect()
    }

    // Başarılı yazımı kaydeder; başarısız yazım kaydedilmezse sonraki turda yeniden denenir
    // Records a successful write; an unrecorded failure is retried on the next tick
    pub fn confirm(&mut self, id: &MonitorId, value: u8) {
        if let Some(leg) = self.legs.iter_mut().find(|l| &l.id == id) {
            leg.written = value;
        }
    }

    // Kaybolan monitörü geçişten çıkarır / Drops a monitor that disappeared mid-ramp
    pub fn drop_leg(&mut self, id: &MonitorId) {
        self.legs.retain(|l| &l.id != id);
    }

    // Süre doldu ve her hedef yazıldıysa (veya son deneme hakkı bittiyse) geçiş biter
    // The ramp ends once its time is up and every target is written (or final retries ran out)
    pub fn is_finished(&mut self, now: Instant) -> bool {
        if now.saturating_duration_since(self.started) < self.duration {
            return false;
        }
        if self.legs.iter().all(|l| l.written == l.to) {
            return true;
        }
        self.retries_left = self.retries_left.saturating_sub(1);
        self.retries_left == 0
    }

    // Geçişin varacağı değerler (kesilirse geri yüklenecek hedefler) / Values the ramp is heading to
    pub fn targets(&self) -> Vec<(MonitorId, u8)> {
        self.legs.iter().map(|l| (l.id.clone(), l.to)).collect()
    }
}
