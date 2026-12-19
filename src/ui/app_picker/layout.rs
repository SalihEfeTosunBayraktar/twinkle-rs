use std::ops::Range;

use crate::config::AppPickerConfig;
use crate::ui::app_picker::state::PickerHit;
use crate::ui::geometry::RectF;

// Seçici penceresinin sabit bölgeleri (DIP, istemci alanı) / Fixed regions of the picker window (DIPs, client area)
#[derive(Debug, Clone, Copy)]
pub struct PickerLayout {
    pub width: f32,
    pub height: f32,
    pub title: RectF,
    pub subtitle: RectF,
    pub search: RectF,
    pub list: RectF,
    pub footer: RectF,
    pub browse: RectF,
    pub add: RectF,
    pub cancel: RectF,
    pub row_height: f32,
}

impl PickerLayout {
    pub fn compute(cfg: &AppPickerConfig, (width, height): (f32, f32)) -> Self {
        let (pad, inner_w) = (cfg.pad, (width - cfg.pad * 2.0).max(0.0));
        let title = RectF::from_xywh(pad, pad, inner_w, cfg.title_height);
        let subtitle = RectF::from_xywh(pad, title.bottom, inner_w, cfg.subtitle_height);
        let search = RectF::from_xywh(pad, subtitle.bottom + cfg.gap, inner_w, cfg.search_height);
        let footer = RectF::from_xywh(0.0, (height - cfg.footer_height).max(search.bottom), width, cfg.footer_height);
        let list = RectF { left: pad, top: search.bottom + cfg.gap, right: width - pad, bottom: (footer.top - cfg.gap).max(search.bottom + cfg.gap) };
        let button_y = footer.center_y() - cfg.button_height * 0.5;
        let cancel = RectF::from_xywh(width - pad - cfg.button_width, button_y, cfg.button_width, cfg.button_height);
        let add = RectF::from_xywh(cancel.left - cfg.button_gap - cfg.wide_button_width, button_y, cfg.wide_button_width, cfg.button_height);
        let browse = RectF::from_xywh(pad, button_y, cfg.button_width, cfg.button_height);
        Self { width, height, title, subtitle, search, list, footer, browse, add, cancel, row_height: cfg.row_height }
    }

    pub fn max_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * self.row_height - self.list.height()).max(0.0)
    }

    // Satırın pencere koordinatındaki dikdörtgeni / A row's rectangle in window coordinates
    pub fn row_rect(&self, row: usize, scroll: f32) -> RectF {
        RectF::from_xywh(self.list.left, self.list.top + row as f32 * self.row_height - scroll, self.list.width(), self.row_height)
    }

    // Görünür alana (kısmen) giren satırlar / Rows that (partly) fall inside the viewport
    pub fn visible_rows(&self, rows: usize, scroll: f32) -> Range<usize> {
        let first = (scroll / self.row_height).floor().max(0.0) as usize;
        let last = ((scroll + self.list.height()) / self.row_height).ceil() as usize;
        first.min(rows)..last.min(rows)
    }

    // Satırı görünür alana getiren kaydırma / Scroll that brings a row into view
    pub fn reveal(&self, row: usize, scroll: f32, rows: usize) -> f32 {
        let top = row as f32 * self.row_height;
        let s = if top < scroll { top } else if top + self.row_height > scroll + self.list.height() { top + self.row_height - self.list.height() } else { scroll };
        s.clamp(0.0, self.max_scroll(rows))
    }

    pub fn hit(&self, x: f32, y: f32, rows: usize, scroll: f32) -> Option<PickerHit> {
        let fixed = [(self.search, PickerHit::Search), (self.browse, PickerHit::Browse), (self.add, PickerHit::Add), (self.cancel, PickerHit::Cancel)];
        if let Some((_, hit)) = fixed.iter().find(|(r, _)| r.contains(x, y)) {
            return Some(*hit);
        }
        if !self.list.contains(x, y) {
            return None;
        }
        let row = ((y - self.list.top + scroll) / self.row_height).floor() as usize;
        (row < rows).then_some(PickerHit::Row(row))
    }
}
