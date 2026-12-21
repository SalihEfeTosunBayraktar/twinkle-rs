use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus};

// Bir monitörün ön ayardaki değerleri / One monitor's stored values inside a preset
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetLevel {
    pub brightness: BrightnessLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contrast: Option<BrightnessLevel>,
}

// Adlandırılmış parlaklık ön ayarı; simge ve renk anahtarları katalogdan gelir
// Named brightness preset; icon and color keys refer to the built-in catalogs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub levels: BTreeMap<MonitorId, PresetLevel>,
}

// Uygulanacak tek monitör yazımı / One monitor write produced by applying a preset
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetStep<'a> {
    pub id: &'a MonitorId,
    pub brightness: BrightnessLevel,
    pub contrast: Option<BrightnessLevel>,
}

// Ön ayar düzenleme komutları (arayüzden işçiye) / Preset commands sent from the UI to the worker
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetCommand {
    Apply(String),
    Create { id: String, name: String, icon: String, color: String },
    Rename { id: String, name: String },
    Delete(String),
    SetIcon { id: String, icon: String },
    SetColor { id: String, color: String },
    // Mevcut değerleri ön ayarın üstüne yazar / Overwrites the preset with the current values
    Overwrite(String),
    // Bir monitörün ön ayardaki değerlerini ekler veya değiştirir; donanıma yazmaz
    // Adds or replaces one monitor's stored values in the preset; never writes to hardware
    SetLevels { id: String, monitor: MonitorId, level: PresetLevel },
}

// Çevrimdışı olmayan monitörlerin anlık değerlerini yakalar / Captures live values of every non-offline monitor
pub fn capture_levels(monitors: &[MonitorInfo]) -> BTreeMap<MonitorId, PresetLevel> {
    monitors
        .iter()
        .filter(|m| m.status != MonitorStatus::Offline)
        .map(|m| (m.id.clone(), PresetLevel { brightness: m.brightness, contrast: m.contrast }))
        .collect()
}

// Ön ayarı uygulama planı: yalnız bağlı ve çevrimiçi monitörler; kontrast yalnız destekleniyorsa
// Apply plan: only connected, online monitors; contrast only where the monitor supports it
pub fn apply_plan<'a>(preset: &'a Preset, monitors: &[MonitorInfo]) -> Vec<PresetStep<'a>> {
    preset
        .levels
        .iter()
        .filter_map(|(id, level)| {
            let monitor = monitors.iter().find(|m| &m.id == id)?;
            (monitor.status != MonitorStatus::Offline).then_some(PresetStep {
                id,
                brightness: level.brightness,
                contrast: monitor.contrast.and(level.contrast),
            })
        })
        .collect()
}

// Ön ayar, bağlı monitörlerin güncel değerleriyle birebir eşleşiyorsa etkindir
// A preset is active when every connected monitor it stores currently holds exactly its values
pub fn is_active(preset: &Preset, monitors: &[MonitorInfo]) -> bool {
    let plan = apply_plan(preset, monitors);
    !plan.is_empty()
        && plan.iter().all(|step| {
            monitors.iter().find(|m| m.id == *step.id).is_some_and(|m| {
                m.brightness == step.brightness && step.contrast.is_none_or(|c| m.contrast == Some(c))
            })
        })
}

// Listeyi komuta göre değiştirir; sınırlar ve geçersiz girişler sessizce yok sayılır
// Mutates the list for a command; limits and invalid input are ignored quietly
pub fn edit_presets(
    list: &mut Vec<Preset>,
    cmd: &PresetCommand,
    current: &BTreeMap<MonitorId, PresetLevel>,
    (max_presets, max_name): (usize, usize),
) {
    match cmd {
        PresetCommand::Create { id, name, icon, color } => {
            let name = clean_name(name, max_name);
            if list.len() < max_presets && !name.is_empty() && !list.iter().any(|p| &p.id == id) {
                let (icon, color) = (icon.clone(), color.clone());
                list.push(Preset { id: id.clone(), name, icon, color, levels: current.clone() });
            }
        }
        PresetCommand::Rename { id, name } => {
            let name = clean_name(name, max_name);
            if let (Some(p), false) = (find_mut(list, id), name.is_empty()) {
                p.name = name;
            }
        }
        PresetCommand::Delete(id) => list.retain(|p| &p.id != id),
        PresetCommand::SetIcon { id, icon } => find_mut(list, id).into_iter().for_each(|p| p.icon = icon.clone()),
        PresetCommand::SetColor { id, color } => find_mut(list, id).into_iter().for_each(|p| p.color = color.clone()),
        PresetCommand::Overwrite(id) => find_mut(list, id).into_iter().for_each(|p| p.levels = current.clone()),
        PresetCommand::SetLevels { id, monitor, level } => {
            find_mut(list, id).into_iter().for_each(|p| { p.levels.insert(monitor.clone(), *level); });
        }
        PresetCommand::Apply(_) => {}
    }
}

fn find_mut<'a>(list: &'a mut [Preset], id: &str) -> Option<&'a mut Preset> {
    list.iter_mut().find(|p| p.id == id)
}

// Kenar boşluklarını atar ve en fazla max karaktere keser / Trims whitespace and truncates to max characters
pub fn clean_name(raw: &str, max: usize) -> String {
    raw.trim().chars().take(max).collect::<String>().trim_end().to_string()
}

#[cfg(test)]
#[path = "preset_tests.rs"]
mod tests;
