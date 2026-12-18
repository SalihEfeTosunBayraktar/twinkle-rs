use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FILL_MODE_WINDING,
    D2D_POINT_2F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1GeometrySink, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_QUADRATIC_BEZIER_SEGMENT,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};

use crate::model::AppError;
use crate::ui::d2d_helpers::point;
use crate::ui::geometry::RectF;
use crate::ui::preset_icons::{icon_segments, ICON_VIEWBOX};
use crate::ui::svg_path::Seg;

// Yol bölütlerini hedef dikdörtgene ölçekleyerek D2D geometri havuzuna yazar
// Streams path segments into a D2D geometry sink, scaled into the target rectangle
struct Builder<'a> {
    sink: &'a ID2D1GeometrySink,
    scale: f32,
    origin: (f32, f32),
    cur: (f32, f32),
    start: (f32, f32),
    open: bool,
}

impl Builder<'_> {
    fn map(&self, x: f32, y: f32) -> D2D_POINT_2F {
        point(self.origin.0 + x * self.scale, self.origin.1 + y * self.scale)
    }

    fn begin(&mut self, at: (f32, f32)) {
        self.end();
        // SAFETY: Sink is open; every figure started here is ended in `end`.
        unsafe { self.sink.BeginFigure(self.map(at.0, at.1), D2D1_FIGURE_BEGIN_FILLED) };
        (self.open, self.cur, self.start) = (true, at, at);
    }

    fn end(&mut self) {
        if self.open {
            // SAFETY: Ends the figure begun by `begin`.
            unsafe { self.sink.EndFigure(D2D1_FIGURE_END_CLOSED) };
            self.open = false;
        }
    }

    fn ensure_open(&mut self) {
        if !self.open {
            self.begin(self.cur);
        }
    }

    fn push(&mut self, seg: &Seg) {
        match *seg {
            Seg::Move(x, y) => return self.begin((x, y)),
            Seg::Close => {
                self.end();
                self.cur = self.start;
                return;
            }
            _ => self.ensure_open(),
        }
        // SAFETY: A figure is open; all points are plain values.
        unsafe {
            match *seg {
                Seg::Line(x, y) => self.sink.AddLine(self.map(x, y)),
                Seg::Cubic([a, b, c, d, x, y]) => self.sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: self.map(a, b),
                    point2: self.map(c, d),
                    point3: self.map(x, y),
                }),
                Seg::Quad([a, b, x, y]) => {
                    self.sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: self.map(a, b), point2: self.map(x, y) })
                }
                Seg::Arc { rx, ry, rotation, large, sweep, x, y } => self.arc(rx, ry, rotation, (large, sweep), (x, y)),
                Seg::Move(..) | Seg::Close => {}
            }
        }
        self.cur = end_point(seg).unwrap_or(self.cur);
    }

    // Sıfır yarıçaplı yay SVG'de düz çizgidir / A zero-radius arc is a straight line in SVG
    unsafe fn arc(&self, rx: f32, ry: f32, rotation: f32, (large, sweep): (bool, bool), (x, y): (f32, f32)) {
        if rx == 0.0 || ry == 0.0 {
            return self.sink.AddLine(self.map(x, y));
        }
        self.sink.AddArc(&D2D1_ARC_SEGMENT {
            point: self.map(x, y),
            size: D2D_SIZE_F { width: rx.abs() * self.scale, height: ry.abs() * self.scale },
            rotationAngle: rotation,
            sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
            arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
        });
    }
}

fn end_point(seg: &Seg) -> Option<(f32, f32)> {
    match *seg {
        Seg::Line(x, y) | Seg::Move(x, y) | Seg::Arc { x, y, .. } => Some((x, y)),
        Seg::Cubic([.., x, y]) | Seg::Quad([.., x, y]) => Some((x, y)),
        Seg::Close => None,
    }
}

// Bölütlerden, dikdörtgenin içine ortalanmış kare bir geometri üretir / Builds a geometry centered in a square inside the rectangle
pub fn icon_geometry(factory: &ID2D1Factory, segs: &[Seg], rect: RectF) -> Result<ID2D1PathGeometry, AppError> {
    let fail = |what: &str, err: windows::core::Error| AppError::Ui(format!("{what} failed: {err}"));
    // SAFETY: Plain factory/geometry calls on live COM objects; the sink is closed before returning.
    unsafe {
        let geometry = factory.CreatePathGeometry().map_err(|e| fail("CreatePathGeometry", e))?;
        let sink = geometry.Open().map_err(|e| fail("PathGeometry::Open", e))?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        let side = rect.width().min(rect.height());
        let origin = (rect.center_x() - side * 0.5, rect.center_y() - side * 0.5);
        let mut builder = Builder { sink: &sink, scale: side / ICON_VIEWBOX, origin, cur: (0.0, 0.0), start: (0.0, 0.0), open: false };
        segs.iter().for_each(|s| builder.push(s));
        builder.end();
        sink.Close().map_err(|e| fail("GeometrySink::Close", e))?;
        Ok(geometry)
    }
}

// Katalogdaki dolu simgeyi dikdörtgenin ortasına çizer; hata çizimi sessizce atlar
// Fills a catalog icon centered in the rectangle; a failure just skips the icon
pub fn fill_icon(rt: &ID2D1RenderTarget, key: &str, rect: RectF, brush: &ID2D1SolidColorBrush) {
    // SAFETY: GetFactory returns an owned reference to the factory that created the target.
    let Ok(factory) = (unsafe { rt.GetFactory() }) else { return };
    if let Ok(geometry) = icon_geometry(&factory, icon_segments(key), rect) {
        // SAFETY: Called between BeginDraw/EndDraw with a live geometry and brush.
        unsafe { rt.FillGeometry(&geometry, brush, None) };
    }
}
