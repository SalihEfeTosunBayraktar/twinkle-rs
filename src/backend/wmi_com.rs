use windows::core::{IUnknown, Interface, BSTR, PCWSTR, VARIANT};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Variant::VT_UI1;
use windows::Win32::System::Wmi::{
    IEnumWbemClassObject, IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator,
    WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
};

use crate::model::AppError;

// COM proxy kimlik doğrulama ve yetkilendirme sabitleri (rpcdce.h)
// COM proxy authentication and authorization constants (rpcdce.h)
const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

// İş parçacığı başına COM yaşam döngüsünü yöneten RAII koruyucu
// RAII guard managing per-thread COM initialization without leaking or clashing with STA
pub(crate) struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    pub(crate) fn init() -> Result<Self, AppError> {
        // SAFETY: CoInitializeEx is safe to call per thread; RPC_E_CHANGED_MODE is handled below.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            // İş parçacığı zaten STA olarak başlatılmış; tekrar kapatılmamalı
            // Thread already initialized as STA; reuse it without calling CoUninitialize
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(AppError::DisplayDiscovery(format!(
                "CoInitializeEx failed: {hr}"
            )))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Matches the successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

// ROOT\WMI ad alanına bağlanır ve güvenlik proxy ayarını uygular
// Connects to ROOT\WMI namespace and configures COM proxy impersonation blanket
pub(crate) fn connect_wmi_root() -> Result<IWbemServices, AppError> {
    // SAFETY: COM is initialized via ComGuard before creating WbemLocator.
    let locator: IWbemLocator = unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }
        .map_err(|err| AppError::DisplayDiscovery(format!("WbemLocator init failed: {err}")))?;

    // SAFETY: Standard WMI ConnectServer call to local ROOT\WMI namespace.
    let services = unsafe {
        locator.ConnectServer(
            &BSTR::from(r"ROOT\WMI"),
            &BSTR::default(),
            &BSTR::default(),
            &BSTR::default(),
            0,
            &BSTR::default(),
            None,
        )
    }
    .map_err(|err| AppError::DisplayDiscovery(format!("WMI ConnectServer failed: {err}")))?;

    apply_proxy_blanket(&services)?;

    Ok(services)
}

// Servis veya numaralandırıcı proxy'sine kimliğe bürünme seviyesini uygular
// Applies the impersonation blanket to a WMI service or enumerator proxy
fn apply_proxy_blanket<T: Interface>(proxy: &T) -> Result<(), AppError> {
    let unknown: IUnknown = proxy
        .cast()
        .map_err(|err| AppError::DisplayDiscovery(format!("proxy QueryInterface failed: {err}")))?;
    // SAFETY: proxy is a live COM interface on this thread; blanket values are the standard WMI set.
    unsafe {
        CoSetProxyBlanket(
            &unknown,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
    }
    .map_err(|err| AppError::DisplayDiscovery(format!("CoSetProxyBlanket failed: {err}")))
}

// İleri yönlü salt okunur WQL sorgusu çalıştırır
// Executes a forward-only WQL query against ROOT\WMI
pub(crate) fn exec_wql(
    services: &IWbemServices,
    query: &str,
) -> Result<IEnumWbemClassObject, AppError> {
    // SAFETY: Valid COM service interface and WQL query strings.
    let enumerator = unsafe {
        services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(query),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .map_err(|err| AppError::DisplayDiscovery(format!("WMI ExecQuery failed: {err}")))?;
    apply_proxy_blanket(&enumerator)?;
    Ok(enumerator)
}

// WMI numaralandırıcısındaki tüm satırları sınırlı beklemeyle toplar
// Drains all IWbemClassObject rows from a WMI enumerator with a bounded wait
pub(crate) fn collect_wmi_objects(
    enumerator: &IEnumWbemClassObject,
    timeout_ms: u32,
) -> Vec<IWbemClassObject> {
    let timeout = i32::try_from(timeout_ms).unwrap_or(i32::MAX);
    let mut rows = Vec::new();
    loop {
        let mut batch: [Option<IWbemClassObject>; 1] = [None];
        let mut returned = 0u32;
        // SAFETY: Single-element slice matches the buffer count passed to Next.
        let hr = unsafe { enumerator.Next(timeout, &mut batch, &mut returned) };
        if returned == 0 || hr.is_err() {
            break;
        }
        if let Some(obj) = batch[0].take() {
            rows.push(obj);
        }
    }
    rows
}

pub(crate) fn get_string_prop(obj: &IWbemClassObject, name: PCWSTR) -> Option<String> {
    let mut val = VARIANT::default();
    // SAFETY: Output VARIANT is properly initialized and dropped by Rust.
    unsafe { obj.Get(name, 0, &mut val, None, None).ok()? };
    BSTR::try_from(&val).ok().map(|s| s.to_string())
}

pub(crate) fn get_bool_prop(obj: &IWbemClassObject, name: PCWSTR) -> Option<bool> {
    let mut val = VARIANT::default();
    // SAFETY: Output VARIANT is properly initialized and dropped by Rust.
    unsafe { obj.Get(name, 0, &mut val, None, None).ok()? };
    bool::try_from(&val).ok()
}

pub(crate) fn get_u8_prop(obj: &IWbemClassObject, name: PCWSTR) -> Option<u8> {
    let mut val = VARIANT::default();
    // SAFETY: Output VARIANT is properly initialized and dropped by Rust.
    unsafe { obj.Get(name, 0, &mut val, None, None).ok()? };
    // SAFETY: Reading the discriminant vt of a valid VARIANT; bVal is active iff vt == VT_UI1.
    unsafe {
        let inner = &val.as_raw().Anonymous.Anonymous;
        if inner.vt == VT_UI1.0 {
            return Some(inner.Anonymous.bVal);
        }
    }
    i32::try_from(&val)
        .ok()
        .and_then(|v| u8::try_from(v).ok())
        .or_else(|| u32::try_from(&val).ok().and_then(|v| u8::try_from(v).ok()))
}
