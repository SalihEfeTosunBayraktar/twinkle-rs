use std::time::Duration;

use tracing::warn;
use windows::Devices::Geolocation::Geolocator;
use windows::Foundation::TimeSpan;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use crate::model::GeoPoint;

// TimeSpan 100 ns birimindedir / TimeSpan counts 100 ns ticks
const TICKS_PER_SECOND: i64 = 10_000_000;
// Kabul edilen en eski konum önbelleği (sn) / Oldest cached position accepted (s)
const MAX_AGE_SECS: i64 = 600;

fn span(secs: i64) -> TimeSpan {
    TimeSpan { Duration: secs * TICKS_PER_SECOND }
}

// Windows konum hizmetinden tek seferlik konum ister; engelleyicidir, bu yüzden ayrı iş parçacığında çağrılır
// Asks the Windows location service once; blocking, so call it from a dedicated thread
pub fn detect_location(timeout: Duration) -> Option<GeoPoint> {
    // SAFETY: Initializes COM (MTA) for this short-lived thread; an "already initialized" result is fine.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let result = (|| {
        let locator = Geolocator::new()?;
        let wait = i64::try_from(timeout.as_secs()).unwrap_or(i64::MAX / TICKS_PER_SECOND);
        let position = locator.GetGeopositionAsyncWithAgeAndTimeout(span(MAX_AGE_SECS), span(wait))?.get()?;
        position.Coordinate()?.Point()?.Position()
    })();
    match result {
        Ok(p) => GeoPoint::from_degrees(p.Latitude, p.Longitude),
        Err(err) => {
            warn!(error = %err, "Windows location request failed (permission off or no provider)");
            None
        }
    }
}
