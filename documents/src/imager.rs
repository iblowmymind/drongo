//! What Pro Illustrator's drawings are drawn with: the pixels of the screen,
//! or what is printed.
use super::draw::{Paint, Picture};
use super::pen::{Line, Path, Pen, Spot, Step};
use super::stroke::Area;
use super::symbols::{self, Points};

const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [0xFF; 3];

/// A color. The screen shows how dark it is, paper also what color it has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shade {
    /// 1 is black.
    pub dark: f32,
    /// The E and S of the color, from -0.5 to 0.5.
    pub hue: [f32; 2],
}

impl Shade {
    pub const BLACK: Shade = Shade { dark: 1.0, hue: [0.0; 2] };
    pub const WHITE: Shade = Shade { dark: 0.0, hue: [0.0; 2] };
}

/// What a shape is filled with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Inside {
    pub shade: Shade,
    pub texture: u32,
    pub opaque: bool,
}

/// No texture: every pixel.
pub(super) const PLAIN: u32 = 0x5555_5555;

/// What something is drawn with.
#[derive(Debug, Clone, Copy)]
pub(super) enum Ink {
    /// Of lines and points. It covers what is under it.
    Line(Shade),
    Inside(Inside),
    /// Paper is given a pattern without a dot for it.
    White,
}

/// Micas in an inch.
pub(super) const INCH: f32 = 2540.0;

/// Draws lines and areas. Places count from the frame's corner on the
/// screen, from the page's in print.
pub(super) trait Imager {
    /// Where the texts of a drawing are shown.
    type Page;
    /// Micas in the imager's unit.
    const MICAS: f32;
    /// No border is thinner.
    const LEAST: f32;
    /// Points smaller than this are pictures.
    const SMALL: f32;
    /// Whether this is paper. There all sides of a rectangle have their whole
    /// length, and what is for the screen alone or lies outside of the frame
    /// is left out.
    const PAPER: bool;

    fn page(&mut self) -> &mut Self::Page;
    /// Whether an area from left, top to right, bottom touches the frame.
    fn touches(&self, area: [f32; 4]) -> bool;
    /// The nearest point of the page to a place. `above` is how many points
    /// it is to the right of the frame's lower left corner and above it.
    fn point(&self, at: [f32; 2], above: [f32; 2]) -> (i32, i32);
    /// An upright rectangle by its corner and size.
    fn rectangle(&mut self, corner: [f32; 2], size: [f32; 2], ink: Ink);
    fn fill(&mut self, path: &Path, ink: Ink);
    fn stroke(&mut self, path: &Path, line: Line<'_>, ink: Ink);
    /// A line of two ends.
    fn straight(&mut self, ends: [Spot; 2], line: Line<'_>, ink: Ink) {
        self.stroke(&Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false }, line, ink);
    }
    /// The round end of a line whose other end is not round.
    fn end(&mut self, at: Spot, width: f32, ink: Ink);
    /// Draws the picture of a small point if there is one.
    fn symbol(&mut self, corner: [f32; 2], size: f32, look: u8) -> bool;
}

/// Which pixels are black for ten steps from white to black.
const STEPS: [[u16; 4]; 10] = [
    [0; 4],
    [0x8888, 0, 0x2222, 0],
    [0x8888, 0x2222, 0x8888, 0x2222],
    [0xAAAA, 0x2222, 0xAAAA, 0x2222],
    [0xAAAA, 0x5555, 0xAAAA, 0x5555],
    [0x7777, 0x5555, 0x7777, 0x5555],
    [0x7777, 0xDDDD, 0x7777, 0xDDDD],
    [0xFFFF, 0xDDDD, 0xFFFF, 0xDDDD],
    [0xFEFE, 0xFFFF, 0xEFEF, 0xFFFF],
    [0xFFFF; 4],
];

/// How many textures there are.
pub(super) const TEXTURE_COUNT: usize = 12;

/// The textures as the screen shows them.
const TEXTURES: [[u16; 4]; TEXTURE_COUNT] = [
    [0x2222; 4],
    [0, 0, 0xFFFF, 0],
    [0x1111, 0x8888, 0x4444, 0x2222],
    [0x1111, 0x2222, 0x4444, 0x8888],
    [0x4444, 0x2222, 0x1111, 0],
    [0x4444, 0x8888, 0x1111, 0],
    [0x3333, 0, 0xDDDD, 0],
    [0x4444, 0x8888, 0x2222, 0x1111],
    [0xAAAA, 0x9999, 0x7777, 0x6666],
    [0x6666, 0xEEEE, 0xEEEE, 0x1111],
    [0xEEEE, 0, 0, 0x1111],
    [0x6666, 0x6666, 0, 0],
];

impl Inside {
    /// Whether there is anything to see.
    pub fn shown(self) -> bool {
        self.shade.dark != 0.0 || self.texture != PLAIN || self.opaque
    }

    /// The textures that lie over one another in it. Two bits say of each
    /// whether it is there: 0 if it is. The last has the rest of its word.
    pub fn textures(self) -> impl Iterator<Item = usize> {
        let [low, high] = [self.texture & 0xFFFF, self.texture >> 16];
        (0..TEXTURE_COUNT).filter(move |&i| match i {
            0..8 => low >> (14 - 2 * i) & 3 == 0,
            8..11 => high >> (14 - 2 * (i - 8)) & 3 == 0,
            _ => high >> 8 & 3 == 0,
        })
    }

    fn paint(self) -> Paint {
        let mut bits = step(self.shade.dark);
        for n in self.textures() {
            for (row, more) in bits.iter_mut().zip(TEXTURES[n]) {
                *row |= more;
            }
        }
        painted(bits, self.opaque.then_some(WHITE))
    }
}

fn step(dark: f32) -> [u16; 4] {
    let step = (dark * 8.6).round_ties_even();
    STEPS.get(step as usize).copied().unwrap_or(STEPS[0])
}

/// Patterns lie still on the page, whatever frame shows them.
const PATTERN_ORIGIN: (i32, i32) = (-1, -1);

fn painted(bits: [u16; 4], ground: Option<[u8; 3]>) -> Paint {
    if bits == STEPS[9] {
        Paint::Solid(BLACK)
    } else {
        Paint::Pattern { bits, color: BLACK, ground, origin: PATTERN_ORIGIN }
    }
}

impl Ink {
    fn paint(self) -> Paint {
        match self {
            Ink::Line(shade) => painted(step(shade.dark), Some(WHITE)),
            Ink::Inside(inside) => inside.paint(),
            Ink::White => Ink::Line(Shade::WHITE).paint(),
        }
    }
}

pub(super) struct Screen<'a> {
    pub pen: Pen<'a>,
    points: &'a Points,
}

impl<'a> Screen<'a> {
    /// Draws in a frame.
    pub fn new(picture: &'a mut Picture, frame: Area, points: &'a Points) -> Screen<'a> {
        Screen { pen: Pen { picture, origin: (frame.x, frame.y) }, points }
    }
}

impl Imager for Screen<'_> {
    type Page = Picture;
    const MICAS: f32 = INCH / 72.0;
    const LEAST: f32 = 1.0;
    const SMALL: f32 = 18.0;
    const PAPER: bool = false;

    fn touches(&self, _: [f32; 4]) -> bool {
        true
    }

    fn page(&mut self) -> &mut Picture {
        self.pen.picture
    }

    fn point(&self, [x, y]: [f32; 2], _: [f32; 2]) -> (i32, i32) {
        self.pen.pixel(x, y)
    }

    fn rectangle(&mut self, [x, y]: [f32; 2], [width, height]: [f32; 2], ink: Ink) {
        self.pen.rectangle(x, y, width, height, ink.paint());
    }

    fn fill(&mut self, path: &Path, ink: Ink) {
        self.pen.fill(std::slice::from_ref(path), ink.paint());
    }

    fn stroke(&mut self, path: &Path, line: Line<'_>, ink: Ink) {
        self.pen.stroke(path, line, ink.paint());
    }

    fn end(&mut self, at: Spot, width: f32, ink: Ink) {
        self.pen.end(at, width, ink.paint());
    }

    fn symbol(&mut self, [x, y]: [f32; 2], size: f32, look: u8) -> bool {
        let size = (size.round_ties_even() as usize).min(symbols::LARGEST);
        let rows = self.points.picture(look, size);
        if let Some(rows) = rows {
            self.pen.picture(x, y, rows, Ink::Line(Shade::BLACK).paint());
        }
        rows.is_some()
    }
}
