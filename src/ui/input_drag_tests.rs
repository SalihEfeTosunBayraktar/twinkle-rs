// Sürükleme dizileri hiçbir zaman istenmemiş bir 0 yazmamalı (Q41)
// Drag sequences must never write a 0 the user did not drag to (Q41)
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use crate::config::AppConfig;
use crate::model::{BrightnessLevel, Language, MonitorId, MonitorStatus, Preset, PresetLevel, ThemeMode, UserSettings};
use crate::service::test_mocks::{monitor, monitor_with_contrast, test_config, MockAutostart, MockBackend, MockClock, MockSettingsRepo};
use crate::service::{BrightnessCoordinator, TimeOfDayScheduler};
use crate::ui::input::{handle_capture_lost, handle_left_down, handle_left_up, handle_mouse_move, InputCtx};
use crate::ui::input_strip::StripPress;
use crate::ui::layout::{compute_layout, FlyoutLayout};
use crate::ui::layout_strip_attach::attach_strip;
use crate::ui::state::{UiInteraction, UiSnapshot};
use crate::ui::worker::{UiNotifier, WorkerHandle};
use crate::ui::worker_tests::wait_until;

const BOE: &str = "BOE0B9E";
const H25: &str = "H25T7";

type Writes = Vec<(MonitorId, u8)>;

struct NoNotify;
impl UiNotifier for NoNotify {
    fn notify(&self) {}
}

// Kullanıcının kayıtlı ön ayarı gibi: her şey 0 / Like the user's stored preset: everything at 0
fn zero_preset() -> Preset {
    let level = |c| PresetLevel { brightness: BrightnessLevel::clamped(0, 0, 100), contrast: c };
    let mut levels = BTreeMap::new();
    levels.insert(MonitorId::new(BOE).unwrap(), level(None));
    levels.insert(MonitorId::new(H25).unwrap(), level(Some(BrightnessLevel::clamped(0, 0, 100))));
    Preset { id: "p0".into(), name: "Zero".into(), icon: "sun".into(), color: "amber".into(), levels }
}

struct Rig {
    cfg: AppConfig,
    backend: Arc<MockBackend>,
    worker: WorkerHandle,
    snap: UiSnapshot,
    layout: FlyoutLayout,
}

impl Rig {
    // H25T7 kontrast paneli açık, şeritte tek ön ayar / H25T7 contrast panel expanded, one preset in the strip
    fn new() -> Self {
        let cfg = test_config();
        let backend = MockBackend::new(vec![monitor(BOE, 5, MonitorStatus::Online), monitor_with_contrast(H25, 5, Some(46), MonitorStatus::Online)]);
        let mut settings = UserSettings::with_defaults(ThemeMode::System, Language::En);
        settings.presets = vec![zero_preset()];
        let coordinator = BrightnessCoordinator::new(backend.clone(), MockSettingsRepo::new(settings), MockAutostart::new(), cfg.clone()).unwrap();
        let worker = WorkerHandle::spawn(coordinator, TimeOfDayScheduler::new(MockClock::new(12, 0)), None, Arc::new(NoNotify)).unwrap();
        wait_until(|| worker.snapshot().monitors.len() == 2);
        let snap = worker.snapshot();
        let expanded: HashSet<_> = [MonitorId::new(H25).unwrap()].into();
        let mut layout = compute_layout(&cfg.ui, &snap, &expanded);
        attach_strip(&mut layout, &cfg.ui, &cfg.presets, 1, 0.0);
        Self { cfg, backend, worker, snap, layout }
    }

    fn ctx(&self) -> InputCtx<'_> {
        InputCtx { layout: &self.layout, snapshot: &self.snap, app: &self.cfg, worker: &self.worker }
    }

    // Kaydırıcı izi üzerindeki yüzde noktası / Point at a percentage of a slider track
    fn brightness_at(&self, pct: f32) -> (f32, f32) {
        let row = &self.layout.monitor_rows[1];
        (row.slider_track.left + row.slider_track.width() * pct / 100.0, (row.slider_hit.top + row.slider_hit.bottom) * 0.5)
    }

    fn contrast_at(&self, pct: f32) -> (f32, f32) {
        let sub = self.layout.monitor_rows[1].contrast.as_ref().unwrap();
        (sub.slider_track.left + sub.slider_track.width() * pct / 100.0, (sub.slider_hit.top + sub.slider_hit.bottom) * 0.5)
    }

    // İşçiyi durdurur; sıradaki tüm komutlar yazılmış olur / Stops the worker so every queued command is written
    fn finish(mut self) -> (Writes, Writes) {
        self.worker.shutdown();
        (self.backend.writes(), self.backend.contrast_writes())
    }
}

fn values(writes: &[(MonitorId, u8)], id: &str) -> Vec<u8> {
    writes.iter().filter(|(m, _)| m.as_str() == id).map(|(_, v)| *v).collect()
}

#[test]
fn hover_after_a_lost_button_up_never_writes() {
    let rig = Rig::new();
    let mut i = UiInteraction::default();
    let (x, y) = rig.brightness_at(50.0);
    handle_left_down(x, y, &rig.ctx(), &mut i);
    let (x30, _) = rig.brightness_at(30.0);
    handle_mouse_move(x30, y, true, &rig.ctx(), &mut i);
    // WM_LBUTTONUP kayboldu; düğme bırakılmış hâlde imleç panelin sol kenarından çıkıyor
    // WM_LBUTTONUP was lost; the released pointer leaves over the flyout's left padding
    handle_mouse_move(2.0, y, false, &rig.ctx(), &mut i);
    assert!(i.dragging_monitor.is_none(), "a move without the button down must end the drag");
    let (b, _) = rig.finish();
    assert_eq!(values(&b, H25).last(), Some(&30), "brightness writes: {b:?}");
    assert!(!values(&b, H25).contains(&0));
}

#[test]
fn capture_loss_ends_the_contrast_drag() {
    let rig = Rig::new();
    let mut i = UiInteraction::default();
    let (x, y) = rig.contrast_at(25.0);
    handle_left_down(x, y, &rig.ctx(), &mut i);
    handle_capture_lost(&mut i);
    handle_mouse_move(2.0, y, true, &rig.ctx(), &mut i);
    let (_, c) = rig.finish();
    assert_eq!(values(&c, H25), vec![25], "contrast writes: {c:?}");
}

#[test]
fn a_new_press_drops_a_stale_slider_drag() {
    let rig = Rig::new();
    let mut i = UiInteraction { dragging_monitor: Some(MonitorId::new(BOE).unwrap()), ..Default::default() };
    let (x, y) = rig.contrast_at(40.0);
    handle_left_down(x, y, &rig.ctx(), &mut i);
    handle_mouse_move(rig.contrast_at(20.0).0, y, true, &rig.ctx(), &mut i);
    handle_left_up(&rig.ctx(), &mut i);
    let (b, c) = rig.finish();
    assert!(values(&b, BOE).is_empty(), "the internal panel must not follow a contrast drag: {b:?}");
    assert_eq!(values(&c, H25).last(), Some(&20));
}

#[test]
fn a_stale_strip_press_never_applies_its_preset_on_a_slider_release() {
    let rig = Rig::new();
    let (x, y) = rig.brightness_at(60.0);
    // Önceki şerit basışı (düğme bırakılmadan panel gizlendi) asılı kaldı
    // An earlier strip press is left hanging (the flyout hid before the button came up)
    let stale = StripPress { start_x: x, start_scroll: 0.0, tile: Some(0), moved: false };
    let mut i = UiInteraction { strip_press: Some(stale), ..Default::default() };
    handle_left_down(x, y, &rig.ctx(), &mut i);
    handle_mouse_move(x + 1.0, y, true, &rig.ctx(), &mut i);
    handle_left_up(&rig.ctx(), &mut i);
    let (b, c) = rig.finish();
    assert!(!values(&b, H25).contains(&0) && !values(&b, BOE).contains(&0), "brightness writes: {b:?}");
    assert!(c.is_empty(), "contrast writes: {c:?}");
    assert!(values(&b, H25).last().is_some_and(|v| *v >= 60), "the slider must follow: {b:?}");
}
