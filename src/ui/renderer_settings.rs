use crate::model::{Language, ThemeMode};
use crate::ui::d2d_helpers::{draw_rounded_rect, draw_text, fill_circle, fill_rounded_rect};
use crate::ui::layout::RectF;
use crate::ui::layout_settings::SettingsLayout;
use crate::ui::renderer::RenderCtx;
use crate::ui::renderer_schedules::draw_schedules;
use crate::ui::state::HitTarget;

pub(crate) const BUTTON_RADIUS: f32 = 6.0;
pub(crate) const FOCUS_RING_STROKE: f32 = 1.6;

// Ayarlar görünümünü (otomatik başlatma, tema, dil, saat bazlı zamanlama) çizer
// Renders the Settings view (autostart, theme, language, and time-of-day schedules)
pub fn draw_settings_view(ctx: &RenderCtx<'_>, layout: &SettingsLayout) {
    draw_autostart_row(ctx, layout);

    draw_text(ctx.rt, &ctx.locale.settings.theme_label, &ctx.formats.caption_left, layout.theme_label, &ctx.brushes.text_sec);
    for (mode, rect) in layout.theme_options {
        let label = match mode {
            ThemeMode::System => &ctx.locale.settings.theme_system,
            ThemeMode::Light => &ctx.locale.settings.theme_light,
            ThemeMode::Dark => &ctx.locale.settings.theme_dark,
        };
        let active = ctx.snapshot.settings.theme == mode;
        draw_segment(ctx, rect, label, active, HitTarget::ThemeOption(mode));
    }

    draw_text(ctx.rt, &ctx.locale.settings.language_label, &ctx.formats.caption_left, layout.language_label, &ctx.brushes.text_sec);
    for (lang, rect) in layout.language_options {
        let label = match lang {
            Language::Tr => &ctx.locale.settings.language_tr,
            Language::En => &ctx.locale.settings.language_en,
        };
        let active = ctx.snapshot.settings.language == lang;
        draw_segment(ctx, rect, label, active, HitTarget::LanguageOption(lang));
    }

    draw_schedules(ctx, layout);
}

fn draw_autostart_row(ctx: &RenderCtx<'_>, layout: &SettingsLayout) {
    let text_w = (layout.autostart_toggle.left - layout.autostart_row.left - 8.0).max(40.0);
    let title_r = RectF::from_xywh(layout.autostart_row.left, layout.autostart_row.top + 2.0, text_w, 20.0);
    let desc_r = RectF::from_xywh(layout.autostart_row.left, layout.autostart_row.top + 22.0, text_w, 18.0);
    draw_text(ctx.rt, &ctx.locale.settings.autostart_label, &ctx.formats.body_left, title_r, &ctx.brushes.text_pri);
    draw_text(ctx.rt, &ctx.locale.settings.autostart_description, &ctx.formats.caption_left, desc_r, &ctx.brushes.text_sec);
    draw_toggle_pill(
        ctx,
        layout.autostart_toggle,
        ctx.snapshot.settings.autostart,
        ctx.interaction.focused_target == Some(HitTarget::AutostartToggle),
    );
}

fn draw_segment(ctx: &RenderCtx<'_>, rect: RectF, label: &str, active: bool, target: HitTarget) {
    let b = ctx.brushes;
    let hovered = ctx.interaction.hovered == Some(target);
    let focused = ctx.interaction.focused_target == Some(target);
    fill_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, &b.elevated);
    let stroke = if focused {
        &b.focus
    } else if active {
        &b.accent
    } else {
        &b.border
    };
    let stroke_w = if active || focused { 1.8 } else if hovered { 1.3 } else { 1.0 };
    draw_rounded_rect(ctx.rt, rect, BUTTON_RADIUS, stroke_w, stroke);
    draw_text(ctx.rt, label, &ctx.formats.body_center, rect, if active { &b.accent } else { &b.text_pri });
}

pub(crate) fn draw_toggle_pill(ctx: &RenderCtx<'_>, rect: RectF, on: bool, focused: bool) {
    let b = ctx.brushes;
    let radius = rect.height() * 0.5;
    fill_rounded_rect(ctx.rt, rect, radius, if on { &b.accent } else { &b.elevated });
    if !on {
        draw_rounded_rect(ctx.rt, rect, radius, 1.0, &b.border);
    }
    if focused {
        let ring = expand_rect(rect, 2.0);
        draw_rounded_rect(ctx.rt, ring, radius + 2.0, FOCUS_RING_STROKE, &b.focus);
    }
    let knob_r = (radius - 3.0).max(4.0);
    let knob_x = if on { rect.right - radius } else { rect.left + radius };
    // Kapalı durumda >= 4.5:1 kontrast için text_sec kullanılır
    // Uses text_sec when OFF so the toggle knob keeps >= 4.5:1 contrast in light & dark themes
    fill_circle(ctx.rt, knob_x, rect.center_y(), knob_r, if on { &b.thumb } else { &b.text_sec });
}

pub(crate) fn expand_rect(rect: RectF, pad: f32) -> RectF {
    RectF::from_xywh(rect.left - pad, rect.top - pad, rect.width() + pad * 2.0, rect.height() + pad * 2.0)
}
