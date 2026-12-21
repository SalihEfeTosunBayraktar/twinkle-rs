// Yayın derlemelerinde konsol penceresini gizler, hata ayıklamada günlükleri gösterir
// Hides console window in release builds while keeping logs visible in debug builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tracing::error;
use tracing_subscriber::EnvFilter;

use rusty_twinkles::config::ConfigBundle;
use rusty_twinkles::fatal_log::log_fatal;
use rusty_twinkles::ui::{run_app, run_probe};

const PROBE_FLAG: &str = "--probe";

fn main() {
    init_tracing();

    let bundle = match ConfigBundle::load_default_paths() {
        Ok(b) => b,
        Err(err) => {
            error!(error = %err, "failed to load application configuration");
            log_fatal(&format!("failed to load application configuration: {err}"));
            std::process::exit(1);
        }
    };

    let probe_mode = std::env::args().any(|arg| arg == PROBE_FLAG);
    let result = if probe_mode {
        run_probe(&bundle)
    } else {
        run_app(bundle)
    };

    if let Err(err) = result {
        error!(error = %err, "application terminated with error");
        log_fatal(&format!("application terminated with error: {err}"));
        std::process::exit(1);
    }
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}
