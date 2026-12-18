use std::time::Duration;

use crate::config::IdleConfig;
use crate::model::{IdleDimMode, IdleSettings};

const SECONDS_PER_MINUTE: u64 = 60;
const PERCENT: u32 = 100;

// Kullanıcı tercihleri + app.toml varsayılanlarından çözülmüş boşta karartma parametreleri
// Idle dimming parameters resolved from user preferences and app.toml defaults
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleParams {
    pub enabled: bool,
    pub threshold: Duration,
    pub mode: IdleDimMode,
    pub level: u8,
    pub ramp: Duration,
    pub dim_during_fullscreen: bool,
}

pub fn resolve(settings: &IdleSettings, cfg: &IdleConfig) -> IdleParams {
    let minutes = settings.minutes.unwrap_or(cfg.default_minutes).clamp(cfg.min_minutes, cfg.max_minutes);
    let ramp_secs = settings.ramp_secs.unwrap_or(cfg.default_ramp_secs).min(cfg.max_ramp_secs);
    IdleParams {
        enabled: settings.enabled,
        threshold: Duration::from_secs(u64::from(minutes) * SECONDS_PER_MINUTE),
        mode: settings.mode,
        level: settings.level.unwrap_or(cfg.default_level).clamp(cfg.min_level, 100),
        ramp: Duration::from_secs(u64::from(ramp_secs)),
        dim_during_fullscreen: settings.dim_during_fullscreen,
    }
}

// Yoklamanın vardığı karar / The decision of one poll
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleAction {
    Nothing,
    Dim,
    Restore,
}

// Durum makinesi: karartılmamış → (boşta ≥ eşik ve engel yok) → karartılmış → (girdi veya engel) → geri yükle
// State machine: not dimmed → (idle >= threshold and not blocked) → dimmed → (input or blocked) → restore
pub fn decide(dimmed: bool, idle: Option<Duration>, blocked: bool, p: &IdleParams) -> IdleAction {
    let idle_enough = p.enabled && idle.is_some_and(|i| i >= p.threshold);
    match (dimmed, idle_enough && !blocked) {
        (false, true) => IdleAction::Dim,
        (true, false) => IdleAction::Restore,
        _ => IdleAction::Nothing,
    }
}

// Bir monitörün karartılmış düzeyi; hiçbir zaman parlatmaz, `floor` altına inmez
// A monitor's dimmed level; never brightens and never goes below `floor`
pub fn dim_level(current: u8, mode: IdleDimMode, level: u8, floor: u8) -> u8 {
    let target = match mode {
        IdleDimMode::Percent => (u32::from(current) * u32::from(level) + PERCENT / 2) / PERCENT,
        IdleDimMode::Absolute => u32::from(level),
    };
    (target as u8).max(floor).min(current)
}
