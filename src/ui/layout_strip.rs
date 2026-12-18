use crate::config::PresetsConfig;
use crate::ui::geometry::RectF;

// Kenar solması gösterimi için yarım piksel payı / Half-pixel slack before an edge fade is shown
const FADE_EPS: f32 = 0.5;

// Ön ayar film şeridi düzeni (pencere DIP koordinatları); karolar kaydırma kadar kaymış gelir
// Preset filmstrip layout in window DIPs; the tiles come already shifted by the scroll offset
#[derive(Debug, Clone)]
pub struct StripLayout {
    pub viewport: RectF,
    pub tiles: Vec<RectF>,
    pub scroll: f32,
    pub max_scroll: f32,
}

impl StripLayout {
    pub fn fade_left(&self) -> bool {
        self.scroll > FADE_EPS
    }

    pub fn fade_right(&self) -> bool {
        self.scroll < self.max_scroll - FADE_EPS
    }
}

fn content_width(cfg: &PresetsConfig, count: usize) -> f32 {
    count as f32 * cfg.tile_width + count.saturating_sub(1) as f32 * cfg.tile_gap
}

// Ön ayar yoksa şerit yoktur; kaydırma [0, max] aralığına sıkıştırılır
// No presets means no strip; the scroll is clamped into [0, max]
pub fn build_strip(cfg: &PresetsConfig, left: f32, top: f32, width: f32, count: usize, scroll: f32) -> Option<StripLayout> {
    if count == 0 {
        return None;
    }
    let max_scroll = (content_width(cfg, count) - width).max(0.0);
    let scroll = scroll.clamp(0.0, max_scroll);
    let tiles = (0..count)
        .map(|i| RectF::from_xywh(left + i as f32 * (cfg.tile_width + cfg.tile_gap) - scroll, top, cfg.tile_width, cfg.tile_height))
        .collect();
    Some(StripLayout { viewport: RectF::from_xywh(left, top, width, cfg.tile_height), tiles, scroll, max_scroll })
}

// Yalnızca görünür alandaki karo isabet alır / Only the part of a tile inside the viewport is hittable
pub fn hit_tile(strip: &StripLayout, x: f32, y: f32) -> Option<usize> {
    if !strip.viewport.contains(x, y) {
        return None;
    }
    strip.tiles.iter().position(|t| t.contains(x, y))
}

// Tekerlek yukarı = sola; adım ve sınır uygulanır / Wheel up scrolls left; step and bounds applied
pub fn wheel_scroll(scroll: f32, wheel_delta: i16, step: f32, max: f32) -> f32 {
    let dir = if wheel_delta >= 0 { -1.0 } else { 1.0 };
    (scroll + dir * step).clamp(0.0, max)
}

// Sürükleme eşiği aşılmadan kaydırma yok; sonra içerik işaretçiyi izler (ters yön)
// No scrolling before the drag threshold; afterwards the content follows the pointer
pub fn drag_scroll(start_scroll: f32, start_x: f32, x: f32, threshold: f32, max: f32, started: bool) -> Option<f32> {
    let dx = x - start_x;
    (started || dx.abs() > threshold).then(|| (start_scroll - dx).clamp(0.0, max))
}

// Odaklı karoyu görünür kılan en küçük kaydırma / Smallest scroll that reveals the focused tile
pub fn scroll_to_show(scroll: f32, index: usize, cfg: &PresetsConfig, viewport_w: f32, count: usize) -> f32 {
    let max = (content_width(cfg, count) - viewport_w).max(0.0);
    let left = index as f32 * (cfg.tile_width + cfg.tile_gap);
    let right = left + cfg.tile_width;
    let next = if left < scroll { left } else if right > scroll + viewport_w { right - viewport_w } else { scroll };
    next.clamp(0.0, max)
}
