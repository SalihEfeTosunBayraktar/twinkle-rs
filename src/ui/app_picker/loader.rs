use std::sync::mpsc::{channel, Receiver, Sender};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::backend::app_icons::{icon_pixels, IconPixels};
use crate::backend::com_apartment::ComApartment;
use crate::backend::running_apps::WindowApps;
use crate::backend::start_menu::StartMenuApps;
use crate::model::app_pick::merge;
use crate::model::{AppProfile, PickEntry};
use crate::ports::{InstalledAppsSource, RunningAppsSource};

// Arka plan yükleyicisi -> seçici: kanalda yeni ileti var / Background loader -> picker: a message is waiting in the channel
pub const WM_APP_PICKER_LOADED: u32 = WM_APP + 12;

// Yükleyicinin gönderdikleri: önce liste, sonra simge grupları / What the loader sends: the list first, then icon batches
pub enum LoaderMsg {
    Entries(Vec<PickEntry>),
    Icons(Vec<(String, IconPixels)>),
}

// Kaynaklardan seçici listesini kurar (testler sahte kaynak verir) / Builds the picker list from the sources (tests pass fakes)
pub fn load_entries(installed: &dyn InstalledAppsSource, running: &dyn RunningAppsSource, rules: &[AppProfile], limit: usize) -> Vec<PickEntry> {
    merge(&installed.list(), &running.list(), rules, limit)
}

// Yükleme parametreleri / Load parameters
pub struct LoadJob {
    pub rules: Vec<AppProfile>,
    pub limit: usize,
    pub icon_px: u32,
    pub batch: usize,
}

// Listeyi ve simgeleri UI iş parçacığı dışında hazırlar; pencere kapanınca kanal düşer ve iş durur
// Prepares the list and icons off the UI thread; when the window closes the channel drops and the work stops
pub fn spawn(hwnd: HWND, job: LoadJob) -> Receiver<LoaderMsg> {
    let (tx, rx) = channel();
    let target = hwnd.0 as isize;
    let _ = std::thread::Builder::new().name("app-picker-loader".into()).spawn(move || run(target, job, tx));
    rx
}

fn run(target: isize, job: LoadJob, tx: Sender<LoaderMsg>) {
    let _com = ComApartment::enter();
    let entries = load_entries(&StartMenuApps, &WindowApps, &job.rules, job.limit);
    let paths: Vec<String> = entries.iter().map(|e| e.path.clone()).collect();
    if !deliver(target, &tx, LoaderMsg::Entries(entries)) {
        return;
    }
    for chunk in paths.chunks(job.batch) {
        let icons = chunk.iter().filter_map(|p| Some((p.clone(), icon_pixels(p, job.icon_px)?))).collect();
        if !deliver(target, &tx, LoaderMsg::Icons(icons)) {
            return;
        }
    }
}

fn deliver(target: isize, tx: &Sender<LoaderMsg>, msg: LoaderMsg) -> bool {
    if tx.send(msg).is_err() {
        return false;
    }
    // SAFETY: Posting to a window handle; a destroyed window just makes the call fail.
    unsafe { PostMessageW(HWND(target as *mut _), WM_APP_PICKER_LOADED, WPARAM(0), LPARAM(0)) }.is_ok()
}
