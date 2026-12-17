// Cihaz kimliği normalizasyonu ve eşleştirme yardımcıları
// Device instance ID normalization and matching utilities

use crate::backend::fallback_names::unknown_display_name;

// Cihaz yolu ve WMI InstanceName farklılıklarını gidererek standart kimlik üretir
// Normalizes DisplayConfig paths and WMI InstanceName into a canonical uppercase key
pub fn normalize_instance_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let stripped = strip_device_prefix(trimmed);
    let segments = split_instance_segments(stripped)?;
    let (prefix, pnp, instance) = segments;

    let clean_instance = strip_trailing_index_suffix(instance);
    if prefix.is_empty() || pnp.is_empty() || clean_instance.is_empty() {
        return None;
    }

    Some(format!(
        "{}\\{}\\{}",
        prefix.to_ascii_uppercase(),
        pnp.to_ascii_uppercase(),
        clean_instance.to_ascii_uppercase()
    ))
}

// İki ham cihaz kimliğinin aynı fiziksel panele ait olup olmadığını kontrol eder
// Checks whether two raw device identifiers refer to the same physical display
pub fn instance_ids_match(left: &str, right: &str) -> bool {
    match (normalize_instance_id(left), normalize_instance_id(right)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

// Normalize edilmiş veya ham kimlikten PnP üretici kodunu (örn. BOE0B9E) çıkarır
// Extracts the PnP monitor code (e.g. BOE0B9E) from a raw or normalized ID
pub fn extract_pnp_id(raw: &str) -> Option<String> {
    let normalized = normalize_instance_id(raw)?;
    let mut parts = normalized.split('\\');
    let _prefix = parts.next()?;
    let pnp = parts.next()?;
    if pnp.is_empty() {
        None
    } else {
        Some(pnp.to_string())
    }
}

// Boş gelen dost adlar için PnP kodu veya GDI adına güvenli geri dönüş sağlar
// Provides a deterministic display name fallback when EDID friendly name is empty
pub fn resolve_display_name(friendly: &str, device_path: &str, gdi_name: &str) -> String {
    let clean_friendly = friendly.trim();
    if !clean_friendly.is_empty() {
        return clean_friendly.to_string();
    }
    if let Some(pnp) = extract_pnp_id(device_path) {
        return pnp;
    }
    let clean_gdi = gdi_name.trim().trim_start_matches("\\\\.\\");
    if !clean_gdi.is_empty() {
        return clean_gdi.to_string();
    }
    unknown_display_name()
}

// Win32 cihaz arayüzü öneklerini (\\?\, \\.\) temizler
// Strips Win32 device namespace prefixes (\\?\, \\.\)
fn strip_device_prefix(value: &str) -> &str {
    value
        .strip_prefix("\\\\?\\")
        .or_else(|| value.strip_prefix("\\\\.\\"))
        .unwrap_or(value)
}

// '#' (DisplayConfig) veya '\' (WMI) ayırıcısına göre ilk üç bileşeni ayırır
// Splits the first three identity segments from '#' (DisplayConfig) or '\' (WMI) paths
fn split_instance_segments(stripped: &str) -> Option<(&str, &str, &str)> {
    let delim = if stripped.contains('#') { '#' } else { '\\' };
    let mut parts = stripped.split(delim);
    let prefix = parts.next()?.trim();
    let pnp = parts.next()?.trim();
    let instance = parts.next()?.trim();
    Some((prefix, pnp, instance))
}

// WMI InstanceName sonundaki "_0" gibi sayısal alt indis ekini kaldırır
// Removes trailing numeric sub-index suffixes like "_0" appended by WMI
fn strip_trailing_index_suffix(instance: &str) -> &str {
    match instance.rsplit_once('_') {
        Some((head, tail)) if !head.is_empty() && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) => {
            head
        }
        _ => instance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_display_config_path_and_wmi_instance_name() {
        let display_config =
            r"\\?\DISPLAY#BOE0B9E#5&c450223&1&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        let wmi_name = r"DISPLAY\BOE0B9E\5&c450223&1&UID4353_0";

        let norm_dc = normalize_instance_id(display_config).unwrap();
        let norm_wmi = normalize_instance_id(wmi_name).unwrap();

        assert_eq!(norm_dc, r"DISPLAY\BOE0B9E\5&C450223&1&UID4353");
        assert_eq!(norm_wmi, r"DISPLAY\BOE0B9E\5&C450223&1&UID4353");
        assert!(instance_ids_match(display_config, wmi_name));
    }

    #[test]
    fn handles_mixed_case_and_multi_digit_wmi_suffix() {
        let raw = r"  display\auo21ed\4&1a2b3c&0&uid256_12  ";
        assert_eq!(
            normalize_instance_id(raw).as_deref(),
            Some(r"DISPLAY\AUO21ED\4&1A2B3C&0&UID256")
        );
    }

    #[test]
    fn preserves_non_numeric_underscores_in_instance_segment() {
        let raw = r"DISPLAY\LEN40A0\4&1234_REV&0&UID1_0";
        assert_eq!(
            normalize_instance_id(raw).as_deref(),
            Some(r"DISPLAY\LEN40A0\4&1234_REV&0&UID1")
        );
    }

    #[test]
    fn rejects_empty_or_incomplete_paths() {
        assert!(normalize_instance_id("").is_none());
        assert!(normalize_instance_id("   ").is_none());
        assert!(normalize_instance_id("DISPLAY\\ONLY_TWO").is_none());
        assert!(!instance_ids_match("DISPLAY\\A", "DISPLAY\\A"));
    }

    #[test]
    fn extracts_pnp_and_resolves_fallback_names() {
        let path = r"\\?\DISPLAY#H25T7#5&1111&0&UID256#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert_eq!(extract_pnp_id(path).as_deref(), Some("H25T7"));
        assert_eq!(resolve_display_name("H25T7", path, r"\\.\DISPLAY2"), "H25T7");
        assert_eq!(resolve_display_name("   ", path, r"\\.\DISPLAY2"), "H25T7");
        assert_eq!(resolve_display_name("", "invalid", r"\\.\DISPLAY2"), "DISPLAY2");
    }
}
