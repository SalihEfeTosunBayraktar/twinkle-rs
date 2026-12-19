use crate::config::{AppConfig, LocaleBundle, SettingsWindowStrings};
use crate::ui::draft::{DraftField, ScheduleDraft};
use crate::ui::state::{UiCommand, UiSnapshot};

// Sayfaya özgü kontrol kimliği; anlamını yalnızca sayfa bilir / Page-local control id; only the page knows its meaning
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlId(pub u16);

// Kartın sağındaki kontrol türleri / Control kinds placed on the right side of a card
#[derive(Debug, Clone, PartialEq)]
pub enum ControlKind {
    Toggle { on: bool },
    Segmented { labels: Vec<String>, selected: Option<usize> },
    Slider { value: u8, min: u8, max: u8 },
    TextInput { field: DraftField, text: String, invalid: bool },
    Button { label: String, enabled: bool },
    IconButton { glyph: &'static str, tooltip: String },
    // Seçici karosu (simge veya renk örneği); seçili olan vurgulanır / Picker tile (icon or color swatch); the selected one is highlighted
    Tile { visual: TileVisual, selected: bool },
}

// Seçici karosunun içeriği: katalog simgesi veya renk anahtarı / What a picker tile shows: a catalog icon or a color key
#[derive(Debug, Clone, PartialEq)]
pub enum TileVisual {
    Icon(&'static str),
    Swatch(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSpec {
    pub id: ControlId,
    pub kind: ControlKind,
}

// Başlık + açıklama + sağda kontroller içeren yuvarlatılmış kart / Rounded card: title, description, controls on the right
#[derive(Debug, Clone, PartialEq)]
pub struct CardSpec {
    pub glyph: Option<&'static str>,
    pub title: String,
    pub description: String,
    pub controls: Vec<ControlSpec>,
}

// Sayfa içeriğinin bir öğesi / One item of a page's scrollable content
#[derive(Debug, Clone, PartialEq)]
pub enum PageItem {
    Section(String),
    Card(CardSpec),
    Empty { glyph: &'static str, title: String, description: String },
    // Başlıklı, satırlara sarılan karo ızgarası (simge/renk seçici) / Titled, wrapping tile grid (icon/color picker)
    Grid { title: String, tiles: Vec<ControlSpec> },
    // Solda özel (vektör) simge çizilen kart; kartın glyph'i yer ayırmak için Some("") olmalı
    // Card with a custom vector icon on the left; the card's glyph must be Some("") to reserve the column
    Badged { icon: String, color: String, card: CardSpec },
}

// Sayfa içeriği üretmek için salt okunur bağlam / Read-only context for building page items
pub struct PageCtx<'a> {
    pub snapshot: &'a UiSnapshot,
    pub app: &'a AppConfig,
    pub locale: &'a LocaleBundle,
    pub draft: &'a ScheduleDraft,
    // Sayfanın seçili öğesi (ör. düzenlenen ön ayar kimliği) / The page's selected item (e.g. the preset being edited)
    pub selection: Option<&'a str>,
}

// Sayfa eylemleri için bağlam; komutlar toplanır, pencere işçiye iletir
// Context for page actions; commands are collected and the window forwards them to the worker
pub struct ActionCtx<'a> {
    pub snapshot: &'a UiSnapshot,
    pub app: &'a AppConfig,
    pub locale: &'a LocaleBundle,
    pub draft: &'a mut ScheduleDraft,
    pub selection: &'a mut Option<String>,
    // Sayfa uygulama seçici penceresini açmak ister / The page asks to open the app picker window
    pub open_picker: bool,
    pub commands: Vec<UiCommand>,
}

// Ayarlar penceresindeki bir kategori sayfası; yeni sayfa = yeni modül + kayıt satırı
// One category page of the settings window; a new page = one module + one registry line
pub trait SettingsPage: Sync {
    // Kalıcı anahtar (testler ve hata ayıklama için) / Stable key (tests and diagnostics)
    fn key(&self) -> &'static str;
    fn glyph(&self) -> &'static str;
    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str;
    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem>;
    // Düğme/anahtar/segment seçimi; metin kutusunda Enter da buraya gelir
    // Button, toggle or segment activation; Enter inside a text input also lands here
    fn activate(&self, _id: ControlId, _option: usize, _ctx: &mut ActionCtx<'_>) {}
    fn set_value(&self, _id: ControlId, _value: u8, _ctx: &mut ActionCtx<'_>) {}
}

impl ControlKind {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, ControlKind::Button { enabled: false, .. })
    }
}
