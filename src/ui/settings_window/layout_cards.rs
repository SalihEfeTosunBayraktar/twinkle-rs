use crate::config::SettingsWindowConfig;
use crate::ui::draft::DraftField;
use crate::ui::settings_window::layout_grid::layout_grid;
use crate::ui::geometry::RectF;
use crate::ui::settings_window::page::{CardSpec, ControlId, ControlKind, PageItem};

// Kart metni ve boş durum iç ölçüleri (DIP) / Card text and empty state inner metrics in DIPs
const TITLE_H: f32 = 20.0;
const DESC_H: f32 = 18.0;
const WRAP_ROW_OFFSET: f32 = 6.0;
const WRAP_BOTTOM_PAD: f32 = 8.0;
const EMPTY_ICON_BOX: f32 = 56.0;
const EMPTY_TITLE_TOP: f32 = 84.0;
const EMPTY_TITLE_H: f32 = 30.0;
const EMPTY_DESC_TOP: f32 = 120.0;
const EMPTY_DESC_H: f32 = 44.0;
const EMPTY_TEXT_MAX_W: f32 = 480.0;

// Kontrolün dikdörtgeni ve parçaları (segmentler, anahtar etiketi+hap, kaydırıcı izi)
// Control rect plus its parts (segments, toggle label + pill, slider track)
#[derive(Debug, Clone, PartialEq)]
pub struct ControlLayout {
    pub id: ControlId,
    pub rect: RectF,
    pub parts: Vec<RectF>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardLayout {
    pub rect: RectF,
    pub glyph: Option<RectF>,
    pub title: RectF,
    pub desc: RectF,
    pub controls: Vec<ControlLayout>,
}

// İçerik öğesi düzeni; y, görünüm alanının üstüne göredir (kaydırma öncesi)
// Content item layout; y is relative to the viewport top before scrolling
#[derive(Debug, Clone, PartialEq)]
pub enum ItemLayout {
    Section(RectF),
    Card(CardLayout),
    Empty { icon: RectF, title: RectF, desc: RectF },
}

// Öğeleri yukarıdan aşağı dizer; (düzenler, içerik yüksekliği) döner
// Stacks items top to bottom; returns (layouts, content height)
pub fn layout_items(cfg: &SettingsWindowConfig, left: f32, width: f32, items: &[PageItem]) -> (Vec<ItemLayout>, f32) {
    let mut y = 0.0;
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let layout = match item {
            PageItem::Section(_) => {
                y += if idx == 0 { 0.0 } else { cfg.section_gap - cfg.card_gap };
                ItemLayout::Section(RectF::from_xywh(left, y, width, cfg.section_height))
            }
            PageItem::Card(card) | PageItem::Badged { card, .. } | PageItem::AppCard { card, .. } => ItemLayout::Card(layout_card(cfg, left, y, width, card)),
            PageItem::Grid { tiles, collapsed, .. } => ItemLayout::Card(layout_grid(cfg, left, y, width, (tiles, *collapsed))),
            PageItem::Collapsible { toggle, .. } => {
                y += if idx == 0 { 0.0 } else { cfg.section_gap - cfg.card_gap };
                ItemLayout::Card(header_layout(RectF::from_xywh(left, y, width, cfg.section_height), toggle.id))
            }
            PageItem::Empty { .. } => empty_layout(left, y, width),
        };
        y = item_bottom(&layout, cfg) + cfg.card_gap;
        out.push(layout);
    }
    (out, (y - cfg.card_gap).max(0.0) + cfg.content_bottom_pad)
}

// Başlık satırı tek bir tıklanabilir kontroldür / The header row is one clickable control
fn header_layout(rect: RectF, id: ControlId) -> CardLayout {
    let empty = RectF::from_xywh(rect.left, rect.bottom, rect.width(), 0.0);
    CardLayout { rect, glyph: None, title: rect, desc: empty, controls: vec![ControlLayout { id, rect, parts: vec![rect] }] }
}

fn item_bottom(layout: &ItemLayout, cfg: &SettingsWindowConfig) -> f32 {
    match layout {
        ItemLayout::Section(r) => r.bottom,
        ItemLayout::Card(c) => c.rect.bottom,
        ItemLayout::Empty { icon, .. } => icon.top + cfg.empty_height,
    }
}

fn empty_layout(left: f32, y: f32, width: f32) -> ItemLayout {
    let cx = left + width * 0.5;
    let text_w = width.min(EMPTY_TEXT_MAX_W);
    ItemLayout::Empty {
        icon: RectF::from_xywh(cx - EMPTY_ICON_BOX * 0.5, y + 12.0, EMPTY_ICON_BOX, EMPTY_ICON_BOX),
        title: RectF::from_xywh(cx - text_w * 0.5, y + EMPTY_TITLE_TOP, text_w, EMPTY_TITLE_H),
        desc: RectF::from_xywh(cx - text_w * 0.5, y + EMPTY_DESC_TOP, text_w, EMPTY_DESC_H),
    }
}

// Kontroller sağa yaslanır; metne yer kalmazsa alt satıra sarılır (Windows 11 SettingsCard gibi)
// Controls are right aligned; when the text gets too narrow they wrap below it (like a Win11 SettingsCard)
pub fn layout_card(cfg: &SettingsWindowConfig, left: f32, top: f32, width: f32, card: &CardSpec) -> CardLayout {
    let text_left = left + cfg.card_pad_x + if card.glyph.is_some() { cfg.card_icon_column } else { 0.0 };
    let right = left + width - cfg.card_pad_x;
    let widths: Vec<f32> = card.controls.iter().map(|c| control_width(cfg, &c.kind)).collect();
    let total = widths.iter().sum::<f32>() + cfg.control_gap * widths.len().saturating_sub(1) as f32;
    let inline_text_w = right - total - cfg.card_pad_x - text_left;
    let wrapped = !card.controls.is_empty() && inline_text_w < cfg.card_min_text_width;
    let rows = if wrapped { split_rows(&widths, right - text_left, cfg.control_gap) } else { std::iter::once(0..widths.len()).collect() };
    let row_pitch = cfg.control_height + cfg.control_gap;
    let extra_rows = rows.len().saturating_sub(1) as f32 * row_pitch;
    let (height, row_top, text_right) = if wrapped {
        let row_top = top + cfg.card_height - WRAP_ROW_OFFSET;
        (row_top + extra_rows + cfg.control_height + WRAP_BOTTOM_PAD + cfg.card_pad_x * 0.5 - top, row_top, right)
    } else {
        let row_top = top + (cfg.card_height - cfg.control_height) * 0.5;
        (cfg.card_height, row_top, right - total - cfg.card_pad_x)
    };
    let controls = place_controls(cfg, card, &widths, rows, (if wrapped { text_left } else { right - total }, row_top));
    let text_mid = top + cfg.card_height * 0.5;
    let (title, desc) = text_rects(text_left, (text_right - text_left).max(0.0), text_mid, card.description.is_empty());
    let glyph = card.glyph.map(|_| RectF::from_xywh(left + cfg.card_pad_x, top, cfg.card_icon_column - 16.0, cfg.card_height));
    CardLayout { rect: RectF::from_xywh(left, top, width, height), glyph, title, desc, controls }
}

// Satırlara bölünmüş kontrolleri yerleştirir; (x, y) ilk satırın başlangıcıdır
// Places the row-split controls; (x, y) is where the first row starts
fn place_controls(cfg: &SettingsWindowConfig, card: &CardSpec, widths: &[f32], rows: Vec<std::ops::Range<usize>>, (x0, y0): (f32, f32)) -> Vec<ControlLayout> {
    let mut controls = Vec::with_capacity(widths.len());
    for (r, row) in rows.into_iter().enumerate() {
        let mut x = x0;
        for i in row {
            let rect = RectF::from_xywh(x, y0 + r as f32 * (cfg.control_height + cfg.control_gap), widths[i], cfg.control_height);
            x += widths[i] + cfg.control_gap;
            controls.push(ControlLayout { id: card.controls[i].id, rect, parts: control_parts(cfg, &card.controls[i].kind, rect) });
        }
    }
    controls
}

// Sığmayan kontrolleri alt satırlara böler (açgözlü); her satır en az bir kontrol alır
// Splits controls that do not fit into extra rows (greedy); every row gets at least one control
fn split_rows(widths: &[f32], available: f32, gap: f32) -> Vec<std::ops::Range<usize>> {
    let mut rows = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, w) in widths.iter().enumerate() {
        if i > start && used + gap + w > available {
            rows.push(start..i);
            (start, used) = (i, 0.0);
        }
        used += if i == start { *w } else { gap + w };
    }
    rows.push(start..widths.len());
    rows
}

fn text_rects(x: f32, w: f32, mid: f32, no_desc: bool) -> (RectF, RectF) {
    if no_desc {
        return (RectF::from_xywh(x, mid - TITLE_H * 0.5, w, TITLE_H), RectF::from_xywh(x, mid, w, 0.0));
    }
    (RectF::from_xywh(x, mid - TITLE_H - 1.0, w, TITLE_H), RectF::from_xywh(x, mid + 1.0, w, DESC_H))
}

pub fn control_width(cfg: &SettingsWindowConfig, kind: &ControlKind) -> f32 {
    match kind {
        ControlKind::Toggle { .. } => cfg.toggle_label_width + cfg.control_gap + cfg.toggle_width,
        ControlKind::Segmented { labels, .. } => cfg.segment_width * labels.len() as f32,
        ControlKind::Slider { .. } => cfg.slider_width,
        ControlKind::TextInput { field: DraftField::Time | DraftField::EditTime | DraftField::EditOffset, .. } => cfg.time_input_width,
        ControlKind::TextInput { field: DraftField::Brightness | DraftField::EditBrightness, .. } => cfg.brightness_input_width,
        ControlKind::TextInput { field: DraftField::Latitude | DraftField::Longitude, .. } => cfg.coord_input_width,
        ControlKind::TextInput { field: DraftField::Offset, .. } => cfg.time_input_width,
        ControlKind::TextInput { field: DraftField::Name | DraftField::Rename, .. } => cfg.name_input_width,
        ControlKind::Button { label, .. } => {
            cfg.button_width.max(label.chars().count() as f32 * cfg.button_char_width + cfg.button_pad)
        }
        ControlKind::IconButton { .. } => cfg.icon_button_size,
        ControlKind::Dropdown { .. } => cfg.dropdown_width,
        ControlKind::Tile { .. } => cfg.picker_tile_size,
    }
}

fn control_parts(cfg: &SettingsWindowConfig, kind: &ControlKind, rect: RectF) -> Vec<RectF> {
    match kind {
        ControlKind::Toggle { .. } => {
            let pill_y = rect.center_y() - cfg.toggle_height * 0.5;
            vec![
                RectF::from_xywh(rect.left, rect.top, cfg.toggle_label_width, rect.height()),
                RectF::from_xywh(rect.right - cfg.toggle_width, pill_y, cfg.toggle_width, cfg.toggle_height),
            ]
        }
        ControlKind::Segmented { labels, .. } => (0..labels.len())
            .map(|i| RectF::from_xywh(rect.left + cfg.segment_width * i as f32, rect.top, cfg.segment_width, rect.height()))
            .collect(),
        _ => vec![rect],
    }
}
