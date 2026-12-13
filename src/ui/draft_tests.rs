use crate::ui::draft::{parse_brightness, parse_time, DraftField, ScheduleDraft};
use crate::ui::input::handle_char_input;
use crate::ui::state::{UiInteraction, UiView};

#[test]
fn parse_time_accepts_standard_and_compact_formats() {
    assert_eq!(parse_time("21:00"), Some((21, 0)));
    assert_eq!(parse_time("8:05"), Some((8, 5)));
    assert_eq!(parse_time("0:00"), Some((0, 0)));
    assert_eq!(parse_time("23:59"), Some((23, 59)));
    assert_eq!(parse_time("0830"), Some((8, 30)));
    assert_eq!(parse_time("0000"), Some((0, 0)));
    assert_eq!(parse_time("2359"), Some((23, 59)));
    assert_eq!(parse_time(" 09:15 "), Some((9, 15)));
}

#[test]
fn parse_time_rejects_invalid_values_and_formats() {
    for bad in ["", "25:00", "24:00", "12:60", "8:5", "123", "12:34:56", "ab:cd", "-1:00", "2400", "1260"] {
        assert_eq!(parse_time(bad), None, "expected None for '{bad}'");
    }
}

#[test]
fn parse_brightness_validates_range_and_digits() {
    assert_eq!(parse_brightness("0", 0, 100).map(|b| b.value()), Some(0));
    assert_eq!(parse_brightness("50", 0, 100).map(|b| b.value()), Some(50));
    assert_eq!(parse_brightness("100", 0, 100).map(|b| b.value()), Some(100));
    assert_eq!(parse_brightness("25", 10, 90).map(|b| b.value()), Some(25));

    assert_eq!(parse_brightness("", 0, 100), None);
    assert_eq!(parse_brightness("101", 0, 100), None);
    assert_eq!(parse_brightness("256", 0, 100), None);
    assert_eq!(parse_brightness("-5", 0, 100), None);
    assert_eq!(parse_brightness("50%", 0, 100), None);
    assert_eq!(parse_brightness("5", 10, 90), None);
    assert_eq!(parse_brightness("95", 10, 90), None);
}

#[test]
fn time_typing_auto_inserts_colon_and_enforces_limits() {
    let mut draft = ScheduleDraft { active_field: Some(DraftField::Time), ..Default::default() };
    assert!(draft.clear_active_text());
    assert_eq!(draft.time_text, "");

    for ch in ['0', '8', '3', '0'] {
        assert!(draft.push_char(ch));
    }
    assert_eq!(draft.time_text, "08:30");
    assert_eq!(parse_time(&draft.time_text), Some((8, 30)));
    // Fazla rakam veya harf reddedilir / Extra digits or letters are rejected
    assert!(!draft.push_char('5'));
    assert!(!draft.push_char('a'));
    assert!(!draft.push_char(':'));
}

#[test]
fn time_typing_supports_single_digit_hour_and_backspace() {
    let mut draft = ScheduleDraft { active_field: Some(DraftField::Time), ..Default::default() };
    draft.clear_active_text();

    // Baştaki ':' reddedilir / Leading colon is rejected
    assert!(!draft.push_char(':'));
    for ch in ['8', ':', '0', '5'] {
        assert!(draft.push_char(ch));
    }
    assert_eq!(draft.time_text, "8:05");
    // İki dakika rakamından sonra üçüncüsü reddedilir / Third minute digit is rejected
    assert!(!draft.push_char('9'));

    assert!(draft.push_char('\u{8}'));
    assert_eq!(draft.time_text, "8:0");
    assert!(draft.push_char('9'));
    assert_eq!(draft.time_text, "8:09");
}

#[test]
fn brightness_typing_filters_digits_and_clears_invalid_flag() {
    let mut draft = ScheduleDraft {
        active_field: Some(DraftField::Brightness),
        invalid_input: true,
        ..Default::default()
    };
    assert!(draft.clear_active_text());
    assert!(!draft.invalid_input);

    assert!(!draft.push_char(':'));
    assert!(!draft.push_char('x'));
    for ch in ['1', '0', '0'] {
        assert!(draft.push_char(ch));
    }
    assert_eq!(draft.brightness_text, "100");
    assert!(!draft.push_char('0'));
    assert!(draft.backspace());
    assert_eq!(draft.brightness_text, "10");
}

#[test]
fn handle_char_input_only_edits_active_field_in_settings_view() {
    let mut interaction = UiInteraction {
        view: UiView::Main,
        draft: ScheduleDraft { active_field: Some(DraftField::Brightness), ..Default::default() },
        ..Default::default()
    };
    assert!(!handle_char_input('9', &mut interaction).needs_repaint);

    interaction.view = UiView::Settings;
    assert!(!handle_char_input('\r', &mut interaction).needs_repaint);
    assert!(handle_char_input('\u{8}', &mut interaction).needs_repaint);
    assert_eq!(interaction.draft.brightness_text, "5");
    assert!(handle_char_input('5', &mut interaction).needs_repaint);
    assert_eq!(interaction.draft.brightness_text, "55");
}

#[test]
fn select_all_replace_on_type_overwrites_time_and_brightness_on_first_digit() {
    let mut draft = ScheduleDraft::default();
    assert_eq!(draft.time_text, "21:00");
    assert_eq!(draft.brightness_text, "50");

    // "21:00" alanına tıklayıp "0830" yazmak doğrudan "08:30" üretmeli
    // Focusing "21:00" and typing "0830" must overwrite directly into "08:30"
    draft.focus_field(DraftField::Time);
    assert!(draft.replace_on_type);
    // Geçersiz karakter seçimi bozmaz / Invalid char preserves existing text and selection
    assert!(!draft.push_char('x'));
    assert!(!draft.push_char(':'));
    assert_eq!(draft.time_text, "21:00");
    assert!(draft.replace_on_type);

    for ch in ['0', '8', '3', '0'] {
        assert!(draft.push_char(ch));
    }
    assert_eq!(draft.time_text, "08:30");
    assert!(!draft.replace_on_type);

    // "50" alanına tıklayıp "80" yazmak doğrudan "80" üretmeli
    // Focusing "50" and typing "80" must overwrite directly into "80"
    draft.focus_field(DraftField::Brightness);
    assert!(draft.replace_on_type);
    assert!(draft.push_char('8'));
    assert!(!draft.replace_on_type);
    assert!(draft.push_char('0'));
    assert_eq!(draft.brightness_text, "80");
}

#[test]
fn ctrl_a_rearms_replace_on_type_and_backspace_clears_selection() {
    let mut interaction = UiInteraction { view: UiView::Settings, ..Default::default() };
    interaction.draft.focus_field(DraftField::Brightness);
    assert!(handle_char_input('7', &mut interaction).needs_repaint);
    assert!(handle_char_input('5', &mut interaction).needs_repaint);
    assert_eq!(interaction.draft.brightness_text, "75");
    assert!(!interaction.draft.replace_on_type);

    // Ctrl+A ('\u{1}') seçimi yeniden etkinleştirir / Ctrl+A re-arms replace_on_type
    assert!(handle_char_input('\u{1}', &mut interaction).needs_repaint);
    assert!(interaction.draft.replace_on_type);
    assert!(handle_char_input('1', &mut interaction).needs_repaint);
    assert!(handle_char_input('0', &mut interaction).needs_repaint);
    assert!(handle_char_input('0', &mut interaction).needs_repaint);
    assert_eq!(interaction.draft.brightness_text, "100");

    // Ctrl+A ardından Backspace tüm metni tek seferde temizler
    // Ctrl+A followed by Backspace clears the entire field in one keystroke
    assert!(handle_char_input('\u{1}', &mut interaction).needs_repaint);
    assert!(handle_char_input('\u{8}', &mut interaction).needs_repaint);
    assert_eq!(interaction.draft.brightness_text, "");
    assert!(!interaction.draft.replace_on_type);
}
