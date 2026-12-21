use crate::config::PresetsStrings;
use crate::model::preset::PresetLevel;
use crate::model::{BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, Preset, PresetCommand};
use crate::ui::settings_window::page::{ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem};
use crate::ui::state::UiCommand;

const GLYPH_BRIGHTNESS: &str = "\u{E706}";
const GLYPH_ADD_DISPLAY: &str = "\u{E710}";

// Monitör başına kimlik tabanları (satır dizini eklenir) / Per-monitor id bases (the row index is added)
const BRIGHTNESS_BASE: u16 = 8000;
const CONTRAST_BASE: u16 = 9000;
const ADD_BASE: u16 = 10000;
const SPAN: u16 = 1000;
const SEPARATOR: &str = "  ·  ";

// Düzenleme panelinin bir monitör satırı: ön ayarda kayıtlı veya henüz eklenmemiş bağlı monitör
// One monitor row of the edit panel: stored in the preset, or connected but not added yet
struct Row {
    id: MonitorId,
    name: String,
    stored: Option<PresetLevel>,
    live: Option<MonitorInfo>,
}

// Önce ön ayardaki monitörler, sonra ön ayarda olmayan bağlı (çevrimiçi) monitörler
// Monitors stored in the preset first, then connected online monitors the preset lacks
fn rows(preset: &Preset, monitors: &[MonitorInfo]) -> Vec<Row> {
    let stored = preset.levels.iter().map(|(id, level)| {
        let live = monitors.iter().find(|m| &m.id == id).cloned();
        let name = live.as_ref().map_or_else(|| id.as_str().to_string(), |m| m.name.clone());
        Row { id: id.clone(), name, stored: Some(*level), live }
    });
    let missing = monitors
        .iter()
        .filter(|m| m.status != MonitorStatus::Offline && !preset.levels.contains_key(&m.id))
        .map(|m| Row { id: m.id.clone(), name: m.name.clone(), stored: None, live: Some(m.clone()) });
    stored.chain(missing).collect()
}

// Seçili ön ayarın monitör kartları: kayıtlılar için kaydırıcılar, eksikler için "Ekle"
// Monitor cards of the edited preset: sliders for stored ones, an Add button for missing ones
pub(super) fn level_items(ctx: &PageCtx<'_>, preset: &Preset) -> Vec<PageItem> {
    let (p, b) = (&ctx.locale.presets, &ctx.app.brightness);
    let suffix = &ctx.locale.flyout.percent_suffix;
    rows(preset, &ctx.snapshot.monitors)
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let at = |base: u16| ControlId(base + i as u16);
            let (description, controls) = match row.stored {
                Some(level) => {
                    let slider = |value: BrightnessLevel| ControlKind::Slider { value: value.value(), min: b.min_brightness, max: b.max_brightness };
                    let mut controls = vec![ControlSpec { id: at(BRIGHTNESS_BASE), kind: slider(level.brightness) }];
                    controls.extend(level.contrast.map(|c| ControlSpec { id: at(CONTRAST_BASE), kind: slider(c) }));
                    (level_text(p, suffix, &level, row.live.is_none()), controls)
                }
                None => {
                    let add = ControlKind::Button { label: p.add_monitor_button.clone(), enabled: true };
                    (p.add_monitor_description.clone(), vec![ControlSpec { id: at(ADD_BASE), kind: add }])
                }
            };
            let glyph = if row.stored.is_some() { GLYPH_BRIGHTNESS } else { GLYPH_ADD_DISPLAY };
            PageItem::Card(CardSpec { glyph: Some(glyph), title: row.name, description, controls })
        })
        .collect()
}

// "Brightness 40% · Contrast 50%" (bağlı değilse son ek) / "Brightness 40% · Contrast 50%" (plus a suffix when not connected)
fn level_text(p: &PresetsStrings, suffix: &str, level: &PresetLevel, offline: bool) -> String {
    let mut parts = vec![format!("{} {}{suffix}", p.brightness_label, level.brightness.value())];
    parts.extend(level.contrast.map(|c| format!("{} {}{suffix}", p.contrast_label, c.value())));
    parts.extend(offline.then(|| p.not_connected.clone()));
    parts.join(SEPARATOR)
}

fn row_of(id: ControlId, base: u16, rows: &[Row]) -> Option<&Row> {
    id.0.checked_sub(base).filter(|i| *i < SPAN).and_then(|i| rows.get(usize::from(i)))
}

// Kaydırıcı/Ekle eylemi; seçili ön ayar yoksa yok sayılır / Slider or Add action; ignored without a selected preset
pub(super) fn handle_level_action(id: ControlId, value: Option<u8>, ctx: &mut ActionCtx<'_>) {
    let Some(preset) = ctx.selection.as_deref().and_then(|s| ctx.snapshot.settings.presets.iter().find(|p| p.id == s)) else { return };
    let rows = rows(preset, &ctx.snapshot.monitors);
    let b = &ctx.app.brightness;
    let level = |v: u8| BrightnessLevel::clamped(v, b.min_brightness, b.max_brightness);
    let next = if let (Some(row), Some(v)) = (row_of(id, BRIGHTNESS_BASE, &rows), value) {
        row.stored.map(|l| (&row.id, PresetLevel { brightness: level(v), ..l }))
    } else if let (Some(row), Some(v)) = (row_of(id, CONTRAST_BASE, &rows), value) {
        row.stored.map(|l| (&row.id, PresetLevel { contrast: Some(level(v)), ..l }))
    } else if let (Some(row), None) = (row_of(id, ADD_BASE, &rows), value) {
        row.live.as_ref().map(|m| (&row.id, PresetLevel { brightness: m.brightness, contrast: m.contrast }))
    } else {
        None
    };
    if let Some((monitor, level)) = next {
        let command = PresetCommand::SetLevels { id: preset.id.clone(), monitor: monitor.clone(), level };
        ctx.commands.push(UiCommand::Preset(command));
    }
}
