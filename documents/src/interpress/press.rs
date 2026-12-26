//! What a page being written has set so far, so that nothing is set twice.
use super::super::screen_font::Face;
use super::super::text::Underline;
use super::master::{op, variable, Master};
use super::typeface;

/// The styles after these do not have their fonts made before the first page.
const MOST_STYLES: usize = 37;

/// How a font is asked for. Every size of Classic and Modern is a font of
/// its own; others are made as large as they are needed.
fn alike(a: Face, b: Face) -> bool {
    a.of_size(0) == b.of_size(0) && (!a.is_sized() || a.size == b.size)
}

/// What the braces around a line keep.
#[derive(Clone, Copy, Default)]
pub(super) struct Set {
    /// A font by its number and size.
    font: Option<(usize, u8)>,
    /// How many fonts there are.
    fonts: usize,
    /// The pattern kept to be used again.
    pub dots: Option<(Dots, Between)>,
}

/// A pattern of black pixels, 16 by 16.
pub(super) type Dots = [u16; 16];

/// What is between a pattern's dots, as the number that Interpress has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Between {
    White = 0,
    Clear = 1,
}

/// How the lines drawn next end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ends {
    Square = 0,
    Flat = 1,
    Round = 2,
}

/// How a line is made to fit its width.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Correct {
    /// Micas the line is wide.
    pub width: i32,
    /// How much wider than usual its spaces are, as a ratio.
    pub spaces: Option<(i32, i32)>,
}

pub(super) struct Press {
    pub out: Master,
    /// The fonts made, by their numbers. What is made in braces is lost
    /// after them.
    fonts: Vec<Face>,
    /// How many of them all pages have.
    shared: usize,
    pub(super) set: Set,
    /// What was set before the braces.
    outer: Set,
    /// Where the next thing goes, once there is one.
    at: Option<(i32, i32)>,
    /// The line that is begun when it has something in it.
    correct: Option<Correct>,
    /// The width set last.
    width: Option<i32>,
    /// Micas the text is above its line.
    raised: i32,
    text: Vec<u8>,
    /// The character set the text is in.
    character_set: u8,
}

impl Press {
    /// Begins a master with the fonts of its text.
    pub fn new(name: &str, sender: &str, fonts: impl Iterator<Item = Face>) -> Press {
        let mut out = Master::new();
        out.op(op::LBRACE);
        out.identifier("docName");
        out.string(name.as_bytes());
        out.identifier("standard");
        out.identifier("jobAttributes");
        out.put(&[2], op::MAKEVEC);
        out.identifier("jobName");
        out.string(name.as_bytes());
        out.identifier("jobSender");
        out.string(sender.as_bytes());
        out.identifier("jobDisposition");
        out.number(0);
        out.identifier("jobPolicy");
        out.identifier("standard");
        out.identifier("primarySets");
        out.put(&[2], op::MAKEVEC);
        out.put(&[2, 2], op::MAKEVEC);
        out.put(&[8], op::MAKEVEC);
        out.put(&[4], op::MAKEVEC);
        out.op(op::RBRACE);
        out.op(op::BEGIN);
        out.op(op::LBRACE);
        let mut press = Press { out, fonts: Vec::new(), shared: 0, set: Set::default(), outer: Set::default(), at: None, correct: None, width: None, raised: 0, text: Vec::new(), character_set: 0 };
        let mut styles = 0;
        for face in fonts.take(MOST_STYLES) {
            press.font(face);
            styles += 1;
        }
        // The numbers of fonts made later begin after those of the styles.
        if let Some(&first) = press.fonts.first() {
            press.fonts.resize(styles, first);
        }
        press.shared = styles;
        press.out.op(op::RBRACE);
        press
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.op(op::END);
        self.out.finish()
    }

    /// The number of a font, which is made if it is new.
    fn font(&mut self, face: Face) -> usize {
        if let Some(known) = self.fonts.iter().position(|&f| alike(f, face)) {
            return known;
        }
        self.show();
        let number = self.fonts.len();
        let (library, typeface) = typeface::name(face);
        self.out.name(&["Xerox", library, &typeface]);
        self.out.op(op::FINDFONT);
        if face.is_sized() {
            self.scale(face.size);
        }
        self.out.put(&[number as i32], op::FSET);
        self.fonts.push(face);
        number
    }

    fn scale(&mut self, size: u8) {
        const MICAS: i32 = 635;
        const POINTS: i32 = 18;
        let size = i32::from(size) * MICAS;
        self.out.ratio(size, POINTS);
        self.out.ratio(-size, POINTS);
        self.out.op(op::SCALE2);
        self.out.op(op::MODIFYFONT);
    }

    /// Begins a page of a size in points; what is on it counts in micas from
    /// its upper left corner.
    pub fn page(&mut self, width: i32, height: i32) {
        self.out.op(op::LBRACE);
        self.out.ratio(1, 100_000);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
        if width > height {
            self.out.put(&[90], op::ROTATE);
        } else {
            self.out.put(&[0, height * 35 + height * 278 / 1000], op::TRANSLATE);
        }
        self.out.op(op::CONCATT);
        self.out.ratio(1, 1);
        self.out.ratio(-1, 1);
        self.out.op(op::SCALE2);
        self.out.op(op::CONCATT);
        self.out.put(&[25, 0], op::SETCORRECTTOLERANCE);
        self.set = Set::default();
        self.width = None;
        self.at = None;
    }

    pub fn end_page(&mut self) {
        self.show();
        self.out.op(op::RBRACE);
        self.fonts.truncate(self.shared);
    }

    /// The next text goes here.
    pub fn place(&mut self, x: i32, y: i32) {
        self.show();
        self.at = Some((x, y));
    }

    /// Whether what follows prints above the rest of the page.
    pub fn above(&mut self, above: bool) {
        self.show();
        self.out.put(&[above.into(), variable::PRIORITY], op::ISET);
    }

    fn figure(&mut self) {
        self.show();
        self.go();
    }

    /// How dark areas are, from white to black.
    pub fn gray(&mut self, (above, below): (i32, i32)) {
        self.figure();
        self.out.ratio(above, below);
        self.out.op(op::SETGRAY);
    }

    /// How dark a shape of an illustration is. The place of a text that has
    /// nothing in it comes after it.
    pub fn shade(&mut self, (above, below): (i32, i32)) {
        self.show();
        self.out.ratio(above, below);
        self.out.op(op::SETGRAY);
    }

    /// Areas are filled with black dots that repeat, and what is under them
    /// shows between.
    pub fn dots(&mut self, dots: Dots) {
        self.pattern(dots, Between::Clear);
    }

    /// Areas are made white by a pattern without a dot.
    pub fn white(&mut self) {
        self.pattern([0; 16], Between::White);
    }

    fn pattern(&mut self, dots: Dots, between: Between) {
        const KEPT: i32 = 49;
        const PIXELS: i32 = 16;
        self.figure();
        if self.set.dots == Some((dots, between)) {
            self.out.put(&[KEPT], op::FGET);
            self.out.put(&[variable::COLOR], op::ISET);
            return;
        }
        for n in [PIXELS, PIXELS, 1, 1, 1] {
            self.out.number(n);
        }
        self.out.ratio(1, PIXELS);
        self.out.op(op::SCALE);
        self.out.put(&[-90], op::ROTATE);
        self.out.op(op::CONCAT);
        self.out.put(&[0, 1], op::TRANSLATE);
        self.out.op(op::CONCAT);
        self.out.pixels(PIXELS as u16, dots.iter().flat_map(|row| [row.to_be_bytes(), [0; 2]].concat()));
        self.out.op(op::MAKEPIXELARRAY);
        self.out.ratio(-4064, 30);
        self.out.ratio(4064, 30);
        self.out.op(op::SCALE2);
        self.out.put(&[variable::TRANSFORMATION], op::IGET);
        self.out.op(op::CONCAT);
        self.out.put(&[between as i32], op::MAKESAMPLEDBLACK);
        self.out.op(op::DUP);
        self.out.put(&[variable::COLOR], op::ISET);
        self.out.put(&[KEPT], op::FSET);
        self.set.dots = Some((dots, between));
    }

    /// Fills the area between two corners.
    pub fn rectangle(&mut self, (left, top): (i32, i32), (right, bottom): (i32, i32)) {
        self.figure();
        self.out.put(&[right, bottom, left - right, top - bottom], op::MASKRECTANGLE);
    }

    /// Fills an area by its corner and size.
    pub fn area_of(&mut self, (x, y): (i32, i32), (width, height): (i32, i32)) {
        self.figure();
        self.out.put(&[x, y, width, height], op::MASKRECTANGLE);
    }

    pub fn width(&mut self, width: i32) {
        self.show();
        self.out.put(&[width, variable::STROKE_WIDTH], op::ISET);
    }

    pub fn ends(&mut self, ends: Ends) {
        self.show();
        self.out.put(&[ends as i32, variable::STROKE_END], op::ISET);
    }

    /// What lies beyond this area is not printed. The rest is.
    pub fn window(&mut self, area: [i32; 4]) {
        self.out.put(&area, op::CLIPRECTANGLE);
        self.out.put(&[1, variable::STROKE_JOINT], op::ISET);
        self.above(true);
    }

    pub fn move_to(&mut self, (x, y): (i32, i32)) {
        self.figure();
        self.out.put(&[x, y], op::MOVETO);
    }

    pub fn line_to(&mut self, (x, y): (i32, i32)) {
        self.out.put(&[x, y], op::LINETO);
    }

    /// A conic section by its control point, its end and its sharpness.
    pub fn conic_to(&mut self, points: [i32; 4], (above, below): (i32, i32)) {
        points.iter().for_each(|&n| self.out.number(n));
        self.out.ratio(above, below);
        self.out.op(op::CONICTO);
    }

    pub fn curve_to(&mut self, points: [i32; 6]) {
        self.out.put(&points, op::CURVETO);
    }

    /// Draws the line since `move_to`, which ends where it begins.
    pub fn stroke_closed(&mut self) {
        self.out.op(op::MASKSTROKECLOSED);
    }

    /// Draws the line since `move_to` in dashes, given with their gaps in
    /// parts of a mica.
    pub fn stroke_dashed(&mut self, dashes: &[i32], parts: i32) {
        dashes.iter().for_each(|&len| self.out.ratio(len, parts));
        self.out.put(&[dashes.len() as i32], op::MAKEVEC);
        self.out.put(&[0, 0], op::MASKDASHEDSTROKE);
    }

    /// Draws the line since `move_to`.
    pub fn stroke(&mut self) {
        self.out.op(op::MASKSTROKE);
    }

    /// Makes the lines since the first `move_to` one outline.
    pub fn outline(&mut self, parts: i32) {
        self.out.put(&[parts], op::MAKEOUTLINE);
    }

    pub fn fill(&mut self) {
        self.out.op(op::MASKFILL);
    }

    /// Puts out a second of what was made last.
    pub fn twice(&mut self) {
        self.out.put(&[1], op::COPY);
    }

    /// What is done here changes nothing after it.
    pub fn aside(&mut self, inside: impl FnOnce(&mut Press)) {
        self.figure();
        self.out.op(op::DOSAVESIMPLEBODY);
        self.out.op(op::LBRACE);
        let fonts = self.fonts.len();
        let (font, width) = (self.set.font, self.width);
        inside(self);
        self.show();
        self.at = None;
        self.fonts.truncate(fonts);
        self.out.op(op::RBRACE);
        self.set = Set { font, ..Set::default() };
        self.width = width;
    }

    /// Makes one unit a 300th of an inch.
    pub fn fine(&mut self) {
        self.out.ratio(2540, 300);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
    }

    pub fn shift(&mut self, (x, y): (i32, i32)) {
        self.out.put(&[x, y], op::TRANSLATE);
        self.out.op(op::CONCATT);
    }

    /// Does something with the shapes made last in all four quarters.
    pub fn quarters(&mut self, shapes: i32, done: impl Fn(&mut Press)) {
        self.in_quarters(shapes, false, done);
    }

    /// Fills the outline made last in all four quarters, and keeps it to be
    /// filled again with these dots, which were set before the color was.
    pub fn ground(&mut self, dots: Dots) {
        self.in_quarters(1, true, Press::fill);
        self.set.dots = Some((dots, Between::Clear));
        self.dots(dots);
    }

    fn in_quarters(&mut self, shapes: i32, keep: bool, done: impl Fn(&mut Press)) {
        let done = |press: &mut Press| (0..shapes).for_each(|_| done(press));
        self.aside(|press| {
            for mirror in [[1, -1], [-1, 1], [1, -1]] {
                press.out.put(&[shapes], op::COPY);
                done(press);
                press.out.put(&mirror, op::SCALE2);
                press.out.op(op::CONCATT);
            }
            if keep {
                press.out.put(&[shapes], op::COPY);
            }
            done(press);
        });
    }

    fn go(&mut self) {
        if let Some((x, y)) = self.at.take() {
            self.out.put(&[x, y], op::SETXY);
        }
    }

    /// Characters of this look come next, raised this much above the line.
    pub fn look(&mut self, face: Face, raised: i32) {
        let number = self.font(face);
        if self.set.font != Some((number, face.size)) {
            self.show();
            if face.is_sized() {
                self.out.put(&[number as i32], op::SETFONT);
            } else {
                self.out.put(&[number as i32], op::FGET);
                self.scale(face.size);
                self.out.put(&[variable::FONT], op::ISET);
            }
            self.set.font = Some((number, face.size));
        }
        if self.raised != raised {
            self.show();
            self.raised = raised;
        }
    }

    /// Sets how wide what is corrected gets.
    pub fn measure(&mut self, width: i32) {
        if self.width != Some(width) {
            self.out.put(&[width, 0], op::SETCORRECTMEASURE);
            self.width = Some(width);
        }
    }

    /// What `line` puts out is made as wide as it should be.
    pub fn correct(&mut self, correct: Correct, line: impl FnOnce(&mut Press)) {
        self.measure(correct.width);
        self.correct = Some(correct);
        line(self);
        self.show();
        if self.correct.take().is_none() {
            self.set = self.outer;
            self.fonts.truncate(self.set.fonts);
            self.out.op(op::RBRACE);
        }
    }

    /// Before anything is put out.
    fn begin(&mut self) {
        self.go();
        if let Some(Correct { spaces, .. }) = self.correct.take() {
            self.outer = Set { fonts: self.fonts.len(), ..self.set };
            self.out.op(op::CORRECT);
            self.out.op(op::LBRACE);
            if let Some((above, below)) = spaces {
                self.out.ratio(above, below);
                self.out.put(&[variable::AMPLIFY_SPACE], op::ISET);
            }
        }
    }

    /// Gives the spaces that follow their own width again.
    pub fn unstretched(&mut self) {
        self.show();
        self.out.put(&[1, variable::AMPLIFY_SPACE], op::ISET);
    }

    pub fn character(&mut self, code: u16) {
        /// Changes the character set.
        const SELECT: u8 = 0xFF;
        if self.text.is_empty() {
            self.begin();
            self.lower(-self.raised);
        }
        let [set, code] = code.to_be_bytes();
        if set != self.character_set {
            self.text.extend([SELECT, set]);
            self.character_set = set;
        }
        self.text.push(code);
    }

    /// Puts out the characters so far.
    pub fn show(&mut self) {
        if !self.text.is_empty() {
            self.out.string(&std::mem::take(&mut self.text));
            self.out.op(op::SHOW);
            self.character_set = 0;
            self.lower(self.raised);
        }
    }

    /// Tells whoever prints the document that something is missing.
    pub fn warn(&mut self, message: &str) {
        /// An error of this class is a warning about the master.
        const WARNING: i32 = 10;
        self.show();
        self.out.string(message.as_bytes());
        self.out.put(&[WARNING], op::ERROR);
    }

    fn lower(&mut self, by: i32) {
        if by != 0 {
            self.out.put(&[by], op::SETYREL);
        }
    }

    /// Before what is to be underlined or struck out.
    pub fn begin_rule(&mut self) {
        self.show();
        self.go();
        self.out.op(op::STARTUNDERLINE);
    }

    /// Draws the lines under and through the text since `begin_rule`.
    pub fn end_rule(&mut self, size: u8, underline: Underline, strikeout: bool) {
        self.show();
        self.go();
        let size = i32::from(size);
        let second = if size < 10 { -14 } else { -13 };
        let lines: &[i32] = match underline {
            Underline::None => &[],
            Underline::Single => &[-8],
            Underline::Double => &[-8, second],
        };
        for line in lines.iter().chain(strikeout.then_some(&10)) {
            self.out.put(&[line * size, 3 * size], op::MASKUNDERLINE);
        }
    }
}
