use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, REG_SZ,
};

use crate::config::AppConfig;
use crate::model::AppError;
use crate::ports::AutostartGateway;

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
            let exe_path = self.resolve_executable_path()?;
            let command = format_quoted_command(&exe_path)?;
            let wide_cmd = to_wide_null(&command);
            let byte_len = wide_cmd.len() * std::mem::size_of::<u16>();
            let key = self.create_or_open_key()?;
            // SAFETY: wide_cmd is valid NUL-terminated UTF-16 backing the byte slice.
            let bytes =
                unsafe { std::slice::from_raw_parts(wide_cmd.as_ptr().cast::<u8>(), byte_len) };
            let status = unsafe {
                RegSetValueExW(
                    key.0,
                    PCWSTR(value_name.as_ptr()),
                    0,
                    REG_SZ,
                    Some(bytes),
                )
            };
            return check_win32(status, "RegSetValueExW");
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
}

// Boşluk içeren çalıştırılabilir dosya yollarını Windows Run anahtarı için tırnaklar
// Quotes executable paths containing spaces for safe Windows Run key execution
fn format_quoted_command(path: &Path) -> Result<String, AppError> {
    let raw = path
        .to_str()
        .ok_or_else(|| AppError::Registry("executable path is not valid UTF-8".into()))?
        .trim();
    if raw.is_empty() {
        return Err(AppError::Registry("executable path cannot be empty".into()));
    }
    let unquoted = raw.trim_matches('"');
    Ok(format!("\"{unquoted}\""))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_command_wraps_paths_with_spaces() {
        let path = PathBuf::from(r"C:\Program Files\Twinkle RS\twinkle-rs.exe");
        let cmd = format_quoted_command(&path).unwrap();
        assert_eq!(cmd, r#""C:\Program Files\Twinkle RS\twinkle-rs.exe""#);
    }

    #[test]
    fn quoted_command_rejects_empty_path() {
        let path = PathBuf::from("   ");
        assert!(format_quoted_command(&path).is_err());
    }
}
