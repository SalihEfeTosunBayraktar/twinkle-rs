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

// Görev çubuğunun hemen üstüne, sağ alt köşeye sabitlenmiş pencere konumunu hesaplar
// Anchors flyout window cleanly above bottom-right taskbar within work area bounds
pub fn compute_flyout_origin(
    work_area: RectF,
    width_px: i32,
    height_px: i32,
    margin_px: i32,
) -> (i32, i32) {
    let x = (work_area.right as i32 - width_px - margin_px).max(work_area.left as i32);
    let y = (work_area.bottom as i32 - height_px - margin_px).max(work_area.top as i32);
    (x, y)
}
