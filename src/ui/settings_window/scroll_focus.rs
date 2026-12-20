use crate::ui::geometry::RectF;
use crate::ui::settings_window::layout::{ControlRef, ItemLayout, SwTarget, WindowLayout};

// Odak görünür kalsın diye kenarda bırakılan pay (DIP) / Margin kept around a focused control when scrolling it into view
const FOCUS_SCROLL_MARGIN: f32 = 12.0;

pub fn clamp_scroll(scroll: f32, max_scroll: f32) -> f32 {
    scroll.clamp(0.0, max_scroll.max(0.0))
}

// Tekerlek: pozitif çentik yukarı kaydırır / Wheel: positive notches scroll up
pub fn wheel_scroll(scroll: f32, notches: f32, step: f32, max_scroll: f32) -> f32 {
    clamp_scroll(scroll - notches * step, max_scroll)
}

// Dikdörtgen görünüm alanı içinde kalacak en küçük kaydırma / Smallest scroll change that brings rect into view
pub fn ensure_visible(scroll: f32, rect: RectF, viewport_h: f32, max_scroll: f32) -> f32 {
    let top = rect.top - FOCUS_SCROLL_MARGIN;
    let bottom = rect.bottom + FOCUS_SCROLL_MARGIN;
    let next = if top < scroll {
        top
    } else if bottom > scroll + viewport_h {
        bottom - viewport_h
    } else {
        scroll
    };
    clamp_scroll(next, max_scroll)
}

// Sekme sırası: gezinme öğeleri, sonra içerikteki tüm kontroller / Tab order: nav items, then every content control
pub fn focus_order(layout: &WindowLayout) -> Vec<SwTarget> {
    let nav = (0..layout.nav.items.len()).map(SwTarget::Nav);
    let controls = layout.items.iter().enumerate().flat_map(|(item, it)| {
        // Gizli (boş dikdörtgenli) karolar sekme sırasına girmez / Hidden (empty-rect) tiles stay out of the tab order
        let shown = match it {
            ItemLayout::Card(card) => card.controls.iter().enumerate().filter(|(_, c)| c.rect.width() > 0.0).map(|(i, _)| i).collect(),
            _ => Vec::new(),
        };
        shown.into_iter().map(move |control| SwTarget::Control(ControlRef { item, control }))
    });
    nav.chain(controls).collect()
}

// Sıradaki/önceki odak hedefi (sarar); odak yoksa ilk veya son / Next or previous focus target with wrap
pub fn step_focus(order: &[SwTarget], current: Option<SwTarget>, forward: bool) -> Option<SwTarget> {
    if order.is_empty() {
        return None;
    }
    let len = order.len();
    let next = match current.and_then(|c| order.iter().position(|o| *o == c)) {
        None if forward => 0,
        None => len - 1,
        Some(i) if forward => (i + 1) % len,
        Some(i) => (i + len - 1) % len,
    };
    Some(order[next])
}

// İçerik kontrolleri arasında hareket (gezinmeye taşmaz) / Moves among content controls only (does not leave content)
pub fn step_content_focus(order: &[SwTarget], current: ControlRef, forward: bool) -> Option<SwTarget> {
    let controls: Vec<SwTarget> = order.iter().copied().filter(|t| matches!(t, SwTarget::Control(_))).collect();
    step_focus(&controls, Some(SwTarget::Control(current)), forward)
}
