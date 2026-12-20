use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, Sender};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::backend::app_icons::{icon_pixels, IconPixels};
use crate::backend::com_apartment::ComApartment;
use crate::backend::running_apps::WindowApps;
use crate::backend::start_menu::StartMenuApps;
use crate::model::{learned_info, resolve_rule_app, AppProfile, InstalledApp, ProfileCommand, RuleApp, RunningApp};
use crate::ports::{InstalledAppsSource, RunningAppsSource};

// Arka plan yükleyicisi -> ayarlar penceresi: kanalda yeni simge var / Background loader -> settings window: new icons in the channel
pub const WM_APP_RULE_ICONS: u32 = WM_APP + 13;

// Bir kuralın çözümü: simge pikselleri ve kurala geri yazılacak bilgi / One rule's result: the icon pixels and what to save back
pub struct RuleIcon {
    pub exe: String,
    pub pixels: Option<IconPixels>,
    pub save: Option<ProfileCommand>,
}

// Kuralları (kayıtlı yoldan, yoksa Başlat menüsü ve çalışan işlemlerden) çözer; kaynaklar yalnız gerekince okunur
// Resolves rules (stored path first, else the Start menu and running processes); the sources are read only when needed
pub fn resolve_rules(
    rules: &[AppProfile],
    installed: &dyn InstalledAppsSource,
    running: &dyn RunningAppsSource,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<(AppProfile, Option<RuleApp>)> {
    let mut sources: Option<(Vec<InstalledApp>, Vec<RunningApp>)> = None;
    let mut out = Vec::with_capacity(rules.len());
    for rule in rules {
        let mut found = resolve_rule_app(rule, &[], &[], exists);
        if found.is_none() {
            let (inst, run) = sources.get_or_insert_with(|| (installed.list(), running.list()));
            found = resolve_rule_app(rule, inst, run, exists);
        }
        out.push((rule.clone(), found));
    }
    out
}

// Kural kimliklerini bir kez ister; sonuçlar kanaldan gelir / Requests each rule id once; results arrive over the channel
pub struct RuleIconLoader {
    requested: HashSet<String>,
    tx: Sender<RuleIcon>,
    rx: Receiver<RuleIcon>,
}

impl Default for RuleIconLoader {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { requested: HashSet::new(), tx, rx }
    }
}

impl RuleIconLoader {
    // Henüz istenmemiş kurallar için arka plan işi başlatır / Starts a background job for rules not yet requested
    pub fn request(&mut self, hwnd: HWND, rules: &[AppProfile], icon_px: u32) {
        let fresh: Vec<AppProfile> = rules.iter().filter(|r| self.requested.insert(r.id.clone())).cloned().collect();
        if fresh.is_empty() {
            return;
        }
        let (tx, target) = (self.tx.clone(), hwnd.0 as isize);
        let _ = std::thread::Builder::new().name("rule-icons".into()).spawn(move || run(target, fresh, icon_px, tx));
    }

    pub fn drain(&self) -> Vec<RuleIcon> {
        self.rx.try_iter().collect()
    }
}

fn run(target: isize, rules: Vec<AppProfile>, icon_px: u32, tx: Sender<RuleIcon>) {
    let _com = ComApartment::enter();
    let exists = |p: &str| std::path::Path::new(p).is_file();
    for (rule, app) in resolve_rules(&rules, &StartMenuApps, &WindowApps, &exists) {
        let pixels = app.as_ref().and_then(|a| icon_pixels(&a.path, icon_px));
        let save = app.as_ref().and_then(|a| learned_info(&rule, a));
        if tx.send(RuleIcon { exe: rule.exe, pixels, save }).is_err() {
            return;
        }
        // SAFETY: Posting to a window handle; a destroyed window just makes the call fail.
        let _ = unsafe { PostMessageW(HWND(target as *mut _), WM_APP_RULE_ICONS, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
#[path = "rule_icons_tests.rs"]
mod tests;
