use crate::model::{AppError, BrightnessLevel, MonitorId};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::UiCommand;
pub use crate::ui::worker_coalesce::drain_and_coalesce;

pub fn execute_command(
    cmd: UiCommand,
    coordinator: &mut BrightnessCoordinator,
    scheduler: &mut TimeOfDayScheduler,
) -> Result<(), AppError> {
    match cmd {
        UiCommand::Refresh => coordinator.refresh_monitors().map(|_| ()),
        UiCommand::SetBrightness { id, level } => coordinator.set_monitor_brightness(&id, level),
        UiCommand::SetContrast { id, level } => coordinator.set_monitor_contrast(&id, level),
        UiCommand::StepBrightness { id, delta } => step_monitor(coordinator, &id, delta),
        UiCommand::StepAll(delta) => coordinator.step_all(delta),
        UiCommand::StepMonitorIndividual { id, delta } => {
            coordinator.step_monitor_individual(&id, delta)
        }
        UiCommand::ToggleLinked(linked) => coordinator.toggle_linked(linked),
        UiCommand::SetAutostart(enabled) => coordinator.set_autostart(enabled),
        UiCommand::SetTheme(theme) => update_settings(coordinator, |s| s.theme = theme),
        UiCommand::SetLanguage(lang) => update_settings(coordinator, |s| s.language = lang),
        UiCommand::AddSchedule(entry) => {
            let max = coordinator.config().ui.max_schedules;
            mutate_schedules(coordinator, |list| {
                if list.len() < max {
                    list.push(entry);
                }
            })
        }
        UiCommand::UpdateSchedule(entry) => mutate_schedules(coordinator, |list| {
            if let Some(slot) = list.iter_mut().find(|s| s.id == entry.id) {
                *slot = entry;
            }
        }),
        UiCommand::ToggleSchedule(id) => mutate_schedules(coordinator, |list| {
            if let Some(item) = list.iter_mut().find(|s| s.id == id) {
                item.enabled = !item.enabled;
            }
        }),
        UiCommand::RemoveSchedule(id) => {
            mutate_schedules(coordinator, |list| list.retain(|s| s.id != id))
        }
        UiCommand::SaveSettingsWindowBounds(bounds) => {
            update_settings(coordinator, |s| s.settings_window = Some(bounds))
        }
        UiCommand::Foreground { exe, fullscreen } => crate::ui::worker_profiles::execute_foreground(&exe, fullscreen, coordinator),
        UiCommand::Profile(cmd) => crate::ui::worker_profiles::execute_profile(&cmd, coordinator),
        UiCommand::Preset(cmd) => crate::ui::worker_presets::execute_preset(cmd, coordinator),
        UiCommand::Setting(change) => crate::ui::worker_settings::execute_setting(change, coordinator, scheduler),
        UiCommand::DetectLocation | UiCommand::Shutdown => Ok(()),
    }
}

fn update_settings(
    coordinator: &mut BrightnessCoordinator,
    f: impl FnOnce(&mut crate::model::UserSettings),
) -> Result<(), AppError> {
    let mut next = coordinator.settings().clone();
    f(&mut next);
    coordinator.update_settings(next)
}

fn mutate_schedules(
    coordinator: &mut BrightnessCoordinator,
    f: impl FnOnce(&mut Vec<crate::model::ScheduleEntry>),
) -> Result<(), AppError> {
    // Geçmiş silinmez: etkin dilimi değiştirmeyen düzenleme elle/ön ayar parlaklığını ezmemeli
    // Memory is kept: an edit that leaves the active slot unchanged must not overwrite manual/preset brightness
    update_settings(coordinator, |s| f(&mut s.schedules))
}

fn step_monitor(
    coordinator: &mut BrightnessCoordinator,
    id: &MonitorId,
    delta: i16,
) -> Result<(), AppError> {
    if coordinator.settings().linked {
        return coordinator.step_all(delta);
    }
    let min = coordinator.config().brightness.min_brightness;
    let max = coordinator.config().brightness.max_brightness;
    let current = coordinator
        .monitors()
        .iter()
        .find(|m| &m.id == id)
        .map(|m| m.brightness)
        .unwrap_or_else(|| BrightnessLevel::clamped(50, min, max));
    coordinator.set_monitor_brightness(id, current.apply_delta(delta, min, max))
}
