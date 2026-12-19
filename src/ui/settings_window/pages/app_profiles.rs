use crate::config::{AppConfig, SettingsWindowStrings};
use crate::model::{AppProfile, ProfileCommand, ProfileTarget};
use crate::ui::settings_window::page::{
    ActionCtx, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, SettingsPage,
};
use crate::ui::settings_window::pages::presets::card;
use crate::ui::state::{UiCommand, UiSnapshot};

const GLYPH_APP_PROFILES: &str = "\u{ECAA}";
const GLYPH_ADD: &str = "\u{E710}";
const GLYPH_ALL_APPS: &str = "\u{E71D}";
const GLYPH_DELETE: &str = "\u{E74D}";
const GLYPH_TARGET: &str = "\u{E8AB}";
const GLYPH_LEVEL: &str = "\u{E706}";

const ADD_BUTTON: ControlId = ControlId(1);
// Kural başına kimlik tabanları (dizin eklenir) / Per-rule id bases (the rule index is added)
const ENABLE_BASE: u16 = 1000;
const SCOPE_BASE: u16 = 2000;
const TARGET_BASE: u16 = 3000;
const DELETE_BASE: u16 = 4000;
const LEVEL_BASE: u16 = 5000;
const BASE_SPAN: u16 = 1000;

// Uygulama profilleri: bir uygulama öndeyken ön ayar veya parlaklık uygula, ayrılınca geri yükle
// App profiles: apply a preset or brightness while an app is in front, restore when it leaves
pub struct AppProfilesPage;

impl SettingsPage for AppProfilesPage {
    fn key(&self) -> &'static str {
        "app_profiles"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_APP_PROFILES
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_app_profiles
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        let (s, profiles) = (&ctx.locale.app_profiles, &ctx.snapshot.settings.app_profiles);
        let mut items = vec![PageItem::Section(s.section_new.clone()), add_card(ctx)];
        if profiles.is_empty() {
            return items;
        }
        items.push(PageItem::Section(s.section_list.clone()));
        for (idx, profile) in profiles.iter().enumerate() {
            items.push(rule_card(ctx, idx, profile));
            if let ProfileTarget::Brightness(value) = profile.target {
                items.push(level_card(ctx, idx, value));
            }
        }
        items
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        if id == ADD_BUTTON {
            ctx.open_picker = !is_full(ctx.app, ctx.snapshot.settings.app_profiles.len());
            return;
        }
        let profiles = &ctx.snapshot.settings.app_profiles;
        let at = |base: u16| id.0.checked_sub(base).filter(|i| *i < BASE_SPAN).and_then(|i| profiles.get(usize::from(i)));
        let command = if let Some(p) = at(ENABLE_BASE) {
            ProfileCommand::SetEnabled { id: p.id.clone(), enabled: !p.enabled }
        } else if let Some(p) = at(SCOPE_BASE) {
            ProfileCommand::SetFullscreenOnly { id: p.id.clone(), fullscreen_only: option == 1 }
        } else if let Some(p) = at(TARGET_BASE) {
            ProfileCommand::SetTarget { id: p.id.clone(), target: next_target(ctx, &p.target) }
        } else if let Some(p) = at(DELETE_BASE) {
            ProfileCommand::Remove(p.id.clone())
        } else {
            return;
        };
        ctx.commands.push(UiCommand::Profile(command));
    }

    fn set_value(&self, id: ControlId, value: u8, ctx: &mut ActionCtx<'_>) {
        let profiles = &ctx.snapshot.settings.app_profiles;
        let found = id.0.checked_sub(LEVEL_BASE).filter(|i| *i < BASE_SPAN).and_then(|i| profiles.get(usize::from(i)));
        if let Some(p) = found {
            let target = ProfileTarget::Brightness(value);
            ctx.commands.push(UiCommand::Profile(ProfileCommand::SetTarget { id: p.id.clone(), target }));
        }
    }
}

fn is_full(app: &AppConfig, count: usize) -> bool {
    count >= app.app_profiles.max_profiles
}

// Tek "Uygulama ekle" kartı; + seçici penceresini açar / The single "Add app" card; + opens the picker window
fn add_card(ctx: &PageCtx<'_>) -> PageItem {
    let s = &ctx.locale.app_profiles;
    let text = if is_full(ctx.app, ctx.snapshot.settings.app_profiles.len()) { &s.full } else { &s.add_description };
    let add = ControlKind::IconButton { glyph: GLYPH_ADD, tooltip: s.add_tooltip.clone() };
    card(GLYPH_ALL_APPS, &s.add_title, text, vec![ControlSpec { id: ADD_BUTTON, kind: add }])
}

fn rule_card(ctx: &PageCtx<'_>, idx: usize, profile: &AppProfile) -> PageItem {
    let s = &ctx.locale.app_profiles;
    let at = |base: u16| ControlId(base + idx as u16);
    let controls = vec![
        ControlSpec { id: at(ENABLE_BASE), kind: ControlKind::Toggle { on: profile.enabled } },
        ControlSpec { id: at(SCOPE_BASE), kind: ControlKind::Segmented {
            labels: vec![s.scope_always.clone(), s.scope_fullscreen.clone()], selected: Some(usize::from(profile.fullscreen_only)),
        } },
        ControlSpec { id: at(TARGET_BASE), kind: ControlKind::IconButton { glyph: GLYPH_TARGET, tooltip: s.target_tooltip.clone() } },
        ControlSpec { id: at(DELETE_BASE), kind: ControlKind::IconButton { glyph: GLYPH_DELETE, tooltip: s.delete_tooltip.clone() } },
    ];
    card(GLYPH_APP_PROFILES, &profile.exe, &summary(ctx, &profile.target), controls)
}

fn level_card(ctx: &PageCtx<'_>, idx: usize, value: u8) -> PageItem {
    let (s, b) = (&ctx.locale.app_profiles, &ctx.app.brightness);
    let slider = ControlKind::Slider { value, min: b.min_brightness, max: b.max_brightness };
    let controls = vec![ControlSpec { id: ControlId(LEVEL_BASE + idx as u16), kind: slider }];
    card(GLYPH_LEVEL, &s.level_title, &format!("{value}{}", ctx.locale.flyout.percent_suffix), controls)
}

fn summary(ctx: &PageCtx<'_>, target: &ProfileTarget) -> String {
    let s = &ctx.locale.app_profiles;
    match target {
        ProfileTarget::Brightness(n) => s.summary_brightness.replace("{n}", &n.to_string()),
        ProfileTarget::Preset(id) => {
            let name = ctx.snapshot.settings.presets.iter().find(|p| &p.id == id).map_or(s.preset_missing.as_str(), |p| p.name.as_str());
            s.summary_preset.replace("{name}", name)
        }
    }
}

// Hedefi sıradaki ön ayara, son ön ayardan sonra sabit parlaklığa, oradan başa döndürür
// Cycles the target through the presets, then a fixed brightness, then back to the first preset
fn next_target(ctx: &ActionCtx<'_>, current: &ProfileTarget) -> ProfileTarget {
    let presets = &ctx.snapshot.settings.presets;
    let fixed = ProfileTarget::Brightness(ctx.app.app_profiles.default_brightness);
    let next = match current {
        ProfileTarget::Preset(id) => presets.iter().position(|p| &p.id == id).map(|i| i + 1).unwrap_or(0),
        ProfileTarget::Brightness(_) => 0,
    };
    presets.get(next).map_or(fixed, |p| ProfileTarget::Preset(p.id.clone()))
}

// Yeni kuralın hedefi: ilk ön ayar, yoksa varsayılan parlaklık / A new rule's target: the first preset, else the default brightness
pub fn default_target(snapshot: &UiSnapshot, app: &AppConfig) -> ProfileTarget {
    snapshot.settings.presets.first().map_or(ProfileTarget::Brightness(app.app_profiles.default_brightness), |p| ProfileTarget::Preset(p.id.clone()))
}
