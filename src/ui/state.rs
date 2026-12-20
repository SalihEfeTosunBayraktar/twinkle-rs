use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use crate::model::{
    AppError, BrightnessLevel, Language, MonitorId, MonitorInfo, PresetCommand, ScheduleEntry, ThemeMode,
    UserSettings, WindowBounds,
};
pub use crate::ui::worker_settings::SettingChange;
pub use crate::ui::draft::{
    parse_brightness, parse_time, DraftField, ScheduleDraft, DEFAULT_DRAFT_BRIGHTNESS,
    DEFAULT_DRAFT_TIME,
};

// Arka plan işçisinden arayüz iş parçacığına paylaşılan salt okunur durum anlık görüntüsü
// Immutable snapshot shared from background worker to the Win32 UI thread
#[derive(Debug, Clone)]
pub struct UiSnapshot {
    pub monitors: Vec<MonitorInfo>,
    pub settings: UserSettings,
    pub loading: bool,
    // Paylaşımlı hata; metin gösterimde yerelleştirilir / Shared error; localized only when rendered
    pub error: Option<Arc<AppError>>,
}

impl UiSnapshot {
    pub fn initial(settings: UserSettings) -> Self {
        Self {
            monitors: Vec::new(),
            settings,
            loading: true,
            error: None,
        }
    }
}

// Arayüzden arka plan işçisine gönderilen engellemesiz komutlar
// Non-blocking commands dispatched from UI thread to background hardware worker
#[derive(Debug, Clone)]
pub enum UiCommand {
    Refresh,
    // Ön plandaki uygulama (dosya adı, tam ekran mı) / The foreground app (file name, whether fullscreen)
    Foreground { exe: String, fullscreen: bool },
    Profile(crate::model::ProfileCommand),
    SetBrightness {
        id: MonitorId,
        level: BrightnessLevel,
    },
    SetContrast {
        id: MonitorId,
        level: BrightnessLevel,
    },
    StepBrightness {
        id: MonitorId,
        delta: i16,
    },
    StepAll(i16),
    StepMonitorIndividual {
        id: MonitorId,
        delta: i16,
    },
    ToggleLinked(bool),
    SetAutostart(bool),
    SetTheme(ThemeMode),
    SetLanguage(Language),
    AddSchedule(ScheduleEntry),
    UpdateSchedule(ScheduleEntry),
    ToggleSchedule(String),
    RemoveSchedule(String),
    // Ayarlar penceresinin son konumu/boyutu / Last settings window position and size
    SaveSettingsWindowBounds(WindowBounds),
    // Ön ayar uygula/oluştur/düzenle / Apply, create or edit a preset
    Preset(PresetCommand),
    // Konum, geçiş süresi, boşta karartma tercihi / Location, ramp duration or idle dimming preference
    Setting(SettingChange),
    // Windows konumunu algıla; ayarlar penceresi yakalar, işçiye ulaşmaz / Detect the Windows location; the settings window intercepts it
    DetectLocation,
    Shutdown,
}

// Etkileşimli hedef türü; fare/klavye isabet testi için kullanılır
// Interactive hit-test target used by mouse and keyboard input handlers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    LinkButton,
    RefreshButton,
    SettingsButton,
    MonitorSlider(usize),
    MonitorExpand(usize),
    MonitorContrastSlider(usize),
    EmptyRefreshButton,
    // Ön ayar şeridindeki karo (ayarlardaki sıra) / A tile of the preset strip (index in settings order)
    PresetTile(usize),
}

// Sadece arayüz iş parçacığına ait geçici etkileşim durumu
// Ephemeral UI-thread-only interaction state (hover, drag, focus, optimistic levels)
pub struct UiInteraction {
    pub hovered: Option<HitTarget>,
    pub focused_row: Option<usize>,
    pub focused_target: Option<HitTarget>,
    pub dragging_monitor: Option<MonitorId>,
    pub dragging_contrast: Option<MonitorId>,
    pub expanded_monitors: HashSet<MonitorId>,
    pub optimistic_levels: HashMap<MonitorId, u8>,
    pub optimistic_contrast: HashMap<MonitorId, u8>,
    pub last_refresh: Instant,
    pub visible: bool,
    pub tracking_mouse_leave: bool,
    // Ön ayar şeridi kaydırması ve basılı etkileşimi / Preset strip scroll offset and the active press
    pub strip_scroll: f32,
    pub strip_press: Option<crate::ui::input_strip::StripPress>,
}

impl Default for UiInteraction {
    fn default() -> Self {
        Self {
            hovered: None,
            focused_row: None,
            focused_target: None,
            dragging_monitor: None,
            dragging_contrast: None,
            expanded_monitors: HashSet::new(),
            optimistic_levels: HashMap::new(),
            optimistic_contrast: HashMap::new(),
            last_refresh: Instant::now(),
            visible: false,
            tracking_mouse_leave: false,
            strip_scroll: 0.0,
            strip_press: None,
        }
    }
}

impl UiInteraction {
    // Sürükleme sırasında akıcı 60fps geri bildirim için iyimser değeri tercih eder
    // Prefers optimistic brightness during active slider drag for lag-free 60fps feedback
    pub fn display_brightness(&self, monitor: &MonitorInfo) -> u8 {
        self.optimistic_levels
            .get(&monitor.id)
            .copied()
            .unwrap_or_else(|| monitor.brightness.value())
    }

    // Kontrast sürüklemesi sırasında akıcı geri bildirim için iyimser değeri döndürür
    // Prefers optimistic contrast during active contrast slider drag for lag-free feedback
    pub fn display_contrast(&self, monitor: &MonitorInfo) -> Option<u8> {
        monitor.contrast.map(|c| {
            self.optimistic_contrast
                .get(&monitor.id)
                .copied()
                .unwrap_or_else(|| c.value())
        })
    }
}
