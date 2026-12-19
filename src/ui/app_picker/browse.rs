use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};

use crate::backend::com_apartment::ComApartment;
use crate::config::AppPickerStrings;
use crate::ui::window_win32::to_wide_null;

const EXE_PATTERN: &str = "*.exe";

// Standart dosya aç iletişim kutusu, yalnız .exe; iptal edilirse None
// Standard file-open dialog limited to .exe; None when cancelled
pub fn choose_exe(owner: HWND, strings: &AppPickerStrings) -> Option<String> {
    let _com = ComApartment::enter();
    let (label, pattern, title) = (to_wide_null(&strings.browse_filter), to_wide_null(EXE_PATTERN), to_wide_null(&strings.browse_title));
    let filter = [COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
    // SAFETY: In-process COM dialog used on this thread; strings outlive the calls; the result buffer is freed below.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetFileTypes(&filter).ok()?;
        dialog.SetTitle(PCWSTR(title.as_ptr())).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
        dialog.Show(owner).ok()?;
        let raw = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}
