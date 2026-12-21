use crate::ui::settings_window::page::{ControlId, ControlKind, ControlSpec, PageCtx, PageItem};

const GLYPH_CHEVRON: &str = "\u{E70D}";
// Başlık anahtarının kimliği; kontrol kimlikleri sayfa içidir ve bunu etkinleştirme zaten genel işler
// The header toggle's id; control ids are page-local and the generic activation handles this one
const HEADER_ID: ControlId = ControlId(u16::MAX);

// Daraltılabilir liste başlığı; `key` oturum boyunca durumu tutar / A collapsible list header; `key` holds its state for the session
pub(super) fn header(ctx: &PageCtx<'_>, key: &str, title: &str) -> PageItem {
    let expanded = !ctx.draft.is_collapsed(key);
    let s = &ctx.locale.settings_window;
    let tooltip = if expanded { s.collapse_tooltip.clone() } else { s.expand_tooltip.clone() };
    let toggle = ControlSpec { id: HEADER_ID, kind: ControlKind::IconButton { glyph: GLYPH_CHEVRON, tooltip } };
    PageItem::Collapsible { key: key.to_string(), title: title.to_string(), expanded, toggle }
}
