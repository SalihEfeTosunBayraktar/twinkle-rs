use std::path::Path;

use crate::model::AppError;

// Kayıt defteri değerinin düzeltilip düzeltilmeyeceği kararı
// Decision on whether the stored Run value must be rewritten
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairAction {
    Keep,
    Rewrite,
}

// Cargo hata ayıklama çıktısı yolu bölümü (iki ayırıcı biçimi)
// Cargo debug output path segments (both separator styles)
const DEBUG_SEGMENTS: [&str; 2] = ["\\target\\debug\\", "/target/debug/"];

// Boşluk içeren çalıştırılabilir dosya yollarını Windows Run anahtarı için tırnaklar
// Quotes executable paths containing spaces for safe Windows Run key execution
pub fn format_quoted_command(path: &Path) -> Result<String, AppError> {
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

// Yol cargo hata ayıklama derlemesine ait mi; böyle derlemeler Run anahtarına dokunmaz
// True for a cargo debug build path; such builds must never touch the Run key
pub fn is_debug_build_path(path: &Path) -> bool {
    let lowered = path.to_string_lossy().to_ascii_lowercase();
    DEBUG_SEGMENTS.iter().any(|seg| lowered.contains(seg))
}

// Saklı komut mevcut exe ile uyuşmuyorsa yeniden yazılmasını söyler; kayıtsız veya debug ise dokunmaz
// Says to rewrite when the stored command differs from the current exe; never when unset or debug
pub fn decide_repair(stored: Option<&str>, desired: &str, debug_build: bool) -> RepairAction {
    let Some(stored) = stored else {
        return RepairAction::Keep;
    };
    if debug_build || stored.trim().eq_ignore_ascii_case(desired.trim()) {
        return RepairAction::Keep;
    }
    RepairAction::Rewrite
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const CURRENT: &str = r#""C:\Apps\RustyTwinkles.exe""#;

    #[test]
    fn quoted_command_wraps_paths_with_spaces() {
        let path = PathBuf::from(r"C:\Program Files\RustyTwinkles\RustyTwinkles.exe");
        let cmd = format_quoted_command(&path).unwrap();
        assert_eq!(cmd, r#""C:\Program Files\RustyTwinkles\RustyTwinkles.exe""#);
    }

    #[test]
    fn quoted_command_rejects_empty_path() {
        let path = PathBuf::from("   ");
        assert!(format_quoted_command(&path).is_err());
    }

    #[test]
    fn stale_path_is_rewritten() {
        let stored = Some(r#""C:\Old\RustyTwinkles.exe""#);
        assert_eq!(decide_repair(stored, CURRENT, false), RepairAction::Rewrite);
    }

    #[test]
    fn matching_path_is_kept_ignoring_case() {
        let stored = Some(r#""c:\apps\RUSTYTWINKLES.exe""#);
        assert_eq!(decide_repair(stored, CURRENT, false), RepairAction::Keep);
    }

    #[test]
    fn missing_entry_is_never_created_by_repair() {
        assert_eq!(decide_repair(None, CURRENT, false), RepairAction::Keep);
    }

    #[test]
    fn debug_build_never_rewrites() {
        let stored = Some(r#""C:\Old\RustyTwinkles.exe""#);
        assert_eq!(decide_repair(stored, CURRENT, true), RepairAction::Keep);
    }

    #[test]
    fn detects_cargo_debug_paths_only() {
        assert!(is_debug_build_path(Path::new(r"C:\p\RustyTwinkles\target\debug\RustyTwinkles.exe")));
        assert!(is_debug_build_path(Path::new(r"C:\P\TARGET\DEBUG\deps\x.exe")));
        assert!(!is_debug_build_path(Path::new(r"C:\p\RustyTwinkles\target\release\RustyTwinkles.exe")));
        assert!(!is_debug_build_path(Path::new(r"C:\Apps\debug-tools\RustyTwinkles.exe")));
    }
}
