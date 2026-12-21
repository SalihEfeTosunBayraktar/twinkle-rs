use crate::ui::geometry::x_to_brightness;
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::page::{ActionCtx, ControlKind, PageItem};
use crate::ui::settings_window::scroll_focus::ensure_visible;
use crate::ui::geometry::RectF;
use crate::ui::settings_window::state::{Env, Frame, MenuRequest, Outcome, SwState};

// Fare tıklaması veya Enter/Boşluk ile hedefi etkinleştirir / Activates a target from a click or Enter/Space
pub fn activate(state: &mut SwState, frame: &Frame, env: &Env<'_>, hit: Hit) -> Outcome {
    match hit.target {
        SwTarget::Nav(idx) => {
            state.select_page(idx);
            Outcome::repaint()
        }
        SwTarget::Control(r) => activate_control(state, frame, env, r, hit.option),
    }
}

fn activate_control(state: &mut SwState, frame: &Frame, env: &Env<'_>, r: ControlRef, option: usize) -> Outcome {
    let Some(spec) = frame.spec(r) else { return Outcome::default() };
    if let Some(PageItem::Collapsible { key, .. }) = frame.items.get(r.item) {
        state.draft.toggle_collapsed(key);
        return Outcome::repaint();
    }
    match &spec.kind {
        ControlKind::TextInput { field, .. } => {
            state.draft.focus_field(*field);
            state.focused = Some(SwTarget::Control(r));
            Outcome::repaint()
        }
        ControlKind::Slider { .. } => Outcome::default(),
        kind if !kind.is_enabled() => Outcome::default(),
        _ => {
            let mut out = run_page_action(state, env, |page, ctx| page.activate(spec.id, option, ctx));
            if let (Some(menu), Some(layout)) = (out.menu.as_mut(), frame.layout.control(r)) {
                menu.anchor = frame.layout.to_window(layout.rect, state.scroll);
            }
            out
        }
    }
}

// Sayfa eylemini çalıştırır ve ürettiği komutları toplar / Runs a page action and collects its commands
pub fn run_page_action(
    state: &mut SwState,
    env: &Env<'_>,
    f: impl FnOnce(&'static dyn crate::ui::settings_window::page::SettingsPage, &mut ActionCtx<'_>),
) -> Outcome {
    let page = state.current_page();
    let mut ctx = ActionCtx {
        snapshot: env.snapshot, app: env.app, locale: env.locale, draft: &mut state.draft,
        selection: &mut state.selection, open_picker: false, menu: None, commands: Vec::new(),
    };
    f(page, &mut ctx);
    let menu = ctx.menu.map(|entries| MenuRequest { anchor: RectF::from_xywh(0.0, 0.0, 0.0, 0.0), entries });
    Outcome { repaint: true, commands: ctx.commands, open_picker: ctx.open_picker, menu, ..Default::default() }
}

// Kaydırıcı değerini işaretçi X konumundan ayarlar / Sets a slider value from the pointer X position
pub fn drag_slider(state: &mut SwState, frame: &Frame, env: &Env<'_>, r: ControlRef, x: f32) -> Outcome {
    let (Some(spec), Some(layout)) = (frame.spec(r), frame.layout.control(r)) else { return Outcome::default() };
    let ControlKind::Slider { min, max, .. } = spec.kind else { return Outcome::default() };
    let value = x_to_brightness(layout.rect, x, min, max);
    run_page_action(state, env, |page, ctx| page.set_value(spec.id, value, ctx))
}

// Odağı ayarlar; metin kutusuna gelince düzenlemeyi açar ve görünür alana kaydırır
// Sets focus; entering a text input starts editing; scrolls the control into view
pub fn apply_focus(state: &mut SwState, frame: &Frame, target: SwTarget) {
    state.focused = Some(target);
    let SwTarget::Control(r) = target else {
        state.draft.blur();
        return;
    };
    match frame.spec(r).map(|s| &s.kind) {
        Some(ControlKind::TextInput { field, .. }) => state.draft.focus_field(*field),
        _ => state.draft.blur(),
    }
    if let Some(layout) = frame.layout.control(r) {
        let l = &frame.layout;
        state.scroll = ensure_visible(state.scroll, layout.rect, l.viewport.height(), l.max_scroll());
    }
}
