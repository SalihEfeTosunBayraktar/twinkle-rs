use std::path::{Path, PathBuf};

use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHGetKnownFolderPath, ShellLink, FOLDERID_CommonPrograms, FOLDERID_Programs, KF_FLAG_DEFAULT,
};

use crate::backend::com_apartment::ComApartment;
use crate::model::InstalledApp;
use crate::ports::InstalledAppsSource;
use crate::ui::window_win32::to_wide_null;

const LINK_EXT: &str = "lnk";
// Başlat menüsü klasör derinliği sınırı / Start menu folder depth limit
const MAX_DEPTH: usize = 4;
const PATH_CHARS: usize = 1024;

// Kullanıcı ve ortak Başlat menüsü Programlar klasörlerindeki .lnk kısayolları
// .lnk shortcuts in the user and common Start menu Programs folders
pub struct StartMenuApps;

impl InstalledAppsSource for StartMenuApps {
    fn list(&self) -> Vec<InstalledApp> {
        let _com = ComApartment::enter();
        // SAFETY: In-process shell link object; used only on this thread.
        let Ok(link) = (unsafe { CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) }) else {
            return Vec::new();
        };
        let Ok(file) = link.cast::<IPersistFile>() else { return Vec::new() };
        let mut links = Vec::new();
        for folder in [FOLDERID_Programs, FOLDERID_CommonPrograms].iter().filter_map(known_folder) {
            collect_links(&folder, 0, &mut links);
        }
        links.iter().filter_map(|lnk| Some(InstalledApp { name: stem(lnk)?, path: resolve(&link, &file, lnk)? })).collect()
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: The returned buffer is copied and then freed with CoTaskMemFree.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(PathBuf::from)
    }
}

fn collect_links(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() && depth < MAX_DEPTH {
            collect_links(&path, depth + 1, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(LINK_EXT)) {
            out.push(path);
        }
    }
}

fn stem(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty())
}

// Kısayolun hedef yolunu okur (çözümleme araması yapmaz, hızlıdır) / Reads the shortcut target path (no resolve search, fast)
fn resolve(link: &IShellLinkW, file: &IPersistFile, lnk: &Path) -> Option<String> {
    let wide = to_wide_null(&lnk.to_string_lossy());
    let mut buf = [0u16; PATH_CHARS];
    // SAFETY: NUL-terminated path; the out buffer is a live stack array.
    unsafe {
        file.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len])).filter(|p| !p.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::app_pick::is_exe_path;

    #[test]
    fn real_start_menu_enumeration_resolves_shortcuts_to_paths() {
        let apps = StartMenuApps.list();
        assert!(!apps.is_empty(), "a Windows install always has Start menu shortcuts");
        assert!(apps.iter().all(|a| !a.name.is_empty() && !a.path.is_empty()));
        assert!(apps.iter().any(|a| is_exe_path(&a.path)), "at least one shortcut points at an .exe");
    }
}
