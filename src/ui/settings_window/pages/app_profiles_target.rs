use crate::config::{AppConfig, LocaleBundle};
use crate::model::{AppProfile, ProfileCommand, ProfileTarget};
use crate::ui::settings_window::page::{ControlKind, DropdownVisual, MenuEntry};
use crate::ui::state::{UiCommand, UiSnapshot};

const GLYPH_FIXED: &str = "\u{E706}";

// Hedef seçicinin düğmesi: sabit parlaklıkta "Sabit parlaklık · %30", ön ayarda ön ayarın simgesi, rengi ve adı
// The target selector button: "Fixed brightness · 30%" for a fixed level, the preset's icon, color and name for a preset
pub(super) fn selector(snapshot: &UiSnapshot, locale: &LocaleBundle, profile: &AppProfile) -> ControlKind {
    let s = &locale.app_profiles;
    match &profile.target {
        ProfileTarget::Brightness(n) => ControlKind::Dropdown {
            visual: DropdownVisual::Glyph(GLYPH_FIXED),
            label: s.target_fixed_value.replace("{n}", &n.to_string()),
        },
        ProfileTarget::Preset(id) => match snapshot.settings.presets.iter().find(|p| &p.id == id) {
            Some(p) => ControlKind::Dropdown { visual: DropdownVisual::Preset { icon: p.icon.clone(), color: p.color.clone() }, label: p.name.clone() },
            None => ControlKind::Dropdown { visual: DropdownVisual::Glyph(GLYPH_FIXED), label: s.preset_missing.clone() },
        },
    }
}

// Menü: "Sabit parlaklık" + her ön ayar; geçerli olan işaretli. Seçim mevcut SetTarget komutunu gönderir
// The menu: "Fixed brightness" plus every preset, the current one checked. Picking one sends the existing SetTarget command
pub(super) fn menu_entries(snapshot: &UiSnapshot, app: &AppConfig, locale: &LocaleBundle, profile: &AppProfile) -> Vec<MenuEntry> {
    let set = |target: ProfileTarget| UiCommand::Profile(ProfileCommand::SetTarget { id: profile.id.clone(), target });
    let fixed = match profile.target {
        ProfileTarget::Brightness(n) => n,
        ProfileTarget::Preset(_) => app.app_profiles.default_brightness,
    };
    let first = MenuEntry {
        label: locale.app_profiles.target_fixed.clone(),
        checked: matches!(profile.target, ProfileTarget::Brightness(_)),
        command: set(ProfileTarget::Brightness(fixed)),
    };
    let presets = snapshot.settings.presets.iter().map(|p| MenuEntry {
        label: p.name.clone(),
        checked: profile.target == ProfileTarget::Preset(p.id.clone()),
        command: set(ProfileTarget::Preset(p.id.clone())),
    });
    std::iter::once(first).chain(presets).collect()
}
