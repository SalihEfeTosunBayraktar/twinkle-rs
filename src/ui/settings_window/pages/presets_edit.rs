use crate::model::{Preset, PresetCommand};
use crate::ui::draft::DraftField;
use crate::ui::preset_icons::icon_keys;
use crate::ui::settings_window::page::{
    ActionCtx, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, TileVisual,
};
use crate::ui::settings_window::pages::presets::card;
use crate::ui::settings_window::pages::presets_levels::{handle_level_action, level_items};
use crate::ui::state::UiCommand;

const GLYPH_RENAME: &str = "\u{E8AC}";
const GLYPH_OVERWRITE: &str = "\u{E72C}";

pub(super) const RENAME_INPUT: ControlId = ControlId(4000);
pub(super) const RENAME_SAVE: ControlId = ControlId(4001);
pub(super) const OVERWRITE: ControlId = ControlId(4002);
// Karo kimlik tabanları (katalog/palet dizini eklenir) / Tile id bases (the catalog or palette index is added)
const ICON_BASE: u16 = 5000;
const COLOR_BASE: u16 = 6000;
// Izgaraların "daha fazla/az" düğmeleri / The grids' show more/less buttons
const ICON_TOGGLE: ControlId = ControlId(7000);
const COLOR_TOGGLE: ControlId = ControlId(7001);

// Seçili ön ayarın düzenleme kartları: ad, simge ızgarası, renk örnekleri
// Edit cards of the selected preset: name, icon grid, color swatches
pub(super) fn edit_items(ctx: &PageCtx<'_>, preset: &Preset) -> Vec<PageItem> {
    let p = &ctx.locale.presets;
    let controls = vec![
        ControlSpec { id: RENAME_INPUT, kind: ControlKind::TextInput {
            field: DraftField::Rename, text: ctx.draft.rename_text.clone(), invalid: false,
        } },
        ControlSpec { id: RENAME_SAVE, kind: ControlKind::Button { label: p.add_button.clone(), enabled: true } },
        ControlSpec { id: OVERWRITE, kind: ControlKind::IconButton { glyph: GLYPH_OVERWRITE, tooltip: p.overwrite_tooltip.clone() } },
    ];
    let icons = icon_keys().enumerate().map(|(i, key)| tile(ICON_BASE, i, TileVisual::Icon(key), preset.icon == key));
    let colors = ctx.app.presets.color_keys.iter().enumerate().map(|(i, key)| {
        tile(COLOR_BASE, i, TileVisual::Swatch(key.clone()), preset.color == *key)
    });
    let (open_icons, open_colors) = (ctx.draft.icons_expanded, ctx.draft.colors_expanded);
    let mut items = vec![
        card(GLYPH_RENAME, &p.rename_title, &p.rename_description, controls),
        grid(&p.icon_title, icons.collect(), (ICON_TOGGLE, open_icons), (&p.show_more, &p.show_less)),
        grid(&p.color_title, colors.collect(), (COLOR_TOGGLE, open_colors), (&p.show_more, &p.show_less)),
    ];
    items.extend(level_items(ctx, preset));
    items
}

// Izgara öğesi: karolar + sonda daralt/genişlet düğmesi / Grid item: tiles plus a trailing collapse/expand button
fn grid(title: &str, mut tiles: Vec<ControlSpec>, (id, expanded): (ControlId, bool), (more, less): (&str, &str)) -> PageItem {
    let label = if expanded { less } else { more };
    tiles.push(ControlSpec { id, kind: ControlKind::Button { label: label.to_string(), enabled: true } });
    PageItem::Grid { title: title.to_string(), tiles, collapsed: Some(!expanded) }
}

fn tile(base: u16, index: usize, visual: TileVisual, selected: bool) -> ControlSpec {
    ControlSpec { id: ControlId(base + index as u16), kind: ControlKind::Tile { visual, selected } }
}

// Düzenleme kartı eylemleri; seçili ön ayar yoksa yok sayılır / Edit card actions; ignored without a selected preset
pub(super) fn handle_edit_action(id: ControlId, _option: usize, ctx: &mut ActionCtx<'_>) {
    let Some(preset_id) = ctx.selection.clone() else { return };
    let command = match id {
        RENAME_INPUT | RENAME_SAVE => {
            ctx.draft.blur();
            PresetCommand::Rename { id: preset_id, name: ctx.draft.rename_text.clone() }
        }
        OVERWRITE => PresetCommand::Overwrite(preset_id),
        ICON_TOGGLE => return ctx.draft.icons_expanded = !ctx.draft.icons_expanded,
        COLOR_TOGGLE => return ctx.draft.colors_expanded = !ctx.draft.colors_expanded,
        ControlId(n) if (ICON_BASE..COLOR_BASE).contains(&n) => {
            let Some(icon) = icon_keys().nth(usize::from(n - ICON_BASE)) else { return };
            PresetCommand::SetIcon { id: preset_id, icon: icon.to_string() }
        }
        ControlId(n) if (COLOR_BASE..ICON_TOGGLE.0).contains(&n) => {
            let Some(color) = ctx.app.presets.color_keys.get(usize::from(n - COLOR_BASE)) else { return };
            PresetCommand::SetColor { id: preset_id, color: color.clone() }
        }
        _ => return handle_level_action(id, None, ctx),
    };
    ctx.commands.push(UiCommand::Preset(command));
}
