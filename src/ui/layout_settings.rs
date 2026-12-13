use crate::config::UiConfig;
use crate::model::{Language, ThemeMode};
use crate::ui::layout::{FlyoutLayout, HeaderLayout, RectF, SECTION_GAP};
use crate::ui::state::{HitTarget, UiSnapshot};

// Ayarlar görünümü düzen sabitleri (DIP) / Settings view layout metrics in DIPs
const SETTING_ROW_HEIGHT: f32 = 44.0;
const SEGMENT_GROUP_HEIGHT: f32 = 32.0;
const LABEL_HEIGHT: f32 = 20.0;
const SCHEDULE_ROW_HEIGHT: f32 = 34.0;
const TOGGLE_PILL_WIDTH: f32 = 40.0;
const TOGGLE_PILL_HEIGHT: f32 = 22.0;
const SMALL_BTN_SIZE: f32 = 24.0;
const SEGMENT_GAP: f32 = 6.0;
const DRAFT_INPUT_HEIGHT: f32 = 30.0;
const DRAFT_TIME_WIDTH: f32 = 96.0;
const DRAFT_BRIGHT_WIDTH: f32 = 76.0;
const DRAFT_GAP: f32 = 8.0;
const DRAFT_ADD_MIN_WIDTH: f32 = 48.0;

#[derive(Debug, Clone)]
pub struct ScheduleRowLayout {
    pub bounds: RectF,
    pub label_rect: RectF,
    pub toggle_rect: RectF,
    pub delete_rect: RectF,
}

#[derive(Debug, Clone)]
pub struct DraftRowLayout {
    pub bounds: RectF,
    pub time_input: RectF,
    pub brightness_input: RectF,
    pub add_btn: RectF,
}

#[derive(Debug, Clone)]
pub struct SettingsLayout {
    pub autostart_row: RectF,
    pub autostart_toggle: RectF,
    pub theme_label: RectF,
    pub theme_options: [(ThemeMode, RectF); 3],
    pub language_label: RectF,
    pub language_options: [(Language, RectF); 2],
    pub schedules_label: RectF,
    pub schedule_rows: Vec<ScheduleRowLayout>,
    pub schedule_empty_rect: Option<RectF>,
    pub draft_row: DraftRowLayout,
}

pub fn build_settings_layout(
    ui: &UiConfig,
    y: f32,
    header: HeaderLayout,
    error_banner: Option<RectF>,
    snapshot: &UiSnapshot,
) -> FlyoutLayout {
    let width = ui.flyout_width as f32;
    let pad = ui.flyout_padding as f32;
    let content_w = (width - pad * 2.0).max(120.0);
    let settings = build_settings_body(
        pad, content_w, y, snapshot.settings.schedules.len(), ui.max_schedules,
    );
    FlyoutLayout {
        width,
        height: settings.draft_row.bounds.bottom + pad,
        header,
        error_banner,
        monitor_rows: Vec::new(),
        empty_state_rect: None,
        empty_refresh_btn: None,
        settings: Some(settings),
    }
}

fn build_settings_body(
    pad: f32,
    content_w: f32,
    mut y: f32,
    schedule_count: usize,
    max_schedules: usize,
) -> SettingsLayout {
    let (autostart_row, autostart_toggle) = build_autostart(pad, &mut y, content_w);
    let theme_label = RectF::from_xywh(pad, y, content_w, LABEL_HEIGHT);
    y += LABEL_HEIGHT + 4.0;
    let t = split_segments(pad, y, content_w, SEGMENT_GROUP_HEIGHT, 3);
    let theme_options = [(ThemeMode::System, t[0]), (ThemeMode::Light, t[1]), (ThemeMode::Dark, t[2])];
    y += SEGMENT_GROUP_HEIGHT + SECTION_GAP;

    let language_label = RectF::from_xywh(pad, y, content_w, LABEL_HEIGHT);
    y += LABEL_HEIGHT + 4.0;
    let l = split_segments(pad, y, content_w, SEGMENT_GROUP_HEIGHT, 2);
    let language_options = [(Language::Tr, l[0]), (Language::En, l[1])];
    y += SEGMENT_GROUP_HEIGHT + SECTION_GAP;

    let schedules_label = RectF::from_xywh(pad, y, content_w, LABEL_HEIGHT);
    y += LABEL_HEIGHT + 4.0;
    let (schedule_rows, schedule_empty_rect, next_y) =
        build_schedule_rows(pad, y, content_w, schedule_count, max_schedules);
    let draft_row = build_draft_row(pad, next_y + 4.0, content_w);

    SettingsLayout {
        autostart_row, autostart_toggle, theme_label, theme_options, language_label,
        language_options, schedules_label, schedule_rows, schedule_empty_rect, draft_row,
    }
}

fn build_autostart(pad: f32, y: &mut f32, content_w: f32) -> (RectF, RectF) {
    let row = RectF::from_xywh(pad, *y, content_w, SETTING_ROW_HEIGHT);
    let toggle = RectF::from_xywh(
        row.right - TOGGLE_PILL_WIDTH,
        row.center_y() - TOGGLE_PILL_HEIGHT * 0.5,
        TOGGLE_PILL_WIDTH,
        TOGGLE_PILL_HEIGHT,
    );
    *y += SETTING_ROW_HEIGHT + SECTION_GAP;
    (row, toggle)
}

fn build_schedule_rows(
    pad: f32,
    mut y: f32,
    content_w: f32,
    count: usize,
    max_schedules: usize,
) -> (Vec<ScheduleRowLayout>, Option<RectF>, f32) {
    if count == 0 {
        let empty = RectF::from_xywh(pad, y, content_w, SCHEDULE_ROW_HEIGHT);
        return (Vec::new(), Some(empty), empty.bottom);
    }
    let visible = count.min(max_schedules);
    let mut rows = Vec::with_capacity(visible);
    for _ in 0..visible {
        let bounds = RectF::from_xywh(pad, y, content_w, SCHEDULE_ROW_HEIGHT);
        let del_y = bounds.center_y() - SMALL_BTN_SIZE * 0.5;
        let delete_rect = RectF::from_xywh(bounds.right - SMALL_BTN_SIZE - 4.0, del_y, SMALL_BTN_SIZE, SMALL_BTN_SIZE);
        let tog_y = bounds.center_y() - TOGGLE_PILL_HEIGHT * 0.5;
        let toggle_rect = RectF::from_xywh(delete_rect.left - TOGGLE_PILL_WIDTH - 8.0, tog_y, TOGGLE_PILL_WIDTH, TOGGLE_PILL_HEIGHT);
        let label_rect = RectF::from_xywh(bounds.left + 8.0, bounds.top, (toggle_rect.left - bounds.left - 14.0).max(40.0), bounds.height());
        rows.push(ScheduleRowLayout { bounds, label_rect, toggle_rect, delete_rect });
        y += SCHEDULE_ROW_HEIGHT + 4.0;
    }
    (rows, None, y - 4.0)
}

fn build_draft_row(pad: f32, y: f32, content_w: f32) -> DraftRowLayout {
    let bounds = RectF::from_xywh(pad, y, content_w, SCHEDULE_ROW_HEIGHT);
    let iy = bounds.center_y() - DRAFT_INPUT_HEIGHT * 0.5;
    let time_input = RectF::from_xywh(bounds.left, iy, DRAFT_TIME_WIDTH, DRAFT_INPUT_HEIGHT);
    let brightness_input = RectF::from_xywh(
        time_input.right + DRAFT_GAP,
        iy,
        DRAFT_BRIGHT_WIDTH,
        DRAFT_INPUT_HEIGHT,
    );
    let add_x = brightness_input.right + DRAFT_GAP;
    let add_w = (bounds.right - add_x).max(DRAFT_ADD_MIN_WIDTH);
    let add_btn = RectF::from_xywh(add_x, iy, add_w, DRAFT_INPUT_HEIGHT);
    DraftRowLayout { bounds, time_input, brightness_input, add_btn }
}

fn split_segments(x: f32, y: f32, total_w: f32, h: f32, count: usize) -> Vec<RectF> {
    let gaps = SEGMENT_GAP * (count.saturating_sub(1) as f32);
    let seg_w = ((total_w - gaps) / (count as f32)).max(24.0);
    (0..count)
        .map(|i| RectF::from_xywh(x + (seg_w + SEGMENT_GAP) * (i as f32), y, seg_w, h))
        .collect()
}

pub fn hit_test_settings(s: &SettingsLayout, x: f32, y: f32) -> Option<HitTarget> {
    if s.autostart_toggle.contains(x, y) || s.autostart_row.contains(x, y) {
        return Some(HitTarget::AutostartToggle);
    }
    if let Some((mode, _)) = s.theme_options.into_iter().find(|(_, r)| r.contains(x, y)) {
        return Some(HitTarget::ThemeOption(mode));
    }
    if let Some((lang, _)) = s.language_options.into_iter().find(|(_, r)| r.contains(x, y)) {
        return Some(HitTarget::LanguageOption(lang));
    }
    for (idx, row) in s.schedule_rows.iter().enumerate() {
        if row.delete_rect.contains(x, y) { return Some(HitTarget::ScheduleDelete(idx)); }
        if row.toggle_rect.contains(x, y) { return Some(HitTarget::ScheduleToggle(idx)); }
    }
    let d = &s.draft_row;
    [
        (d.time_input, HitTarget::DraftTimeInput),
        (d.brightness_input, HitTarget::DraftBrightnessInput),
        (d.add_btn, HitTarget::DraftAddButton),
    ]
    .into_iter()
    .find_map(|(r, t)| r.contains(x, y).then_some(t))
}
