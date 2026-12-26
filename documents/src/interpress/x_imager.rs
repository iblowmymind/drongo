//! Drawings of Pro Illustrator as GlobalView for X prints them. It counts in
//! points from the frame's corner, makes micas of them at the end, all in single
//! precision, and cuts everything at the frame itself.
use super::super::arc::{root_by_x, Arc, Way};
use super::super::imager::{Imager, Ink, Shade, INCH};
use super::super::nib;
use super::super::pen::{Cap, Join, Line, Path, Step};
use super::super::stroke::Area;
use super::flat::{self, Place};
use super::imager::halftone;
use super::master::op;
use super::press::{Ends, Press};

/// Draws on a page of a master.
pub(super) struct XPrinter<'a> {
    press: &'a mut Press,
    /// The frame's lower left corner in micas.
    corner: [f32; 2],
    area: Area,
}

impl Press {
    /// Prints a drawing in its frame on GlobalView for X.
    pub fn x_illustration(&mut self, area: Area, draw: &mut dyn FnMut(&mut XPrinter<'_>)) {
        let [x, y, width, height] = [area.x, area.y, area.width, area.height].map(|points| (points as f32 * (INCH / 72.0)).round());
        self.aside(|press| {
            press.see([x, y, width, height]);
            press.set.ends = None;
            let mut printer = XPrinter { press, corner: [x, y + height], area };
            if printer.press.has_colors() {
                printer.press.clip([x, y, width, height]);
            }
            printer.press.shaded(Shade::WHITE);
            printer.press.block([x, y, width, height]);
            draw(&mut printer);
        });
    }

    /// Writes a path with its curves, as it is done with colors.
    pub fn curved(&mut self, path: &Path<Place>) {
        self.starts(path.start);
        let mut from = path.start;
        for step in &path.steps {
            let to = step.end();
            match *step {
                Step::Line(_) => self.goes(from, to),
                Step::Conic([a, b], [x, y], sharpness) => self.reals(&[a, b, x, y, sharpness], op::CONICTO),
                Step::Bezier([a, b], [c, d], [x, y]) => self.reals(&[a, b, c, d, x, y], op::CURVETO),
            }
            from = to;
        }
    }
}

impl XPrinter<'_> {
    pub fn corner(&self) -> [f32; 2] {
        self.corner
    }

    fn inks(&mut self, ink: Ink, draw: impl Fn(&mut Press)) {
        const LEVELS: f32 = 32.0;
        match ink {
            Ink::Line(shade) => self.press.shaded(shade),
            Ink::White => self.press.shaded(Shade::WHITE),
            Ink::Inside(inside) => {
                if inside.opaque || inside.shade.hue != [0.0; 2] {
                    self.press.covered(inside.shade);
                } else {
                    self.press.textured(halftone((inside.shade.dark * LEVELS).round_ties_even() as u8), inside.texture);
                }
                if let Some(texture) = inside.texture() {
                    draw(self.press);
                    self.press.textured(texture, inside.texture);
                }
            }
        }
        draw(self.press);
    }

    fn line(&mut self, line: Line<'_>, ink: Ink) {
        self.press.broad(line.width);
        self.inks(ink, |_| {});
        self.press.ends(Ends::from(line.cap));
    }

    fn path(&mut self, path: &Path<Place>) {
        self.press.trace(flat::Step::Start(path.start));
        let mut from = path.start;
        for step in &path.steps {
            let to = step.end();
            match *step {
                Step::Line(_) => self.press.trace(flat::Step::Line(to)),
                Step::Conic(control, _, sharpness) => flat::conic([from, control, to], sharpness, &mut |curve| self.press.trace(flat::Step::Curve(curve))),
                Step::Bezier(a, b, _) => self.press.trace(flat::Step::Curve([a, b, to])),
            }
            from = to;
        }
    }

    /// What is seen of a rectangle. With colors the master cuts it.
    fn seen(&self, [x, y]: [f32; 2], [width, height]: [f32; 2]) -> [f32; 4] {
        if self.press.has_colors() {
            return [x, y, width, height];
        }
        let [[left, top], [last, low]] = self.press.seen();
        let (right, bottom) = ((x + width).max(left).min(last), (y + height).max(top).min(low));
        let (x, y) = (x.max(left).min(last), y.max(top).min(low));
        [x, y, right - x, bottom - y]
    }
}

impl Imager for XPrinter<'_> {
    type Page = Press;
    type Spot = Place;
    const MICAS: f32 = 1.0;
    /// A dot of the printer.
    const LEAST: f32 = INCH / 300.0;
    const POINT: f32 = Self::LEAST;
    /// None is a picture.
    const SMALL: f32 = 0.0;
    const PAPER: bool = true;
    const FIRST: usize = 1;
    const LINED: bool = true;
    const CLOSES: bool = false;

    fn dashes(&self) -> f32 {
        100.0
    }

    fn arc(&self, corners: [[f32; 2]; 3], way: Way) -> Arc {
        Arc::new(corners, way, root_by_x)
    }

    fn spot([x, y]: [f32; 2], [left, top]: [f32; 2]) -> Place {
        [x - left, y - top]
    }

    fn touches(&self, [left, top, right, bottom]: [f32; 4]) -> bool {
        let [[first, high], [last, low]] = self.press.seen();
        left < last && right > first && top < low && bottom > high
    }

    fn page(&mut self) -> &mut Press {
        self.press
    }

    fn point(&self, _: [f32; 2], [right, up]: [f32; 2]) -> (i32, i32) {
        // A place in the middle of two points goes by those from the top.
        let down = self.area.height as f32 - up;
        let [x, y] = [right.round() as i32, down.round_ties_even() as i32];
        (self.area.x.saturating_add(x), self.area.y.saturating_add(y))
    }

    fn rectangle(&mut self, corner: [f32; 2], size: [f32; 2], ink: Ink) {
        let seen = self.seen(corner, size);
        // One that is not seen at all is left out.
        if seen[2] > 0.0 && seen[3] > 0.0 {
            self.inks(ink, |press| press.block(seen));
        }
    }

    fn edges(&mut self, sides: [[[f32; 2]; 2]; 4], ink: Ink) {
        let [from, _] = sides[0];
        let [corner, size] = sides[3];
        let whole = self.seen(from, [corner[0] + size[0] - from[0], corner[1] + size[1] - from[1]]);
        if whole[2] <= 0.0 || whole[3] <= 0.0 {
            return;
        }
        for [corner, size] in sides {
            // A side that is not seen is cut to nothing, but written.
            let seen = self.seen(corner, size);
            self.inks(ink, |press| press.block(seen));
        }
    }

    fn fill(&mut self, path: &Path<Place>, ink: Ink) {
        if self.press.has_colors() {
            return self.inks(ink, |press| {
                press.curved(path);
                press.outlined(1);
            });
        }
        self.path(path);
        let parts = self.press.outlines();
        if !parts.is_empty() {
            self.inks(ink, |press| press.filled(&parts));
        }
    }

    fn stroke(&mut self, path: &Path<Place>, line: Line<'_>, ink: Ink) {
        if self.press.has_colors() {
            self.line(line, ink);
            match line.join {
                Join::Corner => self.press.joints(0),
                Join::Cut if line.dashes.is_empty() => self.press.joints(2),
                Join::Cut => {}
            }
            self.press.curved(path);
            self.press.strokes(line.dashes, path.closed);
            return;
        }
        // Dashes do not go on from where the path closes.
        let open = Path { start: path.start, steps: path.steps.clone(), closed: false };
        let dashes = nib::dashes(&open, line);
        for path in dashes.as_deref().unwrap_or(std::slice::from_ref(path)) {
            self.path(path);
            for part in self.press.lines().unwrap_or_default() {
                self.line(line, ink);
                self.press.line_along(&part);
            }
        }
    }

    fn straight(&mut self, ends: [Place; 2], line: Line<'_>, ink: Ink) {
        if self.press.has_colors() {
            self.line(line, ink);
            if line.dashes.is_empty() {
                self.press.vector(ends);
            } else {
                self.press.curved(&Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false });
                self.press.strokes(line.dashes, false);
            }
        } else if line.dashes.is_empty() {
            if let Some(ends) = flat::vector(ends, self.press.seen()) {
                self.line(line, ink);
                self.press.vector(ends);
            }
        } else {
            self.stroke(&Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false }, line, ink);
        }
    }

    fn end(&mut self, at: Place, width: f32, ink: Ink) {
        self.straight([at, at], Line { width, cap: Cap::Round, join: Join::Corner, dashes: &[] }, ink);
    }

    fn symbol(&mut self, _: [f32; 2], _: f32, _: u8, _: Ink) -> bool {
        false
    }
}
