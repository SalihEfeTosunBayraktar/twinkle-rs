use std::cell::RefCell;
use std::collections::HashMap;

use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1RenderTarget};

use crate::backend::app_icons::IconPixels;
use crate::ui::app_picker::icon_cache::IconCache;

// Kural kartlarındaki uygulama simgeleri: exe adına göre pikseller + hedefe bağlı D2D bit eşlemleri
// App icons on the rule cards: pixels by exe name plus render-target bound D2D bitmaps
#[derive(Default)]
pub struct RuleIcons {
    pixels: HashMap<String, IconPixels>,
    cache: RefCell<IconCache>,
}

impl RuleIcons {
    pub fn insert(&mut self, exe: &str, pixels: IconPixels) {
        self.pixels.insert(exe.to_lowercase(), pixels);
    }

    pub fn has(&self, exe: &str) -> bool {
        self.pixels.contains_key(&exe.to_lowercase())
    }

    // Çizim hedefi için bit eşlem; simge yoksa None (genel glif çizilir) / The bitmap for a render target; None means draw the generic glyph
    pub fn bitmap(&self, rt: &ID2D1RenderTarget, exe: &str) -> Option<ID2D1Bitmap> {
        let key = exe.to_lowercase();
        self.cache.borrow_mut().bitmap(rt, &key, self.pixels.get(&key))
    }
}
