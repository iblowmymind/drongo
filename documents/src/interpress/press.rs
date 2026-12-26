//! What a page being written has set so far, so that nothing is set twice.
use super::super::layout::{Marked, Placed};
use super::super::screen_font::Face;
use super::super::imager::Shade;
use super::super::stroke::{BLACK, WHITE};
use super::super::text::{Tone, Underline, WHOLE};
use super::master::{op, variable, Master};
use super::{printed, typeface, Colors, Printing};

/// The styles after these do not have their fonts made before the first page.
const MOST_STYLES: usize = 37;

/// Where the operator that makes colors is kept.
const MODEL: i32 = 47;
/// Where the color under text is kept.
const MARKER: i32 = 46;
/// Where the two colors of a pattern are kept.
const MAP: i32 = 48;

/// How a font is asked for. Every size of Classic and Modern is a font of
/// its own; others are made as large as they are needed.
fn alike(a: Face, b: Face) -> bool {
    a.typeface() == b.typeface() && (!a.is_sized() || a.size == b.size)
}

/// What the braces around a line keep.
#[derive(Clone, Copy)]
pub(super) struct Set {
    /// A font by its number and size.
    font: Option<(usize, u8)>,
    /// How many fonts there are.
    fonts: usize,
    /// The pattern kept to be used again.
    pub tile: Option<Tile>,
    /// The color, unless it is a pattern. It is only known with colors.
    color: Option<Tone>,
}

impl Set {
    /// What a page begins with.
    const NONE: Set = Set { font: None, fonts: 0, tile: None, color: Some([0; 3]) };
}

/// A pattern of black pixels, 16 by 16.
pub(super) type Dots = [u16; 16];

/// What is between the black dots of a pattern, or what it has instead of white
/// and black.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Between {
    White,
    Clear,
    Colors([Tone; 2]),
}

/// A pattern to paint with.
pub(super) type Tile = (Dots, Between);

/// How the lines drawn next end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Ends {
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
    /// The color of the text, by its number.
    tint: u16,
    /// The color put under text last, which is kept to be used again.
    under: Option<u16>,
    /// How much wider the spaces of the line begun are, before it has text.
    spaces: Option<(i32, i32)>,
    /// The character set the text is in.
    character_set: u8,
    /// The document's table of colors, and which of them print.
    tones: Vec<Tone>,
    colors: Colors,
}

/// Begins a master, up to what its preamble makes.
pub(super) fn begun(Printing { name, sender, .. }: Printing<'_>) -> Master {
    let mut out = Master::new();
    out.op(op::LBRACE);
    out.identifier("docName");
    out.string(name);
    out.identifier("standard");
    out.identifier("jobAttributes");
    out.put(&[2], op::MAKEVEC);
    out.identifier("jobName");
    out.string(name);
    out.identifier("jobSender");
    out.string(sender);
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
    out
}

/// Keeps the operator that colors are made with under a number.
pub(super) fn model(out: &mut Master, number: i32) {
    // How far each part goes from none to all.
    for n in [WHOLE, 0, 0, WHOLE, 0, 0] {
        out.number(n);
    }
    out.put(&[6], op::MAKEVEC);
    out.name(&["Xerox", "YESLinear"]);
    out.op(op::FINDCOLORMODELOPERATOR);
    out.op(op::DO);
    out.put(&[number], op::FSET);
}

impl Press {
    /// Begins a master with the fonts of its text.
    pub fn new(printing: Printing<'_>, tones: Vec<Tone>, fonts: impl Iterator<Item = Face>) -> Press {
        let colors = printing.colors;
        let out = begun(printing);
        let mut press = Press { out, fonts: Vec::new(), shared: 0, set: Set::NONE, outer: Set::NONE, at: None, correct: None, width: None, raised: 0, text: Vec::new(), tint: BLACK, under: None, spaces: None, character_set: 0, tones, colors };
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
        if colors == Colors::All {
            press.model();
        }
        press.out.op(op::RBRACE);
        press
    }

    /// Makes the operator that colors are made with, and black by it.
    fn model(&mut self) {
        for n in [0, 0, 0] {
            self.out.number(n);
        }
        self.out.put(&[3], op::MAKEVEC);
        model(&mut self.out, MODEL);
        self.out.put(&[MODEL], op::FGET);
        self.out.op(op::DO);
        self.out.put(&[variable::COLOR], op::ISET);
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
        self.set = Set::NONE;
        self.under = None;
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

    /// How dark a color is where there is only black: a ratio.
    pub fn darkness(&self, number: u16) -> (i32, i32) {
        match self.tones.get(usize::from(number)) {
            Some([WHOLE, ..]) => (0, 1),
            Some([light, ..]) => (WHOLE - light, WHOLE),
            None => (1, 1),
        }
    }

    /// Areas get a color of the document's table.
    pub fn paint(&mut self, number: u16) {
        self.figure();
        self.color(number);
    }

    pub fn has_colors(&self) -> bool {
        self.colors == Colors::All
    }

    /// Lines and text get a color, which without colors is always black.
    pub fn ink(&mut self, number: u16) {
        if self.has_colors() {
            self.show();
            self.color(number);
        }
    }

    /// After an area. Without colors, everything is black again.
    pub fn black(&mut self) {
        self.figure();
        if self.colors == Colors::Black {
            self.gray((1, 1));
        }
    }

    /// Black is set even where everything is black.
    pub fn blacken(&mut self) {
        self.gray((1, 1));
        self.set.color = Some(self.tone_of(BLACK));
    }

    fn color(&mut self, number: u16) {
        if self.has_colors() {
            let tone = self.tone_of(number);
            if self.set.color.replace(tone) == Some(tone) {
                return;
            }
            if number != WHITE && number != BLACK {
                self.made(&tone);
                return self.out.put(&[variable::COLOR], op::ISET);
            }
        }
        let (above, below) = if self.has_colors() { (i32::from(number), 1) } else { self.darkness(number) };
        self.out.ratio(above, below);
        self.out.op(op::SETGRAY);
    }

    /// The colors a pattern of these two numbers has where not all is black.
    pub fn colored(&self, numbers: [u16; 2]) -> Option<Between> {
        self.has_colors().then(|| Between::Colors(numbers.map(|number| self.tone_of(number))))
    }

    /// An unknown one is black.
    fn tone_of(&self, number: u16) -> Tone {
        self.tones.get(usize::from(number)).or(self.tones.get(1)).copied().unwrap_or([0; 3])
    }

    /// The color of a number for what an illustration holds.
    pub fn shade_of(&self, number: u16) -> Shade {
        let [light, hue @ ..] = self.tone_of(number).map(|part| part as f32 / WHOLE as f32);
        Shade { dark: 1.0 - light, hue }
    }

    /// Makes a color.
    fn made(&mut self, tone: &Tone) {
        tone.iter().for_each(|&part| self.out.number(part));
        self.out.put(&[3], op::MAKEVEC);
        self.out.put(&[MODEL], op::FGET);
        self.out.op(op::DO);
    }

    /// How dark areas are, from white to black.
    pub fn gray(&mut self, (above, below): (i32, i32)) {
        self.figure();
        self.set.color = None;
        self.out.ratio(above, below);
        self.out.op(op::SETGRAY);
    }

    /// How dark a shape of an illustration is. The place of a text that has
    /// nothing in it comes after it.
    pub fn shade(&mut self, (above, below): (i32, i32)) {
        self.show();
        self.set.color = None;
        self.out.ratio(above, below);
        self.out.op(op::SETGRAY);
    }

    /// What an illustration has gets a color of its own. GVWin sets it even
    /// before a text that is still to be shown, whose color then stays. Only
    /// raised and lowered text is never left waiting.
    pub fn tone(&mut self, tone: Tone) {
        if self.raised != 0 {
            self.show();
        }
        if self.set.color.replace(tone) != Some(tone) {
            self.made(&tone);
            self.out.put(&[variable::COLOR], op::ISET);
        }
        self.show();
    }

    /// Areas are filled with black dots that repeat, and what is under them
    /// shows between.
    pub fn dots(&mut self, dots: Dots) {
        self.pattern((dots, Between::Clear));
    }

    /// Areas are made white by a pattern without a dot.
    pub fn white(&mut self) {
        self.pattern(([0; 16], Between::White));
    }

    pub fn pattern(&mut self, tile @ (dots, between): Tile) {
        const KEPT: i32 = 49;
        const PIXELS: i32 = 16;
        self.figure();
        self.set.color = None;
        if self.set.tile == Some(tile) {
            self.out.put(&[KEPT], op::FGET);
            self.out.put(&[variable::COLOR], op::ISET);
            return;
        }
        if let Between::Colors(tones) = between {
            for tone in tones {
                self.made(&tone);
            }
            self.out.put(&[2], op::MAKEVEC);
            self.out.name(&["Xerox", "Map"]);
            self.out.op(op::FINDCOLORMODELOPERATOR);
            self.out.op(op::DO);
            self.out.put(&[MAP], op::FSET);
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
        self.out.pixels(1, PIXELS as u16, dots.iter().flat_map(|row| [row.to_be_bytes(), [0; 2]].concat()));
        self.out.op(op::MAKEPIXELARRAY);
        self.out.ratio(-4064, 30);
        self.out.ratio(4064, 30);
        self.out.op(op::SCALE2);
        self.out.put(&[variable::TRANSFORMATION], op::IGET);
        self.out.op(op::CONCAT);
        match between {
            Between::White => self.out.put(&[0], op::MAKESAMPLEDBLACK),
            Between::Clear => self.out.put(&[1], op::MAKESAMPLEDBLACK),
            Between::Colors(_) => {
                self.out.put(&[MAP], op::FGET);
                self.out.op(op::MAKESAMPLEDCOLOR);
            }
        }
        self.out.op(op::DUP);
        self.out.put(&[variable::COLOR], op::ISET);
        self.out.put(&[KEPT], op::FSET);
        self.set.tile = Some(tile);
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
        let (Set { font, color, .. }, width) = (self.set, self.width);
        inside(self);
        self.show();
        self.at = None;
        self.fonts.truncate(fonts);
        self.out.op(op::RBRACE);
        self.set = Set { font, color, ..Set::NONE };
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
    pub fn ground(&mut self, tile: Tile) {
        self.in_quarters(1, true, Press::fill);
        self.set.tile = Some(tile);
        self.pattern(tile);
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

    /// The text that comes next has this color.
    pub fn tint(&mut self, number: u16) {
        if self.has_colors() && self.tint != number {
            self.show();
            self.tint = number;
        }
    }

    /// Puts a color under text, in lines this many points high. The text itself
    /// is what says how long it is.
    pub fn highlight(&mut self, number: u16, height: i32, text: impl FnOnce(&mut Press)) {
        self.show();
        self.open();
        // It is as wide as it would be if the line did not stretch.
        let (set, tint, raised, spaces) = (self.set, self.tint, std::mem::take(&mut self.raised), self.spaces.take());
        self.out.op(op::MAKESIMPLECO);
        self.out.op(op::LBRACE);
        let fresh = self.marker(number);
        (self.tint, self.set.color) = (number, Some(self.tone_of(number)));
        self.out.op(op::STARTUNDERLINE);
        text(self);
        self.show();
        self.band(height);
        if fresh {
            self.out.put(&[variable::COLOR], op::IGET);
        }
        self.out.op(op::RBRACE);
        self.out.op(op::DOSAVEALL);
        if fresh {
            self.out.put(&[MARKER], op::FSET);
        }
        (self.set, self.tint, self.raised, self.spaces) = (set, tint, raised, spaces);
    }

    /// Puts a color under a tab that ends here.
    pub fn highlight_to(&mut self, number: u16, height: i32, (x, y): (i32, i32)) {
        self.show();
        self.go();
        self.out.put(&[variable::COLOR], op::IGET);
        self.out.op(op::GETCP);
        let fresh = self.marker(number);
        self.out.op(op::STARTUNDERLINE);
        self.out.put(&[x, y], op::SETXY);
        self.band(height);
        if fresh {
            self.out.put(&[variable::COLOR], op::IGET);
            self.out.put(&[MARKER], op::FSET);
        }
        self.out.op(op::SETXY);
        self.out.put(&[variable::COLOR], op::ISET);
    }

    /// Sets the color to put under text. Whether it is to be kept, which it is
    /// not when it is the one kept already.
    fn marker(&mut self, number: u16) -> bool {
        let fresh = self.under.replace(number) != Some(number);
        if fresh {
            self.ink(number);
        } else {
            self.out.put(&[MARKER], op::FGET);
            self.out.put(&[variable::COLOR], op::ISET);
        }
        fresh
    }

    /// Draws a line as high as this many points, a quarter of it below.
    fn band(&mut self, height: i32) {
        let micas = |points: i32| points * 35_277 / 1000;
        self.out.put(&[-micas(height / 4), micas(height)], op::MASKUNDERLINE);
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
        let under = self.under;
        line(self);
        self.show();
        self.spaces = None;
        if self.correct.take().is_none() {
            self.set = self.outer;
            self.under = under;
            self.fonts.truncate(self.set.fonts);
            self.out.op(op::RBRACE);
        } else {
            // After a line without anything the color under text is made again.
            self.under = None;
        }
    }

    /// Before anything is put out.
    fn begin(&mut self) {
        self.open();
        if let Some((above, below)) = self.spaces.take() {
            self.out.ratio(above, below);
            self.out.put(&[variable::AMPLIFY_SPACE], op::ISET);
        }
    }

    /// Goes to where the line is, and begins it if it is one to be corrected.
    fn open(&mut self) {
        self.go();
        if let Some(Correct { spaces, .. }) = self.correct.take() {
            self.outer = Set { fonts: self.fonts.len(), ..self.set };
            self.out.op(op::CORRECT);
            self.out.op(op::LBRACE);
            self.spaces = spaces;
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
        }
        let [set, code] = code.to_be_bytes();
        if set != self.character_set {
            self.text.extend([SELECT, set]);
            self.character_set = set;
        }
        self.text.push(code);
    }

    /// A character of a line, with its accents.
    pub fn placed(&mut self, c: &Placed<'_>) {
        let code = printed(c.code);
        match &c.mark {
            Marked::None => self.character(code),
            Marked::Over { to, on } => {
                if *to != 0 || self.raised != 0 {
                    self.show();
                }
                if self.text.is_empty() {
                    self.begin();
                }
                self.lower(-self.raised);
                for (x, code) in [(*to, Some(code)), (-c.glyph.map_or(0, |g| g.mica), None), (*on, None)] {
                    if x != 0 {
                        self.out.put(&[x, 0], op::SETXYREL);
                    }
                    if let Some(code) = code {
                        self.character(code);
                        self.string();
                    }
                }
                self.lower(self.raised);
            }
            Marked::Under { accents, .. } if accents.is_empty() && self.raised == 0 => self.character(code),
            Marked::Under { moved, accents } => {
                if self.raised != 0 || moved[1] != 0 {
                    self.show();
                }
                if self.text.is_empty() {
                    self.begin();
                }
                self.lower(-self.raised);
                self.go_on(moved[1], 0);
                self.character(code);
                let (mut x, mut y) = (moved[1] + c.glyph.map_or(0, |g| g.mica), 0);
                for accent in accents {
                    self.string();
                    self.go_on(accent.across[1] - x, accent.down[1] - y);
                    self.character(printed(accent.code));
                    (x, y) = (accent.across[1] + accent.glyph.mica, accent.down[1]);
                }
                let end = (c.paper - c.from - x, -y);
                if end != (0, 0) || self.raised != 0 {
                    self.string();
                }
                self.go_on(end.0, end.1);
                self.lower(self.raised);
            }
        }
    }

    fn go_on(&mut self, x: i32, y: i32) {
        match (x, y) {
            (0, 0) => {}
            (x, 0) => self.out.put(&[x], op::SETXREL),
            (x, y) => self.out.put(&[x, y], op::SETXYREL),
        }
    }

    /// Puts out the characters so far.
    pub fn show(&mut self) {
        if !self.text.is_empty() {
            self.lower(-self.raised);
            self.string();
            self.lower(self.raised);
        }
    }

    fn string(&mut self) {
        if self.has_colors() {
            self.color(self.tint);
        }
        self.out.string(&std::mem::take(&mut self.text));
        self.out.op(op::SHOW);
        self.character_set = 0;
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
        if underline != Underline::None || strikeout {
            self.go();
        }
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
