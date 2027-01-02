//! Drawings of Pro Illustrator as they are printed. The imager counts in
//! units of 256 micas, of which it keeps 65536ths.
use super::super::arc::{root, Arc, Way};
use super::super::imager::{Imager, INCH, Ink, Inside, Shade, PLAIN, TEXTURE_COUNT};
use super::super::pen::{broad::{self, Piece}, cut_line, fixed, Cap, Line, Path, Spot, Step};
use super::super::stroke::Area;
use super::super::text;
use super::press::{Between, Dots, Ends, Press};

/// Micas in a unit.
const UNIT: f32 = 256.0;
/// Micas in a point.
const POINT: f32 = INCH / 72.0;

/// How near its curve a line of a dashed curve is: five dots of the printer.
const NEAR: f32 = 5.0 * Printer::LEAST;

/// How dark something is, as a ratio.
const WHOLE: i32 = 1 << 16;
const BLACK: (i32, i32) = (WHOLE, WHOLE);

/// Whole micas of a number of 65536ths.
fn micas(parts: i64) -> i32 {
    (parts / 256) as i32
}

/// Draws on a page of a master.
pub(super) struct Printer<'a> {
    press: &'a mut Press,
    /// The frame's left, top, right and bottom, in 65536ths.
    frame: [i64; 4],
    /// The same in points.
    area: Area,
}

fn dark(dark: f32) -> (i32, i32) {
    match fixed(dark) as i32 {
        0 => (0, 1),
        dark => (dark, WHOLE),
    }
}

/// 16 by 16 dots of which so many 32nds are black.
pub(super) fn halftone(level: u8) -> Dots {
    /// The level a dot of the first quarter gets black at. The next quarter
    /// follows in the same order, from the other end.
    const ORDER: [[u8; 4]; 4] = [[16, 8, 7, 9], [10, 2, 1, 5], [13, 4, 3, 6], [15, 12, 11, 14]];
    std::array::from_fn(|y| {
        (0..16).fold(0, |row, x| {
            let first = ORDER[y % 4][x % 4];
            let from = if (x / 4 + y / 4) % 2 == 0 { first } else { 33 - first };
            row << 1 | u16::from(level >= from)
        })
    })
}

/// The step a closed path is printed after: the straight one that ends
/// highest, or the first if none is straight.
fn highest(steps: &[Step]) -> usize {
    let straight = steps.iter().enumerate().filter_map(|(n, step)| match step {
        Step::Line(end) => Some((micas(end.parts()[1]), n)),
        Step::Conic(..) | Step::Bezier(..) => None,
    });
    straight.min().map_or(0, |(_, n)| n)
}

/// The textures as they are printed.
const TEXTURES: [Dots; TEXTURE_COUNT] = [
    [0x0078; 16],
    [0, 0, 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0, 0, 0, 0, 0, 0, 0],
    [0xF800, 0x7C00, 0x3E00, 0x1F00, 0x0F80, 0x07C0, 0x03E0, 0x01F0, 0x00F8, 0x007C, 0x003E, 0x001F, 0x800F, 0xC007, 0xE003, 0xF001],
    [0xE003, 0xC007, 0x800F, 0x001F, 0x003E, 0x007C, 0x00F8, 0x01F0, 0x03E0, 0x07C0, 0x0F80, 0x1F00, 0x3E00, 0x7C00, 0xF800, 0xF001],
    [0, 0, 0, 0x0008, 0x001C, 0x003E, 0x001F, 0x800F, 0xC007, 0xE003, 0xF001, 0xF800, 0x7C00, 0x3E00, 0x1C00, 0x0800],
    [0x1F00, 0x3E00, 0x1C00, 0x0800, 0, 0, 0, 0x0008, 0x001C, 0x003E, 0x007C, 0x00F8, 0x01F0, 0x03E0, 0x07C0, 0x0F80],
    [0x01FE, 0x01FE, 0x01FE, 0x01FE, 0, 0, 0, 0, 0xFFE1, 0xFFE1, 0xFFE1, 0xFFE1, 0, 0, 0, 0],
    [0x00FC, 0x01F8, 0x03F0, 0x03E0, 0x01C0, 0xC081, 0xE003, 0xF003, 0xF801, 0xFC00, 0x7E00, 0x3E00, 0x1C08, 0x081C, 0x003E, 0x007E],
    [0xC1E0, 0xC1FF, 0xC1FF, 0xC1FF, 0x3FF8, 0x3FF8, 0x3FF8, 0x3FF8, 0x3C18, 0xFC1F, 0xFC1F, 0xFC1F, 0xFC00, 0xFFE0, 0xFFE0, 0xC1E0],
    [0x83FF, 0x03FF, 0x07FE, 0x07FC, 0x0FF0, 0x1F80, 0x3F80, 0x7F80, 0xFF80, 0xFF83, 0xFFFF, 0xE0FF, 0xE0FF, 0xC0FF, 0xC1FF, 0x81FF],
    [0xF9FF, 0xF9F0, 0x3FC0, 0x1FC0, 0x1F80, 0x0F00, 0x0600, 0, 0, 0, 0, 0, 0, 0x801F, 0xE07F, 0xF0FF],
    [0x3FE0, 0x3FE0, 0x3FE0, 0, 0, 0, 0, 0, 0, 0, 0, 0x3FE0, 0x3FE0, 0x3FE0, 0x3FE0, 0x3FE0],
];

impl Inside {
    /// The textures as they are printed, if there are any.
    pub(super) fn texture(self) -> Option<Dots> {
        (self.texture != PLAIN).then(|| {
            self.textures().fold([0; 16], |mut dots, n| {
                dots.iter_mut().zip(TEXTURES[n]).for_each(|(row, more)| *row |= more);
                dots
            })
        })
    }
}

impl Press {
    /// Lines and points get their color. Without colors, only how dark it is
    /// prints.
    pub fn shaded(&mut self, Shade { dark: gray, hue: [e, s] }: Shade) {
        let tone = [1.0 - gray, e, s].map(|part| (part * text::WHOLE as f32).round() as i32);
        match (self.has_colors(), self.is_x()) {
            (true, true) => self.kept_tone(tone),
            (true, false) => self.tone(tone),
            (false, _) => self.shadow(gray),
        }
    }

    /// Areas and pictures get theirs. One without E and S stays a gray, except
    /// on GlobalView for X.
    pub fn covered(&mut self, shade: Shade) {
        if shade.hue == [0.0; 2] && !(self.is_x() && self.has_colors()) {
            self.shadow(shade.dark);
        } else {
            self.shaded(shade);
        }
    }

    fn shadow(&mut self, gray: f32) {
        if self.is_x() {
            // It keeps colors in ten thousandths of light.
            self.darken(1.0 - ((1.0 - gray) * 10_000.0).round() / 10_000.0);
        } else {
            self.shade(dark(gray));
        }
    }

    /// The text that a drawing holds is black. ViewPoint has a pattern for it.
    pub fn held_text(&mut self) {
        if self.draws_apart() && !self.is_xws() {
            self.pattern(([0xFFFF; 16], Between::White));
        } else {
            self.shaded(Shade::BLACK);
        }
    }

    /// Prints a drawing in its frame.
    pub fn illustration(&mut self, area: Area, draw: &mut dyn FnMut(&mut Printer<'_>)) {
        let near = |points: i32| (points as f32 * POINT).round_ties_even();
        let [x, y, width, height] = [area.x, area.y, area.width, area.height].map(near);
        let frame = [x, y, x + width, y + height].map(|v| fixed(v / UNIT));
        if self.draws_apart() {
            // It has cut everything itself.
            self.above(true);
            draw(&mut Printer { press: self, frame, area });
        } else {
            self.aside(|press| {
                press.window([x, y, width, height].map(|v| v as i32));
                draw(&mut Printer { press, frame, area });
            });
        }
        self.gray(BLACK);
    }
}

impl From<Cap> for Ends {
    fn from(cap: Cap) -> Ends {
        match cap {
            Cap::Square => Ends::Square,
            Cap::Flat => Ends::Flat,
            Cap::Round => Ends::Round,
        }
    }
}

impl Printer<'_> {
    /// The frame's lower left corner.
    pub fn corner(&self) -> [f32; 2] {
        let [left, _, _, bottom] = self.frame;
        [left, bottom].map(|parts| parts as f32 / (1 << 16) as f32)
    }

    /// Does something with all the colors that lie over one another.
    fn inks(&mut self, ink: Ink, draw: impl Fn(&mut Press)) {
        const LEVELS: f32 = 32.0;
        match ink {
            Ink::Line(shade) => self.press.shaded(shade),
            Ink::White => self.press.white(),
            Ink::Inside(inside) if self.press.draws_apart() && !self.press.is_xws() && (inside.texture != PLAIN || !inside.opaque) => {
                let mut dots = halftone((inside.shade.dark * LEVELS).round_ties_even() as u8);
                dots.iter_mut().zip(inside.texture().unwrap_or_default()).for_each(|(row, more)| *row |= more);
                self.press.pattern((dots, if inside.opaque { Between::White } else { Between::Clear }));
            }
            Ink::Inside(inside) => {
                if inside.opaque {
                    self.press.covered(inside.shade);
                } else {
                    self.press.dots(halftone((inside.shade.dark * LEVELS).round_ties_even() as u8));
                }
                if let Some(texture) = inside.texture() {
                    draw(self.press);
                    self.press.dots(texture);
                }
            }
        }
        draw(self.press);
    }

    fn line(&mut self, width: f32, ends: Ends, ink: Ink) {
        self.inks(ink, |_| {});
        self.press.width(micas(fixed(width)));
        self.press.ends(ends);
    }
}

impl Printer<'_> {
    /// Whether all of an area was outside one side of the frame, so that
    /// nothing but a part of that side is left of it. ViewPoint prints that.
    fn left_out(&self, outline: &Path) -> bool {
        let on = |axis: usize, side: i64| outline.steps.iter().all(|step| step.end().parts()[axis] == side);
        let [left, top, right, bottom] = self.frame;
        self.press.is_xws() && (on(0, left) || on(0, right) || on(1, top) || on(1, bottom))
    }

    /// Prints what ViewPoint makes of a line.
    fn pieces(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            match piece {
                Piece::Area(outline) if self.left_out(outline) => {}
                Piece::Area(outline) => self.press.area_in(outline),
                Piece::Line(ends) => {
                    self.press.path(&Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false });
                    self.press.stroke();
                }
            }
        }
    }
}

impl Press {
    /// Fills an outline of straight lines, from its highest corner around to
    /// it. One that has no size is left out.
    fn area_in(&mut self, outline: &Path) {
        let mut corners: Vec<_> = outline.steps.iter().map(|step| step.end().parts().map(micas)).collect();
        let highest = (0..corners.len()).min_by_key(|&n| corners[n][1]).unwrap_or(0);
        corners.rotate_left(highest);
        if !self.is_xws() {
            corners.dedup();
        }
        let Some((&first, rest @ [_, ..])) = corners.split_first() else { return };
        self.move_to(first.into());
        rest.iter().for_each(|&corner| self.line_to(corner.into()));
        if rest.last() != Some(&first) {
            self.line_to(first.into());
        }
        self.outline(1);
        self.fill();
    }

    fn path(&mut self, path: &Path) {
        let at = |spot: Spot| spot.parts().map(micas);
        let mut steps = path.steps.clone();
        // It takes the end of the last straight step for where a path is, and
        // goes from there to the start.
        let last = steps.iter().rev().find(|step| matches!(step, Step::Line(_)));
        if path.closed && last.is_some_and(|step| step.end() != path.start) {
            steps.push(Step::Line(path.start));
        }
        let after = if path.closed { highest(&steps) + 1 } else { 0 };
        let start = after.checked_sub(1).and_then(|n| steps.get(n)).map_or(path.start, |step| step.end());
        self.move_to(at(start).into());
        for step in steps.iter().cycle().skip(after).take(steps.len()) {
            match *step {
                Step::Line(end) => self.line_to(at(end).into()),
                Step::Conic(control, end, sharpness) => {
                    let ([a, b], [x, y]) = (at(control), at(end));
                    self.conic_to([a, b, x, y], (fixed(sharpness) as i32, WHOLE));
                }
                Step::Bezier(first, second, end) => {
                    let ([a, b], [c, d], [x, y]) = (at(first), at(second), at(end));
                    self.curve_to([a, b, c, d, x, y]);
                }
            }
        }
    }
}

impl Imager for Printer<'_> {
    type Page = Press;
    type Spot = Spot;
    const MICAS: f32 = UNIT;
    /// A dot of the printer.
    const LEAST: f32 = INCH / 300.0 / UNIT;
    /// None is a picture.
    const SMALL: f32 = 0.0;
    const PAPER: bool = true;

    fn spot([x, y]: [f32; 2], corner: [f32; 2]) -> Spot {
        Spot::new(x, y).minus(Spot::new(corner[0], corner[1]))
    }

    fn apart(&self) -> bool {
        self.press.draws_apart() && !self.press.is_xws()
    }

    fn covers(&self) -> bool {
        self.press.draws_apart() && !self.press.is_xws()
    }

    fn draws_white_points(&self) -> bool {
        self.press.is_xws()
    }

    fn aslant(&self) -> bool {
        !self.press.draws_apart()
    }

    fn arc(&self, corners: [[f32; 2]; 3], way: Way) -> Arc {
        if self.press.draws_apart() { Arc::by_middles(corners, way) } else { Arc::new(corners, way, root) }
    }

    fn touches(&self, area: [f32; 4]) -> bool {
        let [left, top, right, bottom] = self.frame.map(|side| side as f32 / WHOLE as f32);
        self.press.draws_apart() && !self.press.is_xws() || area[0] <= right && area[2] >= left && area[1] <= bottom && area[3] >= top
    }

    fn page(&mut self) -> &mut Press {
        self.press
    }

    fn point(&self, _: [f32; 2], [right, up]: [f32; 2]) -> (i32, i32) {
        // A place in the middle of two points goes by those from the top.
        let down = self.area.height as f32 - up;
        let [x, y] = [right, down].map(|v| v.round_ties_even() as i32);
        (self.area.x.saturating_add(x), self.area.y.saturating_add(y))
    }

    fn rectangle(&mut self, [x, y]: [f32; 2], [width, height]: [f32; 2], ink: Ink) {
        let [left, top, right, bottom] = self.frame;
        let sides = |from: f32, len: f32, first: i64, last: i64| [fixed(from), fixed(from) + fixed(len)].map(|v| v.clamp(first, last));
        let [x, right] = sides(x, width, left, right);
        let [y, bottom] = sides(y, height, top, bottom);
        let (corner, far) = ((micas(x), micas(y)), (micas(right - x), micas(bottom - y)));
        self.inks(ink, |press| press.area_of(corner, far));
    }

    fn fill(&mut self, path: &Path, ink: Ink) {
        if path.too_far() {
            return;
        }
        if self.press.draws_apart() {
            let outline = path.cut(self.frame);
            if !self.left_out(&outline) {
                self.inks(ink, |press| press.area_in(&outline));
            }
        } else {
            self.inks(ink, |press| {
                press.path(path);
                press.outline(1);
                press.fill();
            });
        }
    }

    fn stroke(&mut self, path: &Path, line: Line<'_>, ink: Ink) {
        if path.too_far() {
            return;
        }
        if self.press.draws_apart() {
            // Its ends are areas or longer lines.
            self.line(line.width, Ends::from(line.cap), ink);
            let ends = Ends::from(line.cap);
            if ends != Ends::Flat {
                self.press.ends(Ends::Flat);
            }
            self.pieces(&broad::broad(path, line, self.frame));
            if ends != Ends::Flat {
                self.press.ends(ends);
            }
            return;
        }
        self.line(line.width, Ends::from(line.cap), ink);
        if !line.dashes.is_empty() {
            self.press.path(&path.flat(fixed(NEAR)));
            // A length has one word, so that a long one loses its highest digits.
            let dashes: Vec<_> = line.dashes.iter().map(|&len| i32::from(fixed(len) as u16 & !1)).collect();
            self.press.stroke_dashed(&dashes, UNIT as i32);
            return;
        }
        self.press.path(path);
        if path.closed {
            self.press.stroke_closed();
        } else {
            self.press.stroke();
        }
    }

    fn straight(&mut self, ends: [Spot; 2], line: Line<'_>, ink: Ink) {
        let half = fixed(line.width) / 2;
        let [left, top, right, bottom] = self.frame;
        let whole = ends.iter().all(|end| {
            let [x, y] = end.parts();
            (left + half..right - half).contains(&x) && (top + half..bottom - half).contains(&y)
        });
        let path = Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false };
        if self.press.draws_apart() {
            if !line.dashes.is_empty() || path.too_far() {
                return self.stroke(&path, line, ink);
            }
            self.line(line.width, Ends::from(line.cap), ink);
            return self.pieces(&if whole { vec![Piece::Line(ends)] } else { broad::cut_line(ends, line, self.frame) });
        }
        if whole || !line.dashes.is_empty() || ends[0] == ends[1] || path.too_far() {
            return self.stroke(&path, line, ink);
        }
        self.line(line.width, Ends::from(line.cap), ink);
        for shape in cut_line(ends, line) {
            self.press.path(&shape);
            self.press.outline(1);
            self.press.fill();
        }
    }

    fn end(&mut self, at: Spot, width: f32, ink: Ink) {
        self.line(width, Ends::Round, ink);
        self.press.path(&Path { start: at, steps: vec![Step::Line(at)], closed: false });
        self.press.stroke();
    }

    fn symbol(&mut self, _: [f32; 2], _: f32, _: u8, _: Ink) -> bool {
        false
    }
}
