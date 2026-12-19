use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_WRAP,
};

use crate::config::{RgbaColor, SettingsPalette, ThemeConfig, ThemePalette};
use crate::model::AppError;
use crate::ui::d2d_helpers::{create_brush, create_text_format, resolve_icon_font_family};

// Metin seçimi vurgusu saydamlığı / Text selection highlight opacity
const SELECTION_ALPHA: f32 = 0.35;

// Ayarlar penceresi DirectWrite biçimleri / DirectWrite formats of the settings window
pub struct SwFormats {
    pub page_title: IDWriteTextFormat,
    pub section: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub body_center: IDWriteTextFormat,
    pub body_trailing: IDWriteTextFormat,
    pub caption: IDWriteTextFormat,
    pub nav_icon: IDWriteTextFormat,
    pub card_icon: IDWriteTextFormat,
    pub control_icon: IDWriteTextFormat,
    pub empty_icon: IDWriteTextFormat,
    pub empty_title: IDWriteTextFormat,
    pub empty_desc: IDWriteTextFormat,
    // Uygulama seçici: iletişim başlığı, sarılan gövde metni ve küçük glif / App picker: dialog title, wrapping body text, small glyph
    pub dialog_title: IDWriteTextFormat,
    pub body_wrap: IDWriteTextFormat,
    pub small_icon: IDWriteTextFormat,
}

impl SwFormats {
    pub fn new(dwrite: &IDWriteFactory, theme: &ThemeConfig) -> Result<Self, AppError> {
        let fs = &theme.settings_window.fonts;
        let icon = resolve_icon_font_family(dwrite, &theme.icon_font_family, &theme.icon_font_fallback);
        let text = |size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT| {
            let f = create_text_format(dwrite, &theme.font_family, size, weight, align)?;
            set_ellipsis(dwrite, &f);
            Ok::<_, AppError>(f)
        };
        let glyph = |size: f32| create_text_format(dwrite, icon, size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER);
        let wrapping = |align: DWRITE_TEXT_ALIGNMENT| {
            let f = create_text_format(dwrite, &theme.font_family, fs.body_size, DWRITE_FONT_WEIGHT_NORMAL, align)?;
            // SAFETY: Freshly created format owned by this struct.
            unsafe { let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP); }
            Ok::<_, AppError>(f)
        };
        Ok(Self {
            page_title: text(fs.page_title_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            section: text(fs.section_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            body: text(fs.body_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            body_center: text(fs.body_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            body_trailing: text(fs.body_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            caption: text(fs.caption_size, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            nav_icon: glyph(fs.nav_icon_size)?,
            card_icon: glyph(fs.card_icon_size)?,
            control_icon: glyph(fs.control_icon_size)?,
            empty_icon: glyph(fs.empty_icon_size)?,
            empty_title: text(fs.empty_title_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            empty_desc: wrapping(DWRITE_TEXT_ALIGNMENT_CENTER)?,
            dialog_title: text(fs.picker_title_size, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            body_wrap: wrapping(DWRITE_TEXT_ALIGNMENT_LEADING)?,
            small_icon: glyph(fs.caption_size)?,
        })
    }
}

// Taşan metin kırpılmak yerine "…" ile biter / Overflowing text ends with an ellipsis instead of a hard cut
fn set_ellipsis(dwrite: &IDWriteFactory, format: &IDWriteTextFormat) {
    let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
    // SAFETY: Valid factory and format; the sign object is reference counted by DirectWrite.
    unsafe {
        if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(format) {
            let _ = format.SetTrimming(&trimming, &sign);
        }
    }
}

// Ayarlar penceresi fırçaları (ortak palet + Windows 11 yüzeyleri) / Brushes: shared palette + Win11 surfaces
pub struct SwBrushes {
    pub background: ID2D1SolidColorBrush,
    pub card: ID2D1SolidColorBrush,
    pub card_border: ID2D1SolidColorBrush,
    pub nav_hover: ID2D1SolidColorBrush,
    pub nav_selected: ID2D1SolidColorBrush,
    pub control: ID2D1SolidColorBrush,
    pub control_hover: ID2D1SolidColorBrush,
    pub control_pressed: ID2D1SolidColorBrush,
    pub control_border: ID2D1SolidColorBrush,
    pub control_strong: ID2D1SolidColorBrush,
    pub text_on_accent: ID2D1SolidColorBrush,
    pub focus: ID2D1SolidColorBrush,
    pub scrollbar: ID2D1SolidColorBrush,
    pub text_pri: ID2D1SolidColorBrush,
    pub text_sec: ID2D1SolidColorBrush,
    pub accent: ID2D1SolidColorBrush,
    pub accent_hover: ID2D1SolidColorBrush,
    pub selection: ID2D1SolidColorBrush,
    pub invalid: ID2D1SolidColorBrush,
    pub thumb: ID2D1SolidColorBrush,
    pub tooltip: ID2D1SolidColorBrush,
}

impl SwBrushes {
    pub fn new(rt: &ID2D1RenderTarget, p: &ThemePalette, s: &SettingsPalette) -> Result<Self, AppError> {
        let b = |c: RgbaColor| create_brush(rt, c);
        Ok(Self {
            background: b(s.background)?, card: b(s.card)?, card_border: b(s.card_border)?,
            nav_hover: b(s.nav_hover)?, nav_selected: b(s.nav_selected)?, control: b(s.control)?,
            control_hover: b(s.control_hover)?, control_pressed: b(s.control_pressed)?,
            control_border: b(s.control_border)?, control_strong: b(s.control_strong)?,
            text_on_accent: b(s.text_on_accent)?, focus: b(s.focus_outer)?, scrollbar: b(s.scrollbar)?,
            text_pri: b(p.text_primary)?, text_sec: b(p.text_secondary)?, accent: b(p.accent)?,
            accent_hover: b(p.accent_hover)?, selection: b(RgbaColor { a: SELECTION_ALPHA, ..p.accent })?,
            invalid: b(p.status_offline)?, thumb: b(p.thumb_fill)?, tooltip: b(p.surface_elevated)?,
        })
    }
}
