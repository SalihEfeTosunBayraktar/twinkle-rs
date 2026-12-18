use crate::config::SettingsWindowStrings;
use crate::model::{Language, ThemeMode};
use crate::ui::settings_window::page::{
    ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, SettingsPage,
};
use crate::ui::state::UiCommand;

const GLYPH_GENERAL: &str = "\u{E713}";
const GLYPH_AUTOSTART: &str = "\u{E7E8}";
const GLYPH_THEME: &str = "\u{E790}";
const GLYPH_LANGUAGE: &str = "\u{E774}";

const AUTOSTART: ControlId = ControlId(1);
const THEME: ControlId = ControlId(2);
const LANGUAGE: ControlId = ControlId(3);

// Segment sırası düzen ve eylemde ortaktır / Segment order shared by layout and actions
const THEMES: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
const LANGUAGES: [Language; 2] = [Language::Tr, Language::En];

// Genel: otomatik başlatma, tema, dil / General: autostart, theme, language
pub struct GeneralPage;

impl SettingsPage for GeneralPage {
    fn key(&self) -> &'static str {
        "general"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_GENERAL
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_general
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        let (s, w, settings) = (&ctx.locale.settings, &ctx.locale.settings_window, &ctx.snapshot.settings);
        let autostart = card(GLYPH_AUTOSTART, &s.autostart_label, &s.autostart_description, AUTOSTART,
            ControlKind::Toggle { on: settings.autostart });
        let theme_labels = vec![s.theme_system.clone(), s.theme_light.clone(), s.theme_dark.clone()];
        let theme = card(GLYPH_THEME, &s.theme_label, &w.theme_description, THEME, ControlKind::Segmented {
            labels: theme_labels,
            selected: THEMES.iter().position(|t| *t == settings.theme),
        });
        let lang_labels = vec![s.language_tr.clone(), s.language_en.clone()];
        let language = card(GLYPH_LANGUAGE, &s.language_label, &w.language_description, LANGUAGE, ControlKind::Segmented {
            labels: lang_labels,
            selected: LANGUAGES.iter().position(|l| *l == settings.language),
        });
        vec![autostart, theme, language]
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        let cmd = match id {
            AUTOSTART => Some(UiCommand::SetAutostart(!ctx.snapshot.settings.autostart)),
            THEME => THEMES.get(option).map(|t| UiCommand::SetTheme(*t)),
            LANGUAGE => LANGUAGES.get(option).map(|l| UiCommand::SetLanguage(*l)),
            _ => None,
        };
        ctx.commands.extend(cmd);
    }
}

fn card(glyph: &'static str, title: &str, description: &str, id: ControlId, kind: ControlKind) -> PageItem {
    PageItem::Card(CardSpec {
        glyph: Some(glyph),
        title: title.to_string(),
        description: description.to_string(),
        controls: vec![ControlSpec { id, kind }],
    })
}
