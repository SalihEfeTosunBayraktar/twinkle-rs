// SVG yol verisinin (d özniteliği) mutlak koordinatlı bölütlere ayrıştırılması; platformdan bağımsız
// Platform-independent parser turning SVG path data (the `d` attribute) into absolute-coordinate segments

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic([f32; 6]),
    Quad([f32; 4]),
    Arc { rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, x: f32, y: f32 },
    Close,
}

// Ayrıştırıcı durumu: imleç, alt yol başlangıcı ve S/T için son kontrol noktaları
// Parser state: current point, subpath start and the last control points for S/T
struct State<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    cur: (f32, f32),
    start: (f32, f32),
    last_cubic: Option<(f32, f32)>,
    last_quad: Option<(f32, f32)>,
    out: Vec<Seg>,
}

pub fn parse(d: &str) -> Vec<Seg> {
    let mut st = State { chars: d.chars().peekable(), cur: (0.0, 0.0), start: (0.0, 0.0), last_cubic: None, last_quad: None, out: Vec::new() };
    let mut cmd = None;
    loop {
        st.skip_separators();
        let Some(&next) = st.chars.peek() else { break };
        if next.is_ascii_alphabetic() {
            st.chars.next();
            cmd = Some(next);
            if matches!(next, 'z' | 'Z') {
                st.close();
                continue;
            }
        }
        let Some(c) = cmd else { break };
        if !st.run(c) {
            break;
        }
        // Başlangıç taşıması sonrasındaki ek çiftler doğrudan çizgidir / Extra pairs after a moveto are implicit lines
        cmd = Some(match c {
            'M' => 'L',
            'm' => 'l',
            other => other,
        });
    }
    st.out
}

impl State<'_> {
    fn skip_separators(&mut self) {
        while self.chars.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
    }

    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let mut text = String::new();
        if let Some(sign) = self.chars.next_if(|c| *c == '-' || *c == '+') {
            text.push(sign);
        }
        let mut seen_dot = false;
        while let Some(&c) = self.chars.peek() {
            if c.is_ascii_digit() || (c == '.' && !seen_dot) {
                seen_dot |= c == '.';
                text.push(c);
                self.chars.next();
            } else {
                break;
            }
        }
        if matches!(self.chars.peek(), Some('e' | 'E')) {
            text.push(self.chars.next()?);
            if let Some(sign) = self.chars.next_if(|c| *c == '-' || *c == '+') {
                text.push(sign);
            }
            while let Some(d) = self.chars.next_if(|c| c.is_ascii_digit()) {
                text.push(d);
            }
        }
        text.parse().ok()
    }

    // Yay bayrakları tek rakamdır ve sonrakine bitişik olabilir / Arc flags are single digits and may touch the next number
    fn flag(&mut self) -> Option<bool> {
        self.skip_separators();
        match self.chars.next()? {
            '0' => Some(false),
            '1' => Some(true),
            _ => None,
        }
    }

    fn pair(&mut self, rel: bool) -> Option<(f32, f32)> {
        let (x, y) = (self.number()?, self.number()?);
        Some(if rel { (self.cur.0 + x, self.cur.1 + y) } else { (x, y) })
    }

    fn close(&mut self) {
        self.out.push(Seg::Close);
        self.cur = self.start;
        (self.last_cubic, self.last_quad) = (None, None);
    }

    // Tek bir komut argüman kümesi okur; false = veri bitti veya bozuk / Reads one argument set; false = end or malformed
    fn run(&mut self, cmd: char) -> bool {
        let rel = cmd.is_ascii_lowercase();
        let ok = match cmd.to_ascii_uppercase() {
            'M' => self.pair(rel).map(|p| {
                self.out.push(Seg::Move(p.0, p.1));
                (self.cur, self.start) = (p, p);
                (self.last_cubic, self.last_quad) = (None, None);
            }),
            'L' => self.pair(rel).map(|p| self.line(p)),
            'H' => self.number().map(|x| self.line((if rel { self.cur.0 + x } else { x }, self.cur.1))),
            'V' => self.number().map(|y| self.line((self.cur.0, if rel { self.cur.1 + y } else { y }))),
            'C' => self.cubic(rel, false),
            'S' => self.cubic(rel, true),
            'Q' => self.quad(rel, false),
            'T' => self.quad(rel, true),
            'A' => self.arc(rel),
            _ => None,
        };
        ok.is_some()
    }

    fn line(&mut self, p: (f32, f32)) {
        self.out.push(Seg::Line(p.0, p.1));
        self.cur = p;
        (self.last_cubic, self.last_quad) = (None, None);
    }

    fn cubic(&mut self, rel: bool, smooth: bool) -> Option<()> {
        let c1 = if smooth {
            let (lx, ly) = self.last_cubic.unwrap_or(self.cur);
            (2.0 * self.cur.0 - lx, 2.0 * self.cur.1 - ly)
        } else {
            self.pair(rel)?
        };
        let (c2, p) = (self.pair(rel)?, self.pair(rel)?);
        self.out.push(Seg::Cubic([c1.0, c1.1, c2.0, c2.1, p.0, p.1]));
        (self.cur, self.last_cubic, self.last_quad) = (p, Some(c2), None);
        Some(())
    }

    fn quad(&mut self, rel: bool, smooth: bool) -> Option<()> {
        let c = if smooth {
            let (lx, ly) = self.last_quad.unwrap_or(self.cur);
            (2.0 * self.cur.0 - lx, 2.0 * self.cur.1 - ly)
        } else {
            self.pair(rel)?
        };
        let p = self.pair(rel)?;
        self.out.push(Seg::Quad([c.0, c.1, p.0, p.1]));
        (self.cur, self.last_quad, self.last_cubic) = (p, Some(c), None);
        Some(())
    }

    fn arc(&mut self, rel: bool) -> Option<()> {
        let (rx, ry, rotation) = (self.number()?, self.number()?, self.number()?);
        let (large, sweep) = (self.flag()?, self.flag()?);
        let p = self.pair(rel)?;
        self.out.push(Seg::Arc { rx, ry, rotation, large, sweep, x: p.0, y: p.1 });
        (self.cur, self.last_cubic, self.last_quad) = (p, None, None);
        Some(())
    }
}

#[cfg(test)]
#[path = "svg_path_tests.rs"]
mod tests;
