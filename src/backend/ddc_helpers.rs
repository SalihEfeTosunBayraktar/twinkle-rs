use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crate::model::PERCENT_MAX;

// Üstel geri çekilme için üstel kaydırma üst sınırı (taşmayı engeller)
// Shift cap for exponential backoff to prevent u64 overflow on high retry counts
const MAX_BACKOFF_SHIFT: u32 = 16;

// Donanım [min..=max] ham parlaklık değerini 0..=100 yüzdeye ölçekler
// Scales a hardware raw brightness reading in [min..=max] into 0..=100 percent
pub fn scale_range_to_percent(current: u32, min: u32, max: u32) -> u8 {
    if max <= min {
        return current.min(u32::from(PERCENT_MAX)) as u8;
    }
    let clamped = current.clamp(min, max);
    let span = u64::from(max - min);
    let offset = u64::from(clamped - min);
    let rounded = (offset * u64::from(PERCENT_MAX) + span / 2) / span;
    rounded.min(u64::from(PERCENT_MAX)) as u8
}

// 0..=100 yüzde değerini donanımın [min..=max] ham aralığına ölçekler
// Scales a 0..=100 percentage into the hardware's [min..=max] raw value range
pub fn scale_percent_to_range(percent: u8, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let clamped = u64::from(percent.min(PERCENT_MAX));
    let span = u64::from(max - min);
    let scaled = (clamped * span + u64::from(PERCENT_MAX) / 2) / u64::from(PERCENT_MAX);
    min + (scaled as u32).min(max - min)
}

// Deneme indisine göre üstel bekleme süresini (ms) hesaplar
// Computes exponential backoff delay in milliseconds for a zero-based retry index
pub fn compute_backoff_delay_ms(base_ms: u64, attempt_index: u32) -> u64 {
    let shift = attempt_index.min(MAX_BACKOFF_SHIFT);
    base_ms.saturating_mul(1u64 << shift)
}

// Geçici I2C/DDC hatalarında üstel geri çekilmeyle işlemi yeniden dener
// Retries a fallible DDC/CI operation with exponential backoff between failures
pub fn retry_with_backoff<T, E, F>(
    max_attempts: u32,
    base_delay_ms: u64,
    mut operation: F,
) -> Result<T, E>
where
    F: FnMut(u32) -> Result<T, E>,
{
    let attempts = max_attempts.max(1);
    let mut last_err = None;

    for attempt in 0..attempts {
        match operation(attempt) {
            Ok(value) => return Ok(value),
            Err(err) => {
                last_err = Some(err);
                if attempt + 1 < attempts {
                    let delay_ms = compute_backoff_delay_ms(base_delay_ms, attempt);
                    if delay_ms > 0 {
                        thread::sleep(Duration::from_millis(delay_ms));
                    }
                }
            }
        }
    }

    // SAFETY: attempts >= 1 guarantees last_err was populated when loop exits without Ok.
    Err(last_err.expect("retry loop must capture final error"))
}

// Monitör başına DDC/CI I2C hattının aşırı yüklenmesini önleyen hız sınırlayıcı
// Per-monitor rate limiter preventing rapid DDC/CI writes from flooding the I2C bus
#[derive(Debug)]
pub struct MonitorRateLimiter {
    min_interval: Duration,
    last_access: Mutex<HashMap<String, Instant>>,
}

impl MonitorRateLimiter {
    pub fn new(min_interval_ms: u64) -> Self {
        Self {
            min_interval: Duration::from_millis(min_interval_ms),
            last_access: Mutex::new(HashMap::new()),
        }
    }

    // Aynı monitöre çok hızlı ardışık erişim varsa kalan süreyi bekler
    // Sleeps for the remaining cooldown if the same monitor was accessed too recently
    pub fn wait_turn(&self, monitor_key: &str) {
        if self.min_interval.is_zero() {
            return;
        }
        let sleep_for = self.compute_wait_duration(monitor_key);
        if !sleep_for.is_zero() {
            thread::sleep(sleep_for);
        }
        if let Ok(mut guard) = self.last_access.lock() {
            guard.insert(monitor_key.to_string(), Instant::now());
        }
    }

    fn compute_wait_duration(&self, monitor_key: &str) -> Duration {
        let Ok(guard) = self.last_access.lock() else {
            return Duration::ZERO;
        };
        let Some(&previous) = guard.get(monitor_key) else {
            return Duration::ZERO;
        };
        let elapsed = previous.elapsed();
        self.min_interval.saturating_sub(elapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vcp_scaling_round_trips_standard_and_custom_ranges() {
        assert_eq!(scale_range_to_percent(0, 0, 100), 0);
        assert_eq!(scale_range_to_percent(50, 0, 100), 50);
        assert_eq!(scale_range_to_percent(100, 0, 100), 100);

        assert_eq!(scale_range_to_percent(128, 0, 255), 50);
        assert_eq!(scale_percent_to_range(50, 0, 255), 128);
        assert_eq!(scale_percent_to_range(100, 10, 90), 90);
        assert_eq!(scale_percent_to_range(0, 10, 90), 10);
        assert_eq!(scale_range_to_percent(50, 10, 90), 50);
    }

    #[test]
    fn vcp_scaling_handles_degenerate_zero_span() {
        assert_eq!(scale_range_to_percent(42, 0, 0), 42);
        assert_eq!(scale_range_to_percent(200, 50, 50), 100);
        assert_eq!(scale_percent_to_range(75, 10, 10), 10);
    }

    #[test]
    fn backoff_doubles_and_caps_without_overflow() {
        assert_eq!(compute_backoff_delay_ms(100, 0), 100);
        assert_eq!(compute_backoff_delay_ms(100, 1), 200);
        assert_eq!(compute_backoff_delay_ms(100, 2), 400);
        assert_eq!(compute_backoff_delay_ms(u64::MAX, 20), u64::MAX);
    }

    #[test]
    fn retry_succeeds_after_transient_failures() {
        let mut calls = 0u32;
        let result: Result<&str, &str> = retry_with_backoff(3, 0, |attempt| {
            calls += 1;
            if attempt < 2 {
                Err("transient i2c nack")
            } else {
                Ok("ok")
            }
        });
        assert_eq!(result, Ok("ok"));
        assert_eq!(calls, 3);
    }

    #[test]
    fn retry_returns_last_error_when_exhausted() {
        let mut calls = 0u32;
        let result: Result<(), u32> = retry_with_backoff(3, 0, |attempt| {
            calls += 1;
            Err(attempt)
        });
        assert_eq!(result, Err(2));
        assert_eq!(calls, 3);
    }
}
