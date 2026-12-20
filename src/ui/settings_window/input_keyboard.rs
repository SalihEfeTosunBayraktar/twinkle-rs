use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_TAB, VK_UP,
};

use crate::ui::settings_window::actions::{activate, apply_focus, run_page_action};
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::page::ControlKind;
use crate::ui::settings_window::pages::registry;
use crate::ui::settings_window::scroll_focus::{clamp_scroll, focus_order, step_content_focus, step_focus};
use crate::ui::settings_window::state::{Env, Frame, Outcome, SwState};

// Tuş basımı: Tab/oklar odak, Enter/Boşluk etkinleştirme, Esc çıkış, sayfa tuşları kaydırma
// Key press: Tab/arrows move focus, Enter/Space activate, Esc leaves, paging keys scroll
pub fn key_down(state: &mut SwState, frame: &Frame, env: &Env<'_>, vk: u16, shift: bool) -> Outcome {
    state.focus_visible = true;
    if vk == VK_ESCAPE.0 {
        if state.draft.active_field.is_some() {
            if state.draft.is_editing_entry() {
                state.selection = None;
            }
            state.draft.blur();
            return Outcome::repaint();
        }
        return Outcome { close: true, ..Default::default() };
    }
    if state.draft.active_field.is_some() {
        if let Some(out) = editing_key(state, frame, env, vk) {
            return out;
        }
    }
    if let Some(out) = scroll_key(state, frame, vk) {
        return out;
    }
    if vk == VK_TAB.0 {
        let next = step_focus(&focus_order(&frame.layout), state.focused, !shift);
        next.into_iter().for_each(|t| apply_focus(state, frame, t));
        return Outcome::repaint();
    }
    match state.focused {
        None if is_arrow(vk) => {
            apply_focus(state, frame, SwTarget::Nav(state.page));
            Outcome::repaint()
        }
        Some(SwTarget::Nav(i)) => nav_key(state, frame, env, vk, i),
        Some(SwTarget::Control(r)) => control_key(state, frame, env, vk, r),
        None => Outcome::default(),
    }
}

// Metin düzenlenirken: Enter gönderir, Delete temizler; diğer tuşlar normal akışa düşer
// While editing text: Enter submits, Delete clears; other keys fall through to normal handling
fn editing_key(state: &mut SwState, frame: &Frame, env: &Env<'_>, vk: u16) -> Option<Outcome> {
    let Some(SwTarget::Control(r)) = state.focused else { return None };
    if vk == VK_DELETE.0 {
        let changed = state.draft.clear_active_text();
        return Some(Outcome { repaint: changed, ..Default::default() });
    }
    if vk == VK_RETURN.0 {
        let id = frame.spec(r)?.id;
        return Some(run_page_action(state, env, |page, ctx| page.activate(id, 0, ctx)));
    }
    (vk == VK_LEFT.0 || vk == VK_RIGHT.0 || vk == VK_SPACE.0).then(Outcome::default)
}

fn scroll_key(state: &mut SwState, frame: &Frame, vk: u16) -> Option<Outcome> {
    let l = &frame.layout;
    let page = l.viewport.height();
    let next = match vk {
        v if v == VK_HOME.0 => 0.0,
        v if v == VK_END.0 => l.max_scroll(),
        v if v == VK_PRIOR.0 => state.scroll - page,
        v if v == VK_NEXT.0 => state.scroll + page,
        _ => return None,
    };
    state.scroll = clamp_scroll(next, l.max_scroll());
    Some(Outcome::repaint())
}

// Gezinmede seçim odağı izler (Yukarı/Aşağı sayfayı da değiştirir) / In the nav, selection follows focus
fn nav_key(state: &mut SwState, frame: &Frame, env: &Env<'_>, vk: u16, idx: usize) -> Outcome {
    let count = registry().len();
    let next = match vk {
        v if v == VK_UP.0 => (idx + count - 1) % count,
        v if v == VK_DOWN.0 => (idx + 1) % count,
        v if v == VK_RETURN.0 || v == VK_SPACE.0 => {
            return activate(state, frame, env, Hit { target: SwTarget::Nav(idx), option: 0 });
        }
        v if v == VK_RIGHT.0 => {
            let first = focus_order(&frame.layout).into_iter().find(|t| matches!(t, SwTarget::Control(_)));
            first.into_iter().for_each(|t| apply_focus(state, frame, t));
            return Outcome::repaint();
        }
        _ => return Outcome::default(),
    };
    state.select_page(next);
    state.focused = Some(SwTarget::Nav(next));
    Outcome::repaint()
}

fn control_key(state: &mut SwState, frame: &Frame, env: &Env<'_>, vk: u16, r: ControlRef) -> Outcome {
    let Some(spec) = frame.spec(r) else { return Outcome::default() };
    let horizontal = vk == VK_LEFT.0 || vk == VK_RIGHT.0;
    let delta: i16 = if vk == VK_RIGHT.0 { 1 } else { -1 };
    match (&spec.kind, horizontal) {
        (ControlKind::Segmented { labels, selected }, true) => {
            let cur = selected.unwrap_or(0) as i16;
            let option = (cur + delta).clamp(0, labels.len() as i16 - 1) as usize;
            let id = spec.id;
            run_page_action(state, env, |page, ctx| page.activate(id, option, ctx))
        }
        (ControlKind::Slider { value, min, max }, true) => {
            let step = i16::from(env.app.brightness.default_step) * delta;
            let next = (i16::from(*value) + step).clamp(i16::from(*min), i16::from(*max)) as u8;
            let id = spec.id;
            run_page_action(state, env, |page, ctx| page.set_value(id, next, ctx))
        }
        (ControlKind::Tile { .. }, true) => {
            let next = step_content_focus(&focus_order(&frame.layout), r, vk == VK_RIGHT.0);
            next.into_iter().for_each(|t| apply_focus(state, frame, t));
            Outcome::repaint()
        }
        (_, true) if vk == VK_LEFT.0 => {
            apply_focus(state, frame, SwTarget::Nav(state.page));
            Outcome::repaint()
        }
        _ if vk == VK_UP.0 || vk == VK_DOWN.0 => {
            let next = step_content_focus(&focus_order(&frame.layout), r, vk == VK_DOWN.0);
            next.into_iter().for_each(|t| apply_focus(state, frame, t));
            Outcome::repaint()
        }
        (kind, _) if (vk == VK_RETURN.0 || vk == VK_SPACE.0) && !matches!(kind, ControlKind::Segmented { .. }) => {
            activate(state, frame, env, Hit { target: SwTarget::Control(r), option: 0 })
        }
        _ => Outcome::default(),
    }
}

// WM_CHAR: yalnız aktif metin kutusuna yazar / WM_CHAR: types only into the active text input
pub fn char_input(state: &mut SwState, ch: char) -> Outcome {
    if state.draft.active_field.is_none() || ch == '\r' || ch == '\n' || ch == '\u{1b}' || ch == '\t' {
        return Outcome::default();
    }
    Outcome { repaint: state.draft.push_char(ch), ..Default::default() }
}

fn is_arrow(vk: u16) -> bool {
    [VK_UP.0, VK_DOWN.0, VK_LEFT.0, VK_RIGHT.0].contains(&vk)
}
