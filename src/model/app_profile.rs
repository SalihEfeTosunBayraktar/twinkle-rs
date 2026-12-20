use serde::{Deserialize, Serialize};

use crate::model::preset::apply_plan;
use crate::model::{BrightnessLevel, MonitorId, MonitorInfo, MonitorStatus, Preset};

// Kuralın uygulayacağı şey: bir ön ayar ya da tek bir parlaklık yüzdesi
// What a rule applies: a preset or one fixed brightness percentage
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileTarget {
    Preset(String),
    Brightness(u8),
}

// Bir uygulama öndeyken geçerli parlaklık kuralı / A rule that applies while an app is in front
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfile {
    pub id: String,
    // Küçük harfli dosya adı, ör. "vlc.exe" / Lowercase file name, e.g. "vlc.exe"
    pub exe: String,
    pub target: ProfileTarget,
    #[serde(default)]
    pub fullscreen_only: bool,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    // Uygulamanın tam exe yolu (simge için); eski kurallarda yok / Full exe path (for the icon); absent on old rules
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    // Kartta gösterilen ad; yoksa exe adı / Display name shown on the card; the exe name when absent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl AppProfile {
    // Kartın başlığı: ad varsa o, yoksa exe / The card title: the name when known, else the exe
    pub fn title(&self) -> &str {
        self.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or(&self.exe)
    }
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileCommand {
    Add { id: String, exe: String, target: ProfileTarget, path: Option<String>, name: Option<String> },
    Remove(String),
    SetEnabled { id: String, enabled: bool },
    SetFullscreenOnly { id: String, fullscreen_only: bool },
    SetTarget { id: String, target: ProfileTarget },
    // Eksik yol/adı doldurur (eski kuralların simgesi için); yalnız Some olanlar yazılır
    // Fills in a missing path/name (for old rules' icons); only the Some fields are written
    SetInfo { id: String, path: Option<String>, name: Option<String> },
}

// Kullanıcının yazdığı adı dosya adına çevirir: yol atılır, küçük harf, uzantı yoksa ".exe" eklenir
// Turns what the user typed into a file name: path dropped, lowercased, ".exe" added when there is no extension
pub fn normalize_exe(raw: &str) -> String {
    let name = raw.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or_default().trim().to_lowercase();
    match name.as_str() {
        "" => String::new(),
        n if n.contains('.') => name,
        _ => format!("{name}.exe"),
    }
}

// İlk eşleşen etkin kural kazanır; "yalnız tam ekran" kuralı tam ekran değilken eşleşmez
// The first enabled matching rule wins; a "fullscreen only" rule does not match a windowed app
pub fn find_profile<'a>(profiles: &'a [AppProfile], exe: &str, fullscreen: bool) -> Option<&'a AppProfile> {
    let exe = exe.to_lowercase();
    profiles.iter().find(|p| p.enabled && p.exe == exe && (!p.fullscreen_only || fullscreen))
}

// Ön plan değişimi sonrası yapılacak tek adım / The single step to take after a foreground change
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileStep {
    Nothing,
    Enter(String),
    Switch(String),
    Leave,
}

// Durum makinesi: etkin kural kimliği ile şimdi eşleşen kural kimliğini karşılaştırır
// State machine: compares the active rule id with the rule matching now
pub fn profile_step(active: Option<&str>, matched: Option<&str>) -> ProfileStep {
    match (active, matched) {
        (None, None) => ProfileStep::Nothing,
        (None, Some(id)) => ProfileStep::Enter(id.to_string()),
        (Some(_), None) => ProfileStep::Leave,
        (Some(a), Some(m)) if a == m => ProfileStep::Nothing,
        (Some(_), Some(m)) => ProfileStep::Switch(m.to_string()),
    }
}

// Kuralın hedef değerleri: çevrimiçi monitörler için parlaklık (kontrast geri yüklenemediği için dokunulmaz)
// A rule's target levels: brightness for online monitors (contrast is left alone since it cannot be restored)
pub fn profile_targets(target: &ProfileTarget, presets: &[Preset], monitors: &[MonitorInfo]) -> Vec<(MonitorId, BrightnessLevel)> {
    match target {
        ProfileTarget::Brightness(value) => monitors
            .iter()
            .filter(|m| m.status != MonitorStatus::Offline)
            .map(|m| (m.id.clone(), BrightnessLevel::clamped(*value, 0, 100)))
            .collect(),
        ProfileTarget::Preset(id) => presets
            .iter()
            .find(|p| &p.id == id)
            .map(|p| apply_plan(p, monitors).into_iter().map(|s| (s.id.clone(), s.brightness)).collect())
            .unwrap_or_default(),
    }
}

// Kural listesini komuta göre düzenler; sınır aşımı ve boş ad yok sayılır
// Edits the rule list for a command; going over the limit or an empty name is ignored
pub fn edit_profiles(list: &mut Vec<AppProfile>, cmd: &ProfileCommand, max: usize) {
    match cmd {
        ProfileCommand::Add { id, exe, target, path, name } => {
            let exe = normalize_exe(exe);
            if !exe.is_empty() && list.len() < max {
                let (path, name) = (path.clone(), name.clone());
                list.push(AppProfile { id: id.clone(), exe, target: target.clone(), fullscreen_only: false, enabled: true, path, name });
            }
        }
        ProfileCommand::Remove(id) => list.retain(|p| &p.id != id),
        ProfileCommand::SetEnabled { id, enabled } => each(list, id, |p| p.enabled = *enabled),
        ProfileCommand::SetFullscreenOnly { id, fullscreen_only } => each(list, id, |p| p.fullscreen_only = *fullscreen_only),
        ProfileCommand::SetTarget { id, target } => each(list, id, |p| p.target = target.clone()),
        ProfileCommand::SetInfo { id, path, name } => each(list, id, |p| {
            p.path = path.clone().or(p.path.take());
            p.name = name.clone().or(p.name.take());
        }),
    }
}

fn each(list: &mut [AppProfile], id: &str, f: impl FnOnce(&mut AppProfile)) {
    if let Some(p) = list.iter_mut().find(|p| p.id == id) {
        f(p);
    }
}

#[cfg(test)]
#[path = "app_profile_tests.rs"]
mod tests;
