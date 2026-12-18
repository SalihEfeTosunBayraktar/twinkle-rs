use serde::{Deserialize, Serialize};

// Karartma düzeyinin anlamı / How the dim level is interpreted
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdleDimMode {
    // Mevcut parlaklığın yüzdesi / Percent of the current brightness
    #[default]
    Percent,
    // Mutlak parlaklık yüzdesi (daha parlak olan monitör bu değere iner) / Absolute brightness percent
    Absolute,
}

// Boşta karartma tercihleri; None = config/app.toml varsayılanı
// Idle dimming preferences; None means the config/app.toml default
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdleSettings {
    pub enabled: bool,
    pub minutes: Option<u16>,
    pub mode: IdleDimMode,
    pub level: Option<u8>,
    pub ramp_secs: Option<u16>,
    // Tam ekran/sunum sırasında da karart / Dim even during fullscreen or presentations
    pub dim_during_fullscreen: bool,
}
