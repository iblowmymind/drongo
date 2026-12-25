//! Drawings of Pro Illustrator: lists of lines, shapes and curves in a
//! segment of their own, with the text blocks of the page tree among them.
//!
//! Places are kept in the drawing's own unit with Y upward. A shape stores
//! only those of its looks that differ from those of the shape before it in
//! the same group.
use super::draw::{Paint, Picture};
use super::pen::{Cap, Join, Line, Path, Pen, Spot, Step};
use super::stroke::Area;
use super::symbols::{self, Edge, Points};
use super::zone::Ref;
use super::{long, older_illustration, word, words, DocumentError, Result, PAGE};
use std::collections::{HashMap, HashSet};

pub(super) const SEAL: u16 = 0x042A;
/// The words of a page of the segment.
const PAGE_WORDS: usize = PAGE / 2;
/// Deeper than this no drawing nests its groups.
const DEEPEST: usize = 64;

pub(super) fn damaged() -> DocumentError {
    DocumentError::Damaged("an illustration")
}

/// A place in a drawing's own unit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    x: f32,
    y: f32,
}

/// If a line is drawn, and whether in one piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Whole,
    Dashed,
    None,
}

#[derive(Debug, Clone)]
struct Outline {
    style: Style,
    width: f32,
    dashes: Vec<f32>,
    dark: f32,
    ends: [End; 2],
}

/// How one end of a line looks.
#[derive(Debug, Clone, Copy)]
struct End {
    look: u8,
    /// How large it is: so many times the line's width, or by itself.
    size: f32,
    by_width: bool,
}

#[derive(Debug, Clone, Copy)]
struct Inside {
    dark: f32,
    texture: u32,
    opaque: bool,
}

#[derive(Debug, Clone, Copy)]
struct Marker {
    look: u8,
    width: f32,
    dark: f32,
}

/// The looks in force, which the shapes change one after another.
#[derive(Debug, Clone)]
struct Looks {
    outline: Outline,
    inside: Inside,
    marker: Marker,
    /// Left, right, top and bottom of a text.
    margins: [f32; 4],
}

/// No texture: every pixel.
const PLAIN: u32 = 0x5555_5555;
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [0xFF; 3];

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

/// The textures, which can lie over one another.
const TEXTURES: [[u16; 4]; 12] = [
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

impl Looks {
    /// Leaves thin black outlines of what is drawn at this scale.
    fn outlines(&mut self, scale: f32) {
        const POINT: f32 = 3.0;
        let end = End { look: 1, size: 1.0, by_width: true };
        self.outline = Outline { style: Style::Whole, width: 1.0 / scale, dashes: Vec::new(), dark: 1.0, ends: [end; 2] };
        self.inside = Inside { dark: 0.0, texture: PLAIN, opaque: false };
        self.marker = Marker { look: 0, width: POINT / scale, dark: 1.0 };
    }
}

impl Inside {
    /// Whether there is anything to see.
    fn shown(self) -> bool {
        self.dark != 0.0 || self.texture != PLAIN || self.opaque
    }

    fn paint(self) -> Paint {
        let mut bits = step(self.dark);
        // Two bits say of each texture whether it is there: 0 if it is.
        // The last has the rest of its word.
        let [low, high] = [self.texture & 0xFFFF, self.texture >> 16];
        for (i, texture) in TEXTURES.iter().enumerate() {
            let there = match i {
                0..8 => low >> (14 - 2 * i) & 3 == 0,
                8..11 => high >> (14 - 2 * (i - 8)) & 3 == 0,
                _ => high >> 8 & 3 == 0,
            };
            if there {
                for (row, more) in bits.iter_mut().zip(texture) {
                    *row |= more;
                }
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

/// How much of its drawings a document shows, which the person at the
/// workstation chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Detail {
    #[default]
    Whole,
    /// Thin black outlines alone, which are drawn faster.
    Outlines,
}

/// The drawings of a document, by their numbers.
pub(super) struct Illustrations {
    pub detail: Detail,
    /// The segment that holds them all.
    words: Vec<u16>,
    /// Those of Pro Illustrator 2, by their numbers.
    older: HashMap<u16, Vec<u16>>,
}

/// What a drawing has from the page tree, by the node it is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    /// A text block, and where its corner is.
    Text { node: Ref, x: i32, y: i32 },
    /// A picture as large as this.
    Image { node: Ref, area: Area },
}

/// The words of one drawing.
#[derive(Clone, Copy)]
struct Record<'a>(&'a [u16]);

impl Record<'_> {
    fn word(self, at: usize) -> Result<u16> {
        word(self.0, at)
    }

    fn real(self, at: usize) -> Result<f32> {
        let bits = long(self.0, at)? as u32;
        Some(f32::from_bits(bits)).filter(|v| v.is_finite()).ok_or_else(damaged)
    }

    fn place(self, at: usize) -> Result<Place> {
        Ok(Place { x: self.real(at)?, y: self.real(at + 2)? })
    }

    /// What follows one another from here on, each naming the next.
    fn list(self, from: usize) -> Result<Vec<usize>> {
        let mut seen = HashSet::new();
        let mut list = Vec::new();
        let mut next = long(self.0, from)?;
        while next != 0 {
            if !seen.insert(next) {
                return Err(damaged());
            }
            list.push(next);
            next = long(self.0, next)?;
        }
        Ok(list)
    }

    /// How dark a color is.
    fn dark(self, at: usize) -> Result<f32> {
        const MOST: f32 = 65534.0;
        Ok(f32::from(self.word(at)?) / MOST)
    }

    fn looks(self, form: usize, looks: &mut Looks) -> Result<()> {
        for at in self.list(form + 2)? {
            let head = self.word(at + 2)?;
            match head >> 12 {
                1 => looks.marker = Marker { look: self.word(at + 3)?.to_be_bytes()[0], width: self.real(at + 4)?, dark: self.dark(at + 6)? },
                2 => {
                    looks.outline.style = match head & 3 {
                        1 => Style::None,
                        2 => Style::Dashed,
                        _ => Style::Whole,
                    };
                    looks.outline.width = self.real(at + 3)?;
                    looks.outline.dark = self.dark(at + 7)?;
                    looks.outline.dashes = match long(self.0, at + 5)? {
                        0 => Vec::new(),
                        dashes => (0..usize::from(self.word(dashes + 1)?)).flat_map(|i| [2, 4].map(|part| self.real(dashes + 5 * i + part))).collect::<Result<_>>()?,
                    };
                }
                3 => {
                    let [begin, finish] = self.word(at + 3)?.to_be_bytes();
                    looks.outline.ends = [
                        End { look: begin, size: self.real(at + 4)?, by_width: head & 8 != 0 },
                        End { look: finish, size: self.real(at + 6)?, by_width: head & 4 != 0 },
                    ];
                }
                4 => looks.inside = Inside { dark: self.dark(at + 3)?, texture: long(self.0, at + 6)? as u32, opaque: head & 0xC == 4 },
                6 => looks.margins = [self.real(at + 3)?, self.real(at + 5)?, self.real(at + 7)?, self.real(at + 9)?],
                _ => {}
            }
        }
        Ok(())
    }
}

/// Turns places of a drawing into those of its frame's pixels.
#[derive(Clone, Copy)]
struct View {
    scale: f32,
    /// Where the frame's corner is in the window.
    corner: [f32; 2],
    /// Where the drawing's own zero is in the window.
    zero: [f32; 2],
}

impl View {
    /// In the window. A place exactly between two pixels falls to one of
    /// them by the digits that are lost here.
    fn shown(self, place: Place) -> [f32; 2] {
        [self.scale * place.x + self.zero[0], self.zero[1] - self.scale * place.y]
    }

    fn at(self, place: Place) -> [f32; 2] {
        let [x, y] = self.shown(place);
        [x - self.corner[0], y - self.corner[1]]
    }

    fn spot(self, place: Place) -> Spot {
        self.inside(self.shown(place))
    }

    /// From a place in the window.
    fn inside(self, [x, y]: [f32; 2]) -> Spot {
        Spot::new(x, y).minus(Spot::new(self.corner[0], self.corner[1]))
    }

    /// The four corners of a parallelogram in the window.
    fn corners(self, three: [Place; 3]) -> [[f32; 2]; 4] {
        let [a, b, c] = three.map(|p| self.shown(p));
        [a, b, c, [a[0] + c[0] - b[0], a[1] + c[1] - b[1]]]
    }
}

/// The software that a drawing is made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Artist {
    ProIllustrator,
    /// The workstation it runs on leaves white points out. GlobalView shows
    /// small ones black.
    DocuTeam,
}

/// One drawing being drawn.
struct Drawing<'a, 'p> {
    record: Record<'a>,
    artist: Artist,
    view: View,
    pen: Pen<'p>,
    looks: Looks,
    points: &'a Points,
    detail: Detail,
    /// Writes the texts.
    show: &'p mut dyn FnMut(&mut Picture, Held),
}

/// What a line's or shape's edge is made of.
struct Traced {
    path: Path,
    ends: [Spot; 2],
    /// Where the line comes from at its first end and goes to at its last.
    beside: [Spot; 2],
}

impl Illustrations {
    /// They are in the segment that begins with their seal. Its number is
    /// the next one that was free.
    pub fn new(segments: &[(u16, &[u8])]) -> Illustrations {
        let sealed = segments.iter().find(|s| s.1.starts_with(&SEAL.to_be_bytes()));
        let older = segments.iter().filter_map(|&(id, bytes)| {
            let words = words(bytes);
            Some((older_illustration::number(id, &words)?, older_illustration::later(&words).ok()?))
        });
        Illustrations { detail: Detail::default(), words: sealed.map_or(Vec::new(), |s| words(s.1)), older: older.collect() }
    }

    fn record(&self, number: u16) -> Result<Record<'_>> {
        if let Some(words) = self.older.get(&number) {
            return Ok(Record(words));
        }
        let page = |n: usize| n.checked_mul(PAGE_WORDS).ok_or_else(damaged);
        let table = self.words.get(page(long(&self.words, 2)?)?..).ok_or_else(damaged)?;
        const ENTRY: usize = 5;
        for entry in table.get(1..).unwrap_or(&[]).as_chunks::<ENTRY>().0.iter().take(word(table, 0)?.into()) {
            if entry[0] == number {
                let start = page(long(entry, 1)?)?;
                let end = start.checked_add(page(long(entry, 3)?)?).ok_or_else(damaged)?;
                return self.words.get(start..end).map(Record).ok_or_else(damaged);
            }
        }
        Err(damaged())
    }

    /// Draws a drawing in its frame. One that is damaged stops where the
    /// damage is.
    pub fn draw(&self, picture: &mut Picture, area: Area, (artist, number): (Artist, u16), points: &Points, show: &mut dyn FnMut(&mut Picture, Held)) {
        let drawing = |record: Record<'_>| Ok::<_, DocumentError>((record.place(28)?, record.place(32)?, record.real(24)?));
        let Ok(record) = self.record(number) else { return };
        let Ok((low, high, unit)) = drawing(record) else { return };
        /// Hundredths of a millimeter in a point.
        const POINT: f32 = 2540.0 / 72.0;
        /// Where a page's corner is in the window.
        const PAGE: (i32, i32) = (8, 6);
        let scale = unit / POINT;
        let corner = [(PAGE.0 + area.x) as f32, (PAGE.1 + area.y) as f32];
        let zero = [corner[0] - scale * low.x, corner[1] + scale * high.y];
        let mut drawing = Drawing {
            record,
            artist,
            view: View { scale, corner, zero },
            pen: Pen { picture, origin: (area.x, area.y) },
            looks: Looks {
                outline: Outline { style: Style::Whole, width: 1.0, dashes: Vec::new(), dark: 1.0, ends: [End { look: 0, size: 1.0, by_width: true }; 2] },
                inside: Inside { dark: 0.0, texture: PLAIN, opaque: false },
                marker: Marker { look: 1, width: 1.0, dark: 1.0 },
                margins: [4.0; 4],
            },
            points,
            detail: self.detail,
            show,
        };
        // What came before the damage is shown.
        let _ = drawing.forms(0, DEEPEST);
        let _ = drawing.grid();
    }
}

impl Drawing<'_, '_> {
    /// The dots of the grid, which turn what they stand on around, and the
    /// pin in its middle. A grid can be shown as its two axes alone, which
    /// have a place of their own.
    fn grid(&mut self) -> Result<()> {
        const SHOWN: u16 = 0x80;
        const STYLE: u16 = 0x7F;
        const DOTS: u16 = 0;
        /// Whether what is drawn is drawn to the dots, across or down.
        const HOLDS: u16 = 0xC00;
        const AXES: u16 = 0x4000;
        /// Whether there is a pin, with a grid or without.
        const PINNED: u16 = 0x8000;
        const SIZE: f32 = 12.0;
        const ROWS: [u16; 12] = [0x1800, 0x3800, 0x7C00, 0xFE00, 0xFFE0, 0x3FE0, 0x1FC0, 0x0F80, 0x0FC0, 0x0EE0, 0x0C70, 0x0030];
        /// Dots any closer than this many pixels are not shown.
        const CLOSEST: f32 = 3.75;
        if self.record.word(43)? & PINNED != 0 {
            let [x, y] = self.view.at(self.record.place(36)?);
            let step = self.record.place(4)?;
            let step = [step.x, step.y].map(|step| step * self.view.scale);
            let looks = self.record.word(22)?;
            if looks & (SHOWN | STYLE) == SHOWN | DOTS {
                if self.record.word(44)? & AXES != 0 {
                    let far = self.record.place(32)?;
                    let middle = self.view.at(Place { x: far.x * 0.88, y: far.y * 0.75 });
                    self.pen.axes(middle, step.map(|step| if step < CLOSEST { 4.0 } else { step }));
                } else if looks & HOLDS != 0 && step.iter().all(|&step| step >= CLOSEST) {
                    self.pen.grid([x, y], step);
                }
            }
            self.pen.turned(x - SIZE, y - SIZE, &ROWS);
        }
        Ok(())
    }

    fn forms(&mut self, list: usize, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        for at in self.record.list(list)? {
            self.record.looks(at, &mut self.looks)?;
            if self.detail == Detail::Outlines {
                self.looks.outlines(self.view.scale);
            }
            self.form(at, deeper)?;
        }
        Ok(())
    }

    fn form(&mut self, at: usize, depth: usize) -> Result<()> {
        let r = self.record;
        let place = |i: usize| r.place(at + 7 + 4 * i);
        match r.word(at + 6)? & 0xF {
            0 => self.marker(place(0)?),
            1 => {
                let [from, to] = [self.view.spot(place(0)?), self.view.spot(place(1)?)];
                let path = Path { start: from, steps: vec![Step::Line(to)], closed: false };
                self.line(Traced { path, ends: [from, to], beside: [to, from] });
            }
            2 => self.rectangle(place(0)?, place(1)?),
            3 => {
                let corners = [place(0)?, place(1)?, place(2)?];
                let upright = |a: Place, b: Place| a.x == b.x || a.y == b.y;
                if upright(corners[0], corners[1]) && upright(corners[1], corners[2]) {
                    self.rectangle(corners[0], corners[2]);
                } else {
                    self.shape(Path::closed(&self.view.corners(corners).map(|p| self.view.inside(p))), Join::Corner);
                }
            }
            4 => {
                let start = place(0)?;
                let traced = self.trace(start, r.list(at + 11)?)?;
                self.line(traced);
            }
            5 => {
                let edges = r.list(at + 7)?;
                if let Some(&last) = edges.last() {
                    let mut traced = self.trace(r.place(last + 2)?, edges)?;
                    traced.path.closed = true;
                    self.shape(traced.path, Join::Cut);
                }
            }
            6 | 7 => {
                // What the shapes of a group change stays among them.
                let looks = self.looks.clone();
                self.forms(at + 7, depth)?;
                self.looks = looks;
            }
            8 => self.ellipse([place(0)?, place(1)?, place(2)?]),
            10 => {
                let corners = [place(0)?, place(1)?];
                self.rectangle(corners[0], corners[1]);
                // The text begins inside of its margins.
                let [left, _, top, _] = self.looks.margins;
                let [x, y] = self.view.at(Place { x: corners[0].x + left, y: corners[0].y - top });
                let (x, y) = self.pen.pixel(x, y);
                (self.show)(self.pen.picture, Held::Text { node: Ref(r.word(at + 15)?), x, y });
            }
            11 => {
                let corners = [place(0)?, place(1)?];
                self.rectangle(corners[0], corners[1]);
                let area = self.area(corners);
                (self.show)(self.pen.picture, Held::Image { node: Ref(r.word(at + 15)?), area });
            }
            _ => {}
        }
        Ok(())
    }

    /// The pixels between two corners.
    fn area(&self, corners: [Place; 2]) -> Area {
        let [(x, y), (right, bottom)] = corners.map(|corner| self.view.at(corner)).map(|[x, y]| self.pen.pixel(x, y));
        Area { x, y, width: right - x, height: bottom - y }
    }

    fn trace(&self, start: Place, edges: Vec<usize>) -> Result<Traced> {
        let r = self.record;
        let spot = |at: usize| Ok::<_, DocumentError>(self.view.spot(r.place(at)?));
        let begin = self.view.spot(start);
        let (mut from, mut from_place) = (begin, start);
        let mut steps = Vec::new();
        let mut beside = None;
        let mut before = begin;
        for at in edges {
            let end_place = r.place(at + 2)?;
            let end = self.view.spot(end_place);
            let (first, last) = match r.word(at + 6)? & 0xF {
                0 => {
                    steps.push(Step::Line(end));
                    (end, from)
                }
                1 => {
                    let control = spot(at + 7)?;
                    steps.push(Step::Conic(control, end, r.real(at + 11)?));
                    (control, control)
                }
                2 => {
                    let controls = [spot(at + 7)?, spot(at + 11)?];
                    steps.push(Step::Bezier(controls[0], controls[1], end));
                    (controls[0], controls[1])
                }
                3 => {
                    let corners = [r.place(at + 7)?, r.place(at + 11)?, r.place(at + 15)?];
                    self.arc(from_place, corners, end_place, r.word(at + 19)? >> 15 != 0, &mut steps)
                }
                _ => return Err(damaged()),
            };
            beside = beside.or(Some(first));
            before = last;
            (from, from_place) = (end, end_place);
        }
        Ok(Traced { path: Path { start: begin, steps, closed: false }, ends: [begin, from], beside: [beside.unwrap_or(begin), before] })
    }

    /// A part of the ellipse that touches the sides of a parallelogram.
    /// Returns a place straight on from its first end, and one straight
    /// before its last.
    fn arc(&self, from: Place, corners: [Place; 3], end: Place, turned: bool, steps: &mut Vec<Step>) -> (Spot, Spot) {
        let [p, q, r] = corners;
        let center = Place { x: (p.x + r.x) / 2.0, y: (p.y + r.y) / 2.0 };
        // Half of its sides, the ellipse's axes.
        let across = Place { x: (q.x - p.x) / 2.0, y: (q.y - p.y) / 2.0 };
        let down = Place { x: (r.x - q.x) / 2.0, y: (r.y - q.y) / 2.0 };
        let area = across.x * down.y - across.y * down.x;
        if area == 0.0 {
            steps.push(Step::Line(self.view.spot(end)));
            return (self.view.spot(end), self.view.spot(from));
        }
        let angle = |at: Place| {
            let (x, y) = (at.x - center.x, at.y - center.y);
            let [u, v] = [(x * down.y - y * down.x) / area, (across.x * y - across.y * x) / area];
            v.atan2(u)
        };
        let (begin, finish) = (angle(from), angle(end));
        // It goes around in the order of the corners, unless turned.
        let positive = !turned;
        let along = |angle: f32, at: Place, way: f32| {
            let way = if positive { way } else { -way };
            let (sin, cos) = (angle.sin() * way, angle.cos() * way);
            self.view.spot(Place { x: at.x - across.x * sin + down.x * cos, y: at.y - across.y * sin + down.y * cos })
        };
        let beside = (along(begin, from, 1.0), along(finish, end, -1.0));
        let whole = std::f32::consts::TAU;
        let mut way = (finish - begin).rem_euclid(whole);
        if !positive {
            way -= whole;
        }
        if way == 0.0 || way.abs() < 1e-5 {
            way = if positive { whole } else { -whole };
        }
        let at = |angle: f32, reach: f32| {
            let (sin, cos) = (angle.sin() * reach, angle.cos() * reach);
            self.view.spot(Place { x: center.x + across.x * cos + down.x * sin, y: center.y + across.y * cos + down.y * sin })
        };
        // Cut at the ends of the axes.
        const NEAR: f32 = 1e-3;
        let quarter = whole / 4.0;
        let last = begin + way;
        let mut from = begin;
        while (last - from).abs() > NEAR {
            let axis = if positive { ((from + NEAR) / quarter).floor() + 1.0 } else { ((from - NEAR) / quarter).ceil() - 1.0 } * quarter;
            let (to, there) = if (last - axis) * way.signum() > NEAR { (axis, at(axis, 1.0)) } else { (last, self.view.spot(end)) };
            let half = ((to - from) / 2.0).cos();
            steps.push(Step::Conic(at((from + to) / 2.0, 1.0 / half), there, half / (1.0 + half)));
            from = to;
        }
        beside
    }

    /// The line's paint covers what is under it.
    fn ink(&self, dark: f32) -> Paint {
        painted(step(dark), Some(WHITE))
    }

    fn width(&self) -> f32 {
        self.view.scale * self.looks.outline.width
    }

    fn stroke(&mut self, path: &Path, cap: Cap, join: Join) {
        /// Dashes are measured in eightieths of an inch, whatever the illustration's scale.
        const DASH: f32 = 72.0 / 80.0;
        let outline = &self.looks.outline;
        let paint = self.ink(outline.dark);
        let dashes: Vec<f32> = match outline.style {
            Style::Dashed => outline.dashes.iter().map(|len| len * DASH).collect(),
            Style::Whole | Style::None => Vec::new(),
        };
        self.pen.stroke(path, Line { width: self.view.scale * outline.width, cap, join, dashes: &dashes }, paint);
    }

    fn drawn(&self) -> bool {
        self.looks.outline.style != Style::None && self.width() > 0.0
    }

    /// The ends that the imager itself gives a line.
    fn cap(&self) -> Cap {
        match (self.looks.outline.ends.map(|end| end.look), self.looks.outline.style) {
            ([0, 0], Style::Whole) => Cap::Square,
            ([2, 2], Style::Whole) => Cap::Round,
            _ => Cap::Flat,
        }
    }

    fn line(&mut self, traced: Traced) {
        if !self.drawn() {
            return;
        }
        let Traced { mut path, ends, beside } = traced;
        let Outline { ends: looks, dark, .. } = self.looks.outline;
        let cap = self.cap();
        if cap != Cap::Flat {
            return self.stroke(&path, cap, Join::Cut);
        }
        let width = self.width();
        let out = [0, 1].map(|i| ends[i].minus(beside[i]).unit());
        let reach = [0, 1].map(|i| {
            let further = match (looks[i].look, tip(looks[i].look)) {
                (0, _) if width > 1.0 => width / 2.0,
                (_, Some(tip)) => -tip.shorter * self.tip_size(looks[i]),
                _ => 0.0,
            };
            ends[i].on(out[i], further, 0.0)
        });
        path.reach(reach[0], reach[1]);
        self.stroke(&path, Cap::Flat, Join::Cut);
        for i in 0..2 {
            if looks[i].look == 2 {
                let ink = self.ink(dark);
                self.pen.end(ends[i], width, ink);
            } else if let Some(tip) = tip(looks[i].look) {
                let size = self.tip_size(looks[i]);
                let forms = tip.forms.iter().map(|form| outline(form, |x, y| ends[i].on(out[i], x * size, y * size)));
                for (n, form) in forms.enumerate() {
                    // Within a hollow tip lies a white one.
                    let dark = if n == 0 || DOUBLE.contains(&looks[i].look) { dark } else { 0.0 };
                    let ink = self.ink(dark);
                    self.pen.fill(&[form], ink);
                }
            }
        }
    }

    fn tip_size(&self, end: End) -> f32 {
        if end.by_width { self.width() } else { self.view.scale * end.size }
    }

    fn shape(&mut self, path: Path, join: Join) {
        if self.looks.inside.shown() {
            let paint = self.looks.inside.paint();
            self.pen.fill(std::slice::from_ref(&path), paint);
        }
        if self.drawn() {
            self.stroke(&path, Cap::Flat, join);
        }
    }

    fn rectangle(&mut self, a: Place, b: Place) {
        let [a, b] = [self.view.at(a), self.view.at(b)];
        let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
        let (width, height) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
        let style = self.looks.outline.style;
        if style == Style::Dashed {
            let (right, bottom) = (a[0].max(b[0]), a[1].max(b[1]));
            return self.shape(Path::closed(&[Spot::new(x, y), Spot::new(right, y), Spot::new(right, bottom), Spot::new(x, bottom)]), Join::Corner);
        }
        /// No border is thinner than a pixel.
        const LEAST: f32 = 1.0;
        let thick = if self.looks.outline.width == 0.0 { 0.0 } else { self.width().max(LEAST) };
        let half = thick / 2.0;
        let ink = self.ink(self.looks.outline.dark);
        if style == Style::Whole && (width <= thick || height <= thick) {
            return self.pen.rectangle(x - half, y - half, width + thick, height + thick, ink);
        }
        if self.looks.inside.shown() {
            let paint = self.looks.inside.paint();
            self.pen.rectangle(x, y, width, height, paint);
        }
        if style == Style::Whole && thick > 0.0 {
            let (left, top) = (x - half, y - half);
            self.pen.rectangle(left, top, width + thick, thick, ink);
            self.pen.rectangle(left, top + height, width + thick, thick, ink);
            self.pen.rectangle(left, y + half, thick, height - thick, ink);
            self.pen.rectangle(left + width, y + half, thick, height - thick, ink);
        }
    }

    /// The ellipse that touches the sides of a parallelogram.
    fn ellipse(&mut self, corners: [Place; 3]) {
        /// What the program has for the sharpness of a quarter of a circle.
        const QUARTER: f32 = 0.414_213;
        let all = self.view.corners(corners);
        let between = |a: [f32; 2], b: [f32; 2]| self.view.inside([0, 1].map(|i| (a[i] + b[i]) / 2.0));
        let steps = (0..4).map(|i| Step::Conic(self.view.inside(all[i]), between(all[i], all[(i + 1) % 4]), QUARTER)).collect();
        self.shape(Path { start: between(all[3], all[0]), steps, closed: true }, Join::Corner);
    }

    fn marker(&mut self, at: Place) {
        let Marker { look, width, dark } = self.looks.marker;
        if self.artist == Artist::DocuTeam && dark == 0.0 {
            return;
        }
        let [x, y] = self.view.at(at);
        let size = (self.view.scale * width).max(1.0);
        let half = size / 2.0;
        let ink = self.ink(dark);
        let place = self.view.spot(at);
        if look == 0 || size < 3.0 {
            self.pen.rectangle(x - half, y - half, size, size, ink);
            if look == 7 {
                self.pen.rectangle(x - half / 2.0, y - half / 2.0, half, half, Paint::Solid(WHITE));
            }
            return;
        }
        // A small one is a picture, black whatever its color.
        let small = size < 18.0;
        let ink = if small { Paint::Solid(BLACK) } else { ink };
        if small {
            let size = (size.round_ties_even() as usize).min(symbols::LARGEST);
            if let Some(rows) = self.points.picture(look, size) {
                return self.pen.picture(x - half, y - half, rows, ink);
            }
        }
        for form in symbols::POINTS.get(usize::from(look)).copied().unwrap_or(&[]) {
            self.pen.fill(&[outline(form, |x, y| place.on(Spot::new(1.0, 0.0), x * size, y * size))], ink);
        }
    }
}

/// The tips that are two behind one another.
const DOUBLE: std::ops::RangeInclusive<u8> = 21..=23;

fn tip(look: u8) -> Option<symbols::Tip> {
    symbols::TIPS.get(usize::from(look.checked_sub(symbols::FIRST_TIP)?)).copied()
}

/// The outline of a symbol, with its places put where `at` says.
fn outline(form: &[Edge], at: impl Fn(f32, f32) -> Spot) -> Path {
    let steps: Vec<Step> = form
        .iter()
        .map(|&edge| match edge {
            Edge::To(x, y) => Step::Line(at(x, y)),
            Edge::Curve([ax, ay, bx, by, x, y]) => Step::Bezier(at(ax, ay), at(bx, by), at(x, y)),
            Edge::Round([ax, ay, x, y], sharpness) => Step::Conic(at(ax, ay), at(x, y), sharpness),
        })
        .collect();
    let start = steps.last().map_or_else(|| at(0.0, 0.0), |step| step.end());
    Path { start, steps, closed: true }
}
