use std::time::{Duration, Instant};

// Etkinlik kaybıyla gizlenen panelin hemen ardından gelen tepsi tıklaması paneli yeniden açmamalı
// A tray click right after a deactivate-hide must not reopen the flyout (it is the same click)
pub fn within_toggle_guard(last_hide: Option<Instant>, now: Instant, guard_ms: u64) -> bool {
    last_hide.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(guard_ms))
}

// WM_SETTINGCHANGE parametresi tema değişimini mi bildiriyor / Whether the setting name means a theme change
pub fn is_theme_setting(name: Option<&str>) -> bool {
    name == Some(IMMERSIVE_COLOR_SET)
}

const IMMERSIVE_COLOR_SET: &str = "ImmersiveColorSet";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_inside_guard_window_is_ignored() {
        let t0 = Instant::now();
        assert!(within_toggle_guard(Some(t0), t0 + Duration::from_millis(50), 200));
        assert!(!within_toggle_guard(Some(t0), t0 + Duration::from_millis(200), 200));
        assert!(!within_toggle_guard(Some(t0), t0 + Duration::from_secs(5), 200));
    }

    #[test]
    fn no_recorded_hide_never_blocks() {
        assert!(!within_toggle_guard(None, Instant::now(), 200));
    }

    #[test]
    fn only_immersive_color_set_is_a_theme_change() {
        assert!(is_theme_setting(Some("ImmersiveColorSet")));
        assert!(!is_theme_setting(Some("TraySettings")));
        assert!(!is_theme_setting(None));
    }
}
