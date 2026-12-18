use chrono::NaiveDate;

use super::solar::{sun_day, SunDay};

const ISTANBUL: (f64, f64) = (41.0082, 28.9784);
// Istanbul değerleri UTC+3 içindir (2016'dan beri kalıcı) ve USNO Almanac algoritmasıyla çapraz doğrulanmıştır
// Istanbul values are for UTC+3 (permanent since 2016), cross-checked with the USNO Almanac algorithm
const TOLERANCE_MIN: i32 = 3;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn hm(h: i32, m: i32) -> i32 {
    h * 60 + m
}

// Bilinen yayımlanmış gün doğumu/batımı değerleriyle ±3 dk içinde karşılaştırır
// Compares with published sunrise/sunset values within +-3 minutes
fn assert_times(date: NaiveDate, (lat, lon): (f64, f64), tz_min: i32, rise: i32, set: i32) {
    let SunDay::Times { sunrise_min, sunset_min } = sun_day(date, lat, lon, tz_min) else {
        panic!("expected sunrise and sunset on {date} at {lat},{lon}");
    };
    let (sr, ss) = (i32::from(sunrise_min), i32::from(sunset_min));
    assert!((sr - rise).abs() <= TOLERANCE_MIN, "{date} sunrise {sr} vs {rise}");
    assert!((ss - set).abs() <= TOLERANCE_MIN, "{date} sunset {ss} vs {set}");
}

#[test]
fn istanbul_summer_solstice_matches_published_times() {
    assert_times(day(2026, 6, 21), ISTANBUL, 180, hm(5, 32), hm(20, 40));
}

#[test]
fn istanbul_winter_solstice_matches_published_times() {
    assert_times(day(2026, 12, 21), ISTANBUL, 180, hm(8, 25), hm(17, 39));
}

#[test]
fn london_summer_new_york_equinox_and_sydney_winter_match() {
    assert_times(day(2026, 6, 21), (51.5074, -0.1278), 60, hm(4, 43), hm(21, 21));
    assert_times(day(2026, 3, 20), (40.7128, -74.0060), -240, hm(7, 0), hm(19, 10));
    assert_times(day(2026, 6, 21), (-33.8688, 151.2093), 600, hm(7, 0), hm(16, 54));
}

#[test]
fn polar_day_and_night_are_reported_instead_of_times() {
    let tromso = (69.6492, 18.9553);
    assert_eq!(sun_day(day(2026, 6, 21), tromso.0, tromso.1, 120), SunDay::PolarDay);
    assert_eq!(sun_day(day(2026, 12, 21), tromso.0, tromso.1, 60), SunDay::PolarNight);
}

#[test]
fn sunrise_is_always_before_sunset_across_a_year_in_istanbul() {
    let mut date = day(2026, 1, 1);
    while date < day(2027, 1, 1) {
        let SunDay::Times { sunrise_min, sunset_min } = sun_day(date, ISTANBUL.0, ISTANBUL.1, 180) else {
            panic!("Istanbul always has a sunrise: {date}");
        };
        assert!(sunrise_min < sunset_min, "{date}");
        date = date.succ_opt().unwrap();
    }
}
