use std::path::Path;

use crate::backend::app_icons::icon_pixels;
use crate::backend::com_apartment::ComApartment;
use crate::config::ConfigBundle;
use crate::model::{AppProfile, Language, ProfileTarget};
use crate::ui::settings_window::app_profiles_tests::{snapshot, state};
use crate::ui::settings_window::evidence_tests::{render_with_icons, write_png, Shot};
use crate::ui::settings_window::layout::{ControlRef, Hit, SwTarget};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::state::SwState;

const TALL: (f32, f32) = (980.0, 1020.0);
const NARROW: (f32, f32) = (640.0, 1100.0);

fn app(id: &str, exe: &str, path: Option<String>, name: Option<&str>, target: ProfileTarget, fullscreen_only: bool) -> AppProfile {
    AppProfile { id: id.into(), exe: exe.into(), target, fullscreen_only, enabled: true, path, name: name.map(Into::into) }
}

// Gerçek sistem exe'leri: ikisi simgeli, biri yolu olmayan eski kural, biri bulunamayan yol (genel glif)
// Real system exes: three with icons, an old rule without a path, and one missing path (generic glyph)
fn rules() -> Vec<AppProfile> {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let sys = |f: &str| Some(format!(r"{win}\System32\{f}"));
    vec![
        app("a", "notepad.exe", sys("notepad.exe"), Some("Notepad"), ProfileTarget::Brightness(30), false),
        app("b", "explorer.exe", Some(format!(r"{win}\explorer.exe")), Some("File Explorer"), ProfileTarget::Preset("p1".into()), false),
        app("c", "regedit.exe", Some(format!(r"{win}\regedit.exe")), Some("Registry Editor"), ProfileTarget::Preset("p0".into()), true),
        app("d", "eldenring.exe", Some(r"D:\Missing\eldenring.exe".into()), Some("Elden Ring"), ProfileTarget::Brightness(35), true),
        app("e", "vlc.exe", None, None, ProfileTarget::Preset("p2".into()), false),
    ]
}

fn icons(rules: &[AppProfile]) -> RuleIcons {
    let _com = ComApartment::enter();
    let mut icons = RuleIcons::default();
    for r in rules {
        if let Some(px) = r.path.as_deref().and_then(|p| icon_pixels(p, 48)) {
            icons.insert(&r.exe, px);
        }
    }
    icons
}

// SETTINGS_EVIDENCE_DIR ayarlıysa uygulama simgeli kural kartı PNG'lerini yazar / Writes the PNGs of the rule cards with app icons when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_rule_icon_and_selector_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let (t, rules) = (&bundle.theme, rules());
    let icons = icons(&rules);
    assert!(icons.has("notepad.exe") && icons.has("explorer.exe") && !icons.has("eldenring.exe"));
    let (dark, light) = ((&t.dark, &t.settings_window.dark), (&t.light, &t.settings_window.light));
    let keyboard = SwState { focused: Some(SwTarget::Control(ControlRef { item: 3, control: 2 })), focus_visible: true, ..state() };
    let hover = Hit { target: SwTarget::Control(ControlRef { item: 6, control: 2 }), option: 0 };
    let hovered = SwState { hovered: Some(hover), ..state() };
    let shot = |state: SwState, palettes, language, size| Shot { state, snap: snapshot(rules.clone()), palettes, language, size };
    let shots = [
        ("q31-app-profiles-en-dark.png", shot(state(), dark, Language::En, TALL)),
        ("q31-app-profiles-en-light.png", shot(state(), light, Language::En, TALL)),
        ("q31-app-profiles-tr-dark.png", shot(state(), dark, Language::Tr, TALL)),
        ("q31-app-profiles-tr-light.png", shot(hovered, light, Language::Tr, TALL)),
        ("q31-app-profiles-keyboard-en-dark.png", shot(keyboard, dark, Language::En, TALL)),
        ("q31-app-profiles-narrow-en-light.png", shot(state(), light, Language::En, NARROW)),
    ];
    for (file, shot) in shots {
        write_png(&Path::new(&dir).join(file), &render_with_icons(&bundle, &shot, &icons));
    }
}
