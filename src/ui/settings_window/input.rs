use crate::ui::settings_window::actions::{activate, drag_slider};
use crate::ui::settings_window::layout::{hit_test, SwTarget};
use crate::ui::settings_window::page::ControlKind;
use crate::ui::settings_window::scroll_focus::wheel_scroll;
use crate::ui::settings_window::state::{Env, Frame, Outcome, SwState};

pub fn mouse_move(state: &mut SwState, frame: &Frame, env: &Env<'_>, x: f32, y: f32) -> Outcome {
    if let Some(r) = state.dragging {
        return drag_slider(state, frame, env, r, x);
    }
    let hit = hit_test(&frame.layout, x, y, state.scroll);
    if hit == state.hovered {
        return Outcome::default();
    }
    state.hovered = hit;
    Outcome::repaint()
}

// Basılı durum ve kaydırıcı sürüklemesi başlar; true dönerse fare yakalanmalı
// Starts the pressed state and slider drags; returns true when the mouse must be captured
pub fn mouse_down(state: &mut SwState, frame: &Frame, env: &Env<'_>, x: f32, y: f32) -> (Outcome, bool) {
    state.focus_visible = false;
    let hit = hit_test(&frame.layout, x, y, state.scroll);
    state.pressed = hit;
    let Some(hit) = hit else {
        let was_editing = state.draft.active_field.is_some();
        state.draft.blur();
        state.focused = None;
        return (Outcome { repaint: was_editing, ..Default::default() }, false);
    };
    let SwTarget::Control(r) = hit.target else { return (Outcome::repaint(), true) };
    match frame.spec(r).map(|s| &s.kind) {
        Some(ControlKind::Slider { .. }) => {
            state.dragging = Some(r);
            state.focused = Some(hit.target);
            state.draft.blur();
            (drag_slider(state, frame, env, r, x), true)
        }
        Some(ControlKind::TextInput { .. }) => (activate(state, frame, env, hit), true),
        _ => {
            state.draft.blur();
            (Outcome::repaint(), true)
        }
    }
}

// Bırakma aynı hedefin üstündeyse tıklama sayılır (Windows düğme davranışı)
// A release over the same target counts as a click (standard Windows button behavior)
pub fn mouse_up(state: &mut SwState, frame: &Frame, env: &Env<'_>, x: f32, y: f32) -> Outcome {
    let pressed = state.pressed.take();
    if state.dragging.take().is_some() {
        return Outcome::repaint();
    }
    let hit = hit_test(&frame.layout, x, y, state.scroll);
    match (pressed, hit) {
        (Some(p), Some(h)) if p.target == h.target => {
            let is_text = matches!(h.target, SwTarget::Control(r)
                if matches!(frame.spec(r).map(|s| &s.kind), Some(ControlKind::TextInput { .. })));
            if is_text {
                return Outcome::repaint();
            }
            state.focused = None;
            activate(state, frame, env, h)
        }
        (Some(_), _) => Outcome::repaint(),
        _ => Outcome::default(),
    }
}

pub fn mouse_wheel(state: &mut SwState, frame: &Frame, env: &Env<'_>, notches: f32) -> Outcome {
    let next = wheel_scroll(state.scroll, notches, env.app.settings_window.scroll_step, frame.layout.max_scroll());
    if (next - state.scroll).abs() < f32::EPSILON {
        return Outcome::default();
    }
    state.scroll = next;
    state.hovered = None;
    Outcome::repaint()
}

pub fn mouse_leave(state: &mut SwState) -> Outcome {
    state.tracking_leave = false;
    if state.hovered.take().is_some() {
        Outcome::repaint()
    } else {
        Outcome::default()
    }
}
