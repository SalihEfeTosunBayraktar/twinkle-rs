use std::collections::BTreeMap;
use std::path::Path;

use crate::config::{ConfigBundle, ThemePalette};
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, Preset, PresetLevel, ThemeMode, UserSettings,
};
use crate::ui::d2d_helpers::{to_d2d_color, TextFormats};
use crate::ui::layout::compute_layout;
use crate::ui::layout_strip_attach::attach_strip;
use crate::ui::renderer::{draw_frame, PaletteBrushes, RenderCtx};
use crate::ui::state::{HitTarget, UiInteraction, UiSnapshot};
use crate::ui::test_render::{render_offscreen, write_png};

const MONITORS: [(&str, u8); 2] = [("BOE0B9E (Internal)", 70), ("H25T7", 55)];
pub(super) const NAMES: [&str; 9] = ["Day", "Night", "Movie", "Reading", "Gaming", "Presentation", "Focus", "Evening", "Cinema"];
const ICONS: [&str; 9] = ["sun", "moon", "film", "book", "gamepad", "tv", "target", "sunrise", "headphones"];
const COLORS: [&str; 9] = ["amber", "indigo", "rose", "sage", "teal", "sky", "lavender", "coral", "slate"];

fn id(name: &str) -> MonitorId {
    MonitorId::new(name).unwrap()
}

// Güncel değerler "Day" ön ayarıyla aynıdır; yani şeritte etkin görünen o olmalı
// The live values equal the "Day" preset, so that tile must show up as active
pub(super) fn snapshot(count: usize, names: &[&str], language: Language) -> UiSnapshot {
    let monitors = MONITORS
        .iter()
        .map(|(n, level)| MonitorInfo {
            id: id(n), name: (*n).to_string(), backend: MonitorBackend::DdcCi, status: MonitorStatus::Online,
            brightness: BrightnessLevel::clamped(*level, 0, 100), contrast: None, is_internal: n.contains("Internal"),
        })
        .collect();
    let mut settings = UserSettings::with_defaults(ThemeMode::System, language);
    settings.presets = (0..count)
        .map(|i| {
            let shift = if i == 0 { 0 } else { 5 + i as u8 * 4 };
            let levels: BTreeMap<_, _> = MONITORS.iter().map(|(n, l)| (id(n), PresetLevel { brightness: BrightnessLevel::clamped(l.saturating_sub(shift), 0, 100), contrast: None })).collect();
            Preset { id: format!("p{i}"), name: names[i % names.len()].to_string(), icon: ICONS[i % 9].into(), color: COLORS[i % 9].into(), levels }
        })
        .collect();
    UiSnapshot { monitors, settings, loading: false, error: None }
}

struct Case<'a> {
    file: &'a str,
    dark: bool,
    snap: UiSnapshot,
    scroll: f32,
    hovered: Option<usize>,
    focused: Option<usize>,
}

fn render_case(bundle: &ConfigBundle, case: &Case<'_>) {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let palette: &ThemePalette = if case.dark { &bundle.theme.dark } else { &bundle.theme.light };
    let mut layout = compute_layout(&bundle.app.ui, &case.snap, &Default::default());
    attach_strip(&mut layout, &bundle.app.ui, &bundle.app.presets, case.snap.settings.presets.len(), case.scroll);
    let interaction = UiInteraction {
        hovered: case.hovered.map(HitTarget::PresetTile),
        focused_target: case.focused.map(HitTarget::PresetTile),
        ..Default::default()
    };
    let locale = bundle.locales.for_language(case.snap.settings.language);
    let px = render_offscreen((layout.width, layout.height), |rt, dwrite| {
        unsafe { rt.Clear(Some(&to_d2d_color(palette.surface))) };
        let (brushes, formats) = (PaletteBrushes::new(rt, palette).unwrap(), TextFormats::new(dwrite, &bundle.theme).unwrap());
        let ctx = RenderCtx {
            rt, dwrite, layout: &layout, snapshot: &case.snap, interaction: &interaction, app: &bundle.app, theme: &bundle.theme,
            locale, formats: &formats, brushes: &brushes, dark: case.dark,
        };
        draw_frame(&ctx);
    });
    write_png(&Path::new(&dir).join(case.file), &px);
}

// SETTINGS_EVIDENCE_DIR ayarlıysa gerçek çizici ile film şeridi görüntülerini yazar
// Writes real-renderer filmstrip screenshots when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_flyout_strip_evidence_when_requested() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let en = |n| snapshot(n, &NAMES, Language::En);
    let cases = [
        Case { file: "q27-flyout-strip-dark.png", dark: true, snap: en(4), scroll: 0.0, hovered: Some(1), focused: None },
        Case { file: "q27-flyout-strip-light.png", dark: false, snap: en(3), scroll: 0.0, hovered: None, focused: None },
        Case { file: "q27-flyout-strip-overflow-dark.png", dark: true, snap: en(9), scroll: 0.0, hovered: None, focused: None },
        Case { file: "q27-flyout-strip-overflow-mid-light.png", dark: false, snap: en(9), scroll: 150.0, hovered: Some(4), focused: Some(5) },
        Case { file: "q27-flyout-strip-overflow-end-dark.png", dark: true, snap: en(9), scroll: 9999.0, hovered: None, focused: None },
        Case { file: "q27-flyout-strip-tr-long-names-light.png", dark: false, snap: snapshot(5, &["Çok uzun bir ön ayar adı", "Gece", "Film izleme modu", "Okuma", "Oyun"], Language::Tr), scroll: 0.0, hovered: None, focused: None },
        Case { file: "q27-flyout-no-presets-dark.png", dark: true, snap: en(0), scroll: 0.0, hovered: None, focused: None },
    ];
    cases.iter().for_each(|c| render_case(&bundle, c));
}
