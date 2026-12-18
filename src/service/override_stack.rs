use std::collections::BTreeMap;

use crate::model::MonitorId;

// Geçici parlaklık geçersiz kılmasının sahibi; sıra = ekleme sırası (alttaki en eski)
// Owner of a temporary brightness override; order is insertion order (bottom is oldest)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideOwner {
    IdleDim,
    // Uygulama profilleri (Q25) bunu kullanır / Per-app profiles (Q25) use this
    AppProfile,
}

pub type Levels = BTreeMap<MonitorId, u8>;

#[derive(Debug, Clone)]
struct Layer {
    owner: OverrideOwner,
    // Bu katman girilmeden önce ekranda olan değerler (çıkınca geri yüklenir)
    // Values on screen before this layer was entered (restored on exit)
    saved: Levels,
}

// Geçersiz kılma katmanları: her katman girişte önceki değerleri saklar; zamanlama gibi
// "taban" değişiklikleri ekrana değil en alttaki katmanın geri yükleme hedefine yazılır
// Override layers: each saves the values it replaced; "base" changes such as the schedule go to the
// bottom layer's restore target instead of the screen
#[derive(Debug, Default)]
pub struct OverrideStack {
    layers: Vec<Layer>,
}

impl OverrideStack {
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn is_active(&self, owner: OverrideOwner) -> bool {
        self.layers.iter().any(|l| l.owner == owner)
    }

    // Katman ekler; aynı sahip zaten varsa false (çift giriş yok) / Pushes a layer; false if the owner is already active
    pub fn push(&mut self, owner: OverrideOwner, saved: Levels) -> bool {
        if self.is_active(owner) {
            return false;
        }
        self.layers.push(Layer { owner, saved });
        true
    }

    // Katmanı kaldırır. En üstteyse ekrana geri yüklenecek değerleri döner; altta başka katman
    // varsa onların ekrandaki durumu değişmez, üstteki katman çıkanın saklı değerlerini devralır
    // Removes a layer. If it was on top, returns the values to restore on screen; a layer above it
    // inherits the removed layer's saved values and the screen is left alone
    pub fn pop(&mut self, owner: OverrideOwner) -> Option<Levels> {
        let idx = self.layers.iter().position(|l| l.owner == owner)?;
        let removed = self.layers.remove(idx);
        match self.layers.get_mut(idx) {
            Some(above) => {
                above.saved = removed.saved;
                None
            }
            None => Some(removed.saved),
        }
    }

    // Taban değerlerini günceller (ör. zamanlama); katman yoksa false, ekrana yazılmalıdır
    // Updates base values (e.g. the schedule); false when there is no layer, so the caller writes to the screen
    pub fn update_base(&mut self, levels: &Levels) -> bool {
        let Some(bottom) = self.layers.first_mut() else { return false };
        bottom.saved.extend(levels.iter().map(|(id, v)| (id.clone(), *v)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OverrideOwner::{AppProfile, IdleDim};

    fn levels(pairs: &[(&str, u8)]) -> Levels {
        pairs.iter().map(|(id, v)| (MonitorId::new(*id).unwrap(), *v)).collect()
    }

    #[test]
    fn top_layer_pop_returns_what_it_saved() {
        let mut s = OverrideStack::default();
        assert!(s.push(IdleDim, levels(&[("A", 80)])));
        assert!(!s.push(IdleDim, levels(&[("A", 10)])), "an owner cannot be entered twice");
        assert_eq!(s.pop(IdleDim), Some(levels(&[("A", 80)])));
        assert!(s.is_empty());
        assert_eq!(s.pop(IdleDim), None);
    }

    #[test]
    fn schedule_update_goes_to_the_base_not_the_screen_while_dimmed() {
        let mut s = OverrideStack::default();
        assert!(!s.update_base(&levels(&[("A", 30)])), "no layer: caller writes to the screen");
        s.push(IdleDim, levels(&[("A", 80), ("B", 60)]));
        assert!(s.update_base(&levels(&[("A", 30)])));
        assert_eq!(s.pop(IdleDim), Some(levels(&[("A", 30), ("B", 60)])), "restore lands on the new schedule value");
    }

    #[test]
    fn removing_a_lower_layer_hands_its_base_to_the_layer_above() {
        let mut s = OverrideStack::default();
        s.push(AppProfile, levels(&[("A", 80)]));
        s.push(IdleDim, levels(&[("A", 25)]));
        assert_eq!(s.pop(AppProfile), None, "the screen stays dimmed");
        assert_eq!(s.pop(IdleDim), Some(levels(&[("A", 80)])), "idle restore returns to the pre-profile base");
    }

    #[test]
    fn schedule_update_targets_the_bottom_layer_with_two_layers() {
        let mut s = OverrideStack::default();
        s.push(AppProfile, levels(&[("A", 80)]));
        s.push(IdleDim, levels(&[("A", 25)]));
        s.update_base(&levels(&[("A", 40)]));
        assert_eq!(s.pop(IdleDim), Some(levels(&[("A", 25)])), "idle returns to the profile level");
        assert_eq!(s.pop(AppProfile), Some(levels(&[("A", 40)])), "profile exit returns to the scheduled base");
    }
}
