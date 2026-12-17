// Bağımsız DIP dikdörtgeni / Platform-agnostic DIP rectangle
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn center_x(self) -> f32 {
        (self.left + self.right) * 0.5
    }

    pub fn center_y(self) -> f32 {
        (self.top + self.bottom) * 0.5
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

// Parlaklık yüzdesini kaydırıcı izi üzerindeki X koordinatına dönüştürür
// Maps brightness percentage to horizontal X position along the slider track
pub fn brightness_to_x(track: RectF, value: u8, min: u8, max: u8) -> f32 {
    if max <= min || track.width() <= 0.0 {
        return track.left;
    }
    let clamped = value.clamp(min, max);
    let ratio = f32::from(clamped - min) / f32::from(max - min);
    track.left + ratio * track.width()
}

// Kaydırıcı üzerindeki X koordinatını yapılandırma sınırlarına yuvarlanmış parlaklığa çevirir
// Converts pointer X position on slider track into clamped brightness value
pub fn x_to_brightness(track: RectF, x: f32, min: u8, max: u8) -> u8 {
    if max <= min || track.width() <= 0.0 {
        return min;
    }
    let ratio = ((x - track.left) / track.width()).clamp(0.0, 1.0);
    let span = f32::from(max - min);
    (f32::from(min) + (ratio * span).round()) as u8
}

// Görev çubuğunun bulunduğu ekran kenarı / Screen edge hosting the taskbar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarEdge {
    Bottom,
    Top,
    Left,
    Right,
}

// Tepsi simgesi çalışma alanının hangi tarafında kalıyorsa görev çubuğu o kenardadır
// The taskbar sits on the side of the work area where the tray icon lies outside it
pub fn taskbar_edge(tray: RectF, work: RectF) -> TaskbarEdge {
    let (cx, cy) = (tray.center_x(), (tray.top + tray.bottom) * 0.5);
    if cy >= work.bottom {
        TaskbarEdge::Bottom
    } else if cy < work.top {
        TaskbarEdge::Top
    } else if cx < work.left {
        TaskbarEdge::Left
    } else if cx >= work.right {
        TaskbarEdge::Right
    } else {
        TaskbarEdge::Bottom
    }
}

// Görev çubuğunun yanındaki köşeye sabitlenmiş pencere konumunu çalışma alanı içinde hesaplar
// Anchors the flyout to the work-area corner next to the taskbar edge
pub fn compute_flyout_origin_at(
    edge: TaskbarEdge,
    work_area: RectF,
    width_px: i32,
    height_px: i32,
    margin_px: i32,
) -> (i32, i32) {
    let right_x = (work_area.right as i32 - width_px - margin_px).max(work_area.left as i32);
    let left_x = (work_area.left as i32 + margin_px).min(right_x);
    let bottom_y = (work_area.bottom as i32 - height_px - margin_px).max(work_area.top as i32);
    let top_y = (work_area.top as i32 + margin_px).min(bottom_y);
    match edge {
        TaskbarEdge::Bottom | TaskbarEdge::Right => (right_x, bottom_y),
        TaskbarEdge::Top => (right_x, top_y),
        TaskbarEdge::Left => (left_x, bottom_y),
    }
}

// Görev çubuğunun hemen üstüne, sağ alt köşeye sabitlenmiş pencere konumunu hesaplar
// Anchors flyout window cleanly above bottom-right taskbar within work area bounds
pub fn compute_flyout_origin(
    work_area: RectF,
    width_px: i32,
    height_px: i32,
    margin_px: i32,
) -> (i32, i32) {
    compute_flyout_origin_at(TaskbarEdge::Bottom, work_area, width_px, height_px, margin_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> RectF {
        RectF::from_xywh(0.0, 0.0, 1920.0, 1032.0)
    }

    #[test]
    fn edge_follows_which_side_the_tray_icon_lies_outside_the_work_area() {
        let at = |x, y| RectF::from_xywh(x, y, 24.0, 24.0);
        assert_eq!(taskbar_edge(at(1800.0, 1040.0), work()), TaskbarEdge::Bottom);
        assert_eq!(taskbar_edge(at(1800.0, -40.0), work()), TaskbarEdge::Top);
        assert_eq!(taskbar_edge(at(-50.0, 500.0), work()), TaskbarEdge::Left);
        assert_eq!(taskbar_edge(at(1925.0, 500.0), work()), TaskbarEdge::Right);
        assert_eq!(taskbar_edge(at(1000.0, 500.0), work()), TaskbarEdge::Bottom);
    }

    #[test]
    fn origin_hugs_the_corner_beside_the_taskbar() {
        let w = work();
        assert_eq!(compute_flyout_origin_at(TaskbarEdge::Bottom, w, 360, 220, 12), (1548, 800));
        assert_eq!(compute_flyout_origin_at(TaskbarEdge::Top, w, 360, 220, 12), (1548, 12));
        assert_eq!(compute_flyout_origin_at(TaskbarEdge::Left, w, 360, 220, 12), (12, 800));
        assert_eq!(compute_flyout_origin_at(TaskbarEdge::Right, w, 360, 220, 12), (1548, 800));
    }

    #[test]
    fn origin_on_a_secondary_monitor_stays_inside_its_own_work_area() {
        let second = RectF::from_xywh(-1920.0, 0.0, 1920.0, 1040.0);
        let (x, y) = compute_flyout_origin_at(TaskbarEdge::Bottom, second, 360, 220, 12);
        assert_eq!((x, y), (-372, 808));
    }

    #[test]
    fn oversized_flyout_is_clamped_to_work_area_origin() {
        let tiny = RectF::from_xywh(100.0, 50.0, 200.0, 100.0);
        assert_eq!(compute_flyout_origin_at(TaskbarEdge::Top, tiny, 360, 220, 12), (100, 50));
    }
}
