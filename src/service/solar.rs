use chrono::NaiveDate;

// NOAA güneş hesabı sabitleri / NOAA solar calculator constants
const MINUTES_PER_DAY: f64 = 1440.0;
const NOON_MINUTES: f64 = 720.0;
const JD_AT_CE_DAY_ONE: f64 = 1_721_424.5;
const JD_J2000: f64 = 2_451_545.0;
const DAYS_PER_CENTURY: f64 = 36_525.0;
// Güneşin görünür yarıçapı + kırılma payı olan zirve açısı / Zenith including solar radius and refraction
const SUNRISE_ZENITH_DEG: f64 = 90.833;
const MINUTES_PER_DEGREE: f64 = 4.0;

// Bir gün için güneş durumu; dakikalar yerel gece yarısından itibarendir
// Sun state for one day; minutes count from local midnight
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SunDay {
    Times { sunrise_min: u16, sunset_min: u16 },
    // Güneş hiç batmaz / The sun never sets
    PolarDay,
    // Güneş hiç doğmaz / The sun never rises
    PolarNight,
}

// Çevrimdışı NOAA algoritması; enlem kuzey +, boylam doğu +, utc_offset_min yerel UTC farkıdır
// Offline NOAA algorithm; latitude north +, longitude east +, utc_offset_min is the local UTC offset
pub fn sun_day(date: NaiveDate, lat_deg: f64, lon_deg: f64, utc_offset_min: i32) -> SunDay {
    let offset = f64::from(utc_offset_min);
    let jd = f64::from(date_ce_days(date)) + JD_AT_CE_DAY_ONE + (NOON_MINUTES - offset) / MINUTES_PER_DAY;
    let jc = (jd - JD_J2000) / DAYS_PER_CENTURY;
    let (decl, eq_time) = declination_and_equation_of_time(jc);
    let lat = lat_deg.to_radians();
    let cos_ha = SUNRISE_ZENITH_DEG.to_radians().cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
    if cos_ha > 1.0 {
        return SunDay::PolarNight;
    }
    if cos_ha < -1.0 {
        return SunDay::PolarDay;
    }
    let half_day_min = cos_ha.acos().to_degrees() * MINUTES_PER_DEGREE;
    let noon = NOON_MINUTES - MINUTES_PER_DEGREE * lon_deg - eq_time + offset;
    SunDay::Times { sunrise_min: wrap_day(noon - half_day_min), sunset_min: wrap_day(noon + half_day_min) }
}

fn date_ce_days(date: NaiveDate) -> i32 {
    chrono::Datelike::num_days_from_ce(&date)
}

fn wrap_day(minutes: f64) -> u16 {
    minutes.round().rem_euclid(MINUTES_PER_DAY) as u16
}

// Güneş sapması (rad) ve zaman denklemi (dk) / Solar declination (rad) and equation of time (min)
fn declination_and_equation_of_time(jc: f64) -> (f64, f64) {
    let l0 = (280.46646 + jc * (36000.76983 + jc * 0.0003032)).rem_euclid(360.0).to_radians();
    let m = (357.52911 + jc * (35999.05029 - 0.0001537 * jc)).to_radians();
    let ecc = 0.016708634 - jc * (0.000042037 + 0.0000001267 * jc);
    let center = m.sin() * (1.914602 - jc * (0.004817 + 0.000014 * jc))
        + (2.0 * m).sin() * (0.019993 - 0.000101 * jc)
        + (3.0 * m).sin() * 0.000289;
    let omega = (125.04 - 1934.136 * jc).to_radians();
    let apparent_long = (l0.to_degrees() + center - 0.00569 - 0.00478 * omega.sin()).to_radians();
    let mean_obliq = 23.0 + (26.0 + (21.448 - jc * (46.815 + jc * (0.00059 - jc * 0.001813))) / 60.0) / 60.0;
    let obliq = (mean_obliq + 0.00256 * omega.cos()).to_radians();
    let decl = (obliq.sin() * apparent_long.sin()).asin();
    let y = (obliq / 2.0).tan().powi(2);
    let eq = y * (2.0 * l0).sin() - 2.0 * ecc * m.sin() + 4.0 * ecc * y * m.sin() * (2.0 * l0).cos()
        - 0.5 * y * y * (4.0 * l0).sin()
        - 1.25 * ecc * ecc * (2.0 * m).sin();
    (decl, eq.to_degrees() * MINUTES_PER_DEGREE)
}
