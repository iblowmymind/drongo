//! What a page being written has set so far, so that nothing is set twice.
use super::super::beside::Edition;
use super::super::layout::{FAST_HYPHEN, Marked, Placed, SOFT_HYPHEN};
use super::super::screen_font::Face;
use super::super::imager::Shade;
use super::super::palette;
use super::super::stroke::{BLACK, WHITE};
use super::super::text::{Tone, Underline, WHOLE};
use super::figure::Grid;
use super::flat::{Flat, Part, Place, Step, Window};
use super::master::{op, variable, Master, NEWEST};
use super::{printed, typeface, Colors, Printing};

/// The styles after these do not have their fonts made before the first page.
const MOST_STYLES: usize = 37;

/// Where the operator that makes colors is kept.
const MODEL: i32 = 47;
/// Where the color under text is kept.
const MARKER: i32 = 46;
/// Where the colors of a pattern or a picture are kept.
pub const MAP: i32 = 48;

/// What the braces around a line keep.
#[derive(Clone, Copy)]
pub(super) struct Set {
    /// A font by its number and size.
    font: Option<Lettering>,
    /// Whether it has lines under and through it. Only Star looks at it.
    rules: [bool; 2],
    /// How many fonts there are.
    fonts: usize,
    /// The pattern kept to be used again.
    pub tile: Option<Tile>,
    /// The color, unless it is a pattern. It is only known with colors.
    color: Option<Tone>,
    /// How much wider the spaces are.
    spaces: (i32, i32),
    /// How wide lines are. Only GlobalView for X looks at it.
    stroke: Option<f32>,
    /// How they end. Only GlobalView for X looks at it.
    pub ends: Option<Ends>,
    /// How they are joined, as Interpress counts it. Only GlobalView for X looks at it.
    joint: Option<i32>,
    /// What everything is painted with, once known. Only GlobalView for X looks at it.
    paint: Option<Kept>,
}

impl Set {
    /// What a page begins with.
    const NONE: Set = Set { font: None, rules: [false; 2], fonts: 0, tile: None, color: Some([0; 3]), spaces: (1, 1), stroke: None, ends: None, joint: Some(0), paint: Some(Kept::Gray(1.0)) };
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

/// The lines under and through text: its font, and which they are.
type Ruling = (Face, Underline, bool);

/// A font and the language of what is written with it.
type Lettering = (Face, u16);

/// What is kept to be used again.
#[derive(Clone, Copy, PartialEq)]
enum Kept {
    Font(Lettering),
    /// A color without a pattern, which has no number.
    Gray(f32),
    /// The operator that colors are made with, on GlobalView for X.
    Model,
    /// A color of a drawing, which GlobalView for X makes only once.
    Color(Tone),
    /// The operator for a pattern of two colors.
    Map([Tone; 2]),
    /// Only GlobalView for X keeps patterns among the fonts: first their dots,
    /// then with what is between them.
    /// Each is made again for every pattern of textures it is part of.
    Dots(Dots, u32),
    Tile(Tile, u32),
}

/// Which program's way of writing a master is followed.
pub(super) enum Writer {
    Windows(Edition),
    /// ViewPoint 2.0, which GVWin's comes from.
    ViewPoint,
    /// Star 5, which ViewPoint comes from.
    Star,
    /// GlobalView for X, with the path that is being made.
    X(Flat),
}

pub(super) struct Press {
    pub out: Master,
    writer: Writer,
    /// The fonts made, by their numbers. What is made in braces is lost
    /// after them.
    fonts: Vec<Kept>,
    /// How many of them all pages have.
    shared: Vec<Kept>,
    /// Their numbers, the one last used at the end.
    used: Vec<usize>,
    pub(super) set: Set,
    /// What was set before the braces.
    outer: Set,
    /// Where the next thing goes, once there is one.
    at: Option<(i32, i32)>,
    /// The line that is begun when it has something in it.
    correct: Option<Correct>,
    /// The width set last.
    width: Option<i32>,
    /// The font of the next text on GlobalView for X, which sets it only then.
    face: Option<Lettering>,
    /// The lines under and through the text on GlobalView for X.
    ruling: Option<Ruling>,
    /// Micas the text is above its line.
    raised: i32,
    /// How many of them GlobalView for X has gone already.
    lifted: i32,
    /// If a run of Star's text begins, which goes up from the line anew.
    run: bool,
    /// How far text behind a tab of Star's is to be raised again.
    again: i32,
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
    /// Where places of figures are counted from.
    from: (i32, i32),
}

/// Begins a master, up to what its preamble makes.
pub(super) fn begun(Printing { name, sender, .. }: Printing<'_>) -> Master {
    let mut out = Master::new(NEWEST);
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

/// Begins one that says nothing of itself.
fn bare(version: &str) -> Master {
    let mut out = Master::new(version);
    out.op(op::BEGIN);
    out.op(op::LBRACE);
    out
}

/// Makes the operator that colors are made with.
pub(super) fn model(out: &mut Master) {
    // How far each part goes from none to all.
    for n in [WHOLE, 0, 0, WHOLE, 0, 0] {
        out.number(n);
    }
    out.put(&[6], op::MAKEVEC);
    out.name(&["Xerox", "YESLinear"]);
    out.op(op::FINDCOLORMODELOPERATOR);
    out.op(op::DO);
}

impl Press {
    /// Begins a master with the fonts of its text.
    pub fn new(writer: Writer, printing: Printing<'_>, tones: Vec<Tone>, fonts: impl Iterator<Item = Lettering>) -> Press {
        let colors = printing.colors;
        let out = match writer {
            Writer::Windows(Edition::Xws) | Writer::X(_) => bare(NEWEST),
            Writer::Windows(_) => begun(printing),
            Writer::ViewPoint => bare("2.2"),
            Writer::Star => bare("1.0"),
        };
        let mut press = Press { out, writer, fonts: Vec::new(), shared: Vec::new(), used: Vec::new(), set: Set::NONE, outer: Set::NONE, at: None, correct: None, width: None, face: None, ruling: None, raised: 0, lifted: 0, run: false, again: 0, text: Vec::new(), tint: BLACK, under: None, spaces: None, character_set: 0, tones, colors, from: (0, 0) };
        let mut styles = 0;
        for face in fonts.take(MOST_STYLES) {
            press.font(face);
            styles += 1;
        }
        // The numbers of fonts made later begin after those of the styles.
        if let (Writer::Windows(_) | Writer::ViewPoint, Some(&first)) = (&press.writer, press.fonts.first()) {
            press.fonts.resize(styles, first);
        }
        if colors == Colors::All {
            press.model();
        }
        press.shared.clone_from(&press.fonts);
        press.out.op(op::RBRACE);
        press
    }

    /// Makes the operator that colors are made with, and black by it unless on
    /// GlobalView for X.
    fn model(&mut self) {
        if self.is_x() {
            model(&mut self.out);
            self.keep(Kept::Model);
            return;
        }
        for n in [0, 0, 0] {
            self.out.number(n);
        }
        self.out.put(&[3], op::MAKEVEC);
        model(&mut self.out);
        self.out.put(&[MODEL], op::FSET);
        self.out.put(&[MODEL], op::FGET);
        self.out.op(op::DO);
        self.out.put(&[variable::COLOR], op::ISET);
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.op(op::END);
        self.out.finish()
    }

    /// Whether every size of a font is one of its own, as of Classic and Modern
    /// or on GlobalView for X. Others are made as large as they are needed.
    fn is_sized(&self, face: Face) -> bool {
        self.is_x() || face.is_sized()
    }

    fn alike(&self, (a, spoken): Lettering, (b, other): Lettering) -> bool {
        a.typeface() == b.typeface() && (!self.is_sized(a) || a.size == b.size) && (!self.is_x() || !a.is_classic() || spoken == other)
    }

    /// The number of a font, which is made if it is new.
    pub fn font(&mut self, font @ (face, _): Lettering) -> usize {
        if let Some(known) = self.fonts.iter().position(|kept| matches!(kept, Kept::Font(known) if self.alike(*known, font))) {
            return known;
        }
        self.show();
        let (library, typeface) = typeface::name(face);
        self.out.name(&[if self.is_viewpoint() { "XEROX" } else { "Xerox" }, library, &typeface]);
        self.out.op(op::FINDFONT);
        if self.is_sized(face) {
            self.scale(face.size);
        }
        self.keep(Kept::Font(font))
    }

    fn scale(&mut self, size: u8) {
        const MICAS: i32 = 635;
        const POINTS: i32 = 18;
        let size = i32::from(size) * MICAS;
        match self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => {
                self.out.ratio(size, POINTS);
                self.out.ratio(-size, POINTS);
            }
            Writer::X(_) => [1, -1].into_iter().for_each(|way| self.out.number(way * (size / POINTS))),
        }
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
        if width > height || self.is_star() && width == height {
            self.out.put(&[90], op::ROTATE);
        } else {
            self.out.put(&[0, height * 35 + height * 278 / 1000], op::TRANSLATE);
        }
        self.out.op(op::CONCATT);
        self.out.ratio(1, 1);
        self.out.ratio(-1, 1);
        self.out.op(op::SCALE2);
        self.out.op(op::CONCATT);
        match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => self.out.put(&[25, 0], op::SETCORRECTTOLERANCE),
            Writer::X(flat) => *flat = Flat::default(),
        }
        self.set = Set::NONE;
        self.under = None;
        self.width = None;
        self.at = None;
    }

    pub fn end_page(&mut self) {
        self.show();
        self.out.op(op::RBRACE);
        self.fonts.clone_from(&self.shared);
        self.used = (0..self.shared.len()).collect();
    }

    /// The next text goes here.
    pub fn place(&mut self, x: i32, y: i32) {
        self.show();
        if self.is_x() && self.raised != 0 {
            self.rise();
        }
        self.lifted = if self.is_x() { self.raised } else { 0 };
        self.at = Some((x, y - self.lifted));
    }

    /// A line of text begins here.
    pub fn line_at(&mut self, x: i32, y: i32) {
        self.show();
        if self.is_x() {
            self.raised = 0;
        }
        self.place(x, y);
    }

    /// Whether what follows prints above the rest of the page.
    pub fn above(&mut self, above: bool) {
        self.show();
        self.out.put(&[above.into(), variable::PRIORITY], op::ISET);
    }

    /// Whether every dash and every part of a curve is a line of its own.
    pub fn draws_apart(&self) -> bool {
        matches!(self.writer, Writer::Windows(Edition::Xws) | Writer::ViewPoint | Writer::Star)
    }

    pub fn is_xws(&self) -> bool {
        matches!(self.writer, Writer::Windows(Edition::Xws))
    }

    pub fn is_viewpoint(&self) -> bool {
        matches!(self.writer, Writer::ViewPoint | Writer::Star)
    }

    /// Whether a full line says how wide its spaces are. Older software leaves
    /// that to the printer, which knows how wide the line is.
    fn stretches(&self) -> bool {
        matches!(self.writer, Writer::Windows(Edition::Later) | Writer::X(_))
    }

    /// Micas from the page's edge, for whole points.
    pub fn micas(&self, points: i32) -> i32 {
        if self.is_star() {
            points * 35 + points * 278 / 1000
        } else {
            (i64::from(points) * 35_277 / 1000) as i32
        }
    }

    pub fn is_star(&self) -> bool {
        matches!(self.writer, Writer::Star)
    }

    pub fn is_x(&self) -> bool {
        matches!(self.writer, Writer::X(_))
    }

    /// A number that is no whole one.
    pub fn ratio(&mut self, above: i32, below: i32) {
        match self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => self.out.ratio(above, below),
            Writer::X(_) => self.out.real(above as f32 / below as f32),
        }
    }

    /// How places of figures are counted.
    pub fn grid(&self) -> Grid {
        match self.writer {
            Writer::Windows(_) | Writer::X(_) => Grid::POINTS,
            Writer::ViewPoint | Writer::Star => Grid { from: self.from, ..Grid::LARGER },
        }
    }

    /// ViewPoint counts places in a figure from its corner, and this from the
    /// page's. What is lost of both is lost twice.
    pub fn count_from(&mut self, corner: (i32, i32)) {
        self.from = corner;
    }

    /// Before a color is set. ViewPoint goes to where the next text is only
    /// when something is drawn.
    fn ready(&mut self) {
        self.show();
        if !self.is_viewpoint() {
            self.go();
        }
    }

    fn figure(&mut self) {
        self.show();
        self.go();
    }

    /// How dark a color is where there is only black: a ratio.
    pub fn darkness(&self, number: u16) -> (i32, i32) {
        match self.tones.get(usize::from(number)) {
            Some([WHOLE, ..]) => (0, 1),
            Some([0, ..]) if self.is_viewpoint() => (1, 1),
            Some([light, ..]) => (WHOLE - light, WHOLE),
            None => (1, 1),
        }
    }

    /// Areas get a color of the document's table.
    pub fn paint(&mut self, number: u16) {
        self.ready();
        self.color(number);
    }

    /// The same for a shape that is no rectangle. The place of a text that has
    /// nothing in it comes after it.
    pub fn paint_outline(&mut self, number: u16) {
        self.show();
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
        self.ready();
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
        let share = if self.has_colors() { (i32::from(number), 1) } else { self.darkness(number) };
        self.dark(share);
    }

    fn dark(&mut self, (above, below): (i32, i32)) {
        match self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => {
                self.out.ratio(above, below);
                self.out.op(op::SETGRAY);
            }
            Writer::X(_) => self.darken(above as f32 / below as f32),
        }
    }

    /// Sets how dark everything is on GlobalView for X, from 0 for white.
    pub fn darken(&mut self, gray: f32) {
        self.show();
        self.set.color = None;
        if gray == 1.0 && self.set.paint == Some(Kept::Color([0; 3])) {
            return;
        }
        if self.set.paint.replace(Kept::Gray(gray)) != Some(Kept::Gray(gray)) {
            self.out.real(gray);
            self.out.op(op::SETGRAY);
        }
    }

    /// Sets how wide lines are on GlobalView for X.
    pub fn broad(&mut self, width: f32) {
        self.show();
        if self.set.stroke.replace(width) != Some(width) {
            self.out.real(width);
            self.out.put(&[variable::STROKE_WIDTH], op::ISET);
        }
    }

    /// Sets a color of a drawing on GlobalView for X.
    pub fn kept_tone(&mut self, tone: Tone) {
        self.show();
        self.set.color = None;
        let kept = Kept::Color(tone);
        if self.set.paint.replace(kept) == Some(kept) {
            return;
        }
        let number = self.fonts.iter().position(|&known| known == kept).unwrap_or_else(|| {
            self.made(&tone);
            self.keep(kept)
        });
        self.touch(number);
        self.out.put(&[number as i32], op::FGET);
        self.out.put(&[variable::COLOR], op::ISET);
    }

    /// Sets how the parts of a line are joined on GlobalView for X.
    pub fn joints(&mut self, joint: i32) {
        self.show();
        if self.set.joint.replace(joint) != Some(joint) {
            self.out.put(&[joint, variable::STROKE_JOINT], op::ISET);
        }
    }

    /// Nothing outside of this area is printed.
    pub fn clip(&mut self, area: [f32; 4]) {
        self.show();
        area.iter().for_each(|&v| self.out.real(v));
        self.out.op(op::CLIPRECTANGLE);
    }

    /// Begins a path that keeps its curves.
    pub fn starts(&mut self, at: Place) {
        self.show();
        self.reals(&at, op::MOVETO);
    }

    /// Goes on with it from one place to another, straight.
    pub fn goes(&mut self, from: Place, to: Place) {
        match to {
            [x, y] if from[1] == y => self.reals(&[x], op::LINETOX),
            [x, y] if from[0] == x => self.reals(&[y], op::LINETOY),
            _ => self.reals(&to, op::LINETO),
        }
    }

    pub fn reals(&mut self, numbers: &[f32], op: u16) {
        numbers.iter().for_each(|&v| self.out.real(v));
        self.out.op(op);
    }

    /// Goes on with a path.
    pub fn trace(&mut self, step: Step) {
        if let Writer::X(flat) = &mut self.writer {
            flat.go(step);
        }
    }

    /// Only this area is seen.
    pub fn see(&mut self, area: [f32; 4]) {
        if let Writer::X(flat) = &mut self.writer {
            flat.see(area);
        }
    }

    pub fn seen(&self) -> Window {
        match &self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => Flat::default().window,
            Writer::X(flat) => flat.window,
        }
    }

    /// Fills a rectangle, given by its corner and size, as far as it is seen.
    pub fn block(&mut self, area: [f32; 4]) {
        self.show();
        area.iter().for_each(|&v| self.out.real(v));
        self.out.op(op::MASKRECTANGLE);
    }

    /// The outlines of the path made, as far as they are seen.
    pub fn outlines(&mut self) -> Vec<Part> {
        match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => Vec::new(),
            Writer::X(flat) => flat.outlines(),
        }
    }

    /// Fills what these go around.
    pub fn filled(&mut self, parts: &[Part]) {
        self.show();
        parts.iter().for_each(|part| self.part(part));
        self.outlined(parts.len() as i32);
    }

    /// Fills what the last lines go around.
    pub fn outlined(&mut self, parts: i32) {
        self.out.put(&[parts], op::MAKEOUTLINE);
        self.out.op(op::MASKFILL);
    }

    /// Draws the line made last, in dashes if there are any.
    pub fn strokes(&mut self, dashes: &[f32], closed: bool) {
        /// It measures dashes in other parts of an inch than without colors.
        const LONGER: f32 = 100.0 / 99.0;
        if !dashes.is_empty() {
            dashes.iter().for_each(|&len| self.out.real(len * LONGER));
            self.out.put(&[dashes.len() as i32], op::MAKEVEC);
            self.out.put(&[0, 0], op::MASKDASHEDSTROKE);
        } else if closed {
            self.out.op(op::MASKSTROKECLOSED);
        } else {
            self.out.op(op::MASKSTROKE);
        }
    }

    /// Draws a line of two ends.
    pub fn vector(&mut self, ends: [Place; 2]) {
        self.show();
        ends.iter().flatten().for_each(|&v| self.out.real(v));
        self.out.op(op::MASKVECTOR);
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
        let mut tone = self.tone_of(number);
        if self.is_x() {
            tone = palette::printed_by_x(tone.map(|part| part.clamp(-WHOLE, WHOLE) as i16));
        }
        let [light, hue @ ..] = tone.map(|part| part as f32 / WHOLE as f32);
        Shade { dark: 1.0 - light, hue }
    }

    /// Makes a color.
    pub fn made(&mut self, tone: &Tone) {
        tone.iter().for_each(|&part| self.out.number(part));
        self.out.put(&[3], op::MAKEVEC);
        let number = if self.is_x() {
            let number = self.fonts.iter().position(|&kept| kept == Kept::Model).unwrap_or_else(|| {
                model(&mut self.out);
                self.keep(Kept::Model)
            });
            self.touch(number);
            number as i32
        } else {
            MODEL
        };
        self.out.put(&[number], op::FGET);
        self.out.op(op::DO);
    }

    /// How dark areas are, from white to black.
    pub fn gray(&mut self, share: (i32, i32)) {
        self.ready();
        self.set.color = None;
        self.dark(share);
    }

    /// How dark a shape of an illustration is. The place of a text that has
    /// nothing in it comes after it.
    pub fn shade(&mut self, share: (i32, i32)) {
        self.show();
        self.set.color = None;
        self.dark(share);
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

    /// The same for a shape with these textures on GlobalView for X.
    pub fn textured(&mut self, dots: Dots, textures: u32) {
        self.show();
        self.set.color = None;
        self.x_pattern((dots, Between::Clear), textures);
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
        if self.is_x() {
            return self.x_pattern(tile, 0);
        }
        if self.set.tile == Some(tile) {
            self.out.put(&[KEPT], op::FGET);
            self.out.put(&[variable::COLOR], op::ISET);
            return;
        }
        if let Between::Colors(tones) = between {
            for tone in tones {
                self.made(&tone);
            }
            self.map(2);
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
        self.dot_rows(dots);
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

    /// Makes the operator that gives pixels the colors made last, so many.
    pub fn map(&mut self, colors: usize) {
        self.out.put(&[colors as i32], op::MAKEVEC);
        self.out.name(&["Xerox", "Map"]);
        self.out.op(op::FINDCOLORMODELOPERATOR);
        self.out.op(op::DO);
    }

    /// The same on GlobalView for X.
    fn x_pattern(&mut self, tile @ (dots, between): Tile, textures: u32) {
        if self.set.paint.replace(Kept::Tile(tile, textures)) == Some(Kept::Tile(tile, textures)) {
            return;
        }
        let find = |press: &Press, kept: Kept| press.fonts.iter().position(|&known| known == kept);
        let number = find(self, Kept::Tile(tile, textures)).unwrap_or_else(|| {
            let array = find(self, Kept::Dots(dots, textures)).unwrap_or_else(|| {
                for n in [16, 16, 1, 1, 1] {
                    self.out.number(n);
                }
                self.out.put(&[-90], op::ROTATE);
                self.out.put(&[0, 16], op::TRANSLATE);
                self.out.op(op::CONCAT);
                self.dot_rows(dots);
                self.keep(Kept::Dots(dots, textures))
            });
            self.touch(array);
            self.out.put(&[array as i32], op::FGET);
            self.ratio(-2540, 300);
            self.ratio(2540, 300);
            self.out.op(op::SCALE2);
            self.out.put(&[variable::TRANSFORMATION], op::IGET);
            self.out.op(op::CONCAT);
            if let Between::Colors(tones) = between {
                tones.iter().for_each(|tone| self.made(tone));
                self.map(2);
                let map = self.keep(Kept::Map(tones));
                self.out.put(&[map as i32], op::FGET);
                self.out.op(op::MAKESAMPLEDCOLOR);
            } else {
                self.out.put(&[1], op::MAKESAMPLEDBLACK);
            }
            self.keep(Kept::Tile(tile, textures))
        });
        self.touch(number);
        self.out.put(&[number as i32], op::FGET);
        self.out.put(&[variable::COLOR], op::ISET);
    }

    fn dot_rows(&mut self, dots: Dots) {
        if self.is_star() {
            self.out.bytes(dots.iter().flat_map(|row| (0..16).rev().map(move |bit| (row >> bit & 1) as u8)));
        } else {
            self.out.pixels(1, 16, dots.iter().flat_map(|row| [row.to_be_bytes(), [0; 2]].concat()));
        }
        self.out.op(op::MAKEPIXELARRAY);
    }

    /// Keeps what was just made under the next number.
    fn keep(&mut self, kept: Kept) -> usize {
        /// GlobalView for X has room for so many. After that, the one that was
        /// not used the longest makes way.
        const MOST_KEPT: usize = 50;
        let number = match self.used.first() {
            Some(&oldest) if self.is_x() && self.fonts.len() >= MOST_KEPT => oldest,
            _ => self.fonts.len(),
        };
        self.out.put(&[number as i32], op::FSET);
        match self.fonts.get_mut(number) {
            Some(old) => *old = kept,
            None => self.fonts.push(kept),
        }
        self.touch(number);
        number
    }

    fn touch(&mut self, number: usize) {
        self.used.retain(|&n| n != number);
        self.used.push(number);
    }

    /// What is done here is done aside on GlobalView for X only.
    pub fn apart(&mut self, inside: impl FnOnce(&mut Press)) {
        if self.is_x() {
            self.aside(inside);
        } else {
            inside(self);
        }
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
        if self.is_x() {
            return self.broad(width as f32);
        }
        self.out.put(&[width, variable::STROKE_WIDTH], op::ISET);
    }

    pub fn ends(&mut self, ends: Ends) {
        self.show();
        if self.set.ends.replace(ends) == Some(ends) && self.is_x() {
            return;
        }
        self.out.put(&[ends as i32, variable::STROKE_END], op::ISET);
    }

    /// What lies beyond this area is not printed. The rest is.
    pub fn window(&mut self, area: [i32; 4]) {
        if let Writer::X(flat) = &mut self.writer {
            flat.see(area.map(|v| v as f32));
            return self.above(true);
        }
        self.out.put(&area, op::CLIPRECTANGLE);
        self.out.put(&[1, variable::STROKE_JOINT], op::ISET);
        self.above(true);
    }

    pub fn move_to(&mut self, (x, y): (i32, i32)) {
        self.figure();
        match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => self.out.put(&[x, y], op::MOVETO),
            Writer::X(flat) => flat.go(Step::Start([x as f32, y as f32])),
        }
    }

    pub fn line_to(&mut self, (x, y): (i32, i32)) {
        match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => self.out.put(&[x, y], op::LINETO),
            Writer::X(flat) => flat.go(Step::Line([x as f32, y as f32])),
        }
    }

    /// A conic section by its control point, its end and its sharpness.
    pub fn conic_to(&mut self, points: [i32; 4], (above, below): (i32, i32)) {
        points.iter().for_each(|&n| self.out.number(n));
        self.ratio(above, below);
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
        dashes.iter().for_each(|&len| self.ratio(len, parts));
        self.out.put(&[dashes.len() as i32], op::MAKEVEC);
        self.out.put(&[0, 0], op::MASKDASHEDSTROKE);
    }

    /// Draws the line since `move_to`.
    pub fn stroke(&mut self) {
        match self.lines() {
            Some(parts) => {
                for part in parts {
                    self.line_along(&part);
                }
            }
            None => self.out.op(op::MASKSTROKE),
        }
    }

    /// The lines that GlobalView for X makes of the path, if there is one.
    pub fn lines(&mut self) -> Option<Vec<Part>> {
        match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => None,
            Writer::X(flat) => flat.lines(),
        }
    }

    /// Draws a line through these places.
    pub fn line_along(&mut self, part: &Part) {
        self.show();
        self.part(part);
        self.out.op(op::MASKSTROKE);
    }

    fn part(&mut self, part: &Part) {
        let mut last = None;
        for &place in part {
            match last.replace(place) {
                None => self.reals(&place, op::MOVETO),
                Some(from) if self.has_colors() => self.goes(from, place),
                Some(_) => self.reals(&place, op::LINETO),
            }
        }
    }

    /// Makes the lines since the first `move_to` one outline.
    pub fn outline(&mut self, parts: i32) {
        let parts = match &mut self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => parts,
            Writer::X(flat) => {
                let parts = flat.outlines();
                parts.iter().for_each(|part| self.part(part));
                parts.len() as i32
            }
        };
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
        let fonts = self.fonts.clone();
        let (Set { font, rules, color, spaces, stroke, ends, paint, .. }, width) = (self.set, self.width);
        let window = match &self.writer {
            Writer::Windows(_) | Writer::ViewPoint | Writer::Star => None,
            Writer::X(flat) => Some(flat.window),
        };
        inside(self);
        self.show();
        if let (Writer::X(flat), Some(window)) = (&mut self.writer, window) {
            flat.window = window;
        }
        self.at = None;
        self.fonts = fonts;
        self.out.op(op::RBRACE);
        // Star goes on with the pattern it kept.
        let tile = self.set.tile.filter(|_| self.is_star());
        self.set = Set { font, rules, tile, color, spaces, stroke, ends, paint, ..Set::NONE };
        self.width = width.filter(|_| !self.is_viewpoint());
    }

    /// Makes one unit a 300th of an inch.
    pub fn fine(&mut self) {
        self.ratio(2540, 300);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
    }

    /// Makes one unit a mica again.
    pub fn coarse(&mut self) {
        self.ratio(300, 2540);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
    }

    /// Makes units this large. GlobalView for X gives one number if they are the
    /// same both ways.
    pub fn stretch(&mut self, (x, below): (i32, i32), (y, under): (i32, i32)) {
        self.ratio(x, below);
        if self.is_x() && x as f32 / below as f32 == y as f32 / under as f32 {
            self.out.op(op::SCALE);
        } else {
            self.ratio(y, under);
            self.out.op(op::SCALE2);
        }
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
        if let Some(parts) = self.lines() {
            parts.iter().for_each(|part| self.part(part));
        }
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

    pub fn go(&mut self) {
        if let Some((x, y)) = self.at.take() {
            self.out.put(&[x, y], op::SETXY);
        }
    }

    /// Characters of this look come next, raised this much above the line.
    pub fn look(&mut self, face: Lettering, raised: i32) {
        if self.is_x() {
            if self.face != Some(face) || self.raised != raised {
                self.show();
            }
            (self.face, self.raised) = (Some(face), raised);
            return;
        }
        self.set_font(face);
        if self.raised != raised {
            self.show();
            self.raised = raised;
        }
    }

    /// A run of text begins, which is raised or not.
    pub fn begin_run(&mut self, raised: bool) {
        self.run = true;
        if raised {
            self.show();
        }
    }

    /// Goes to a tab's stop, on Star along the line itself.
    pub fn tab(&mut self, x: i32, y: i32) {
        let lifted = if self.is_star() { self.lifted } else { 0 };
        if lifted != 0 {
            self.show();
            self.go();
            self.lower(lifted);
        }
        self.place(x, y);
        self.again = lifted;
    }

    /// Goes up again behind a tab in raised text.
    pub fn rise_again(&mut self) {
        let again = std::mem::take(&mut self.again);
        if again != 0 {
            self.open();
            self.lower(-again);
            self.lifted = again;
        }
    }

    /// Star goes back to the line and up again before it looks at the font, for
    /// each run of text. It sets the font also where only its lines are others.
    pub fn star_look(&mut self, face: Lettering, raised: i32, rules: [bool; 2]) {
        let lifted = std::mem::replace(&mut self.lifted, raised);
        let known = self.set.font == Some(face) && self.set.rules == rules;
        if !std::mem::take(&mut self.run) && lifted == raised && known {
            return;
        }
        if lifted != 0 || raised != 0 {
            self.show();
            self.open();
            self.go();
            self.lower(lifted);
            self.lower(-raised);
        }
        if !known {
            self.show();
            self.set.font = None;
        }
        self.set.rules = rules;
        self.set_font(face);
    }

    pub fn set_font(&mut self, font @ (face, _): Lettering) {
        if self.set.font.is_none_or(|set| !self.alike(set, font) || set.0.size != face.size) {
            let number = self.font(font);
            self.show();
            if self.is_sized(face) {
                self.touch(number);
                self.out.put(&[number as i32], op::SETFONT);
            } else {
                self.out.put(&[number as i32], op::FGET);
                self.scale(face.size);
                self.out.put(&[variable::FONT], op::ISET);
            }
            self.set.font = Some(font);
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

    /// Puts a color under one character of a line that runs down, as a line
    /// this many points wide.
    pub fn highlight_down(&mut self, number: u16, width: i32, ends: [(i32, i32); 2]) {
        self.show();
        let set = self.set;
        self.out.op(op::MAKESIMPLECO);
        self.out.op(op::LBRACE);
        self.set.color = None;
        self.color(number);
        self.line_between(ends, self.micas(width));
        self.out.op(op::RBRACE);
        self.out.op(op::DOSAVEALL);
        self.set = set;
    }

    /// Draws a line this many micas wide.
    pub fn line_between(&mut self, [from, to]: [(i32, i32); 2], width: i32) {
        self.width(width);
        self.ends(Ends::Flat);
        self.move_to(from);
        self.line_to(to);
        self.stroke();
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
        self.out.put(&[-self.micas(height / 4), self.micas(height)], op::MASKUNDERLINE);
    }

    /// Sets how wide what is corrected gets.
    pub fn measure(&mut self, width: i32) {
        if !self.is_x() && self.width != Some(width) {
            self.out.put(&[width, 0], op::SETCORRECTMEASURE);
            self.width = Some(width);
        }
    }

    /// The spaces of what comes next are as wide as they are.
    pub fn evenly(&mut self) {
        if self.is_x() {
            self.spaces = Some((1, 1));
        }
    }

    /// What `line` puts out is made as wide as it should be.
    pub fn correct(&mut self, correct: Correct, line: impl FnOnce(&mut Press)) {
        if self.is_x() {
            self.show();
            self.spaces = Some(correct.spaces.unwrap_or((1, 1)));
            line(self);
            self.show();
            return;
        }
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
        let known = self.set.spaces;
        if let Some((above, below)) = self.spaces.take().filter(|&spaces| self.stretches() && (!self.is_x() || known != spaces)) {
            self.ratio(above, below);
            self.out.put(&[variable::AMPLIFY_SPACE], op::ISET);
            self.set.spaces = (above, below);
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

    /// Goes along the line, before or after what it says there is begun.
    pub fn along(&mut self, x: i32, begun: bool) {
        self.show();
        if begun {
            self.begin();
        } else {
            self.open();
        }
        self.go_on(x, 0);
    }

    /// Gives the spaces that follow their own width again.
    pub fn unstretched(&mut self) {
        if self.is_x() {
            return;
        }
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
        // Star has a character of its own for a hyphen no line ends at.
        let code = if self.is_star() && matches!(c.code, FAST_HYPHEN | SOFT_HYPHEN) { c.code } else { printed(c.code) };
        if self.is_x() && !matches!(c.mark, Marked::None) {
            self.show();
            self.begin();
        }
        match &c.mark {
            Marked::None => self.character(code),
            Marked::Over { to, on } => {
                if *to != 0 || self.raised != 0 {
                    self.show();
                }
                if self.text.is_empty() {
                    self.begin();
                }
                self.rise();
                for (x, code) in [(*to, Some(code)), (-c.glyph.map_or(0, |g| g.mica), None), (*on, None)] {
                    match self.writer {
                        Writer::X(_) if x != 0 || code.is_none() => self.out.put(&[x], op::SETXREL),
                        Writer::Windows(_) | Writer::ViewPoint | Writer::Star if x != 0 => self.out.put(&[x, 0], op::SETXYREL),
                        Writer::X(_) | Writer::Windows(_) | Writer::ViewPoint | Writer::Star => {}
                    }
                    if let Some(code) = code {
                        self.character(code);
                        self.string();
                    }
                }
                self.settle();
            }
            Marked::Under { accents, .. } if accents.is_empty() && self.raised == 0 && !self.is_x() => self.character(code),
            Marked::Under { moved, accents } => {
                if self.raised != 0 || moved[1] != 0 {
                    self.show();
                }
                if self.text.is_empty() {
                    self.begin();
                }
                self.rise();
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
                if end != (0, 0) || self.raised != 0 || self.is_x() {
                    self.string();
                }
                self.go_on(end.0, end.1);
                self.settle();
            }
        }
    }

    fn go_on(&mut self, x: i32, y: i32) {
        match (x, y) {
            (0, 0) if !self.is_x() => {}
            (x, 0) => self.out.put(&[x], op::SETXREL),
            (0, y) if self.is_x() => self.out.put(&[y], op::SETYREL),
            (x, y) => self.out.put(&[x, y], op::SETXYREL),
        }
    }

    /// Puts out the characters so far.
    pub fn show(&mut self) {
        if !self.text.is_empty() {
            self.rise();
            self.string();
            self.settle();
        }
    }

    /// Goes from the line to where raised text is. GlobalView for X only goes
    /// from where the text before was.
    fn rise(&mut self) {
        let raised = self.raised;
        if self.is_x() {
            let lifted = std::mem::replace(&mut self.lifted, raised);
            self.lower(lifted - raised);
        } else {
            self.lower(-raised);
        }
    }

    fn settle(&mut self) {
        if !self.is_x() {
            self.lower(self.raised);
        }
    }

    fn string(&mut self) {
        let text = std::mem::take(&mut self.text);
        if self.has_colors() {
            self.color(self.tint);
        }
        if let (true, Some(face)) = (self.is_x(), self.face) {
            self.set_font(face);
        }
        self.out.string(&text);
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
        if self.is_star() {
            self.open();
        }
        self.go();
        self.out.op(op::STARTUNDERLINE);
    }

    /// On GlobalView for X lines go under and through all that comes until they
    /// change, or the line of text ends.
    pub fn rule_like(&mut self, ruling: Option<Ruling>) {
        let within = ruling.is_some();
        let ruling = ruling.filter(|&(_, underline, strikeout)| underline != Underline::None || strikeout);
        if self.ruling != ruling {
            if let Some((face, underline, strikeout)) = self.ruling {
                // Between the characters of a line they are drawn twice.
                let twice = within && self.at.is_none();
                self.end_rule(face.size, underline, strikeout);
                if twice {
                    self.rules(face.size, underline, strikeout);
                }
            }
            if ruling.is_some() {
                self.begin_rule();
            }
        }
        self.ruling = ruling;
    }

    /// Draws the lines under and through the text since `begin_rule`.
    pub fn end_rule(&mut self, size: u8, underline: Underline, strikeout: bool) {
        self.show();
        if underline != Underline::None || strikeout {
            self.go();
        }
        let raised = if self.is_x() { self.raised } else { 0 };
        let lifted = std::mem::take(&mut self.lifted);
        self.lower(lifted);
        self.lower(raised);
        self.rules(size, underline, strikeout);
        self.lower(-raised);
    }

    fn rules(&mut self, size: u8, underline: Underline, strikeout: bool) {
        let size = i32::from(size);
        let second = if size < 10 { -14 } else { -13 };
        let lines: &[i32] = match underline {
            Underline::None => &[],
            Underline::Single => &[-8],
            Underline::Double => &[-8, second],
        };
        // Star strikes out a little higher.
        let through = if self.is_star() { 12 } else { 10 };
        for line in lines.iter().chain(strikeout.then_some(&through)) {
            self.out.put(&[line * size, 3 * size], op::MASKUNDERLINE);
        }
    }
}
