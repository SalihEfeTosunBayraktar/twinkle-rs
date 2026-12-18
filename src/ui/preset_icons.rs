use std::sync::OnceLock;

use crate::ui::svg_path::{parse, Seg};

// Gömülü dolu simge kataloğu: her satır "<anahtar> <SVG yolu>" / Embedded filled icon catalog: one "<key> <SVG path>" per line
const DATA: &str = include_str!("../../assets/preset_icons.txt");
// Simgelerin çizildiği kare koordinat alanı / Side of the square coordinate box the icons are drawn in
pub const ICON_VIEWBOX: f32 = 24.0;

static CATALOG: OnceLock<Vec<(&'static str, Vec<Seg>)>> = OnceLock::new();

// Anahtar ve ayrıştırılmış bölütler, dosya sırasıyla / Keys and parsed segments in file order
pub fn catalog() -> &'static [(&'static str, Vec<Seg>)] {
    CATALOG.get_or_init(|| {
        DATA.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once(' '))
            .map(|(key, path)| (key, parse(path)))
            .collect()
    })
}

pub fn icon_keys() -> impl Iterator<Item = &'static str> {
    catalog().iter().map(|(key, _)| *key)
}

// Anahtara göre bölütler; bilinmeyen anahtarda ilk simge / Segments by key; unknown keys fall back to the first icon
pub fn icon_segments(key: &str) -> &'static [Seg] {
    let all = catalog();
    all.iter().find(|(k, _)| *k == key).or_else(|| all.first()).map_or(&[], |(_, segs)| segs.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_at_least_48_unique_icons() {
        let keys: Vec<_> = icon_keys().collect();
        assert!(keys.len() >= 48, "only {} icons", keys.len());
        let unique: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len(), "duplicate keys");
    }

    #[test]
    fn unknown_key_falls_back_to_the_first_icon() {
        assert_eq!(icon_segments("nope"), icon_segments(icon_keys().next().unwrap()));
    }
}
