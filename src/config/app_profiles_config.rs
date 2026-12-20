use serde::Deserialize;

// Uygulama profili sınırları ve geçiş süresi (app.toml [app_profiles])
// App profile limits and the transition time (app.toml [app_profiles])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AppProfilesConfig {
    pub max_profiles: usize,
    // Profile girerken/çıkarken yumuşak geçiş (ms), 0 = anında / Smooth ramp on enter and leave (ms), 0 = instant
    pub ramp_ms: u64,
    // Yeni kuralın ön ayar yokken varsayılan parlaklığı (%) / Default brightness (%) of a new rule when there is no preset
    pub default_brightness: u8,
    // Kural kartındaki uygulama simgesi (DIP) / App icon on a rule card (DIPs)
    pub icon_size: f32,
}

impl Default for AppProfilesConfig {
    fn default() -> Self {
        Self { max_profiles: 24, ramp_ms: 400, default_brightness: 30, icon_size: 24.0 }
    }
}

impl AppProfilesConfig {
    pub fn is_valid(&self) -> bool {
        self.max_profiles > 0 && self.default_brightness <= 100 && self.icon_size > 0.0
    }
}
