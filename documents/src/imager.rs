//! What Pro Illustrator's drawings are drawn with: the pixels of the screen,
//! or what is printed.
use super::draw::{Paint, Picture, Turning};
use super::pen::{Line, Path, Pen, Spot, Step};
use super::stroke::Area;
use super::arc::{root, Arc, Way};
use super::symbols::{self, Points};
use super::text::Form;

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
    /// How it keeps a place.
    type Spot: Copy + PartialEq;
    /// Micas in the imager's unit.
    const MICAS: f32;
    /// No border is thinner.
    const LEAST: f32;
    /// How large a point without a size is drawn.
    const POINT: f32 = 0.0;
    /// Points smaller than this are pictures.
    const SMALL: f32;
    /// Whether this is paper. There all sides of a rectangle have their whole
    /// length, and what is for the screen alone or lies outside of the frame
    /// is left out.
    const PAPER: bool;
    /// How many parts of an inch dashes are measured in, whatever the
    /// drawing's scale.
    fn dashes(&self) -> f32 {
        80.0
    }
    /// Which corner of a dashed box is the first, counted clockwise from the
    /// lower left one.
    const FIRST: usize = 0;
    /// Whether the line around a text or a picture is one line around its
    /// corners. Otherwise it is four thin boxes.
    const LINED: bool = false;
    /// Whether the line around a closed shape is joined where it began.
    const CLOSES: bool = true;

    /// Whether the left and right sides of a rectangle leave its corners to
    /// the others.
    fn apart(&self) -> bool {
        !Self::PAPER
    }

    /// Whether a point with a hole is a shape with a white one on it.
    /// Otherwise it is one shape, and what is behind it shows in the hole.
    fn covers(&self) -> bool {
        false
    }

    /// Whether DocuTeam's white points are drawn. Only XWS prints them.
    fn draws_white_points(&self) -> bool {
        false
    }

    /// Whether the square end of an arc goes on aslant, not around.
    fn aslant(&self) -> bool {
        true
    }

    /// An ellipse in the parallelogram of these corners.
    fn arc(&self, corners: [[f32; 2]; 3], way: Way) -> Arc {
        Arc::new(corners, way, root)
    }

    /// Draws the four sides of a rectangle.
    fn edges(&mut self, sides: [[[f32; 2]; 2]; 4], ink: Ink) {
        for [corner, size] in sides {
            self.rectangle(corner, size, ink);
        }
    }

    /// How large the unit of a drawing, so many micas, is shown.
    fn scale(unit: f32) -> f32 {
        unit / Self::MICAS
    }
    /// How wide the border of a box is drawn.
    fn border(width: f32) -> f32 {
        width.max(Self::LEAST)
    }
    /// The color of a small point.
    fn small(&self, _: Shade) -> Shade {
        Shade::BLACK
    }
    /// A place in the window, counted from a corner there.
    fn spot(at: [f32; 2], corner: [f32; 2]) -> Self::Spot;
    fn page(&mut self) -> &mut Self::Page;
    /// Whether an area from left, top to right, bottom touches the frame.
    fn touches(&self, area: [f32; 4]) -> bool;
    /// The nearest point of the page to a place. `above` is how many points
    /// it is to the right of the frame's lower left corner and above it.
    fn point(&self, at: [f32; 2], above: [f32; 2]) -> (i32, i32);
    /// An upright rectangle by its corner and size.
    fn rectangle(&mut self, corner: [f32; 2], size: [f32; 2], ink: Ink);
    fn fill(&mut self, path: &Path<Self::Spot>, ink: Ink);
    fn stroke(&mut self, path: &Path<Self::Spot>, line: Line<'_>, ink: Ink);
    /// A line of two ends.
    fn straight(&mut self, ends: [Self::Spot; 2], line: Line<'_>, ink: Ink) {
        self.stroke(&Path { start: ends[0], steps: vec![Step::Line(ends[1])], closed: false }, line, ink);
    }
    /// The round end of a line whose other end is not round.
    fn end(&mut self, at: Self::Spot, width: f32, ink: Ink);
    /// Draws the picture of a small point if there is one.
    fn symbol(&mut self, corner: [f32; 2], size: f32, look: u8, ink: Ink) -> bool;
}

/// Draws in a frame on the screen.
pub(super) trait Window<'a>: Imager<Page = Picture> {
    fn new(picture: &'a mut Picture, frame: Area, points: &'a Points) -> Self;
    /// Where the corner of a frame is in the window. Places are reckoned
    /// from the window's, and lose digits by it.
    fn corner(frame: Area) -> [f32; 2];
    fn pen(&mut self) -> &mut Pen<'a>;

    /// Where the drawing's own zero ends up, of a drawing in this area.
    fn zero(at: [f32; 2], _: Area) -> [f32; 2] {
        at
    }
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

    /// Which pixels are black where its textures lie over these.
    pub fn over(self, mut bits: [u16; 4]) -> [u16; 4] {
        for n in self.textures() {
            for (row, more) in bits.iter_mut().zip(TEXTURES[n]) {
                *row |= more;
            }
        }
        bits
    }

    fn paint(self) -> Paint {
        painted(self.over(dots(self.shade.dark)), self.opaque.then_some(WHITE))
    }
}

/// The dots of the nearest step from white to black.
pub(super) fn dots(dark: f32) -> [u16; 4] {
    STEPS.get((dark * 8.6).round_ties_even() as usize).copied().unwrap_or(STEPS[0])
}

/// Patterns lie still on the page, whatever frame shows them.
const PATTERN_ORIGIN: (i32, i32) = (-1, -1);

fn painted(bits: [u16; 4], ground: Option<[u8; 3]>) -> Paint {
    pattern(bits, ground, PATTERN_ORIGIN)
}

pub(super) fn pattern(bits: [u16; 4], ground: Option<[u8; 3]>, origin: (i32, i32)) -> Paint {
    if bits == STEPS[9] { Paint::Solid(BLACK) } else { Paint::Pattern { bits, color: BLACK, ground, origin } }
}

impl Ink {
    fn paint(self) -> Paint {
        match self {
            Ink::Line(shade) => painted(dots(shade.dark), Some(WHITE)),
            Ink::Inside(inside) => inside.paint(),
            Ink::White => Ink::Line(Shade::WHITE).paint(),
        }
    }
}

/// What small points are shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SmallPoints {
    /// Their own color, as on a Xerox workstation.
    Shaded,
    Black,
}

/// The screen of a workstation and of GlobalView for Windows.
pub(super) struct Screen<'a> {
    pen: Pen<'a>,
    points: &'a Points,
    small: SmallPoints,
}

impl<'a> Screen<'a> {
    pub fn viewpoint(picture: &'a mut Picture, frame: Area, points: &'a Points) -> Screen<'a> {
        let mut screen = Screen::xws(picture, frame, points);
        screen.pen.form = Form::Short;
        screen
    }

    /// XWS's.
    pub fn xws(picture: &'a mut Picture, frame: Area, points: &'a Points) -> Screen<'a> {
        Screen { small: SmallPoints::Shaded, ..Screen::new(picture, frame, points) }
    }
}

impl<'a> Window<'a> for Screen<'a> {
    fn new(picture: &'a mut Picture, frame: Area, points: &'a Points) -> Screen<'a> {
        Screen { pen: Pen { picture, origin: (frame.x, frame.y), turning: Turning::Opposite, form: Form::Words }, points, small: SmallPoints::Black }
    }

    fn corner(frame: Area) -> [f32; 2] {
        /// Where a page's corner is in the window.
        const PAGE: (i32, i32) = (8, 6);
        [(PAGE.0 + frame.x) as f32, (PAGE.1 + frame.y) as f32]
    }

    fn pen(&mut self) -> &mut Pen<'a> {
        &mut self.pen
    }
}

impl Imager for Screen<'_> {
    type Page = Picture;
    type Spot = Spot;
    const MICAS: f32 = INCH / 72.0;
    const LEAST: f32 = 1.0;
    const SMALL: f32 = 18.0;
    const PAPER: bool = false;

    fn covers(&self) -> bool {
        self.pen.form.is_viewpoint()
    }

    fn dashes(&self) -> f32 {
        if self.pen.form.is_viewpoint() { 72.0 } else { 80.0 }
    }

    fn aslant(&self) -> bool {
        !self.pen.form.is_viewpoint()
    }

    fn small(&self, shade: Shade) -> Shade {
        match self.small {
            SmallPoints::Shaded => shade,
            SmallPoints::Black => Shade::BLACK,
        }
    }

    fn arc(&self, corners: [[f32; 2]; 3], way: Way) -> Arc {
        if self.pen.form.is_viewpoint() { Arc::by_middles(corners, way) } else { Arc::new(corners, way, root) }
    }

    fn spot([x, y]: [f32; 2], corner: [f32; 2]) -> Spot {
        Spot::new(x, y).minus(Spot::new(corner[0], corner[1]))
    }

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

    fn symbol(&mut self, [x, y]: [f32; 2], size: f32, look: u8, ink: Ink) -> bool {
        let size = (size.round_ties_even() as usize).min(symbols::LARGEST);
        let rows = self.points.picture(look, size).filter(|_| !self.pen.form.is_viewpoint() || symbols::is_early(look));
        if let Some(rows) = rows {
            self.pen.picture(self.pen.pixel(x, y), rows, ink.paint());
        }
        rows.is_some()
    }
}
