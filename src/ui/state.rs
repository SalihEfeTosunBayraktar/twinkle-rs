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
    // Odak halkası yalnız klavye gezintisinden sonra görünür (focus-visible) / Focus ring shows only after keyboard navigation
    pub keyboard_nav: bool,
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
            keyboard_nav: false,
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
    // Fare girdisi odak halkasını gizler; klavye odağı mantıksal olarak korunur
    // Pointer input hides the focus ring; the logical keyboard focus is kept
    pub fn note_pointer(&mut self) {
        self.keyboard_nav = false;
    }

    // Klavye girdisi odak halkasını görünür kılar / Keyboard input makes the focus ring visible
    pub fn note_key(&mut self) {
        self.keyboard_nav = true;
    }

    // Basılı işaretçi etkileşimini (kaydırıcı/şerit sürükleme) yazım yapmadan bitirir; bir şey bittiyse true
    // Ends any pressed-pointer interaction (slider or strip drag) without writing; true when one was active
    pub fn end_pointer_interaction(&mut self) -> bool {
        let slider = self.dragging_monitor.take().is_some() | self.dragging_contrast.take().is_some();
        slider | self.strip_press.take().is_some()
    }

    // Açılış/kapanışta odağı tamamen sıfırlar / Fully resets focus on flyout open/close
    pub fn reset_focus(&mut self) {
        self.keyboard_nav = false;
        self.focused_row = None;
        self.focused_target = None;
    }

    // Halka çizilecek mi: yalnız klavye gezintisinde / Whether a ring should be drawn: only while keyboard-navigating
    pub fn ring_target(&self, target: HitTarget) -> bool {
        self.keyboard_nav && self.focused_target == Some(target)
    }

    pub fn ring_row(&self, idx: usize) -> bool {
        self.keyboard_nav
            && self.focused_row == Some(idx)
            && self.focused_target != Some(HitTarget::MonitorContrastSlider(idx))
    }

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
