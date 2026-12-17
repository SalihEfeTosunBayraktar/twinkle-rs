pub mod autostart;
mod autostart_command;
pub mod brightness_coordinator;
mod coordinator_settings;
mod coordinator_stepping;
pub mod scheduler;
pub mod settings_store;

#[cfg(test)]
mod coordinator_startup_tests;
#[cfg(test)]
mod coordinator_tests;
#[cfg(test)]
mod scheduler_tests;
#[cfg(test)]
mod settings_store_tests;
#[cfg(test)]
pub(crate) mod test_mocks;
#[cfg(test)]
mod test_mocks_ports;

pub use autostart::WindowsAutostartGateway;
pub use brightness_coordinator::BrightnessCoordinator;
pub use scheduler::{SystemClock, TimeOfDayScheduler};
pub use settings_store::FileSettingsRepository;
