//! The screen of GlobalView for X. It reckons places in single precision
//! from the frame's own corner, draws lines with nibs and shows the colors.
use super::arc::{root_by_x, Arc, Way};
use super::draw::{Paint, Picture, Turning};
use super::imager::{dots, pattern, Imager, INCH, Ink, Inside, Shade, Window, PLAIN};
use super::nib::{self, nearest, Outline, Spot};
use super::palette;
use super::pen::{Cap, Join, Line, Path, Pen};
use super::stroke::Area;
use super::symbols::{self, Points};
use super::text::Form;

const WHITE: [u8; 3] = [0xFF; 3];
/// No drawing on a page reaches farther than this many pixels.
const FARTHEST: f32 = 30_000.0;

pub(super) struct GvxScreen<'a> {
    pen: Pen<'a>,
    points: &'a Points,
}

/// The color shown for one, never a pattern of dots.
fn solid(Shade { dark, hue: [e, s] }: Shade) -> [u8; 3] {
    palette::shown_by_x([1.0 - dark, e, s].map(|part| (part * 10_000.0).round() as i16))
}

impl GvxScreen<'_> {
    fn paint(&self, ink: Ink) -> Paint {
        match ink {
            Ink::Line(shade) => Paint::Solid(solid(shade)),
            Ink::White => Paint::Solid(WHITE),
            Ink::Inside(inside) => self.inside(inside),
        }
    }

    /// An area covers what is under it if it has a color, with its textures
    /// in black upon it. Otherwise it is made of black dots. All dots lie
    /// still in the frame.
    fn inside(&self, inside: Inside) -> Paint {
        let colored = inside.opaque || inside.shade.hue != [0.0; 2];
        if colored && inside.shown() {
            let color = solid(inside.shade);
            return if inside.texture == PLAIN { Paint::Solid(color) } else { pattern(inside.over([0; 4]), Some(color), self.pen.origin) };
        }
        pattern(inside.over(dots(inside.shade.dark)), None, self.pen.origin)
    }

    fn cover(&mut self, outlines: &[Outline], paint: Paint) {
        let shown = self.pen.picture.shown();
        let top = shown.y - self.pen.origin.1;
        for run in nib::runs(outlines, top..top + shown.height) {
            self.pen.run(run.from, run.to, run.y, paint);
        }
    }
}

impl<'a> Window<'a> for GvxScreen<'a> {
    fn new(picture: &'a mut Picture, frame: Area, points: &'a Points) -> GvxScreen<'a> {
        GvxScreen { pen: Pen { picture, origin: (frame.x, frame.y), turning: Turning::Neighbor, form: Form::Bytes }, points }
    }

    fn corner(_: Area) -> [f32; 2] {
        [0.0; 2]
    }

    /// It is counted on the page and then in the frame, which loses digits.
    fn zero([x, y]: [f32; 2], frame: Area) -> [f32; 2] {
        let [left, top] = [frame.x, frame.y].map(|v| v as f32);
        [(left + x) - left, (top + y) - top]
    }

    fn pen(&mut self) -> &mut Pen<'a> {
        &mut self.pen
    }
}

impl Imager for GvxScreen<'_> {
    type Page = Picture;
    type Spot = Spot;
    const MICAS: f32 = INCH / 72.0;
    const LEAST: f32 = 1.0;
    const SMALL: f32 = 18.0;
    const PAPER: bool = false;
    /// GlobalView takes this from the size that the X server says its screen
    /// has. Ours is 1400 pixels and 356 millimeters wide.
    const FIRST: usize = 3;
    const CLOSES: bool = false;

    /// One of a drawing measured in points comes out a digit above 1, which
    /// decides places exactly between two pixels.
    fn scale(unit: f32) -> f32 {
        const SMALL_UNIT: f32 = 100.0;
        let scale = unit / Self::MICAS;
        if unit < SMALL_UNIT { scale.next_up() } else { scale }
    }

    fn border(width: f32) -> f32 {
        if width < 1.5 { 1.0 } else { width }
    }

    fn small(&self, shade: Shade) -> Shade {
        shade
    }

    fn dashes(&self) -> f32 {
        99.0
    }

    fn arc(&self, corners: [[f32; 2]; 3], way: Way) -> Arc {
        Arc::new(corners, way, root_by_x)
    }

    fn spot([x, y]: [f32; 2], [left, top]: [f32; 2]) -> Spot {
        [y - top, x - left].map(|v| v.clamp(-FARTHEST, FARTHEST))
    }

    fn page(&mut self) -> &mut Picture {
        self.pen.picture
    }

    fn touches(&self, _: [f32; 4]) -> bool {
        true
    }

    fn point(&self, [x, y]: [f32; 2], _: [f32; 2]) -> (i32, i32) {
        let pixel = |v: f32| nearest(v.clamp(-FARTHEST, FARTHEST)) as i32;
        (self.pen.origin.0 + pixel(x), self.pen.origin.1 + pixel(y))
    }

    fn rectangle(&mut self, [x, y]: [f32; 2], [width, height]: [f32; 2], ink: Ink) {
        let (left, top) = self.point([x, y], [0.0; 2]);
        let (right, bottom) = self.point([x + width, y + height], [0.0; 2]);
        let paint = self.paint(ink);
        self.pen.picture.paint(Area { x: left, y: top, width: right - left, height: bottom - top }, paint);
    }

    fn fill(&mut self, path: &Path<Spot>, ink: Ink) {
        self.cover(&[nib::area(path)], self.paint(ink));
    }

    fn stroke(&mut self, path: &Path<Spot>, line: Line<'_>, ink: Ink) {
        let paint = self.paint(ink);
        self.cover(&nib::stroke(path, line), paint);
    }

    fn end(&mut self, at: Spot, width: f32, ink: Ink) {
        self.stroke(&Path { start: at, steps: Vec::new(), closed: false }, Line { width, cap: Cap::Round, join: Join::Corner, dashes: &[] }, ink);
    }

    fn symbol(&mut self, [x, y]: [f32; 2], size: f32, look: u8, ink: Ink) -> bool {
        let size = (nearest(size) as usize).min(symbols::LARGEST);
        let rows = self.points.picture(look, size);
        if let Some(rows) = rows {
            // Unlike the edges of areas, halves go to the even pixels.
            let [x, y] = [x, y].map(|v| v.clamp(-FARTHEST, FARTHEST).round_ties_even() as i32);
            self.pen.picture((self.pen.origin.0 + x, self.pen.origin.1 + y), rows, self.paint(ink));
        }
        rows.is_some()
    }
}
