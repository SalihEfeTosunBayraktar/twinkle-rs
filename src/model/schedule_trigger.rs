use serde::{Deserialize, Serialize};

// Koordinatlar 1/1000 derece tamsayı olarak saklanır (Eq türetilebilsin, JSON kararlı kalsın); ~110 m hassasiyet
// Coordinates are stored as integer thousandths of a degree (keeps Eq and stable JSON); ~110 m precision
const MDEG_PER_DEG: f64 = 1000.0;
const MAX_LATITUDE_MDEG: i32 = 90_000;
const MAX_LONGITUDE_MDEG: i32 = 180_000;

// Kullanıcının konumu (güneş hesabı için) / User location used for the offline solar calculation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat_mdeg: i32,
    pub lon_mdeg: i32,
}

impl GeoPoint {
    // Derece cinsinden doğrular; aralık dışı veya sonsuz değerleri reddeder
    // Validates degrees; rejects out-of-range or non-finite values
    pub fn from_degrees(lat: f64, lon: f64) -> Option<Self> {
        if !lat.is_finite() || !lon.is_finite() {
            return None;
        }
        let lat_mdeg = (lat * MDEG_PER_DEG).round() as i32;
        let lon_mdeg = (lon * MDEG_PER_DEG).round() as i32;
        let valid = lat_mdeg.abs() <= MAX_LATITUDE_MDEG && lon_mdeg.abs() <= MAX_LONGITUDE_MDEG;
        valid.then_some(Self { lat_mdeg, lon_mdeg })
    }

    pub fn latitude(&self) -> f64 {
        f64::from(self.lat_mdeg) / MDEG_PER_DEG
    }

    pub fn longitude(&self) -> f64 {
        f64::from(self.lon_mdeg) / MDEG_PER_DEG
    }
}

// Kuralın tetikleyicisi: sabit saat veya gün doğumu/batımı ± dakika
// Entry trigger: fixed clock time or sunrise/sunset plus or minus minutes
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScheduleTrigger {
    #[default]
    Fixed,
    Sunrise { offset_min: i16 },
    Sunset { offset_min: i16 },
}

impl ScheduleTrigger {
    pub fn is_solar(&self) -> bool {
        !matches!(self, ScheduleTrigger::Fixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geo_point_roundtrips_degrees_and_rejects_out_of_range() {
        let p = GeoPoint::from_degrees(41.0082, 28.9784).unwrap();
        assert_eq!((p.lat_mdeg, p.lon_mdeg), (41_008, 28_978));
        assert!((p.latitude() - 41.008).abs() < 1e-9);
        assert!(GeoPoint::from_degrees(90.5, 0.0).is_none());
        assert!(GeoPoint::from_degrees(0.0, -180.5).is_none());
        assert!(GeoPoint::from_degrees(f64::NAN, 0.0).is_none());
    }

    #[test]
    fn trigger_serializes_with_a_kind_tag_and_defaults_to_fixed() {
        let json = serde_json::to_string(&ScheduleTrigger::Sunset { offset_min: -20 }).unwrap();
        assert_eq!(json, r#"{"kind":"sunset","offset_min":-20}"#);
        let back: ScheduleTrigger = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ScheduleTrigger::Sunset { offset_min: -20 });
        assert_eq!(ScheduleTrigger::default(), ScheduleTrigger::Fixed);
    }
}
