use std::time::Instant;

use crate::model::app_profile::edit_profiles;
use crate::model::{AppError, ProfileCommand};
use crate::service::BrightnessCoordinator;

// Ön plan uygulaması değişti; eşleşen profil uygulanır ya da önceki değerler geri yüklenir
// The foreground app changed; the matching profile is applied or the previous values are restored
pub fn execute_foreground(exe: &str, fullscreen: bool, coordinator: &mut BrightnessCoordinator) -> Result<(), AppError> {
    coordinator.apply_foreground(exe, fullscreen, Instant::now())
}

// Profil listesini düzenler, kalıcı kaydeder ve hâlihazırdaki ön plan uygulamasına göre yeniden değerlendirir
// Edits the profile list, persists it and re-evaluates it against the current foreground app
pub fn execute_profile(cmd: &ProfileCommand, coordinator: &mut BrightnessCoordinator) -> Result<(), AppError> {
    let mut next = coordinator.settings().clone();
    edit_profiles(&mut next.app_profiles, cmd, coordinator.config().app_profiles.max_profiles);
    if next != *coordinator.settings() {
        coordinator.update_settings(next)?;
    }
    coordinator.reevaluate_profiles(Instant::now())
}
