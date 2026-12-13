use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::AppError;

// Yüzde ölçeğinin protokol üst ve alt sınırları / Protocol percentage invariants
pub const PERCENT_MIN: u8 = 0;
pub const PERCENT_MAX: u8 = 100;

// Monitörleri yeniden bağlantı ve uyku sonrası kararlı eşleştirmek için kimlik
// Stable monitor identifier to survive hotplug and sleep/wake cycles
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MonitorId(String);

impl MonitorId {
    pub fn new(raw: impl Into<String>) -> Result<Self, AppError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::DisplayDiscovery(
                "monitor id cannot be empty".to_string(),
            ));
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MonitorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// Parlaklık kontrol protokolü; dahili paneller WMI, hariciler DDC/CI kullanır
// Brightness control backend; internal panels use WMI, externals use DDC/CI
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonitorBackend {
    Wmi,
    DdcCi,
}

// Geçici DDC/CI kesintilerini arayüzde görünür kılmak için durum izleme
// Connection status to surface transient DDC/CI dropouts in the UI
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonitorStatus {
    Online,
    Recovering,
    Offline,
}

// Geçersiz parlaklık değerlerinin donanım çağrılarına ulaşmasını engelleyen tür
// Validated brightness newtype preventing out-of-range hardware writes
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct BrightnessLevel(u8);

impl BrightnessLevel {
    pub fn new(value: u8, min: u8, max: u8) -> Result<Self, AppError> {
        if value < min || value > max || max > PERCENT_MAX {
            return Err(AppError::InvalidBrightness { value, min, max });
        }
        Ok(Self(value))
    }

    pub fn clamped(value: u8, min: u8, max: u8) -> Self {
        let upper = max.min(PERCENT_MAX);
        let lower = min.min(upper);
        Self(value.clamp(lower, upper))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    // Bağlı modda kaydırma farkını taşma olmadan uygular
    // Applies relative delta in linked mode without integer overflow
    pub fn apply_delta(self, delta: i16, min: u8, max: u8) -> Self {
        let upper = i16::from(max.min(PERCENT_MAX));
        let lower = i16::from(min.min(max.min(PERCENT_MAX)));
        let next = (i16::from(self.0) + delta).clamp(lower, upper) as u8;
        Self(next)
    }
}

impl TryFrom<u8> for BrightnessLevel {
    type Error = AppError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value, PERCENT_MIN, PERCENT_MAX)
    }
}

impl From<BrightnessLevel> for u8 {
    fn from(level: BrightnessLevel) -> Self {
        level.0
    }
}

// Keşfedilen tek bir monitörün anlık alan modeli / Snapshot domain model for a discovered monitor
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: MonitorId,
    pub name: String,
    pub backend: MonitorBackend,
    pub status: MonitorStatus,
    pub brightness: BrightnessLevel,
    // Harici DDC/CI monitörlerde desteklenen kontrast değeri; dahili panellerde None
    // Supported contrast level on external DDC/CI monitors; None on internal panels
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contrast: Option<BrightnessLevel>,
    pub is_internal: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_rejects_out_of_range_values() {
        assert!(BrightnessLevel::new(101, 0, 100).is_err());
        assert!(BrightnessLevel::new(4, 5, 95).is_err());
        assert!(BrightnessLevel::try_from(150).is_err());
    }

    #[test]
    fn brightness_clamps_within_configured_bounds() {
        assert_eq!(BrightnessLevel::clamped(120, 10, 90).value(), 90);
        assert_eq!(BrightnessLevel::clamped(0, 10, 90).value(), 10);
        assert_eq!(BrightnessLevel::clamped(55, 10, 90).value(), 55);
    }

    #[test]
    fn brightness_delta_clamps_without_underflow_or_overflow() {
        let base = BrightnessLevel::clamped(50, 0, 100);
        assert_eq!(base.apply_delta(80, 0, 100).value(), 100);
        assert_eq!(base.apply_delta(-80, 0, 100).value(), 0);
        assert_eq!(base.apply_delta(-15, 0, 100).value(), 35);
    }

    #[test]
    fn monitor_id_rejects_blank_strings() {
        assert!(MonitorId::new("   ").is_err());
        assert_eq!(MonitorId::new(" BOE0B9E ").unwrap().as_str(), "BOE0B9E");
    }
}
