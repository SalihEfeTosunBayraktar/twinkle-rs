use crate::model::app_pick::{file_name, is_exe_path};
use crate::model::app_profile::normalize_exe;
use crate::model::{AppProfile, InstalledApp, ProfileCommand, RunningApp};

// Bir kuralın uygulaması: simge için tam yol ve (biliniyorsa) görünen ad
// A rule's app: the full path for the icon and, when known, the display name
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleApp {
    pub path: String,
    pub name: Option<String>,
}

// Kuralın exe yolunu çözer: kayıtlı yol (varsa dosya hâlâ duruyorsa), sonra Başlat menüsü kısayolu (ad + yol),
// sonra çalışan işlem (yalnız yol; pencere başlığı iyi bir ad değildir). Hiçbiri yoksa None
// Resolves a rule's exe path: the stored path (while the file still exists), then a Start menu shortcut (name + path),
// then a running process (path only; a window title is no good as a name). None when nothing matches
pub fn resolve_rule_app(
    rule: &AppProfile,
    installed: &[InstalledApp],
    running: &[RunningApp],
    exists: impl Fn(&str) -> bool,
) -> Option<RuleApp> {
    let exe = normalize_exe(&rule.exe);
    if let Some(path) = rule.path.as_deref().filter(|p| is_exe_path(p) && exists(p)) {
        return Some(RuleApp { path: path.to_string(), name: rule.name.clone() });
    }
    let same = |path: &str| is_exe_path(path) && normalize_exe(file_name(path)) == exe;
    if let Some(app) = installed.iter().find(|a| same(&a.path) && exists(&a.path)) {
        return Some(RuleApp { path: app.path.clone(), name: Some(app.name.clone()) });
    }
    running.iter().find(|r| same(&r.path) && exists(&r.path)).map(|r| RuleApp { path: r.path.clone(), name: None })
}

// Çözülen uygulamadan kurala yazılacak komut: yalnız yeni bilgi varsa (yol değişti veya ad öğrenildi)
// The command that saves a resolved app onto its rule: only when there is something new (the path changed or a name was learned)
pub fn learned_info(rule: &AppProfile, app: &RuleApp) -> Option<ProfileCommand> {
    let path = (rule.path.as_deref() != Some(app.path.as_str())).then(|| app.path.clone());
    let name = app.name.clone().filter(|_| rule.name.is_none());
    (path.is_some() || name.is_some()).then(|| ProfileCommand::SetInfo { id: rule.id.clone(), path, name })
}

#[cfg(test)]
#[path = "rule_app_tests.rs"]
mod tests;
