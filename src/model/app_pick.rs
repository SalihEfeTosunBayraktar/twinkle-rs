use crate::model::app_profile::normalize_exe;
use crate::model::{AppProfile, RunningApp};

// Kaldırıcı/kurulum/güncelleme yardımcılarını ele veren sözcükler / Words that give away uninstallers, setups and updaters
const HELPER_WORDS: [&str; 3] = ["unins", "setup", "update"];
const EXE_SUFFIX: &str = ".exe";

// Başlat menüsü kısayolundan yüklü uygulama: kısayol adı + hedef exe yolu
// An installed app from a Start menu shortcut: shortcut name + target exe path
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
}

// Seçicide listelenen uygulama / An app listed in the picker
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickEntry {
    pub name: String,
    pub path: String,
    // Küçük harfli dosya adı (kural anahtarı) / Lowercase file name (the rule key)
    pub exe: String,
    pub running: bool,
}

// Yoldaki dosya adı / The file name part of a path
pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or_default()
}

// Yol bir .exe mi / Whether the path points at an .exe
pub fn is_exe_path(path: &str) -> bool {
    path.to_lowercase().ends_with(EXE_SUFFIX)
}

// Kaldırıcı, kurulum veya güncelleyici gibi görünen uygulama / Looks like an uninstaller, setup or updater
pub fn is_helper(name: &str, exe: &str) -> bool {
    let (name, exe) = (name.to_lowercase(), exe.to_lowercase());
    HELPER_WORDS.iter().any(|w| exe.contains(w)) || name.contains("uninstall")
}

// Gözat ile seçilen exe'den satır; .exe değilse None / A row from a browsed exe; None when it is not an .exe
pub fn entry_from_path(path: &str) -> Option<PickEntry> {
    let file = file_name(path);
    if !is_exe_path(file) {
        return None;
    }
    let name = file[..file.len() - EXE_SUFFIX.len()].to_string();
    Some(PickEntry { name, path: path.to_string(), exe: normalize_exe(file), running: false })
}

// Yüklü ve çalışan uygulamaları birleştirir: exe'ye göre tekil, yardımcılar ve kuralı olanlar atılır,
// çalışanlar önce, sonra ada göre sıralı, sınıra kesilir
// Merges installed and running apps: unique by exe, helpers and apps with a rule dropped,
// running apps first, then sorted by name, capped at the limit
pub fn merge(installed: &[InstalledApp], running: &[RunningApp], rules: &[AppProfile], limit: usize) -> Vec<PickEntry> {
    let mut taken: Vec<String> = rules.iter().map(|r| normalize_exe(&r.exe)).collect();
    let mut sorted: Vec<&InstalledApp> = installed.iter().collect();
    sorted.sort_by_key(|a| a.name.to_lowercase());
    let from_links = sorted.into_iter().filter(|a| is_exe_path(&a.path)).map(|a| PickEntry {
        name: a.name.clone(), path: a.path.clone(), exe: normalize_exe(file_name(&a.path)), running: false,
    });
    let from_windows = running.iter().map(|r| PickEntry {
        name: r.title.clone(), path: if r.path.is_empty() { r.exe.clone() } else { r.path.clone() }, exe: normalize_exe(&r.exe), running: true,
    });
    let mut out: Vec<PickEntry> = Vec::new();
    for entry in from_links.chain(from_windows) {
        if entry.exe.is_empty() || is_helper(&entry.name, &entry.exe) || taken.contains(&entry.exe) {
            continue;
        }
        taken.push(entry.exe.clone());
        out.push(entry);
    }
    out.iter_mut().for_each(|e| e.running |= running.iter().any(|r| normalize_exe(&r.exe) == e.exe));
    out.sort_by_key(|e| (!e.running, e.name.to_lowercase()));
    out.truncate(limit);
    out
}

// Arama: ad veya yol içinde büyük/küçük harf duyarsız / Search: case-insensitive match on name or path
pub fn matches(entry: &PickEntry, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || entry.name.to_lowercase().contains(&q) || entry.path.to_lowercase().contains(&q)
}

#[cfg(test)]
#[path = "app_pick_tests.rs"]
mod tests;
