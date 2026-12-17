use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::ui::d2d_helpers::draw_text;
use crate::ui::layout::RectF;

// Windows 11 Segoe Fluent Icons Unicode glif sabitleri / Windows 11 Segoe Fluent Icons glyph constants
const GLYPH_LAPTOP: &str = "\u{E770}";
const GLYPH_MONITOR: &str = "\u{E7F4}";
const GLYPH_LINK: &str = "\u{E71B}";
const GLYPH_REFRESH: &str = "\u{E72C}";
const GLYPH_SETTINGS: &str = "\u{E713}";
const GLYPH_BACK: &str = "\u{E72B}";
const GLYPH_DELETE: &str = "\u{E74D}";
const GLYPH_CHEVRON_DOWN: &str = "\u{E70D}";
const GLYPH_CHEVRON_UP: &str = "\u{E70E}";
const GLYPH_BRIGHTNESS: &str = "\u{E706}";

// Verilen glifi simge yazı tipiyle merkeze çizer / Draws a centered Segoe Fluent Icons glyph
fn draw_glyph(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    glyph: &str,
    brush: &ID2D1SolidColorBrush,
) {
    draw_text(rt, glyph, format, rect, brush);
}

// Dahili dizüstü ekran simgesi / Internal laptop display glyph
pub fn draw_laptop(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_LAPTOP, brush);
}

// Harici monitör simgesi / External monitor display glyph
pub fn draw_monitor(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_MONITOR, brush);
}

// Ekran bağlama/eşitleme zincir simgesi / Link or sync displays glyph
pub fn draw_link(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_LINK, brush);
}

// Yenileme simgesi / Refresh circular arrow glyph
pub fn draw_refresh(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_REFRESH, brush);
}

// Ayarlar dişli simgesi / Settings gear glyph
pub fn draw_gear(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_SETTINGS, brush);
}

// Geri dönüş oku simgesi / Back arrow glyph
pub fn draw_back_arrow(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_BACK, brush);
}

// Çöp kutusu silme simgesi / Trash delete glyph
pub fn draw_trash(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_glyph(rt, format, rect, GLYPH_DELETE, brush);
}

// Genişlet/daralt şevron simgesi / Expand or collapse chevron glyph
pub fn draw_chevron(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    expanded: bool,
    brush: &ID2D1SolidColorBrush,
) {
    let glyph = if expanded { GLYPH_CHEVRON_UP } else { GLYPH_CHEVRON_DOWN };
    draw_glyph(rt, format, rect, glyph, brush);
}

// Parlaklık (güneş) simgesi; tekerlek OSD'sinde kullanılır / Brightness sun glyph used by the wheel OSD
pub fn draw_brightness(
    rt: &ID2D1RenderTarget,
    format: &IDWriteTextFormat,
    rect: RectF,
    brush: &ID2D1SolidColorBrush,
) {
    draw_text(rt, GLYPH_BRIGHTNESS, format, rect, brush);
}
