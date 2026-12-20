pub mod autostart;
mod autostart_command;
pub mod brightness_coordinator;
mod coordinator_overrides;
mod coordinator_presets;
mod coordinator_profiles;
mod coordinator_ramp;
mod coordinator_settings;
mod coordinator_stepping;
pub mod idle_dimmer;
pub mod idle_logic;
pub mod override_stack;
pub mod ramp;
pub mod scheduler;
pub mod settings_store;
pub mod solar;
pub mod solar_entry;

#[cfg(test)]
mod coordinator_presets_tests;
#[cfg(test)]
mod coordinator_profiles_tests;
#[cfg(test)]
mod coordinator_startup_tests;
#[cfg(test)]
mod coordinator_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod ramp_tests;
#[cfg(test)]
mod scheduler_ramp_tests;
#[cfg(test)]
mod scheduler_master_tests;
#[cfg(test)]
mod scheduler_manual_tests;
#[cfg(test)]
mod scheduler_tests;
#[cfg(test)]
mod solar_tests;
#[cfg(test)]
mod settings_store_tests;
#[cfg(test)]
pub(crate) mod test_mocks;
#[cfg(test)]
mod test_mocks_ports;

pub use autostart::WindowsAutostartGateway;
pub use brightness_coordinator::BrightnessCoordinator;
pub use idle_dimmer::IdleDimmer;
pub use scheduler::{SystemClock, TimeOfDayScheduler};
pub use settings_store::FileSettingsRepository;
