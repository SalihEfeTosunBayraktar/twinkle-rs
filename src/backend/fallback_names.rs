use std::sync::RwLock;

use crate::config::{ConfigBundle, StatusStrings};

// Keşifte ad bulunamadığında kullanılan yerelleştirilmiş yedek monitör adları
// Localized fallback monitor names used when discovery yields no usable name
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackNames {
    pub internal_display: String,
    pub unknown_display: String,
}

impl FallbackNames {
    pub fn from_status(status: &StatusStrings) -> Self {
        Self {
            internal_display: status.internal_display.clone(),
            unknown_display: status.unknown_display.clone(),
        }
    }
}

static NAMES: RwLock<Option<FallbackNames>> = RwLock::new(None);

// Etkin dil değiştiğinde çağrılır; sonraki keşifler yeni adları kullanır
// Call on startup and language change; later discoveries use the new names
pub fn set_fallback_names(status: &StatusStrings) {
    if let Ok(mut guard) = NAMES.write() {
        *guard = Some(FallbackNames::from_status(status));
    }
}

fn current() -> FallbackNames {
    if let Some(names) = NAMES.read().ok().and_then(|g| g.clone()) {
        return names;
    }
    // Ayarlanmadıysa gömülü dil paketine düşer; dil her zaman config/locales'ten gelir
    // Unset: fall back to the embedded default locale; text always comes from config/locales
    let bundle = ConfigBundle::load_embedded().ok();
    let status = bundle.as_ref().map(|b| &b.locales.en.status);
    status.map(FallbackNames::from_status).unwrap_or(FallbackNames {
        internal_display: String::new(),
        unknown_display: String::new(),
    })
}

pub fn internal_display_name() -> String {
    current().internal_display
}

pub fn unknown_display_name() -> String {
    current().unknown_display
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_locale_status_strings() {
        let bundle = ConfigBundle::load_embedded().unwrap();
        let tr = FallbackNames::from_status(&bundle.locales.tr.status);
        assert_eq!(tr.internal_display, "Dahili Ekran");
        assert_eq!(tr.unknown_display, "Ekran");
        let en = FallbackNames::from_status(&bundle.locales.en.status);
        assert_eq!(en.internal_display, "Internal Display");
    }
}
