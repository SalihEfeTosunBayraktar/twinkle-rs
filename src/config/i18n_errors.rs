use crate::config::i18n::StatusStrings;
use crate::model::AppError;

// Hata türünü kullanıcıya gösterilecek yerelleştirilmiş kısa metne eşler (ham İngilizce ayrıntı sızmaz)
// Maps an error kind to its localized user-facing message so raw English detail never reaches the UI
pub fn localized_error<'a>(err: &AppError, status: &'a StatusStrings) -> &'a str {
    match err {
        AppError::Config(_) => &status.error_config,
        AppError::DisplayDiscovery(_) => &status.error_discovery,
        AppError::BrightnessRead { .. } => &status.error_brightness_read,
        AppError::BrightnessWrite { .. } => &status.error_brightness_write,
        AppError::InvalidBrightness { .. } => &status.error_invalid_brightness,
        AppError::Registry(_) => &status.error_registry,
        AppError::Storage(_) => &status.error_storage,
        AppError::Ui(_) => &status.error_ui,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigBundle;
    use crate::model::Language;

    #[test]
    fn every_error_kind_maps_to_non_empty_text_in_both_languages() {
        let bundle = ConfigBundle::load_embedded().unwrap();
        let errors = [
            AppError::Config("x".into()),
            AppError::DisplayDiscovery("x".into()),
            AppError::BrightnessRead { monitor: "m".into(), reason: "r".into() },
            AppError::BrightnessWrite { monitor: "m".into(), reason: "r".into() },
            AppError::InvalidBrightness { value: 1, min: 2, max: 3 },
            AppError::Registry("x".into()),
            AppError::Storage("x".into()),
            AppError::Ui("x".into()),
        ];
        for lang in [Language::En, Language::Tr] {
            let status = &bundle.locales.for_language(lang).status;
            for err in &errors {
                let text = localized_error(err, status);
                assert!(!text.trim().is_empty(), "{err:?} {lang:?}");
                assert!(!text.contains(": "), "raw detail leaked: {text}");
            }
        }
    }

    #[test]
    fn turkish_text_differs_from_english() {
        let bundle = ConfigBundle::load_embedded().unwrap();
        let err = AppError::Registry("x".into());
        let en = localized_error(&err, &bundle.locales.en.status);
        let tr = localized_error(&err, &bundle.locales.tr.status);
        assert_ne!(en, tr);
    }
}
