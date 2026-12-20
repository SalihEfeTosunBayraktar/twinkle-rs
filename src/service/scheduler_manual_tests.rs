use std::time::Instant;

use crate::model::{BrightnessLevel, MonitorId, PresetCommand, ScheduleTrigger};
use crate::service::scheduler_ramp_tests::{entry, level, setup, Clk};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::state::{SettingChange, UiCommand};
use crate::ui::worker_commands::execute_command;

// Kullanıcının durumu: 02:00 dilimi (5%) uygulanmış, sonra "Gün Işığı" ön ayarı (28%) uygulanmış
// The user's case: the 02:00 slot (5%) is applied, then the "daylight" preset (28%) is applied
fn preset_applied_over_the_slot() -> (BrightnessCoordinator, TimeOfDayScheduler) {
    let schedules = vec![entry("zero", 0, 0, 20, ScheduleTrigger::Fixed), entry("two", 2, 0, 5, ScheduleTrigger::Fixed)];
    let (mut coord, _backend) = setup(schedules, None);
    let mut scheduler = TimeOfDayScheduler::new(Clk::at(2, 30, (2026, 12, 21)));
    let id = MonitorId::new("M1").unwrap();
    coord.set_monitor_brightness(&id, BrightnessLevel::clamped(28, 0, 100)).unwrap();
    let create = PresetCommand::Create { id: "p".into(), name: "Day".into(), icon: "sun".into(), color: "amber".into() };
    execute_command(UiCommand::Preset(create), &mut coord, &mut scheduler).unwrap();
    coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap();
    assert_eq!(level(&coord), 5, "the due slot lands first");
    execute_command(UiCommand::Preset(PresetCommand::Apply("p".into())), &mut coord, &mut scheduler).unwrap();
    assert_eq!(level(&coord), 28, "the preset is written");
    (coord, scheduler)
}

#[test]
fn schedule_edits_that_keep_the_active_slot_do_not_undo_the_preset() {
    let (mut coord, mut scheduler) = preset_applied_over_the_slot();
    let later = entry("eight", 8, 0, 35, ScheduleTrigger::Fixed);
    execute_command(UiCommand::AddSchedule(later), &mut coord, &mut scheduler).unwrap();
    execute_command(UiCommand::Setting(SettingChange::RampMinutes(3)), &mut coord, &mut scheduler).unwrap();
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_none());
    assert_eq!(level(&coord), 28, "adding a future entry or changing the ramp must not re-apply 02:00");
}

#[test]
fn edits_that_change_the_active_slot_still_apply() {
    let (mut coord, mut scheduler) = preset_applied_over_the_slot();
    let mut next = coord.settings().clone();
    next.schedules[1].brightness = BrightnessLevel::clamped(12, 0, 100);
    coord.update_settings(next).unwrap();
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_some());
    assert_eq!(level(&coord), 12, "a new level for the active entry is applied");
    execute_command(UiCommand::RemoveSchedule("two".into()), &mut coord, &mut scheduler).unwrap();
    assert!(coord.apply_due_schedule_at(&mut scheduler, Instant::now()).unwrap().is_some());
    assert_eq!(level(&coord), 20, "removing the active entry falls back to the previous one");
}
