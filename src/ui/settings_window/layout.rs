use crate::config::SettingsWindowConfig;
use crate::ui::geometry::RectF;
pub use crate::ui::settings_window::layout_cards::{CardLayout, ControlLayout, ItemLayout};
use crate::ui::settings_window::layout_cards::layout_items;
use crate::ui::settings_window::page::PageItem;

// Başlık metninin üst boşluğu (DIP) / Page title top inset in DIPs
const TITLE_INSET_Y: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct NavLayout {
    pub compact: bool,
    pub width: f32,
    pub items: Vec<RectF>,
}

// Pencerenin tamamı: sol gezinme, sabit sayfa başlığı, kaydırılabilir içerik
// Whole window: left navigation, fixed page title and scrollable content
#[derive(Debug, Clone, PartialEq)]
pub struct WindowLayout {
    pub width: f32,
    pub height: f32,
    pub nav: NavLayout,
    pub title: RectF,
    pub viewport: RectF,
    pub items: Vec<ItemLayout>,
    pub content_height: f32,
}

// Kontrol başvurusu: içerik öğesi ve öğedeki kontrol dizini / Control reference: content item and control index
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlRef {
    pub item: usize,
    pub control: usize,
}

// Odak/hover hedefi / Focusable or hoverable target
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwTarget {
    Nav(usize),
    Control(ControlRef),
}

// İsabet: hedef + seçenek (segment dizini, diğerlerinde 0) / Hit: target plus option (segment index, else 0)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub target: SwTarget,
    pub option: usize,
}

pub fn compute_window_layout(
    cfg: &SettingsWindowConfig,
    size: (f32, f32),
    page_count: usize,
    items: &[PageItem],
) -> WindowLayout {
    let (width, height) = size;
    let nav = layout_nav(cfg, width, page_count);
    let content_left = nav.width + cfg.content_pad_x;
    let content_w = (width - nav.width - cfg.content_pad_x * 2.0).clamp(0.0, cfg.content_max_width);
    let title = RectF::from_xywh(content_left, TITLE_INSET_Y, content_w, cfg.header_height - TITLE_INSET_Y * 2.0);
    let viewport = RectF::from_xywh(nav.width, cfg.header_height, (width - nav.width).max(0.0), (height - cfg.header_height).max(0.0));
    let (items, content_height) = layout_items(cfg, content_left, content_w, items);
    WindowLayout { width, height, nav, title, viewport, items, content_height }
}

// Dar pencerede gezinme yalnız simgelere daralır (Windows 11 NavigationView kompakt modu)
// In a narrow window the navigation collapses to icons only (Win11 NavigationView compact mode)
pub fn layout_nav(cfg: &SettingsWindowConfig, window_w: f32, count: usize) -> NavLayout {
    let compact = window_w < cfg.nav_compact_below;
    let width = if compact { cfg.nav_compact_width } else { cfg.nav_width };
    let item_w = (width - cfg.nav_pad * 2.0).max(0.0);
    let items = (0..count)
        .map(|i| {
            let y = cfg.nav_pad + (cfg.nav_item_height + cfg.nav_item_gap) * i as f32;
            RectF::from_xywh(cfg.nav_pad, y, item_w, cfg.nav_item_height)
        })
        .collect();
    NavLayout { compact, width, items }
}

// Pencere koordinatındaki noktayı hedefe çevirir; içerik kaydırması hesaba katılır
// Maps a window-space point to a target, accounting for the content scroll offset
pub fn hit_test(layout: &WindowLayout, x: f32, y: f32, scroll: f32) -> Option<Hit> {
    if let Some(idx) = layout.nav.items.iter().position(|r| r.contains(x, y)) {
        return Some(Hit { target: SwTarget::Nav(idx), option: 0 });
    }
    if !layout.viewport.contains(x, y) {
        return None;
    }
    let cy = y - layout.viewport.top + scroll;
    layout.items.iter().enumerate().find_map(|(item, it)| {
        let ItemLayout::Card(card) = it else { return None };
        card.controls.iter().enumerate().find_map(|(control, c)| {
            if !c.rect.contains(x, cy) {
                return None;
            }
            let option = c.parts.iter().position(|p| p.contains(x, cy)).unwrap_or(0);
            Some(Hit { target: SwTarget::Control(ControlRef { item, control }), option })
        })
    })
}

impl WindowLayout {
    pub fn control(&self, r: ControlRef) -> Option<&ControlLayout> {
        match self.items.get(r.item)? {
            ItemLayout::Card(card) => card.controls.get(r.control),
            _ => None,
        }
    }

    // İçerik koordinatındaki dikdörtgeni pencere koordinatına taşır / Content-space rect to window space
    pub fn to_window(&self, r: RectF, scroll: f32) -> RectF {
        let dy = self.viewport.top - scroll;
        RectF { top: r.top + dy, bottom: r.bottom + dy, ..r }
    }

    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.viewport.height()).max(0.0)
    }
}
