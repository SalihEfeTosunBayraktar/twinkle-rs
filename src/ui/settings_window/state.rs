use crate::config::{AppConfig, LocaleBundle};
use crate::ui::draft::ScheduleDraft;
use crate::ui::settings_window::layout::{compute_window_layout, ControlRef, Hit, SwTarget, WindowLayout};
use crate::ui::settings_window::page::{ControlSpec, PageCtx, PageItem, SettingsPage};
use crate::ui::settings_window::pages::registry;
use crate::ui::state::{UiCommand, UiSnapshot};

// Ayarlar penceresinin UI iş parçacığına ait etkileşim durumu / UI-thread interaction state of the settings window
#[derive(Debug, Clone, Default)]
pub struct SwState {
    pub page: usize,
    pub hovered: Option<Hit>,
    pub pressed: Option<Hit>,
    pub focused: Option<SwTarget>,
    // Odak çerçevesi yalnız klavye kullanılınca görünür / Focus rectangle shows only after keyboard use
    pub focus_visible: bool,
    pub scroll: f32,
    pub draft: ScheduleDraft,
    // Sayfa içi seçili öğe (düzenlenen ön ayar kimliği); sayfa değişince sıfırlanır / In-page selection, cleared on page change
    pub selection: Option<String>,
    pub dragging: Option<ControlRef>,
    pub tracking_leave: bool,
}

// Bir kare için sayfa içeriği ve düzen / Page content and layout for one frame
pub struct Frame {
    pub items: Vec<PageItem>,
    pub layout: WindowLayout,
}

// Girdi işleyicilerinin ortak ortamı / Shared environment for input handlers
pub struct Env<'a> {
    pub snapshot: &'a UiSnapshot,
    pub app: &'a AppConfig,
    pub locale: &'a LocaleBundle,
    pub size: (f32, f32),
}

// Girdi sonrası pencerenin yapacakları / What the window does after an input event
#[derive(Debug, Default)]
pub struct Outcome {
    pub repaint: bool,
    pub commands: Vec<UiCommand>,
    pub close: bool,
    // Uygulama seçici penceresi açılsın / Open the app picker window
    pub open_picker: bool,
    // Açılacak menü (denetimin pencere koordinatındaki dikdörtgeni ve satırlar) / The menu to open (control rect in window space and rows)
    pub menu: Option<MenuRequest>,
}

// Açılır menü isteği / A request to open a drop-down menu
#[derive(Debug)]
pub struct MenuRequest {
    pub anchor: crate::ui::geometry::RectF,
    pub entries: Vec<crate::ui::settings_window::page::MenuEntry>,
}

impl Outcome {
    pub fn repaint() -> Self {
        Self { repaint: true, ..Default::default() }
    }
}

impl SwState {
    pub fn current_page(&self) -> &'static dyn SettingsPage {
        let pages = registry();
        pages[self.page.min(pages.len() - 1)]
    }

    pub fn build_frame(&self, env: &Env<'_>) -> Frame {
        let selection = self.selection.as_deref();
        let ctx = PageCtx { snapshot: env.snapshot, app: env.app, locale: env.locale, draft: &self.draft, selection };
        let items = self.current_page().items(&ctx);
        let layout = compute_window_layout(&env.app.settings_window, env.size, registry().len(), &items);
        Frame { items, layout }
    }

    // Sayfa değiştirir; kaydırma ve metin düzenleme sıfırlanır / Switches page; resets scroll and text editing
    pub fn select_page(&mut self, idx: usize) {
        if idx >= registry().len() {
            return;
        }
        if idx != self.page {
            self.scroll = 0.0;
            self.hovered = None;
            self.selection = None;
        }
        self.page = idx;
        self.draft.blur();
    }

    // Kaydırmayı ve odağı yeni içeriğe göre sınırlar (ör. silinen girişten sonra)
    // Clamps scroll and drops a focus target that no longer exists (e.g. after a deleted entry)
    pub fn sanitize(&mut self, frame: &Frame) {
        self.scroll = self.scroll.clamp(0.0, frame.layout.max_scroll());
        if let Some(SwTarget::Control(r)) = self.focused {
            if frame.layout.control(r).is_none_or(|c| c.rect.width() <= 0.0) {
                self.focused = None;
                self.draft.blur();
            }
        }
    }
}

impl Frame {
    pub fn spec(&self, r: ControlRef) -> Option<&ControlSpec> {
        match self.items.get(r.item)? {
            PageItem::Card(card) | PageItem::Badged { card, .. } | PageItem::AppCard { card, .. } => card.controls.get(r.control),
            PageItem::Grid { tiles, .. } => tiles.get(r.control),
            PageItem::Collapsible { toggle, .. } => (r.control == 0).then_some(toggle),
            _ => None,
        }
    }
}
