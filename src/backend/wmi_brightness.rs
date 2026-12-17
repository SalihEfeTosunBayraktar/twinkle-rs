use std::ptr;

use windows::core::{w, BSTR, VARIANT};
use windows::Win32::System::Wmi::{IWbemClassObject, IWbemServices, WBEM_GENERIC_FLAG_TYPE};

use crate::backend::instance_id::{instance_ids_match, normalize_instance_id};
use crate::backend::wmi_com::{
    collect_wmi_objects, exec_wql, get_bool_prop, get_string_prop, get_u8_prop,
};
use crate::backend::wmi_session::{with_wmi, WmiSession};
use crate::model::{AppError, PERCENT_MAX};

// WMI üzerinden okunan tek bir dahili panel parlaklık örneği
// Single internal panel brightness sample read from root\wmi
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WmiBrightnessSample {
    pub instance_name: String,
    pub normalized_id: String,
    pub brightness: u8,
}

// Aktif tüm WmiMonitorBrightness örneklerini sorgular
// Queries all active WmiMonitorBrightness instances from root\wmi
pub fn query_wmi_brightness(timeout_ms: u32) -> Result<Vec<WmiBrightnessSample>, AppError> {
    with_wmi(timeout_ms, |session| {
        let enumerator = exec_wql(
            &session.services,
            "SELECT InstanceName, CurrentBrightness, Active FROM WmiMonitorBrightness",
        )?;
        let rows = collect_wmi_objects(&enumerator, session.timeout_ms);
        Ok(rows.iter().filter_map(parse_brightness_object).collect())
    })
}

// Belirli bir WMI panel örneğinin parlaklığını WmiSetBrightness ile günceller
// Updates a specific WMI panel instance using WmiMonitorBrightnessMethods::WmiSetBrightness
pub fn set_wmi_brightness(
    target_instance: &str,
    level: u8,
    timeout_ms: u32,
) -> Result<(), AppError> {
    let clamped = level.min(PERCENT_MAX);
    with_wmi(timeout_ms, |session| {
        exec_set_brightness(session, target_instance, clamped)
    })
}

fn exec_set_brightness(
    session: &WmiSession,
    target_instance: &str,
    level: u8,
) -> Result<(), AppError> {
    let services = &session.services;
    let obj_path = find_method_object_path(session, target_instance)?;
    let in_params = build_set_brightness_params(services, level)?;

    // SAFETY: All COM interfaces are valid on this initialized thread.
    unsafe {
        services.ExecMethod(
            &BSTR::from(obj_path.as_str()),
            &BSTR::from("WmiSetBrightness"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            &in_params,
            None,
            None,
        )
    }
    .map_err(|err| AppError::BrightnessWrite {
        monitor: target_instance.to_string(),
        reason: format!("WmiSetBrightness failed: {err}"),
    })
}

// Tek bir WmiMonitorBrightness satırından kimlik ve parlaklık değerini okur
// Extracts normalized identity and brightness percentage from one WMI row
fn parse_brightness_object(obj: &IWbemClassObject) -> Option<WmiBrightnessSample> {
    if let Some(active) = get_bool_prop(obj, w!("Active")) {
        if !active {
            return None;
        }
    }
    let instance_name = get_string_prop(obj, w!("InstanceName"))?;
    let brightness = get_u8_prop(obj, w!("CurrentBrightness"))?.min(PERCENT_MAX);
    let normalized_id =
        normalize_instance_id(&instance_name).unwrap_or_else(|| instance_name.to_ascii_uppercase());

    Some(WmiBrightnessSample {
        instance_name,
        normalized_id,
        brightness,
    })
}

// WmiSetBrightness metodunu çağırabilmek için eşleşen __PATH değerini bulur
// Resolves the exact WMI __PATH of the matching WmiMonitorBrightnessMethods instance
fn find_method_object_path(
    session: &WmiSession,
    target_instance: &str,
) -> Result<String, AppError> {
    let enumerator = exec_wql(
        &session.services,
        "SELECT InstanceName, __PATH FROM WmiMonitorBrightnessMethods",
    )?;
    for obj in collect_wmi_objects(&enumerator, session.timeout_ms) {
        let Some(name) = get_string_prop(&obj, w!("InstanceName")) else {
            continue;
        };
        if name.eq_ignore_ascii_case(target_instance) || instance_ids_match(&name, target_instance) {
            if let Some(path) = get_string_prop(&obj, w!("__PATH")) {
                return Ok(path);
            }
        }
    }

    Err(AppError::BrightnessWrite {
        monitor: target_instance.to_string(),
        reason: "matching WmiMonitorBrightnessMethods instance not found".to_string(),
    })
}

// WmiSetBrightness giriş parametre nesnesini (Timeout=0, Brightness=level) oluşturur
// Builds the WmiSetBrightness input parameter object with Timeout=0 and Brightness=level
fn build_set_brightness_params(
    services: &IWbemServices,
    level: u8,
) -> Result<IWbemClassObject, AppError> {
    let class_obj = fetch_method_class(services)?;
    let mut in_def: Option<IWbemClassObject> = None;
    // SAFETY: Retrieves method signature for WmiSetBrightness; out-params pointer is null.
    unsafe { class_obj.GetMethod(w!("WmiSetBrightness"), 0, &mut in_def, ptr::null_mut()) }
        .map_err(|err| AppError::BrightnessWrite {
            monitor: "WMI".to_string(),
            reason: format!("GetMethod WmiSetBrightness failed: {err}"),
        })?;

    let in_def = in_def.ok_or_else(|| AppError::BrightnessWrite {
        monitor: "WMI".to_string(),
        reason: "WmiSetBrightness input schema was null".to_string(),
    })?;
    // SAFETY: Spawns an editable parameter instance from the method input schema.
    let in_params = unsafe { in_def.SpawnInstance(0) }.map_err(|err| AppError::BrightnessWrite {
        monitor: "WMI".to_string(),
        reason: format!("SpawnInstance failed: {err}"),
    })?;

    populate_set_brightness_params(&in_params, level)?;
    Ok(in_params)
}

fn fetch_method_class(services: &IWbemServices) -> Result<IWbemClassObject, AppError> {
    let mut class_obj: Option<IWbemClassObject> = None;
    // SAFETY: Fetches WmiMonitorBrightnessMethods class definition from ROOT\WMI.
    unsafe {
        services.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            Some(&mut class_obj),
            None,
        )
    }
    .map_err(|err| AppError::BrightnessWrite {
        monitor: "WMI".to_string(),
        reason: format!("GetObject WmiMonitorBrightnessMethods failed: {err}"),
    })?;

    class_obj.ok_or_else(|| AppError::BrightnessWrite {
        monitor: "WMI".to_string(),
        reason: "WmiMonitorBrightnessMethods class object was null".to_string(),
    })
}

fn populate_set_brightness_params(
    in_params: &IWbemClassObject,
    level: u8,
) -> Result<(), AppError> {
    // WMI Otomasyon kurallarına göre CIM_UINT32 parametreleri VT_I4 (i32) olarak geçilmelidir; VT_UI4 WBEM_E_TYPE_MISMATCH verir.
    // Per WMI Automation rules, CIM_UINT32 method parameters must be passed as VT_I4 (i32); VT_UI4 fails with WBEM_E_TYPE_MISMATCH.
    let timeout = VARIANT::from(0i32);
    let brightness = VARIANT::from(level);
    // SAFETY: Valid VARIANT values matching WMI uint32 (VT_I4) Timeout and uint8 (VT_UI1) Brightness.
    unsafe { in_params.Put(w!("Timeout"), 0, &timeout, 0) }.map_err(|err| {
        AppError::BrightnessWrite {
            monitor: "WMI".to_string(),
            reason: format!("Put Timeout param failed: {err}"),
        }
    })?;
    // SAFETY: Valid VARIANT value for uint8 Brightness.
    unsafe { in_params.Put(w!("Brightness"), 0, &brightness, 0) }.map_err(|err| {
        AppError::BrightnessWrite {
            monitor: "WMI".to_string(),
            reason: format!("Put Brightness param failed: {err}"),
        }
    })
}
