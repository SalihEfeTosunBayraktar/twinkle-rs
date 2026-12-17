use std::time::{Duration, Instant};

use crate::config::LocaleBundle;
use crate::model::MonitorInfo;
use crate::ui::state::UiCommand;

// NOTIFYICONDATAW.szTip 128 UTF-16 birimi tutar (127 karakter + NUL)
// NOTIFYICONDATAW.szTip holds 128 UTF-16 units (127 units + NUL terminator)
pub const TRAY_TIP_MAX_UTF16: usize = 127;

// Orta tıkta hedefi döndürür: Tüm Ekranlar -> 0 -> 1 -> ... -> Tüm Ekranlar
// Cycles tray scroll target on middle-click: All Displays -> 0 -> 1 -> ... -> All Displays
pub fn cycle_tray_target(current: Option<usize>, monitor_count: usize) -> Option<usize> {
    if monitor_count == 0 {
        return None;
    }
    match current {
        None => Some(0),
        Some(idx) if idx + 1 < monitor_count => Some(idx + 1),
        Some(_) => None,
    }
}

// Tepsi ipucunu yerelleştirilmiş metinle biçimlendirir ve 127 UTF-16 sınırına kırpar
// Formats localized tray tooltip and clamps it to the 127-UTF16-unit Win32 limit
pub fn format_tray_tooltip(
    locale: &LocaleBundle,
    monitors: &[MonitorInfo],
    target: Option<usize>,
) -> String {
    let raw = match target.and_then(|idx| monitors.get(idx)) {
        Some(mon) => format!(
            "{} · {} ({}{})",
            locale.app.title,
            mon.name,
            mon.brightness.value(),
            locale.flyout.percent_suffix
        ),
        None => format!("{} · {}", locale.app.title, locale.flyout.all_displays),
    };
    clamp_utf16(&raw, TRAY_TIP_MAX_UTF16)
}

// Çok baytlı karakterleri bölmeden UTF-16 kod birimi sınırında güvenli kırpma yapar
// Truncates safely on UTF-8 char boundaries without exceeding max UTF-16 code units
pub fn clamp_utf16(text: &str, max_units: usize) -> String {
    let mut out = String::new();
    let mut units = 0;
    for ch in text.chars() {
        let len = ch.len_utf16();
        if units + len > max_units {
            break;
        }
        out.push(ch);
        units += len;
    }
    out
}

// Tepsi tekerlek olayını hedef monitöre veya tüm ekranlara yönelik worker komutuna çevirir
// Resolves a tray wheel event into either a single-monitor or all-monitors worker command
pub fn resolve_tray_wheel_command(
    monitors: &[MonitorInfo],
    tray_scroll_target: &mut Option<usize>,
    explicit_index: Option<usize>,
    delta: i16,
) -> Option<UiCommand> {
    if monitors.is_empty() || delta == 0 {
        return None;
    }
    match explicit_index.or(*tray_scroll_target) {
        Some(idx) => {
            if let Some(mon) = monitors.get(idx) {
                Some(UiCommand::StepMonitorIndividual {
                    id: mon.id.clone(),
                    delta,
                })
            } else if explicit_index.is_none() {
                // Monitör sayısı azaldıysa geçersiz hedefi sıfırlayıp tüm ekranlara geçer
                // Resets stale target to All Displays when the monitor count shrinks
                *tray_scroll_target = None;
                Some(UiCommand::StepAll(delta))
            } else {
                None
            }
        }
        None => Some(UiCommand::StepAll(delta)),
    }
}

// Tekerlek serisinin başı: ilk adım ya da son adımdan beri `idle_ms` geçmiş olması
// Start of a wheel burst: the first step ever, or `idle_ms` elapsed since the previous step
pub fn is_wheel_burst_start(last_step: Option<Instant>, now: Instant, idle_ms: u64) -> bool {
    last_step.is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(idle_ms))
}
