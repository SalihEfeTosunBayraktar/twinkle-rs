use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP};

use crate::ui::app_picker::layout::PickerLayout;
use crate::ui::app_picker::state::{PickerFocus, PickerHit, PickerOutcome, PickerState};

const BACKSPACE: char = '\u{8}';
const FOCUS_ORDER: [PickerFocus; 5] = [PickerFocus::Search, PickerFocus::List, PickerFocus::Browse, PickerFocus::Add, PickerFocus::Cancel];

pub fn mouse_move(state: &mut PickerState, layout: &PickerLayout, x: f32, y: f32) -> PickerOutcome {
    let hit = layout.hit(x, y, state.visible().len(), state.scroll);
    if hit == state.hovered {
        return PickerOutcome::default();
    }
    state.hovered = hit;
    PickerOutcome::repaint()
}

pub fn mouse_leave(state: &mut PickerState) -> PickerOutcome {
    state.hovered = None;
    PickerOutcome::repaint()
}

pub fn mouse_down(state: &mut PickerState, layout: &PickerLayout, x: f32, y: f32) -> PickerOutcome {
    state.pressed = layout.hit(x, y, state.visible().len(), state.scroll);
    state.focus_visible = false;
    if state.pressed == Some(PickerHit::Search) {
        state.focus = PickerFocus::Search;
    }
    PickerOutcome::repaint()
}

// Basılan hedefin üzerinde bırakılırsa etkinleşir / Activates when released over the pressed target
pub fn mouse_up(state: &mut PickerState, layout: &PickerLayout, x: f32, y: f32) -> PickerOutcome {
    let pressed = state.pressed.take();
    let hit = layout.hit(x, y, state.visible().len(), state.scroll);
    match pressed.filter(|p| Some(*p) == hit) {
        Some(target) => activate(state, target),
        None => PickerOutcome::repaint(),
    }
}

pub fn mouse_wheel(state: &mut PickerState, layout: &PickerLayout, notches: f32, step: f32) -> PickerOutcome {
    let max = layout.max_scroll(state.visible().len());
    state.scroll = (state.scroll - notches * step).clamp(0.0, max);
    PickerOutcome::repaint()
}

pub fn activate(state: &mut PickerState, hit: PickerHit) -> PickerOutcome {
    match hit {
        PickerHit::Search => state.focus = PickerFocus::Search,
        PickerHit::Row(row) => {
            state.toggle_row(row);
            state.focus = PickerFocus::List;
        }
        PickerHit::Browse => return PickerOutcome { browse: true, repaint: true, ..Default::default() },
        PickerHit::Add if state.can_add() => return PickerOutcome { add: state.checked_in_order(), close: true, ..Default::default() },
        PickerHit::Add => return PickerOutcome::default(),
        PickerHit::Cancel => return PickerOutcome::close(),
    }
    PickerOutcome::repaint()
}

pub fn key_down(state: &mut PickerState, layout: &PickerLayout, vk: u16, shift: bool) -> PickerOutcome {
    match vk {
        v if v == VK_ESCAPE.0 => PickerOutcome::close(),
        v if v == VK_TAB.0 => {
            let at = FOCUS_ORDER.iter().position(|f| *f == state.focus).unwrap_or(0);
            let n = FOCUS_ORDER.len();
            state.focus = FOCUS_ORDER[if shift { (at + n - 1) % n } else { (at + 1) % n }];
            state.focus_visible = true;
            PickerOutcome::repaint()
        }
        v if v == VK_DOWN.0 || v == VK_UP.0 => move_cursor(state, layout, v == VK_DOWN.0),
        v if v == VK_RETURN.0 => enter(state),
        _ => PickerOutcome::default(),
    }
}

fn move_cursor(state: &mut PickerState, layout: &PickerLayout, down: bool) -> PickerOutcome {
    let rows = state.visible().len();
    state.focus_visible = true;
    match (state.focus, down) {
        (PickerFocus::List, false) if state.cursor == 0 => state.focus = PickerFocus::Search,
        (PickerFocus::List, false) => state.cursor -= 1,
        (PickerFocus::List, true) => state.cursor = (state.cursor + 1).min(rows.saturating_sub(1)),
        (PickerFocus::Search, true) if rows > 0 => (state.focus, state.cursor) = (PickerFocus::List, 0),
        _ => return PickerOutcome::default(),
    }
    state.scroll = layout.reveal(state.cursor, state.scroll, rows);
    PickerOutcome::repaint()
}

// Enter: odaktaki düğmeyi, yoksa "Seçilenleri ekle"yi, o da kapalıysa imleçteki satırı işler
// Enter: runs the focused button, else "Add selected", else toggles the row under the cursor
fn enter(state: &mut PickerState) -> PickerOutcome {
    match state.focus {
        PickerFocus::Browse => activate(state, PickerHit::Browse),
        PickerFocus::Cancel => activate(state, PickerHit::Cancel),
        _ if state.can_add() => activate(state, PickerHit::Add),
        PickerFocus::List => activate(state, PickerHit::Row(state.cursor)),
        _ => PickerOutcome::default(),
    }
}

// Boşluk listede/düğmede etkinleştirir; diğer karakterler aramaya yazılır
// Space activates in the list or on a button; other characters go into the search box
pub fn char_input(state: &mut PickerState, ch: char) -> PickerOutcome {
    match (state.focus, ch) {
        (PickerFocus::List, ' ') => activate(state, PickerHit::Row(state.cursor)),
        (PickerFocus::Browse, ' ') => activate(state, PickerHit::Browse),
        (PickerFocus::Add, ' ') => activate(state, PickerHit::Add),
        (PickerFocus::Cancel, ' ') => activate(state, PickerHit::Cancel),
        (_, BACKSPACE) => {
            let mut q = state.query.clone();
            q.pop();
            state.focus = PickerFocus::Search;
            state.set_query(q);
            PickerOutcome::repaint()
        }
        (_, c) if c.is_control() => PickerOutcome::default(),
        (_, c) => {
            state.focus = PickerFocus::Search;
            state.set_query(format!("{}{c}", state.query));
            PickerOutcome::repaint()
        }
    }
}
