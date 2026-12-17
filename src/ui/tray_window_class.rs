use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, WindowFromPoint, GA_ROOT,
};

// Tepsi simgelerini barındıran kabuk pencere sınıfları (Win10 ve Win11, ikincil ekran, taşma paneli)
// Shell window classes hosting notification icons (Win10/11, secondary monitor, overflow flyout)
const TRAY_WINDOW_CLASSES: [&str; 4] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];

const CLASS_NAME_BUF: usize = 64;

pub fn is_tray_window_class(class: &str) -> bool {
    TRAY_WINDOW_CLASSES.contains(&class)
}

// Noktanın altındaki üst düzey pencere bir görev çubuğu/taşma penceresi mi (kanca içinden ucuz çağrı)
// Whether the top-level window under the point is a taskbar/overflow window (cheap, hook-safe)
pub fn is_tray_window_at(pt: POINT) -> bool {
    // SAFETY: Read-only window queries; every returned handle is checked before use.
    unsafe {
        let hit = WindowFromPoint(pt);
        if hit.is_invalid() {
            return false;
        }
        let root = GetAncestor(hit, GA_ROOT);
        let target = if root.is_invalid() { hit } else { root };
        let mut buf = [0u16; CLASS_NAME_BUF];
        let len = GetClassNameW(target, &mut buf);
        len > 0 && is_tray_window_class(&String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_taskbar_and_overflow_classes() {
        for class in TRAY_WINDOW_CLASSES {
            assert!(is_tray_window_class(class), "{class}");
        }
    }

    #[test]
    fn rejects_game_and_desktop_classes() {
        for class in ["UnityWndClass", "Progman", "WorkerW", "", "shell_traywnd"] {
            assert!(!is_tray_window_class(class), "{class}");
        }
    }

    #[test]
    fn point_far_outside_any_window_is_not_tray() {
        assert!(!is_tray_window_at(POINT { x: -32000, y: -32000 }));
    }
}
