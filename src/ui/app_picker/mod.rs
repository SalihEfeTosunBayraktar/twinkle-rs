// "Uygulama ekle" seçici penceresi: açık ve yüklü uygulamaları listeler, işaretlenenlere kural ekler
// "Add app" picker window: lists open and installed apps and adds a rule for each checked one
pub mod browse;
pub mod icon_cache;
pub mod input;
pub mod layout;
pub mod loader;
pub mod render;
mod render_list;
pub mod state;
pub mod window;
pub mod window_create;
pub mod window_proc;

#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod state_tests;
