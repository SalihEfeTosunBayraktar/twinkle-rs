use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::SettingsWindowStrings;
use crate::model::preset::is_active;
use crate::model::{MonitorInfo, Preset, PresetCommand};
use crate::ui::draft::DraftField;
use crate::ui::settings_window::page::{
    ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, SettingsPage,
};
use crate::ui::settings_window::pages::collapse::header;
use crate::ui::settings_window::pages::presets_edit::{edit_items, handle_edit_action};
use crate::ui::settings_window::pages::presets_levels::handle_level_action;
use crate::ui::state::UiCommand;

const GLYPH_PRESETS: &str = "\u{E728}";
const GLYPH_ADD: &str = "\u{E710}";
const GLYPH_EDIT: &str = "\u{E70F}";
const GLYPH_DELETE: &str = "\u{E74D}";

pub(super) const ADD_NAME: ControlId = ControlId(1);
pub(super) const ADD_BUTTON: ControlId = ControlId(2);
// Ön ayar başına kimlik tabanları (dizin eklenir) / Per-preset id bases (the preset index is added)
const APPLY_BASE: u16 = 1000;
const EDIT_BASE: u16 = 2000;
const DELETE_BASE: u16 = 3000;
const COLLAPSE_BASE: u16 = 11000;
pub(super) const LIST_KEY: &str = "presets";
const GLYPH_CHEVRON_UP: &str = "\u{E70E}";
const GLYPH_CHEVRON_DOWN: &str = "\u{E70D}";
const SUMMARY_SEPARATOR: &str = "  ·  ";

// Parlaklık ön ayarları: kaydet, uygula, yeniden adlandır, sil / Brightness presets: save, apply, rename, delete
pub struct PresetsPage;

impl SettingsPage for PresetsPage {
    fn key(&self) -> &'static str {
        "presets"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_PRESETS
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_presets
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        let (p, presets) = (&ctx.locale.presets, &ctx.snapshot.settings.presets);
        let mut items = vec![PageItem::Section(p.section_new.clone()), add_card(ctx)];
        if presets.is_empty() {
            return items;
        }
        items.push(header(ctx, LIST_KEY, &p.section_list));
        if ctx.draft.is_collapsed(LIST_KEY) {
            return items;
        }
        for (idx, preset) in presets.iter().enumerate() {
            items.push(preset_card(ctx, idx, preset));
            if ctx.selection == Some(preset.id.as_str()) && !ctx.draft.is_collapsed(&preset.id) {
                items.extend(edit_items(ctx, preset));
            }
        }
        items
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        if matches!(id, ADD_NAME | ADD_BUTTON) {
            return create_preset(ctx);
        }
        let presets = &ctx.snapshot.settings.presets;
        let indexed = |base: u16| id.0.checked_sub(base).filter(|i| *i < 1000).and_then(|i| presets.get(usize::from(i)));
        if let Some(p) = indexed(APPLY_BASE) {
            ctx.commands.push(UiCommand::Preset(PresetCommand::Apply(p.id.clone())));
        } else if let Some(p) = indexed(DELETE_BASE) {
            delete_preset(ctx, p.id.clone());
        } else if let Some(p) = indexed(COLLAPSE_BASE) {
            ctx.draft.toggle_collapsed(&p.id);
        } else if let Some(p) = indexed(EDIT_BASE) {
            toggle_edit(ctx, p);
        } else {
            handle_edit_action(id, option, ctx);
        }
    }

    fn set_value(&self, id: ControlId, value: u8, ctx: &mut ActionCtx<'_>) {
        handle_level_action(id, Some(value), ctx);
    }
}

fn add_card(ctx: &PageCtx<'_>) -> PageItem {
    let (p, draft) = (&ctx.locale.presets, ctx.draft);
    let full = ctx.snapshot.settings.presets.len() >= ctx.app.presets.max_presets;
    let active = draft.active_field == Some(DraftField::Name);
    let shown = if draft.name_text.is_empty() && !active { default_name(ctx.locale, ctx.snapshot.settings.presets.len()) } else { draft.name_text.clone() };
    let controls = vec![
        ControlSpec { id: ADD_NAME, kind: ControlKind::TextInput { field: DraftField::Name, text: shown, invalid: false } },
        ControlSpec { id: ADD_BUTTON, kind: ControlKind::Button { label: p.add_button.clone(), enabled: !full } },
    ];
    let description = if full { &p.full } else { &p.add_description };
    card(GLYPH_ADD, &p.add_title, description, controls)
}

fn preset_card(ctx: &PageCtx<'_>, idx: usize, preset: &Preset) -> PageItem {
    let p = &ctx.locale.presets;
    let at = |base: u16| ControlId(base + idx as u16);
    let active = is_active(preset, &ctx.snapshot.monitors);
    let mut controls = vec![
        ControlSpec { id: at(APPLY_BASE), kind: ControlKind::Button {
            label: if active { p.active_button.clone() } else { p.apply_button.clone() }, enabled: !active,
        } },
        ControlSpec { id: at(EDIT_BASE), kind: ControlKind::IconButton { glyph: GLYPH_EDIT, tooltip: p.edit_tooltip.clone() } },
        ControlSpec { id: at(DELETE_BASE), kind: ControlKind::IconButton { glyph: GLYPH_DELETE, tooltip: p.delete_tooltip.clone() } },
    ];
    if ctx.selection == Some(preset.id.as_str()) {
        let folded = ctx.draft.is_collapsed(&preset.id);
        let (glyph, tooltip) = if folded { (GLYPH_CHEVRON_DOWN, &ctx.locale.settings_window.expand_tooltip) } else { (GLYPH_CHEVRON_UP, &ctx.locale.settings_window.collapse_tooltip) };
        controls.push(ControlSpec { id: at(COLLAPSE_BASE), kind: ControlKind::IconButton { glyph, tooltip: tooltip.clone() } });
    }
    let summary = summary_text(preset, &ctx.snapshot.monitors, &ctx.locale.flyout.percent_suffix, &p.summary_none);
    let card = CardSpec { glyph: Some(""), title: preset.name.clone(), description: summary, controls };
    PageItem::Badged { icon: preset.icon.clone(), color: preset.color.clone(), card }
}

// "Ekran 40% · Ekran 2 60%" biçiminde özet / Summary such as "Display 40% · Display 2 60%"
pub(super) fn summary_text(preset: &Preset, monitors: &[MonitorInfo], suffix: &str, none: &str) -> String {
    let parts: Vec<String> = preset
        .levels
        .iter()
        .map(|(id, level)| {
            let name = monitors.iter().find(|m| &m.id == id).map_or(id.as_str(), |m| m.name.as_str());
            format!("{name} {}{suffix}", level.brightness.value())
        })
        .collect();
    if parts.is_empty() { none.to_string() } else { parts.join(SUMMARY_SEPARATOR) }
}

pub(super) fn card(glyph: &'static str, title: &str, description: &str, controls: Vec<ControlSpec>) -> PageItem {
    PageItem::Card(CardSpec { glyph: Some(glyph), title: title.to_string(), description: description.to_string(), controls })
}

fn default_name(locale: &crate::config::LocaleBundle, count: usize) -> String {
    locale.presets.default_name.replace("{n}", &(count + 1).to_string())
}

fn create_preset(ctx: &mut ActionCtx<'_>) {
    let count = ctx.snapshot.settings.presets.len();
    if count >= ctx.app.presets.max_presets {
        return;
    }
    let typed = ctx.draft.name_text.trim();
    let name = if typed.is_empty() { default_name(ctx.locale, count) } else { typed.to_string() };
    let keys = &ctx.app.presets.color_keys;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    ctx.commands.push(UiCommand::Preset(PresetCommand::Create {
        id: format!("preset_{stamp}"),
        name,
        icon: ctx.app.presets.default_icon.clone(),
        color: keys[count % keys.len()].clone(),
    }));
    ctx.draft.name_text.clear();
    ctx.draft.blur();
}

fn delete_preset(ctx: &mut ActionCtx<'_>, id: String) {
    if ctx.selection.as_deref() == Some(id.as_str()) {
        *ctx.selection = None;
    }
    ctx.commands.push(UiCommand::Preset(PresetCommand::Delete(id)));
}

fn toggle_edit(ctx: &mut ActionCtx<'_>, preset: &Preset) {
    ctx.draft.blur();
    if ctx.selection.as_deref() == Some(preset.id.as_str()) {
        *ctx.selection = None;
        return;
    }
    ctx.draft.collapsed.remove(&preset.id);
    ctx.draft.rename_text = preset.name.clone();
    *ctx.selection = Some(preset.id.clone());
}
