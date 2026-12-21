use std::thread;
use std::time::Duration;

use crate::backend::geolocation::detect_location;
use crate::ui::state::{SettingChange, UiCommand};
use crate::ui::worker::WorkerClient;

// Komutu işçiye iletir; konum algılama engelleyici olduğundan ayrı iş parçacığında çalışır ve sonucu kaydeder
// Forwards a command to the worker; location detection blocks, so it runs on its own thread and saves the result
pub fn forward(client: &WorkerClient, cmd: UiCommand, timeout: Duration) {
    if !matches!(cmd, UiCommand::DetectLocation) {
        client.send(cmd);
        return;
    }
    let client = client.clone();
    let spawned = thread::Builder::new().name("rustytwinkles-locate".to_string()).spawn(move || {
        if let Some(point) = detect_location(timeout) {
            client.send(UiCommand::Setting(SettingChange::Location(Some(point))));
        }
    });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "could not start the location thread");
    }
}
