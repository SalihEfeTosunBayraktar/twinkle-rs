use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, REG_SZ,
};

use crate::config::AppConfig;
use crate::model::AppError;
use crate::ports::AutostartGateway;
use crate::service::autostart_command::{
    decide_repair, format_quoted_command, is_debug_build_path, RepairAction,
};

// Run değeri okuma arabelleği (UTF-16 birimi); MAX_PATH'ten geniş
// Run value read buffer in UTF-16 units, wider than MAX_PATH
const READ_BUFFER_U16: usize = 1024;

// Kayıt defteri tutamacının her çıkış yolunda kapanmasını sağlayan RAII sarmalayıcı
// RAII wrapper guaranteeing registry handles are closed on every exit path
struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: RegistryKey owns a valid open HKEY returned by RegOpenKeyExW/RegCreateKeyExW.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

// HKCU Run anahtarı üzerinden Windows otomatik başlatma geçidi
// Windows autostart gateway backed by HKCU Run registry key
pub struct WindowsAutostartGateway {
    run_key_path: String,
    value_name: String,
    executable_override: Option<PathBuf>,
}

impl WindowsAutostartGateway {
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            run_key_path: config.app.registry_run_key.clone(),
            value_name: config.app.app_name.clone(),
            executable_override: None,
        }
    }

    pub fn new(
        run_key_path: String,
        value_name: String,
        executable_override: Option<PathBuf>,
    ) -> Self {
        Self {
            run_key_path,
            value_name,
            executable_override,
        }
    }

    fn resolve_executable_path(&self) -> Result<PathBuf, AppError> {
        if let Some(path) = &self.executable_override {
            return Ok(path.clone());
        }
        std::env::current_exe()
            .map_err(|err| AppError::Registry(format!("failed to resolve current exe path: {err}")))
    }

    // Run değerini yazar; cargo debug derlemesi kayıt defterine asla yazmaz
    // Writes the Run value; a cargo debug build never writes to the registry
    fn write_command(&self) -> Result<(), AppError> {
        let exe_path = self.resolve_executable_path()?;
        if is_debug_build_path(&exe_path) {
            return Err(AppError::Registry("debug builds do not register autostart".into()));
        }
        let wide_cmd = to_wide_null(&format_quoted_command(&exe_path)?);
        let byte_len = wide_cmd.len() * std::mem::size_of::<u16>();
        let key = self.create_or_open_key()?;
        let value_name = to_wide_null(&self.value_name);
        // SAFETY: wide_cmd is valid NUL-terminated UTF-16 backing the byte slice.
        let bytes = unsafe { std::slice::from_raw_parts(wide_cmd.as_ptr().cast::<u8>(), byte_len) };
        // SAFETY: key.0 is open with KEY_SET_VALUE; value_name is NUL-terminated UTF-16.
        let status = unsafe {
            RegSetValueExW(key.0, PCWSTR(value_name.as_ptr()), 0, REG_SZ, Some(bytes))
        };
        check_win32(status, "RegSetValueExW")
    }

    // Saklı Run komutunu okur; değer yoksa None
    // Reads the stored Run command, None when absent
    fn read_command(&self) -> Result<Option<String>, AppError> {
        let Some(key) = self.open_key(KEY_QUERY_VALUE)? else {
            return Ok(None);
        };
        let value_name = to_wide_null(&self.value_name);
        let mut buf = vec![0u16; READ_BUFFER_U16];
        let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
        // SAFETY: buf provides `size` writable bytes; key.0 is an open HKEY.
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(value_name.as_ptr()),
                None,
                None,
                Some(buf.as_mut_ptr().cast::<u8>()),
                Some(&mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check_win32(status, "RegQueryValueExW")?;
        let units = (size as usize / std::mem::size_of::<u16>()).min(buf.len());
        let text = String::from_utf16_lossy(&buf[..units]);
        Ok(Some(text.trim_end_matches('\0').to_string()))
    }

    fn open_key(&self, access: REG_SAM_FLAGS) -> Result<Option<RegistryKey>, AppError> {
        let subkey = to_wide_null(&self.run_key_path);
        let mut handle = HKEY::default();
        // SAFETY: subkey is NUL-terminated UTF-16 and handle is a valid out-pointer.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                access,
                &mut handle,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check_win32(status, "RegOpenKeyExW")?;
        Ok(Some(RegistryKey(handle)))
    }

    fn create_or_open_key(&self) -> Result<RegistryKey, AppError> {
        if let Some(existing) = self.open_key(KEY_SET_VALUE)? {
            return Ok(existing);
        }
        let subkey = to_wide_null(&self.run_key_path);
        let mut handle = HKEY::default();
        // SAFETY: subkey is NUL-terminated UTF-16 and handle is a valid out-pointer.
        let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut handle) };
        check_win32(status, "RegCreateKeyW")?;
        Ok(RegistryKey(handle))
    }
}

impl AutostartGateway for WindowsAutostartGateway {
    fn is_enabled(&self) -> Result<bool, AppError> {
        let Some(key) = self.open_key(KEY_QUERY_VALUE)? else {
            return Ok(false);
        };
        let value_name = to_wide_null(&self.value_name);
        // SAFETY: key.0 is an open HKEY; null data/size probes value existence without allocating.
        let status = unsafe {
            RegQueryValueExW(key.0, PCWSTR(value_name.as_ptr()), None, None, None, None)
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        check_win32(status, "RegQueryValueExW")?;
        Ok(true)
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AppError> {
        let value_name = to_wide_null(&self.value_name);
        if enabled {
            return self.write_command();
        }

        let Some(key) = self.open_key(KEY_SET_VALUE)? else {
            return Ok(());
        };
        // SAFETY: key.0 is open with KEY_SET_VALUE and value_name is NUL-terminated UTF-16.
        let status = unsafe { RegDeleteValueW(key.0, PCWSTR(value_name.as_ptr())) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check_win32(status, "RegDeleteValueW")
    }

    // Kayıtlı komut mevcut exe'den farklıysa günceller; debug derlemeler dokunmaz
    // Rewrites the stored command when it differs from the current exe; debug builds never touch it
    fn repair(&self) -> Result<bool, AppError> {
        let exe_path = self.resolve_executable_path()?;
        let desired = format_quoted_command(&exe_path)?;
        let stored = self.read_command()?;
        match decide_repair(stored.as_deref(), &desired, is_debug_build_path(&exe_path)) {
            RepairAction::Keep => Ok(false),
            RepairAction::Rewrite => self.write_command().map(|()| true),
        }
    }
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check_win32(status: WIN32_ERROR, operation: &str) -> Result<(), AppError> {
    if status == ERROR_SUCCESS {
        return Ok(());
    }
    Err(AppError::Registry(format!(
        "{operation} failed with Win32 error code {}",
        status.0
    )))
}
