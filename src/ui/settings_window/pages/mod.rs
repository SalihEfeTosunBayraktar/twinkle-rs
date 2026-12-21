pub mod app_profiles;
mod app_profiles_target;
mod collapse;
mod general;
mod idle_dimming;
#[cfg(test)]
mod idle_tests;
mod presets;
mod presets_edit;
mod presets_levels;
mod schedule;
mod schedule_actions;
mod schedule_cards;
mod schedule_edit;
#[cfg(test)]
mod schedule_edit_tests;
#[cfg(test)]
mod schedule_tests;

use crate::ui::settings_window::page::SettingsPage;

// Kayıtlı kategori sayfaları (gezinme sırası); yeni sayfa için modül + bir satır ekleyin
// Registered category pages in navigation order; add a page with one module + one line here
static PAGES: [&dyn SettingsPage; 5] = [
    &general::GeneralPage,
    &schedule::SchedulePage,
    &presets::PresetsPage,
    &app_profiles::AppProfilesPage,
    &idle_dimming::IdleDimmingPage,
];

pub fn registry() -> &'static [&'static dyn SettingsPage] {
    &PAGES
}
