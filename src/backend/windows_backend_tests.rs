use super::*;
use crate::config::AppConfig;

const EMBEDDED_APP_TOML: &str = include_str!("../../config/app.toml");

// Salt okunur canlı donanım doğrulama testi (parlaklığı değiştirmez)
// Read-only live hardware probe test (does not modify display brightness)
#[test]
#[ignore = "live Windows hardware smoke test; run with -- --ignored --nocapture"]
fn live_hardware_probe_discovers_monitors_read_only() {
    let cfg = AppConfig::from_toml_str(EMBEDDED_APP_TOML).expect("valid embedded app.toml");
    let backend = WindowsDisplayBackend::new(cfg.timing);
    let monitors = backend
        .discover_monitors()
        .expect("discover_monitors should succeed on Windows host");

    println!("Discovered {} monitor(s):", monitors.len());
    for mon in &monitors {
        let live_read = backend
            .get_brightness(&mon.id)
            .expect("read-only get_brightness should succeed");
        println!(
            "  - id={} | name={} | backend={:?} | internal={} | discovered={}% | live_read={}%",
            mon.id,
            mon.name,
            mon.backend,
            mon.is_internal,
            mon.brightness.value(),
            live_read.value()
        );
    }
    assert!(
        !monitors.is_empty(),
        "expected at least one active monitor on host"
    );
}
