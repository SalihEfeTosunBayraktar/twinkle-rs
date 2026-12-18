use crate::config::SettingsWindowStrings;
use crate::model::{IdleDimMode, IdleSettings};
use crate::service::idle_logic::resolve;
use crate::ui::settings_window::page::{
    ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, SettingsPage,
};
use crate::ui::state::{SettingChange, UiCommand};

const GLYPH_IDLE_DIMMING: &str = "\u{E708}";
const GLYPH_TIMER: &str = "\u{E823}";
const GLYPH_SUN: &str = "\u{E706}";
const GLYPH_SCREEN: &str = "\u{E7F4}";

const ENABLE: ControlId = ControlId(1);
const MINUTES: ControlId = ControlId(2);
const MODE: ControlId = ControlId(3);
const LEVEL: ControlId = ControlId(4);
const FADE: ControlId = ControlId(5);
const FULLSCREEN: ControlId = ControlId(6);

// Segment sırası düzen ve eylemde ortaktır / Segment order shared by layout and actions
const MODES: [IdleDimMode; 2] = [IdleDimMode::Percent, IdleDimMode::Absolute];

// Boşta karartma: aç/kapat, süre, düzey türü ve değeri, sönme süresi, tam ekran davranışı
// Idle dimming: toggle, idle time, level type and value, fade duration, fullscreen behavior
pub struct IdleDimmingPage;

impl SettingsPage for IdleDimmingPage {
    fn key(&self) -> &'static str {
        "idle_dimming"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_IDLE_DIMMING
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_idle_dimming
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        let (p, cfg) = (&ctx.locale.idle_page, &ctx.app.idle);
        let settings = &ctx.snapshot.settings.idle;
        let r = resolve(settings, cfg);
        let (minutes, secs) = ((r.threshold.as_secs() / 60).to_string(), r.ramp.as_secs());
        let level_desc = match r.mode {
            IdleDimMode::Percent => &p.level_percent_description,
            IdleDimMode::Absolute => &p.level_absolute_description,
        };
        let ramp_desc = if secs == 0 { p.ramp_instant.clone() } else { p.ramp_description.replace("{n}", &secs.to_string()) };
        let labels = vec![p.mode_percent.clone(), p.mode_absolute.clone()];
        vec![
            card(GLYPH_IDLE_DIMMING, &p.enable_title, &p.enable_description, ENABLE, ControlKind::Toggle { on: settings.enabled }),
            card(GLYPH_TIMER, &p.minutes_title, &p.minutes_description.replace("{n}", &minutes), MINUTES,
                slider(r.threshold.as_secs() / 60, u64::from(cfg.min_minutes), u64::from(cfg.max_minutes))),
            card(GLYPH_SUN, &p.mode_title, &p.mode_description, MODE,
                ControlKind::Segmented { labels, selected: MODES.iter().position(|m| *m == r.mode) }),
            card(GLYPH_SUN, &p.level_title, &level_desc.replace("{n}", &r.level.to_string()), LEVEL,
                slider(u64::from(r.level), u64::from(cfg.min_level), 100)),
            card(GLYPH_TIMER, &p.ramp_title, &ramp_desc, FADE, slider(secs, 0, u64::from(cfg.max_ramp_secs))),
            card(GLYPH_SCREEN, &p.fullscreen_title, &p.fullscreen_description, FULLSCREEN,
                ControlKind::Toggle { on: settings.dim_during_fullscreen }),
        ]
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        let mut next = ctx.snapshot.settings.idle;
        match id {
            ENABLE => next.enabled = !next.enabled,
            FULLSCREEN => next.dim_during_fullscreen = !next.dim_during_fullscreen,
            MODE => match MODES.get(option) {
                Some(mode) => next.mode = *mode,
                None => return,
            },
            _ => return,
        }
        send(ctx, next);
    }

    fn set_value(&self, id: ControlId, value: u8, ctx: &mut ActionCtx<'_>) {
        let mut next = ctx.snapshot.settings.idle;
        match id {
            MINUTES => next.minutes = Some(u16::from(value)),
            LEVEL => next.level = Some(value),
            FADE => next.ramp_secs = Some(u16::from(value)),
            _ => return,
        }
        send(ctx, next);
    }
}

fn send(ctx: &mut ActionCtx<'_>, next: IdleSettings) {
    ctx.commands.push(UiCommand::Setting(SettingChange::Idle(next)));
}

// Kaydırıcı sınırları u8'e sığar (app.toml sınırları 100-120 civarıdır) / Slider bounds fit u8 (app.toml bounds are around 100-120)
fn slider(value: u64, min: u64, max: u64) -> ControlKind {
    let to_u8 = |v: u64| u8::try_from(v).unwrap_or(u8::MAX);
    ControlKind::Slider { value: to_u8(value), min: to_u8(min), max: to_u8(max) }
}

fn card(glyph: &'static str, title: &str, description: &str, id: ControlId, kind: ControlKind) -> PageItem {
    PageItem::Card(CardSpec {
        glyph: Some(glyph),
        title: title.to_string(),
        description: description.to_string(),
        controls: vec![ControlSpec { id, kind }],
    })
}
