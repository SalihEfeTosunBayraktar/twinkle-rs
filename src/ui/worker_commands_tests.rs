use std::sync::mpsc;

use crate::model::{BrightnessLevel, MonitorId, WindowBounds};
use crate::ui::state::UiCommand;
use crate::ui::worker_commands::drain_and_coalesce;
use crate::ui::worker_tests::{spawn_test_worker, wait_until};

fn drain(cmds: Vec<UiCommand>) -> Vec<UiCommand> {
    let mut iter = cmds.into_iter();
    let first = iter.next().expect("at least one command");
    let (tx, rx) = mpsc::channel();
    for cmd in iter {
        tx.send(cmd).unwrap();
    }
    drain_and_coalesce(first, &rx)
}

#[test]
fn drain_and_coalesce_sums_step_all_and_drops_zero_net_delta() {
    // 10 ardışık tekerlek adımı tek bir StepAll(50) komutunda birleşmeli
    // 10 rapid wheel notches must coalesce into one single StepAll(50) write
    let burst = vec![UiCommand::StepAll(5); 10];
    let out = drain(burst);
    assert_eq!(out.len(), 1);
    assert!(matches!(out[0], UiCommand::StepAll(50)));

    // Birbirini iptal eden adımlar donanıma hiç yazılmamalı / Cancelling steps emit nothing
    let cancelled = drain(vec![UiCommand::StepAll(5), UiCommand::StepAll(-5)]);
    assert!(cancelled.is_empty());

    // Araya başka komut girerse sıra korunarak ayrı birleştirme yapılır
    // Interleaved non-step commands preserve strict execution order
    let mixed = drain(vec![
        UiCommand::StepAll(5),
        UiCommand::StepAll(5),
        UiCommand::ToggleLinked(false),
        UiCommand::StepAll(-5),
        UiCommand::StepAll(-5),
    ]);
    assert_eq!(mixed.len(), 3);
    assert!(matches!(mixed[0], UiCommand::StepAll(10)));
    assert!(matches!(mixed[1], UiCommand::ToggleLinked(false)));
    assert!(matches!(mixed[2], UiCommand::StepAll(-10)));
}

#[test]
fn drain_and_coalesce_sums_step_individual_per_monitor() {
    let m1 = MonitorId::new("BOE0B9E").unwrap();
    let m2 = MonitorId::new("H25T7").unwrap();

    let out = drain(vec![
        UiCommand::StepMonitorIndividual { id: m1.clone(), delta: 5 },
        UiCommand::StepMonitorIndividual { id: m2.clone(), delta: -5 },
        UiCommand::StepMonitorIndividual { id: m1.clone(), delta: 5 },
        UiCommand::StepMonitorIndividual { id: m2.clone(), delta: 5 },
        UiCommand::StepMonitorIndividual { id: m1.clone(), delta: 5 },
    ]);
    // m2 toplamı 0 olduğundan elenir; m1 tek yazım (+15) olarak kalır
    // m2 cancels to 0 and is dropped; m1 collapses into a single +15 write
    assert_eq!(out.len(), 1);
    assert!(matches!(
        &out[0],
        UiCommand::StepMonitorIndividual { id, delta: 15 } if id == &m1
    ));
}

#[test]
fn drain_and_coalesce_sums_step_brightness_and_preserves_slider_order() {
    let m1 = MonitorId::new("BOE0B9E").unwrap();
    let m2 = MonitorId::new("H25T7").unwrap();

    let step_b = drain(vec![
        UiCommand::StepBrightness { id: m1.clone(), delta: -5 },
        UiCommand::StepBrightness { id: m1.clone(), delta: -5 },
        UiCommand::StepBrightness { id: m2.clone(), delta: 5 },
    ]);
    assert_eq!(step_b.len(), 2);
    assert!(matches!(&step_b[0], UiCommand::StepBrightness { id, delta: -10 } if id == &m1));
    assert!(matches!(&step_b[1], UiCommand::StepBrightness { id, delta: 5 } if id == &m2));

    // SetBrightness ardından StepBrightness sırası korunmalıdır / Slider write precedes step
    let ordered = drain(vec![
        UiCommand::SetBrightness { id: m1.clone(), level: BrightnessLevel::clamped(50, 0, 100) },
        UiCommand::StepBrightness { id: m1.clone(), delta: 5 },
    ]);
    assert_eq!(ordered.len(), 2);
    assert!(matches!(ordered[0], UiCommand::SetBrightness { .. }));
    assert!(matches!(ordered[1], UiCommand::StepBrightness { delta: 5, .. }));
}

#[test]
fn settings_window_bounds_are_persisted_through_the_worker_client() {
    let mut worker = spawn_test_worker("BOE0B9E", 60);
    let client = worker.client();
    let bounds = WindowBounds { x: 120, y: 80, width: 1000, height: 720, maximized: true };
    client.send(UiCommand::SaveSettingsWindowBounds(bounds));
    wait_until(|| client.snapshot().settings.settings_window == Some(bounds));
    worker.shutdown();
}
