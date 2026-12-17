use windows::Win32::Foundation::RECT;

use crate::config::{LocaleBundle, OsdConfig};
use crate::model::MonitorInfo;
use crate::ui::layout::RectF;

// Tam görünür OSD saydamlığı (BLENDFUNCTION.SourceConstantAlpha) / Fully visible OSD alpha
pub const OSD_OPAQUE_ALPHA: u8 = 255;

// OSD'de gösterilecek hedef adı ve parlaklık değeri / Target name and brightness shown by the OSD
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsdContent {
    pub target: Option<usize>,
    pub label: String,
    pub value: u8,
}

// OSD kartı içindeki öğe dikdörtgenleri (DIP) / Element rectangles inside the OSD card (DIPs)
#[derive(Debug, Clone, Copy)]
pub struct OsdLayout {
    pub icon: RectF,
    pub name: RectF,
    pub value: RectF,
    pub bar: RectF,
}

// Son etkinlikten geçen süreye göre saydamlık: boşta tam, sonra yumuşak sönme, bitince None
// Alpha for time since last activity: opaque while idle, smoothstep fade-out, None once gone
pub fn osd_alpha(elapsed_ms: u64, idle_ms: u64, fade_ms: u64) -> Option<u8> {
    if elapsed_ms < idle_ms {
        return Some(OSD_OPAQUE_ALPHA);
    }
    let into = elapsed_ms - idle_ms;
    if into >= fade_ms.max(1) {
        return None;
    }
    let t = into as f32 / fade_ms.max(1) as f32;
    let eased = t * t * (3.0 - 2.0 * t);
    Some(((1.0 - eased) * f32::from(OSD_OPAQUE_ALPHA)).round() as u8)
}

// Tepsi simgesinin üstüne, çalışma alanı içinde ortalar; üstte yer yoksa altına koyar
// Centers above the tray icon inside the work area; flips below when there is no room above
pub fn compute_osd_origin(tray: RECT, work: RECT, size: (i32, i32), gap: i32, margin: i32) -> (i32, i32) {
    let (w, h) = size;
    let min_x = work.left + margin;
    let max_x = (work.right - margin - w).max(min_x);
    let x = ((tray.left + tray.right) / 2 - w / 2).clamp(min_x, max_x);
    let min_y = work.top + margin;
    let max_y = (work.bottom - margin - h).max(min_y);
    let above = tray.top - gap - h;
    let y = if above >= min_y { above.min(max_y) } else { (tray.bottom + gap).clamp(min_y, max_y) };
    (x, y)
}

// Parlaklığı [min, max] aralığında 0..1 doluluk oranına çevirir / Maps brightness to a 0..1 bar fill
pub fn bar_fraction(value: u8, min: u8, max: u8) -> f32 {
    if max <= min {
        return 0.0;
    }
    (f32::from(value.clamp(min, max) - min) / f32::from(max - min)).clamp(0.0, 1.0)
}

pub fn osd_value_text(value: u8, locale: &LocaleBundle) -> String {
    format!("{value}{}", locale.flyout.percent_suffix)
}

// Kart içi yerleşim: sol simge, ad, sağda değer, altta ince çubuk / Icon, name, value row over a thin bar
pub fn osd_layout(cfg: &OsdConfig) -> OsdLayout {
    let pad = cfg.padding;
    let row_h = (cfg.height - pad * 2.0 - cfg.bar_gap - cfg.bar_height).max(1.0);
    let inner_w = cfg.width - pad * 2.0;
    let name_w = (inner_w - cfg.icon_width - cfg.value_width).max(1.0);
    OsdLayout {
        icon: RectF::from_xywh(pad, pad, cfg.icon_width, row_h),
        name: RectF::from_xywh(pad + cfg.icon_width, pad, name_w, row_h),
        value: RectF::from_xywh(cfg.width - pad - cfg.value_width, pad, cfg.value_width, row_h),
        bar: RectF::from_xywh(pad, pad + row_h + cfg.bar_gap, inner_w, cfg.bar_height),
    }
}

// Anlık görüntüden taban değer: tek monitör ya da tüm monitörlerin yuvarlanmış ortalaması
// Base value from the snapshot: one monitor, or the rounded mean across all monitors
fn snapshot_value(monitors: &[MonitorInfo], target: Option<usize>) -> u8 {
    if let Some(mon) = target.and_then(|idx| monitors.get(idx)) {
        return mon.brightness.value();
    }
    if monitors.is_empty() {
        return 0;
    }
    let sum: u32 = monitors.iter().map(|m| u32::from(m.brightness.value())).sum();
    ((sum as f32) / monitors.len() as f32).round() as u8
}

// Tekerlek adımı sonrası gösterilecek içeriği hesaplar; aynı hedefte süren OSD kendi değerinden devam eder
// Builds OSD content after a wheel step; a live OSD on the same target continues from its own value
pub fn osd_content(
    locale: &LocaleBundle,
    monitors: &[MonitorInfo],
    target: Option<usize>,
    delta: i16,
    live: Option<(Option<usize>, u8)>,
    bounds: (u8, u8),
) -> OsdContent {
    let target = target.filter(|idx| *idx < monitors.len());
    let base = match live {
        Some((live_target, value)) if live_target == target => value,
        _ => snapshot_value(monitors, target),
    };
    let next = (i32::from(base) + i32::from(delta)).clamp(i32::from(bounds.0), i32::from(bounds.1));
    let label = match target.and_then(|idx| monitors.get(idx)) {
        Some(mon) => mon.name.clone(),
        None => locale.flyout.all_displays.clone(),
    };
    OsdContent { target, label, value: next as u8 }
}
