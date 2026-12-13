pub mod autostart;
pub mod brightness_coordinator;
pub mod scheduler;
pub mod settings_store;

#[cfg(test)]
mod coordinator_tests;
#[cfg(test)]
pub(crate) mod test_mocks;

pub use autostart::WindowsAutostartGateway;
pub use brightness_coordinator::BrightnessCoordinator;
pub use scheduler::{SystemClock, TimeOfDayScheduler};
pub use settings_store::FileSettingsRepository;
