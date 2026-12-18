use windows::core::PCWSTR;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};

use crate::config::ThemeConfig;
use crate::model::AppError;

// Metin formatlama için varsayılan yerel ayar (boş = kullanıcı yerel ayarı)
// Empty locale lets DirectWrite use the active Windows user locale
const EMPTY_LOCALE_UTF16: [u16; 1] = [0];

// Önbelleğe alınmış DirectWrite metin ve simge biçimleri / Cached DirectWrite text and icon formats
pub struct TextFormats {
    pub title_left: IDWriteTextFormat,
    pub body_left: IDWriteTextFormat,
    pub body_center: IDWriteTextFormat,
    pub value_right: IDWriteTextFormat,
    pub caption_left: IDWriteTextFormat,
    pub caption_center: IDWriteTextFormat,
    pub icon: IDWriteTextFormat,
    // Ön ayar karosu etiketi: ortalı, taşarsa "…" / Preset tile label: centered, ellipsis on overflow
    pub tile_label: IDWriteTextFormat,
}

impl TextFormats {
    pub fn new(dwrite: &IDWriteFactory, theme: &ThemeConfig) -> Result<Self, AppError> {
        let f = &theme.font_family;
        let icon_family = resolve_icon_font_family(
            dwrite,
            &theme.icon_font_family,
            &theme.icon_font_fallback,
        );
        let tile_label = create_text_format(dwrite, f, theme.font_sizes.caption, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?;
        set_ellipsis(dwrite, &tile_label);
        Ok(Self {
            title_left: create_text_format(dwrite, f, theme.font_sizes.title, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            body_left: create_text_format(dwrite, f, theme.font_sizes.body, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            body_center: create_text_format(dwrite, f, theme.font_sizes.body, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            value_right: create_text_format(dwrite, f, theme.font_sizes.title, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            caption_left: create_text_format(dwrite, f, theme.font_sizes.caption, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            caption_center: create_text_format(dwrite, f, theme.font_sizes.caption, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            icon: create_text_format(dwrite, icon_family, theme.icon_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            tile_label,
        })
    }
}

// Birincil simge yazı tipi kurulu değilse Windows 10 yedeğine (Segoe MDL2 Assets) düşer
// Probes system fonts and falls back to Windows 10 icon font when Segoe Fluent Icons is absent
pub fn resolve_icon_font_family<'a>(
    dwrite: &IDWriteFactory,
    primary: &'a str,
    fallback: &'a str,
) -> &'a str {
    if is_system_font_installed(dwrite, primary) {
        primary
    } else {
        fallback
    }
}

fn is_system_font_installed(dwrite: &IDWriteFactory, family: &str) -> bool {
    let mut collection: Option<IDWriteFontCollection> = None;
    // SAFETY: Out-pointer is valid; check_for_updates=false reads the cached system font list.
    if unsafe { dwrite.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return false;
    }
    let Some(collection) = collection else {
        return false;
    };
    let wide: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
    let mut index = 0u32;
    let mut exists = BOOL::default();
    // SAFETY: wide is NUL-terminated UTF-16 and output pointers are valid stack locals.
    unsafe { collection.FindFamilyName(PCWSTR(wide.as_ptr()), &mut index, &mut exists) }.is_ok()
        && exists.as_bool()
}

pub fn create_text_format(
    dwrite: &IDWriteFactory,
    font_family: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
) -> Result<IDWriteTextFormat, AppError> {
    let family_w: Vec<u16> = font_family.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: family_w and EMPTY_LOCALE_UTF16 are NUL-terminated UTF-16 slices.
    let fmt = unsafe {
        dwrite.CreateTextFormat(
            PCWSTR(family_w.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            PCWSTR(EMPTY_LOCALE_UTF16.as_ptr()),
        )
    }
    .map_err(|err| AppError::Ui(format!("CreateTextFormat failed: {err}")))?;

    // SAFETY: Setting alignment and wrapping on freshly created IDWriteTextFormat.
    unsafe {
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    }
    Ok(fmt)
}

// Tek satırlık metnin DIP cinsinden genişliğini DirectWrite ile ölçer
// Measures single-line text width in DIPs using DirectWrite text layout metrics
pub fn measure_text_width(
    dwrite: &IDWriteFactory,
    text: &str,
    format: &IDWriteTextFormat,
) -> f32 {
    const MAX_MEASURE_EXTENT: f32 = 1000.0;
    const FALLBACK_CHAR_WIDTH: f32 = 6.5;
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: Valid DirectWrite factory and text format; layout is scoped to this function.
    let layout = unsafe {
        dwrite.CreateTextLayout(&wide, format, MAX_MEASURE_EXTENT, MAX_MEASURE_EXTENT)
    };
    if let Ok(layout) = layout {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
            return metrics.widthIncludingTrailingWhitespace.ceil();
        }
    }
    (text.chars().count() as f32) * FALLBACK_CHAR_WIDTH
}

// Taşan metin "…" ile biter / Overflowing text ends with an ellipsis
fn set_ellipsis(dwrite: &IDWriteFactory, format: &IDWriteTextFormat) {
    let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
    // SAFETY: Valid factory and format; the sign object is reference counted by DirectWrite.
    unsafe {
        if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(format) {
            let _ = format.SetTrimming(&trimming, &sign);
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, DWRITE_FACTORY_TYPE_SHARED};

    use super::*;

    #[test]
    fn resolve_icon_font_family_falls_back_when_primary_missing() {
        let dwrite: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.unwrap();
        assert_eq!(
            resolve_icon_font_family(&dwrite, "Segoe UI", "Segoe MDL2 Assets"),
            "Segoe UI"
        );
        assert_eq!(
            resolve_icon_font_family(&dwrite, "NonExistentTwinkleFont999", "Segoe MDL2 Assets"),
            "Segoe MDL2 Assets"
        );
    }
}
