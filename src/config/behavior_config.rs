use serde::Deserialize;

// Parlaklık geçişleri (app.toml [transitions]): süreler dk/ms, sınırlar kullanıcı girişi içindir
// Brightness transitions (app.toml [transitions]): durations in min/ms, bounds apply to user input
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TransitionConfig {
    pub default_ramp_minutes: u16,
    pub max_ramp_minutes: u16,
    // Geçiş adım aralığı; yalnız değer değiştiyse yazılır / Ramp step interval; a write happens only when the value changed
    pub ramp_step_ms: u64,
    // Geçiş süresi bittikten sonra son değeri yazmak için ek deneme sayısı / Extra attempts to write the final value after the ramp ended
    pub final_retry_max: u8,
    pub max_solar_offset_min: i16,
    // Windows konum isteği için en uzun bekleme (sn) / Longest wait for a Windows location request (s)
    pub locate_timeout_secs: u64,
}

impl Default for TransitionConfig {
    fn default() -> Self {
        Self { default_ramp_minutes: 15, max_ramp_minutes: 60, ramp_step_ms: 1000, final_retry_max: 5, max_solar_offset_min: 180, locate_timeout_secs: 10 }
    }
}

// Boşta karartma (app.toml [idle]): kullanıcı seçmediyse varsayılanlar, sınırlar ve yoklama aralıkları
// Idle dimming (app.toml [idle]): defaults when the user has not chosen, bounds and poll intervals
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct IdleConfig {
    pub default_minutes: u16,
    pub min_minutes: u16,
    pub max_minutes: u16,
    pub default_level: u8,
    pub min_level: u8,
    pub default_ramp_secs: u16,
    pub max_ramp_secs: u16,
    // Karartma yokken ucuz yoklama (sn), karartılmışken hızlı yoklama (ms) / Cheap poll when not dimmed (s), fast poll while dimmed (ms)
    pub poll_secs: u64,
    pub dimmed_poll_ms: u64,
}

impl Default for IdleConfig {
    fn default() -> Self {
        Self {
            default_minutes: 5, min_minutes: 1, max_minutes: 60, default_level: 40, min_level: 5,
            default_ramp_secs: 20, max_ramp_secs: 120, poll_secs: 5, dimmed_poll_ms: 250,
        }
    }
}

impl TransitionConfig {
    pub fn is_valid(&self) -> bool {
        self.ramp_step_ms > 0 && self.default_ramp_minutes <= self.max_ramp_minutes && self.max_solar_offset_min > 0
    }
}

impl IdleConfig {
    pub fn is_valid(&self) -> bool {
        self.poll_secs > 0
            && self.dimmed_poll_ms > 0
            && self.min_minutes >= 1
            && (self.min_minutes..=self.max_minutes).contains(&self.default_minutes)
            && (self.min_level..=100).contains(&self.default_level)
            && self.default_ramp_secs <= self.max_ramp_secs
    }
}
