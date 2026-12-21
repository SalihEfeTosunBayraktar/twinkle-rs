// Windows 11 Ayarlar tarzı ayrı ayarlar penceresi (D2D ile özel çizim)
// Separate Windows 11 Settings-style window, custom drawn with Direct2D
pub mod actions;
pub mod input;
pub mod input_keyboard;
pub mod layout;
pub mod layout_cards;
pub mod layout_grid;
pub mod location_detect;
pub mod page;
pub mod pages;
pub mod placement;
pub mod renderer;
pub mod renderer_cards;
pub mod renderer_controls;
pub mod renderer_dropdown;
pub mod renderer_frame;
pub mod renderer_inputs;
pub mod renderer_tiles;
pub mod menu;
pub mod resources;
pub mod rule_icons;
pub mod rule_icons_loader;
pub mod scroll_focus;
pub mod state;
pub mod window;
pub mod window_create;
pub mod window_proc;

#[cfg(test)]
mod evidence_presets_tests;
#[cfg(test)]
mod evidence_q23_tests;
#[cfg(test)]
mod evidence_q26_tests;
#[cfg(test)]
mod evidence_q28_tests;
#[cfg(test)]
mod evidence_q30_tests;
#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod presets_tests;
#[cfg(test)]
mod app_profiles_tests;
#[cfg(test)]
mod app_profiles_target_tests;
#[cfg(test)]
mod evidence_q31_tests;
#[cfg(test)]
mod presets_collapse_tests;
#[cfg(test)]
mod presets_levels_tests;
#[cfg(test)]
mod evidence_q37_tests;
#[cfg(test)]
mod collapse_tests;
#[cfg(test)]
mod evidence_q42_tests;
#[cfg(test)]
mod evidence_q34_tests;
