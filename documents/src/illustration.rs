//! Drawings of Pro Illustrator: lists of lines, shapes and curves in a
//! segment of their own, with the text blocks of the page tree among them.
//!
//! Places are kept in the drawing's own unit with Y upward. A shape stores
//! only those of its looks that differ from those of the shape before it in
//! the same group.
use super::arc::{root, Way, QUARTER};
use super::beside::Edition;
use super::draw::Picture;
use super::gvx_screen::GvxScreen;
use super::imager::{Imager, INCH, Ink, Inside, Screen, Shade, Window, PLAIN};
use super::pen::{Cap, Join, Line, Path, Step};
use super::stroke::Area;
use super::symbols::{self, Edge, Points};
use super::text::Form;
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
    shade: Shade,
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
struct Marker {
    look: u8,
    width: f32,
    shade: Shade,
}

/// The looks in force, which the shapes change one after another.
#[derive(Debug, Clone)]
struct Looks {
    /// Whether it is on paper too, not on the screen alone.
    printed: bool,
    outline: Outline,
    inside: Inside,
    marker: Marker,
    /// Left, right, top and bottom of a text.
    margins: [f32; 4],
}

impl Looks {
    /// What a drawing begins with.
    fn new() -> Self {
        Self {
            printed: true,
            outline: Outline { style: Style::Whole, width: 1.0, dashes: Vec::new(), shade: Shade::BLACK, ends: [End { look: 1, size: 1.0, by_width: true }; 2] },
            inside: Inside { shade: Shade::WHITE, texture: PLAIN, opaque: false },
            marker: Marker { look: 1, width: 1.0, shade: Shade::BLACK },
            margins: [4.0; 4],
        }
    }

    /// Leaves thin black outlines of what is drawn at this scale.
    fn outlines(&mut self, scale: f32) {
        const POINT: f32 = 3.0;
        let end = End { look: 1, size: 1.0, by_width: true };
        self.outline = Outline { style: Style::Whole, width: 1.0 / scale, dashes: Vec::new(), shade: Shade::BLACK, ends: [end; 2] };
        self.inside = Inside { shade: Shade::WHITE, texture: PLAIN, opaque: false };
        self.marker = Marker { look: 0, width: POINT / scale, shade: Shade::BLACK };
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
    pub edition: Edition,
    /// How the document's text is stored, which tells the software.
    form: Form,
    /// The segment that holds them all.
    words: Vec<u16>,
    /// Those of Pro Illustrator 2, by their numbers.
    older: HashMap<u16, Vec<u16>>,
}

/// What a drawing has from the page tree, by the node it is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    /// A text block, and where its corner is.
    Text { node: Ref, x: i32, y: i32, around: Area },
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

    /// A color: how dark it is, and its two differences, where 0 is none.
    fn shade(self, at: usize) -> Result<Shade> {
        const MOST: f32 = 65534.0;
        let part = |at| Ok(f32::from(self.word(at)?) / MOST);
        let hue = |at| Ok(if self.word(at)? == 0 { 0.0 } else { part(at)? - 0.5 });
        Ok(Shade { dark: part(at)?, hue: [hue(at + 1)?, hue(at + 2)?] })
    }

    fn looks(self, form: usize, looks: &mut Looks) -> Result<()> {
        for at in self.list(form + 2)? {
            let head = self.word(at + 2)?;
            match head >> 12 {
                0 => looks.printed = self.word(at + 3)? >> 14 == 0,
                1 => looks.marker = Marker { look: self.word(at + 3)?.to_be_bytes()[0], width: self.real(at + 4)?, shade: self.shade(at + 6)? },
                2 => {
                    looks.outline.style = match head & 3 {
                        1 => Style::None,
                        2 => Style::Dashed,
                        _ => Style::Whole,
                    };
                    looks.outline.width = self.real(at + 3)?;
                    looks.outline.shade = self.shade(at + 7)?;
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
                4 => looks.inside = Inside { shade: self.shade(at + 3)?, texture: long(self.0, at + 6)? as u32, opaque: head & 0xC == 4 },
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
    /// The lower left of what the frame shows.
    low: Place,
    /// Points in the drawing's own unit.
    points: f32,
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
struct Drawing<'a, 'p, I: Imager> {
    record: Record<'a>,
    artist: Artist,
    view: View,
    imager: &'p mut I,
    looks: Looks,
    detail: Detail,
    /// Writes the texts.
    show: &'p mut dyn FnMut(&mut I::Page, Held),
}

/// What a line's or shape's edge is made of.
struct Traced<S> {
    /// Whether it is a line of two ends, not a curve that has edges.
    single: bool,
    path: Path<S>,
    ends: [Place; 2],
    /// Where the line comes from at its first end and goes to at its last.
    beside: [Place; 2],
    /// The corners of the arc that an end belongs to.
    arcs: [Option<[Place; 3]>; 2],
}

impl Illustrations {
    /// They are in the segment that begins with their seal. Its number is
    /// the next one that was free.
    pub fn new(segments: &[(u16, &[u8])], form: Form) -> Illustrations {
        let sealed = segments.iter().find(|s| s.1.starts_with(&SEAL.to_be_bytes()));
        let older = segments.iter().filter_map(|&(id, bytes)| {
            let words = words(bytes);
            Some((older_illustration::number(id, &words)?, older_illustration::later(&words).ok()?))
        });
        Illustrations { detail: Detail::default(), edition: Edition::Later, form, words: sealed.map_or(Vec::new(), |s| words(s.1)), older: older.collect() }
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
    pub fn draw(&self, picture: &mut Picture, points: &Points, area: Area, drawn: (Artist, u16), show: &mut dyn FnMut(&mut Picture, Held)) {
        match self.form {
            Form::Star | Form::Short => self.draw_in(Screen::viewpoint(picture, area, points), area, drawn, show),
            Form::Words if self.edition == Edition::Xws => self.draw_in(Screen::xws(picture, area, points), area, drawn, show),
            Form::Words => self.draw_in(Screen::new(picture, area, points), area, drawn, show),
            Form::Bytes => self.draw_in(GvxScreen::new(picture, area, points), area, drawn, show),
        }
    }

    fn draw_in<'w, W: Window<'w>>(&self, mut screen: W, area: Area, drawn: (Artist, u16), show: &mut dyn FnMut(&mut Picture, Held)) {
        let corner = W::corner(area);
        let zero = |scale: f32, low: Place, high: Place| {
            let at = [corner[0] - scale * low.x, corner[1] + scale * high.y];
            // ViewPoint has it on a whole pixel.
            W::zero(if self.form.is_viewpoint() { at.map(f32::round) } else { at }, area)
        };
        let Some(mut drawing) = self.drawing(&mut screen, corner, zero, drawn, show) else { return };
        drawing.detail = self.detail;
        // What came before the damage is shown.
        let _ = drawing.forms(0, DEEPEST);
        let _ = drawing.grid();
    }

    /// Prints a drawing whose frame has its lower left corner at a place of
    /// the imager's.
    pub fn print<I: Imager>(&self, imager: &mut I, corner: [f32; 2], drawn: (Artist, u16), show: &mut dyn FnMut(&mut I::Page, Held)) {
        if let Some(mut drawing) = self.drawing(imager, [0.0; 2], |scale, low, _| [corner[0] - scale * low.x, corner[1] + scale * low.y], drawn, show) {
            let _ = drawing.forms(0, DEEPEST);
        }
    }

    /// Begins a drawing. `from` is the place that the imager counts from,
    /// `zero` gives that of the drawing's own by its scale and corners.
    fn drawing<'p, I: Imager>(&'p self, imager: &'p mut I, from: [f32; 2], zero: impl FnOnce(f32, Place, Place) -> [f32; 2], (artist, number): (Artist, u16), show: &'p mut dyn FnMut(&mut I::Page, Held)) -> Option<Drawing<'p, 'p, I>> {
        let record = self.record(number).ok()?;
        let (low, high, unit) = (record.place(28).ok()?, record.place(32).ok()?, record.real(24).ok()?);
        let scale = I::scale(unit);
        Some(Drawing {
            record,
            artist,
            view: View { scale, corner: from, zero: zero(scale, low, high), low, points: unit / (INCH / 72.0) },
            imager,
            looks: Looks::new(),
            detail: Detail::Whole,
            show,
        })
    }
}

impl<'w, W: Window<'w>> Drawing<'_, '_, W> {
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
                    self.imager.pen().axes(middle, step.map(|step| if step < CLOSEST { 4.0 } else { step }));
                } else if looks & HOLDS != 0 && step.iter().all(|&step| step >= CLOSEST) {
                    self.imager.pen().grid([x, y], step);
                }
            }
            let corner = self.imager.point([x - SIZE, y - SIZE], [0.0; 2]);
            self.imager.pen().turned(corner, &ROWS);
        }
        Ok(())
    }
}

impl<I: Imager> Drawing<'_, '_, I> {
    fn spot(&self, place: Place) -> I::Spot {
        self.inside(self.view.shown(place))
    }

    /// From a place in the window.
    fn inside(&self, at: [f32; 2]) -> I::Spot {
        I::spot(at, self.view.corner)
    }

    fn forms(&mut self, list: usize, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        for at in self.record.list(list)? {
            self.record.looks(at, &mut self.looks)?;
            if self.detail == Detail::Outlines {
                self.looks.outlines(self.view.scale);
            }
            let group = matches!(self.record.word(at + 6)? & 0xF, 6 | 7);
            if group || !I::PAPER || self.looks.printed && self.imager.touches(self.reach(at)?) {
                self.form(at, deeper)?;
            }
        }
        Ok(())
    }

    /// The left, top, right and bottom of all that a shape may cover.
    fn reach(&self, at: usize) -> Result<[f32; 4]> {
        let r = self.record;
        let places = |from: usize, count: usize| (0..count).map(move |i| r.place(from + 4 * i)).collect::<Result<Vec<_>>>();
        let outline = &self.looks.outline;
        let kind = r.word(at + 6)? & 0xF;
        let list = if kind == 4 { r.list(at + 11)? } else { Vec::new() };
        let edges = if kind == 5 { r.list(at + 7)? } else { list };
        let mut held = match kind {
            0 | 4 => places(at + 7, 1)?,
            1 | 2 | 10 | 11 => places(at + 7, 2)?,
            3 | 8 => {
                let [a, b, c] = [r.place(at + 7)?, r.place(at + 11)?, r.place(at + 15)?];
                vec![a, b, c, Place { x: a.x + c.x - b.x, y: a.y + c.y - b.y }]
            }
            _ => Vec::new(),
        };
        for edge in edges {
            held.push(r.place(edge + 2)?);
            held.extend(places(edge + 7, [0, 1, 2, 3][usize::from(r.word(edge + 6)? & 3)])?);
        }
        let tips = outline.ends.iter().filter_map(|end| Some(tip(end.look)?.reach() * if end.by_width { outline.width } else { end.size }));
        let wide = match kind {
            0 => self.looks.marker.width,
            1 | 4 | 5 => tips.fold(outline.width, f32::max),
            _ => outline.width,
        } * self.view.scale;
        let all = held.into_iter().map(|place| self.view.at(place));
        Ok(all.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[left, top, right, bottom], [x, y]| [left.min(x - wide), top.min(y - wide), right.max(x + wide), bottom.max(y + wide)]))
    }

    fn form(&mut self, at: usize, depth: usize) -> Result<()> {
        let r = self.record;
        let place = |i: usize| r.place(at + 7 + 4 * i);
        match r.word(at + 6)? & 0xF {
            0 => self.marker(place(0)?),
            1 => {
                let [from, to] = [place(0)?, place(1)?];
                let path = Path { start: self.spot(from), steps: vec![Step::Line(self.spot(to))], closed: false };
                self.line(Traced { single: true, path, ends: [from, to], beside: [to, from], arcs: [None; 2] });
            }
            2 => self.rectangle(place(0)?, place(1)?, I::border, None),
            3 => {
                let corners = [place(0)?, place(1)?, place(2)?];
                let upright = |a: Place, b: Place| alike(a.x, b.x) || alike(a.y, b.y);
                if upright(corners[0], corners[1]) && upright(corners[1], corners[2]) {
                    self.rectangle(corners[0], corners[2], |width| width.max(I::LEAST), None);
                } else {
                    let corners = self.view.corners(corners).map(|p| self.inside(p));
                    self.shape(&Path::closed(corners[0], &corners[1..]), Cap::Flat, Join::Corner);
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
                    traced.path.closed = I::CLOSES;
                    self.shape(&traced.path, self.cap(), Join::Cut);
                }
            }
            6 => self.forms(at + 7, depth)?,
            7 => {
                // A cluster has looks of its own, and leaves those around it as they are.
                let looks = std::mem::replace(&mut self.looks, Looks::new());
                self.forms(at + 7, depth)?;
                self.looks = looks;
            }
            8 => self.ellipse([place(0)?, place(1)?, place(2)?]),
            10 => {
                let corners = [place(0)?, place(1)?];
                // The text begins inside of its margins.
                let [left, _, top, _] = self.looks.margins;
                let (x, y) = self.point(Place { x: corners[0].x + left, y: corners[0].y - top });
                let around = self.area(corners);
                self.rectangle(corners[0], corners[1], I::border, Some(Held::Text { node: Ref(r.word(at + 15)?), x, y, around }));
            }
            11 => {
                let corners = [place(0)?, place(1)?];
                let area = self.area(corners);
                self.rectangle(corners[0], corners[1], I::border, Some(Held::Image { node: Ref(r.word(at + 15)?), area }));
            }
            _ => {}
        }
        Ok(())
    }

    /// The pixel of a place, or one far outside of any page.
    fn point(&self, place: Place) -> (i32, i32) {
        const FAR: i32 = 1 << 24;
        let View { points, low, .. } = self.view;
        let (x, y) = self.imager.point(self.view.at(place), [points * place.x - points * low.x, points * place.y - points * low.y]);
        (x.clamp(-FAR, FAR), y.clamp(-FAR, FAR))
    }

    /// The pixels between two corners.
    fn area(&self, corners: [Place; 2]) -> Area {
        let [(x, y), (right, bottom)] = corners.map(|corner| self.point(corner));
        Area { x, y, width: right - x, height: bottom - y }
    }

    fn trace(&self, start: Place, edges: Vec<usize>) -> Result<Traced<I::Spot>> {
        let r = self.record;
        let mut from = start;
        let mut steps = Vec::new();
        let mut beside = None;
        let mut before = start;
        let mut arcs = [None; 2];
        for (n, at) in edges.into_iter().enumerate() {
            let end = r.place(at + 2)?;
            let to = self.spot(end);
            arcs[1] = None;
            let (first, last) = match r.word(at + 6)? & 0xF {
                0 => {
                    steps.push(Step::Line(to));
                    (end, from)
                }
                1 => {
                    let control = r.place(at + 7)?;
                    steps.push(Step::Conic(self.spot(control), to, r.real(at + 11)?));
                    (control, control)
                }
                2 => {
                    let controls = [r.place(at + 7)?, r.place(at + 11)?];
                    steps.push(Step::Bezier(self.spot(controls[0]), self.spot(controls[1]), to));
                    (controls[0], controls[1])
                }
                3 => {
                    let corners = [r.place(at + 7)?, r.place(at + 11)?, r.place(at + 15)?];
                    arcs[1] = Some(corners);
                    self.arc(from, corners, end, r.word(at + 19)? >> 15 != 0, &mut steps)
                }
                _ => return Err(damaged()),
            };
            beside = beside.or(Some(first));
            if n == 0 {
                arcs[0] = arcs[1];
            }
            (from, before) = (end, last);
        }
        let path = Path { start: self.spot(start), steps, closed: false };
        Ok(Traced { single: false, path, ends: [start, from], beside: [beside.unwrap_or(start), before], arcs })
    }

    /// A part of the ellipse that touches the sides of a parallelogram.
    /// Returns a place straight on from its first end, and one straight
    /// before its last.
    fn arc(&self, from: Place, corners: [Place; 3], end: Place, turned: bool, steps: &mut Vec<Step<I::Spot>>) -> (Place, Place) {
        let [p, q, r] = corners;
        let center = middle(p, r);
        // Half of its sides, the ellipse's axes.
        let across = Place { x: (q.x - p.x) / 2.0, y: (q.y - p.y) / 2.0 };
        let down = Place { x: (r.x - q.x) / 2.0, y: (r.y - q.y) / 2.0 };
        let area = across.x * down.y - across.y * down.x;
        if area == 0.0 {
            steps.push(Step::Line(self.spot(end)));
            return (end, from);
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
            Place { x: at.x - across.x * sin + down.x * cos, y: at.y - across.y * sin + down.y * cos }
        };
        let beside = (along(begin, from, 1.0), along(finish, end, -1.0));
        let place = |at: Place| self.view.shown(at);
        let arc = self.imager.arc(corners.map(place), if turned { Way::Up } else { Way::Down });
        arc.trace(place(from), place(end), |control, end, sharpness| steps.push(Step::Conic(self.inside(control), self.inside(end), sharpness)));
        beside
    }

    fn width(&self) -> f32 {
        self.view.scale * self.looks.outline.width
    }

    fn stroke(&mut self, path: &Path<I::Spot>, cap: Cap, join: Join) {
        self.pull(cap, join, |imager, line, ink| imager.stroke(path, line, ink));
    }

    /// Draws with the line that is set.
    fn pull(&mut self, cap: Cap, join: Join, draw: impl FnOnce(&mut I, Line<'_>, Ink)) {
        let outline = &self.looks.outline;
        let dashes: Vec<f32> = match outline.style {
            Style::Dashed => outline.dashes.iter().map(|len| len * (INCH / I::MICAS / self.imager.dashes())).collect(),
            Style::Whole | Style::None => Vec::new(),
        };
        draw(self.imager, Line { width: self.view.scale * outline.width, cap, join, dashes: &dashes }, Ink::Line(outline.shade));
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

    fn line(&mut self, traced: Traced<I::Spot>) {
        if !self.drawn() {
            return;
        }
        let Traced { single, mut path, ends, beside, arcs } = traced;
        let Outline { ends: looks, shade, .. } = self.looks.outline;
        let cap = self.cap();
        if cap != Cap::Flat {
            return self.along(&path, single, cap);
        }
        let width = self.width();
        // A line of two ends is made longer or shorter in the window, a curve in the drawing.
        let scale = if single { self.view.scale } else { 1.0 };
        // The last end goes on from where the first one went.
        let mut gone = None;
        let reach = [0, 1].map(|i| {
            let further = match (looks[i].look, tip(looks[i].look)) {
                (0, _) if width > I::LEAST => scale * self.looks.outline.width / 2.0,
                (_, Some(tip)) => -tip.shorter * (scale * self.tip_size(looks[i])),
                _ => return self.spot(ends[i]),
            };
            if single {
                let [end, beside] = [ends[i], beside[i]].map(|place| self.view.shown(place));
                let on = further_on(end, gone.unwrap_or(beside), further);
                gone = Some(on);
                self.inside(on)
            } else {
                let from = match arcs[i] {
                    Some(corners) if looks[i].look == 0 && !self.imager.aslant() => return self.spot(around(ends[i], beside[i], corners, further)),
                    // An arc's end goes on aslant: the workstation takes the
                    // way from the center for the way from the end.
                    Some([first, _, last]) if looks[i].look == 0 => {
                        let center = middle(first, last);
                        Place { x: center.x + beside[i].x - ends[i].x, y: center.y + beside[i].y - ends[i].y }
                    }
                    _ => beside[i],
                };
                let [x, y] = further_on([ends[i].x, ends[i].y], [from.x, from.y], further);
                self.spot(Place { x, y })
            }
        });
        let longer = [0, 1].map(|i| looks[i].look == 0 && arcs[i].is_some() && width > I::LEAST);
        let [first, last] = [0, 1].map(|i| if longer[i] { self.spot(ends[i]) } else { reach[i] });
        path.reach(first, last);
        if longer[0] {
            path.steps.insert(0, Step::Line(path.start));
            path.start = reach[0];
        }
        if longer[1] {
            path.steps.push(Step::Line(reach[1]));
        }
        self.along(&path, single, Cap::Flat);
        for i in 0..2 {
            if looks[i].look == 2 {
                if single && looks[0].look == looks[1].look {
                    continue;
                }
                self.imager.end(self.spot(ends[i]), width, Ink::Line(shade));
            } else if let Some(tip) = tip(looks[i].look) {
                let Some(turned) = self.turned(ends[i], beside[i], looks[i]) else { continue };
                let forms = tip.forms.iter().map(|form| outline(form, turned));
                for (n, form) in forms.enumerate() {
                    // Within a hollow tip lies a white one.
                    let ink = if n == 0 || DOUBLE.contains(&looks[i].look) { Ink::Line(shade) } else { Ink::White };
                    self.imager.fill(&form, ink);
                }
            }
        }
    }

    fn along(&mut self, path: &Path<I::Spot>, single: bool, cap: Cap) {
        match path.steps[..] {
            [Step::Line(end)] if single => self.pull(cap, Join::Cut, |imager, line, ink| imager.straight([path.start, end], line, ink)),
            _ => self.stroke(path, cap, Join::Cut),
        }
    }

    /// In the drawing's own points.
    fn tip_size(&self, end: End) -> f32 {
        if end.by_width { self.looks.outline.width } else { end.size }
    }

    /// Puts the places of a tip where a line ends, turned as the line goes.
    /// A line without a length has none.
    fn turned(&self, end: Place, beside: Place, look: End) -> Option<impl Fn(f32, f32) -> I::Spot + Copy + use<I>> {
        let view = self.view;
        let (x, y) = (end.x - beside.x, end.y - beside.y);
        let len = root(x * x + y * y);
        if len == 0.0 {
            return None;
        }
        let size = self.tip_size(look);
        let along = [x, y].map(|side| settled(settled(settled(side / len) * settled(size)) * settled(view.scale)));
        // A half tip of its own size stands on the side of the line.
        let aside = match (look.look, look.by_width || size == self.looks.outline.width) {
            (24 | 25, false) => (size - self.looks.outline.width) / 2.0 * if (look.look == 24) == (x > 0.0) { 1.0 } else { -1.0 },
            _ => 0.0,
        };
        let end = if aside == 0.0 { end } else { Place { x: end.x + 1.0, y: end.y + aside } };
        let (right, down) = (view.scale * end.x + settled(view.zero[0]), settled(view.zero[1]) - view.scale * end.y);
        Some(move |ahead: f32, left: f32| {
            I::spot([ahead * along[0] - left * along[1] + right, down - (ahead * along[1] + left * along[0])], view.corner)
        })
    }

    fn shape(&mut self, path: &Path<I::Spot>, cap: Cap, join: Join) {
        self.around(path, cap, join, None);
    }

    fn hold(&mut self, held: Option<Held>) {
        if let Some(held) = held {
            (self.show)(self.imager.page(), held);
        }
    }

    /// A shape around what it holds.
    fn around(&mut self, path: &Path<I::Spot>, cap: Cap, join: Join, held: Option<Held>) {
        if self.looks.inside.shown() {
            self.imager.fill(path, Ink::Inside(self.looks.inside));
        }
        self.hold(held);
        if self.drawn() {
            self.stroke(path, cap, join);
        }
    }

    /// A rectangle around what it holds, which is below its border on the
    /// screen and above it on paper.
    fn rectangle(&mut self, a: Place, b: Place, border: fn(f32) -> f32, held: Option<Held>) {
        let (below, above) = if I::PAPER { (None, held) } else { (held, None) };
        if I::LINED && above.is_some() {
            let style = std::mem::replace(&mut self.looks.outline.style, Style::None);
            self.boxed([a, b], border, below);
            self.looks.outline.style = style;
            if self.drawn() {
                self.stroke(&self.sides([a, b]), Cap::Flat, Join::Corner);
            }
        } else {
            self.boxed([a, b], border, below);
        }
        self.hold(above);
    }

    /// The line around a box between two corners.
    fn sides(&self, corners: [Place; 2]) -> Path<I::Spot> {
        let [a, b] = corners.map(|corner| self.view.at(corner));
        let [x, y, right, bottom] = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        let mut corners = [[x, bottom], [x, y], [right, y], [right, bottom]];
        corners.rotate_left(I::FIRST);
        if I::LINED {
            corners[3] = [0, 1].map(|i| corners[0][i] + corners[2][i] - corners[1][i]);
        }
        let corners = corners.map(|at| I::spot(at, [0.0; 2]));
        Path::closed(corners[0], &corners[1..])
    }

    /// The same as GlobalView for X dashes it on paper: from the lower right
    /// corner around to it, the last corner worked out from the others.
    fn dashed_sides(&self, corners: [Place; 2]) -> Path<I::Spot> {
        let [a, b] = corners.map(|corner| self.view.at(corner));
        let [x, y, right, bottom] = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        let corners = [[right, bottom], [x, bottom], [x, y], [right + x - x, bottom + y - bottom]].map(|at| I::spot(at, [0.0; 2]));
        Path { closed: false, ..Path::closed(corners[0], &corners[1..]) }
    }

    fn boxed(&mut self, places: [Place; 2], border: fn(f32) -> f32, held: Option<Held>) {
        let [a, b] = places.map(|place| self.view.at(place));
        let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
        let (width, height) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
        let style = self.looks.outline.style;
        if style == Style::Dashed {
            let sides = if I::LINED { self.dashed_sides(places) } else { self.sides(places) };
            return self.around(&sides, Cap::Flat, Join::Corner, held);
        }
        let thick = if self.looks.outline.width == 0.0 { 0.0 } else { border(self.width()) };
        let half = thick / 2.0;
        let ink = Ink::Line(self.looks.outline.shade);
        if style == Style::Whole && (width <= thick || height <= thick) {
            self.hold(held);
            return self.imager.rectangle([x - half, y - half], [width + thick, height + thick], ink);
        }
        if self.looks.inside.shown() {
            self.imager.rectangle([x, y], [width, height], Ink::Inside(self.looks.inside));
        }
        self.hold(held);
        if style == Style::Whole && thick > 0.0 {
            let (left, top, apart) = (x - half, y - half, self.imager.apart());
            let (across, up) = ([width + thick, thick], if apart { height - thick } else { height + thick });
            let from = if apart { y + half } else { top };
            self.imager.edges([[[left, top], across], [[left, top + height], across], [[left, from], [thick, up]], [[left + width, from], [thick, up]]], ink);
        }
    }

    /// The ellipse that touches the sides of a parallelogram.
    fn ellipse(&mut self, corners: [Place; 3]) {
        let all = self.view.corners(corners);
        let between = |a: [f32; 2], b: [f32; 2]| self.inside([0, 1].map(|i| (a[i] + b[i]) / 2.0));
        let steps = (0..4).map(|i| Step::Conic(self.inside(all[i]), between(all[i], all[(i + 1) % 4]), QUARTER)).collect();
        self.shape(&Path { start: between(all[3], all[0]), steps, closed: true }, Cap::Flat, Join::Corner);
    }

    fn marker(&mut self, at: Place) {
        let Marker { look, width, shade } = self.looks.marker;
        if self.artist == Artist::DocuTeam && shade.dark == 0.0 && !self.imager.draws_white_points() {
            return;
        }
        let [x, y] = self.view.at(at);
        let size = if width == 0.0 { I::POINT } else { (self.view.scale * width).max(I::LEAST) };
        let corner = [x - size / 2.0, y - size / 2.0];
        let mut ink = Ink::Line(shade);
        let covers = self.imager.covers();
        if look == 0 || look == 7 && covers || size < 3.0 * I::LEAST {
            self.imager.rectangle(corner, [size; 2], ink);
            if look == 7 {
                let quarter = size / 2.0 / 2.0;
                let white = if covers { Ink::White } else { Ink::Line(Shade::WHITE) };
                self.imager.rectangle([x - quarter, y - quarter], [size / 2.0; 2], white);
            }
            return;
        }
        // A small one is a picture.
        if size < I::SMALL {
            ink = Ink::Line(self.imager.small(shade));
            if self.imager.symbol(corner, size, look, ink) {
                return;
            }
        }
        let [x, y] = self.view.shown(at);
        let forms = |look: usize| symbols::POINTS.get(look).copied().unwrap_or(&[]).iter().copied();
        let place = |ahead: f32, up: f32| self.inside([x + ahead * size, y - up * size]);
        let paths: Vec<_> = match symbols::ring(look).filter(|_| covers) {
            Some((around, hole)) => {
                let hole = match hole {
                    symbols::Hole::Edges(form) => outline(form, place),
                    symbols::Hole::Arc { side: [from, to], corners } => {
                        let shown = |[ahead, up]: [f32; 2]| [x + ahead * size, y - up * size];
                        let mut steps = vec![Step::Line(self.inside(shown(to)))];
                        let arc = self.imager.arc(corners.map(shown), Way::Up);
                        arc.trace(shown(to), shown(from), |control, end, sharpness| steps.push(Step::Conic(self.inside(control), self.inside(end), sharpness)));
                        Path { start: self.inside(shown(from)), steps, closed: true }
                    }
                };
                let dot = forms(usize::from(look)).skip(1);
                let dot = dot.map(|form| (outline(form, place), ink));
                forms(around).map(|form| (outline(form, place), ink)).chain([(hole, Ink::White)]).chain(dot).collect()
            }
            None => forms(usize::from(look)).map(|form| (outline(form, place), ink)).collect(),
        };
        for (path, ink) in &paths {
            self.imager.fill(path, *ink);
        }
    }
}

/// The tips that are two behind one another.
const DOUBLE: std::ops::RangeInclusive<u8> = 21..=23;

fn middle(a: Place, b: Place) -> Place {
    Place { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }
}

/// So far on from the end of a line, away from the place beside it.
fn further_on(end: [f32; 2], beside: [f32; 2], further: f32) -> [f32; 2] {
    let (x, y) = (end[0] - beside[0], end[1] - beside[1]);
    let len = root(x * x + y * y);
    if len == 0.0 { end } else { [end[0] + further / len * x, end[1] + further / len * y] }
}

/// So far on around an arc from its end, away from the place beside it. The
/// corners are those of the arc's parallelogram.
fn around(end: Place, beside: Place, [first, corner, last]: [Place; 3], further: f32) -> Place {
    let [across, down] = [first, last].map(|from| [(corner.x - from.x) / 2.0, (corner.y - from.y) / 2.0]);
    let size = across[0] * down[1] - across[1] * down[0];
    if size == 0.0 {
        return end;
    }
    let [x, y] = [down[1] / size * further, across[1] / size * further];
    let turn = root(x * x + y * y);
    let back = root(1.0 + turn * turn);
    let center = middle(first, last);
    let on = |center: f32, end: f32, beside: f32| center + (end - center + turn * (end - beside)) / back;
    Place { x: on(center.x, end.x, beside.x), y: on(center.y, end.y, beside.y) }
}

/// Whether the workstation takes two places for one. It looks at the powers
/// of 2 in them and in their difference.
fn alike(a: f32, b: f32) -> bool {
    const NEAR: f32 = 1.0 / 1024.0;
    a == b || (a - b).abs() < a.abs().max(b.abs()).log2().floor().exp2() * NEAR
}

/// A number of a turn or a move as the workstation keeps it: one that is
/// nearly 0 or 1 is just that.
fn settled(number: f32) -> f32 {
    const NOTHING: f32 = 1.0 / 131_072.0;
    const ONE: f32 = 1.0 / 65_536.0;
    if number.abs() < NOTHING {
        0.0
    } else if (number.abs() - 1.0).abs() < ONE {
        number.signum()
    } else {
        number
    }
}

fn tip(look: u8) -> Option<symbols::Tip> {
    symbols::TIPS.get(usize::from(look.checked_sub(symbols::FIRST_TIP)?)).copied()
}

/// The outline of a symbol, with its places put where `at` says.
fn outline<S: Copy>(form: &[Edge], at: impl Fn(f32, f32) -> S) -> Path<S> {
    let steps: Vec<Step<S>> = form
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
