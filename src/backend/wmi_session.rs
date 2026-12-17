use std::cell::RefCell;

use windows::Win32::System::Wmi::IWbemServices;

use crate::backend::wmi_com::{connect_wmi_root, ComGuard};
use crate::model::AppError;

// İş parçacığı başına önbelleğe alınan COM + ROOT\WMI bağlantısı
// Per-thread cached COM initialization and ROOT\WMI connection
pub(crate) struct WmiSession {
    // Alan sırası önemli: önce servis bırakılır, sonra COM kapatılır
    // Field order matters: the service is released before COM is uninitialized
    pub(crate) services: IWbemServices,
    pub(crate) timeout_ms: u32,
    _com: ComGuard,
}

thread_local! {
    static SESSION: RefCell<Option<WmiSession>> = const { RefCell::new(None) };
}

fn open_session(timeout_ms: u32) -> Result<WmiSession, AppError> {
    let com = ComGuard::init()?;
    let services = connect_wmi_root()?;
    Ok(WmiSession {
        services,
        timeout_ms,
        _com: com,
    })
}

// Önbellekteki bağlantıyla çalıştırır; hata olursa bağlantıyı yenileyip bir kez daha dener
// Runs with the cached connection; on error reconnects once and retries
pub(crate) fn with_wmi<T>(
    timeout_ms: u32,
    op: impl Fn(&WmiSession) -> Result<T, AppError>,
) -> Result<T, AppError> {
    SESSION.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(session) = slot.as_ref() {
            if let Ok(value) = op(session) {
                return Ok(value);
            }
        }
        *slot = None;
        let session = open_session(timeout_ms)?;
        let result = op(&session);
        if result.is_ok() {
            *slot = Some(session);
        }
        result
    })
}
