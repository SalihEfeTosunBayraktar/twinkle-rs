use serde::Deserialize;

// Kabuk/tepsi davranış ayarları / Shell and tray behavior settings (app.toml [shell])
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub tray_retry_initial_ms: u64,
    pub tray_retry_max_ms: u64,
    pub flyout_toggle_guard_ms: u64,
    pub offline_reprobe_secs: u64,
    pub worker_join_timeout_ms: u64,
    pub paint_retry_max: u32,
    pub wheel_refresh_idle_ms: u64,
}

// Eski app.toml geçersiz kılmalarıyla uyumluluk için varsayılanlar (embedded app.toml ile aynı)
// Fallbacks keep older on-disk app.toml overrides loadable (mirrors the embedded app.toml)
impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            tray_retry_initial_ms: 1000,
            tray_retry_max_ms: 30000,
            flyout_toggle_guard_ms: 200,
            offline_reprobe_secs: 30,
            worker_join_timeout_ms: 3000,
            paint_retry_max: 3,
            wheel_refresh_idle_ms: 2000,
        }
    }
}
