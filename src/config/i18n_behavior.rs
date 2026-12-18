use serde::Deserialize;

// Zamanlama sayfasının konum, geçiş ve güneş metinleri / Schedule page strings for location, transitions and sun entries
#[derive(Debug, Clone, Deserialize)]
pub struct SchedulePageStrings {
    pub master_title: String,
    pub master_description: String,
    pub section_location: String,
    pub latitude_title: String,
    pub latitude_description: String,
    pub longitude_title: String,
    pub longitude_description: String,
    pub location_title: String,
    pub location_saved: String,
    pub location_none: String,
    pub location_save: String,
    pub location_detect: String,
    pub location_detect_description: String,
    pub section_transition: String,
    pub ramp_title: String,
    pub ramp_description: String,
    pub ramp_instant: String,
    pub trigger_title: String,
    pub trigger_description: String,
    pub trigger_fixed: String,
    pub trigger_sunrise: String,
    pub trigger_sunset: String,
    pub add_solar_description: String,
    pub sunrise_name: String,
    pub sunset_name: String,
    pub minutes_short: String,
    pub entry_today: String,
    pub entry_no_location: String,
    pub entry_no_sun: String,
}

// Boşta karartma sayfası metinleri; {n} yer tutucusu değerle değişir / Idle dimming page strings; {n} is replaced by the value
#[derive(Debug, Clone, Deserialize)]
pub struct IdlePageStrings {
    pub enable_title: String,
    pub enable_description: String,
    pub minutes_title: String,
    pub minutes_description: String,
    pub mode_title: String,
    pub mode_description: String,
    pub mode_percent: String,
    pub mode_absolute: String,
    pub level_title: String,
    pub level_percent_description: String,
    pub level_absolute_description: String,
    pub ramp_title: String,
    pub ramp_description: String,
    pub ramp_instant: String,
    pub fullscreen_title: String,
    pub fullscreen_description: String,
}
