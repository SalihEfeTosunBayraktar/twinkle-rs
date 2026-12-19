use std::collections::HashMap;

use crate::backend::app_icons::IconPixels;
use crate::model::app_pick::{entry_from_path, matches};
use crate::model::app_profile::normalize_exe;
use crate::model::{AppProfile, PickEntry, ProfileCommand, ProfileTarget};
use crate::ui::state::UiCommand;

// Klavye odağının durduğu yer / Where keyboard focus sits
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerFocus {
    #[default]
    Search,
    List,
    Browse,
    Add,
    Cancel,
}

// Fare isabeti; Row görünür satır dizinidir / Mouse hit; Row is the visible row index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerHit {
    Search,
    Row(usize),
    Browse,
    Add,
    Cancel,
}

// Seçici penceresinin UI iş parçacığı durumu / UI-thread state of the picker window
#[derive(Debug, Default)]
pub struct PickerState {
    pub entries: Vec<PickEntry>,
    pub loading: bool,
    pub query: String,
    // İşaretli exe'ler (küçük harf) / Checked exes (lowercase)
    pub checked: Vec<String>,
    // Klavye imlecinin görünür satırı / Visible row under the keyboard cursor
    pub cursor: usize,
    pub scroll: f32,
    pub focus: PickerFocus,
    pub focus_visible: bool,
    pub hovered: Option<PickerHit>,
    pub pressed: Option<PickerHit>,
    // Yola göre simge pikselleri (arka plandan gelir) / Icon pixels by path (arrive from the background)
    pub icons: HashMap<String, IconPixels>,
}

// Girdi sonrası pencerenin yapacakları / What the window does after an input event
#[derive(Debug, Default, PartialEq)]
pub struct PickerOutcome {
    pub repaint: bool,
    pub close: bool,
    pub browse: bool,
    // Kural eklenecek exe'ler (Seçilenleri ekle) / Exes to add rules for (Add selected)
    pub add: Vec<String>,
}

impl PickerOutcome {
    pub fn repaint() -> Self {
        Self { repaint: true, ..Default::default() }
    }

    pub fn close() -> Self {
        Self { close: true, ..Default::default() }
    }
}

impl PickerState {
    pub fn loading() -> Self {
        Self { loading: true, ..Default::default() }
    }

    pub fn set_entries(&mut self, entries: Vec<PickEntry>) {
        self.entries = entries;
        self.loading = false;
        self.cursor = 0;
    }

    // Aramaya uyan satırların girdi dizinleri / Entry indices of the rows matching the search
    pub fn visible(&self) -> Vec<usize> {
        (0..self.entries.len()).filter(|i| matches(&self.entries[*i], &self.query)).collect()
    }

    pub fn is_checked(&self, exe: &str) -> bool {
        self.checked.iter().any(|c| c == exe)
    }

    pub fn can_add(&self) -> bool {
        !self.checked.is_empty()
    }

    // Görünür satırı işaretler veya işareti kaldırır / Checks or unchecks a visible row
    pub fn toggle_row(&mut self, row: usize) {
        let Some(&idx) = self.visible().get(row) else { return };
        let exe = self.entries[idx].exe.clone();
        match self.checked.iter().position(|c| *c == exe) {
            Some(pos) => { self.checked.remove(pos); }
            None => self.checked.push(exe),
        }
        self.cursor = row;
    }

    // İşaretli exe'ler liste sırasıyla / Checked exes in list order
    pub fn checked_in_order(&self) -> Vec<String> {
        self.entries.iter().filter(|e| self.is_checked(&e.exe)).map(|e| e.exe.clone()).collect()
    }

    // Arama metni değişti: imleç ve kaydırma başa döner / The search changed: cursor and scroll go back to the top
    pub fn set_query(&mut self, query: String) {
        self.query = query;
        self.cursor = 0;
        self.scroll = 0.0;
    }

    // Gözat ile seçilen exe işaretli eklenir; kuralı olan veya exe olmayan yok sayılır
    // A browsed exe is added checked; one with a rule or a non-exe is ignored
    pub fn add_browsed(&mut self, path: &str, rules: &[AppProfile]) -> bool {
        let Some(entry) = entry_from_path(path) else { return false };
        if rules.iter().any(|r| normalize_exe(&r.exe) == entry.exe) {
            return false;
        }
        if !self.entries.iter().any(|e| e.exe == entry.exe) {
            self.entries.insert(0, entry.clone());
        }
        if !self.is_checked(&entry.exe) {
            self.checked.push(entry.exe.clone());
        }
        self.set_query(String::new());
        self.cursor = self.visible().iter().position(|i| self.entries[*i].exe == entry.exe).unwrap_or(0);
        true
    }
}

// İşaretli her exe için bir Add komutu (Q29 ile aynı varsayılan hedef) / One Add command per checked exe (same default target as Q29)
pub fn profile_adds(exes: &[String], target: &ProfileTarget, stamp: u128) -> Vec<UiCommand> {
    exes.iter()
        .enumerate()
        .map(|(i, exe)| UiCommand::Profile(ProfileCommand::Add { id: format!("profile_{stamp}_{i}"), exe: exe.clone(), target: target.clone() }))
        .collect()
}
