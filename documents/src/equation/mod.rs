//! Equations: a tree of parts in a segment of its own, each stored with its
//! size and the height of its axis, from which the parts in it get their
//! places.
mod older;
pub(super) use older::glyph as older_glyph;
mod symbol;
#[cfg(test)]
pub(super) mod tests;
#[cfg(test)]
pub(super) use older::tests as older_tests;

use super::draw::Picture;
use super::interpress::figure::Grid;
use super::older::Maker;
use super::screen_font::{Face, ScreenFonts};
use super::shape::Point;
use super::stroke::Area;
use super::text::BLACK;
use super::zone::Ref;
use super::{word, words, DocumentError, Result};
use symbol::{pixels, MICAS};
pub(super) use symbol::{Mark, Measure, Symbol};
use std::collections::HashSet;

const SEAL: [u8; 4] = [0xA7, 0x2E, 0x03, 0x00];
/// The segment of the page tree, which has the same seal.
const PAGES: u16 = 0;
/// Deeper than this no equation nests.
const DEEPEST: usize = 64;
/// No equation is drawn with more pieces.
const MOST: usize = 4096;
/// Nothing in an equation is farther away, in micas.
const FAR: i32 = 1 << 20;
/// The height of an axis is stored in this many parts of the height.
const WHOLE: i64 = 3200;

/// A place that others are reckoned from.
fn near(at: i32) -> Result<i32> {
    if at.abs() > FAR { Err(damaged()) } else { Ok(at) }
}

fn damaged() -> DocumentError {
    DocumentError::Damaged("an equation")
}

/// What an equation is measured in. The screen rounds every place in every
/// part; paper has them as they are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Pixels,
    Micas,
}

impl Unit {
    fn corner(self, pixel: Point) -> Point {
        match self {
            Unit::Pixels => pixel,
            Unit::Micas => Point { x: Grid::POINTS.micas(pixel.x), y: Grid::POINTS.micas(pixel.y) },
        }
    }

    fn of(self, micas: i32) -> i32 {
        match self {
            Unit::Pixels => pixels(micas),
            Unit::Micas => micas,
        }
    }

    /// As many as whole pixels are.
    fn whole(self, micas: i32) -> i32 {
        match self {
            Unit::Pixels => pixels(micas),
            Unit::Micas => pixels(micas) * MICAS,
        }
    }

    /// A symbol's width and height.
    fn size(self, symbol: &Measure) -> (i32, i32) {
        match self {
            Unit::Pixels => (symbol.width, symbol.height),
            Unit::Micas => (symbol.across, symbol.down),
        }
    }
}

/// How a screen draws a line one pixel wide that is wider than it is high.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slope {
    Even,
    /// From its first step up on it is a pixel to the left: GVWin's.
    Behind,
}

/// Something an equation is drawn with, by its corner.
#[derive(Debug, Clone, Copy)]
pub(super) enum Piece {
    /// A text of the document.
    Text(Ref, Point),
    Symbol(Measure, Point),
    /// The line over what a root is of.
    Over(Area),
    /// A field with nothing in it, which only the screen shows.
    Empty(Area),
    /// The slash of a fraction, from the lower left to the upper right.
    Slash { area: Area, thick: i32 },
    /// A character of an older equation, by the beginning of its line. Here
    /// and in a bar places are pixels on paper too. On the screen it is cut
    /// where its room ends, from one column to before another.
    Letter { face: Face, code: u16, at: Point, room: (i32, i32) },
    /// The line of an older fraction, or over something.
    Bar(Area),
}

impl Piece {
    /// Shows all but a text.
    pub fn draw(&self, picture: &mut Picture, fonts: &ScreenFonts, slope: Slope) {
        match *self {
            Piece::Text(..) => {}
            Piece::Over(area) | Piece::Bar(area) => picture.fill(area, BLACK),
            Piece::Letter { face, code, at, room: (from, to) } => {
                if let Some(glyph) = older_glyph(fonts, face, code) {
                    picture.stamp(&glyph, at.x, at.y - glyph.ascent, from..to);
                }
            }
            Piece::Empty(area) => {
                for y in area.y..area.y + area.height {
                    for x in (area.x..area.x + area.width).filter(|x| (x + y) % 2 == 0) {
                        picture.set(x, y, BLACK);
                    }
                }
            }
            Piece::Slash { area, .. } => thin(picture, Point { x: area.x, y: area.y + area.height - 1 }, Point { x: area.x + area.width - 1, y: area.y }, slope),
            Piece::Symbol(symbol, at) => {
                if let Symbol::Across | Symbol::Down = symbol.symbol {
                    return picture.fill(Area { x: at.x, y: at.y, width: symbol.width, height: symbol.height }, BLACK);
                }
                for (code, right, down) in symbol.pieces() {
                    let Some(glyph) = fonts.glyph(symbol.face, code) else { continue };
                    picture.stamp(&glyph, at.x + right - glyph.columns().start, at.y + down, ..);
                }
                let middle = Point { x: at.x + 6, y: at.y + symbol.height / 2 };
                match symbol.mark() {
                    None | Some((Mark::None, _)) => {}
                    Some((Mark::Ring, across)) => ring(picture, middle, across / 2),
                    Some((Mark::Slash, across)) => {
                        let [right, up] = [0.866, 0.5].map(|way: f32| ((way * across as f32).round() as i32 + 1) / 2);
                        thin(picture, Point { x: middle.x - right, y: middle.y + up }, Point { x: middle.x + right, y: middle.y - up }, slope);
                    }
                }
            }
        }
    }
}

/// A line one pixel wide.
fn thin(picture: &mut Picture, from: Point, to: Point, slope: Slope) {
    let (across, up) = (to.x - from.x, from.y - to.y);
    let long = across.max(up).max(1);
    // What is halfway between two stays with the one it comes from.
    let part = |n: i32, of: i32| ((2 * i64::from(n) * i64::from(of) + i64::from(long) - 1) / (2 * i64::from(long))) as i32;
    for n in 0..=long {
        let risen = part(n, up);
        let back = i32::from(slope == Slope::Behind && across > up && risen > 0);
        picture.set(from.x + part(n, across) - back, from.y - risen, BLACK);
    }
}

/// A circle one pixel wide.
fn ring(picture: &mut Picture, middle: Point, radius: i32) {
    let (mut along, mut out, mut over) = (0, radius, 3 - 2 * radius);
    while along <= out {
        for (x, y) in [(along, out), (out, along)] {
            for (x, y) in [(x, y), (-x, y), (x, -y), (-x, -y)] {
                picture.set(middle.x + x, middle.y + y, BLACK);
            }
        }
        if over < 0 {
            over += 4 * along + 6;
        } else {
            over += 4 * (along - out) + 10;
            out -= 1;
        }
        along += 1;
    }
}

/// The equations of a document.
pub(super) enum Equations {
    Later(Parts),
    /// The words of the page tree they are in.
    Older(Vec<u16>, Maker),
}

/// The parts of the later equations.
pub(super) struct Parts {
    words: Vec<u16>,
}

/// One part of an equation.
#[derive(Clone, Copy)]
struct Part<'a> {
    kind: u16,
    data: &'a [u16],
    width: i32,
    height: i32,
    /// How far down its axis is.
    axis: i32,
}

impl Part<'_> {
    fn word(&self, at: usize) -> Result<u16> {
        word(self.data, at)
    }

    /// A gap in micas, which may be negative.
    fn gap(&self, at: usize) -> Result<i32> {
        Ok((self.word(at)? as i16).into())
    }

    /// A longer one, not so far that places could get out of range.
    fn long(&self, at: usize) -> Result<i32> {
        Ok(((i32::from(self.word(at + 1)?) << 16) | i32::from(self.word(at)?)).clamp(-FAR, FAR))
    }

    fn below(&self) -> i32 {
        self.height - self.axis
    }
}

/// How something shorter lies beside something longer.
fn aligned(how: u16, spare: i32) -> i32 {
    match how {
        0 => 0,
        1 => spare / 2,
        _ => spare,
    }
}

/// Moves places so that none is left of or above the corner.
fn cornered<const N: usize>(mut places: [(i32, i32); N]) -> [(i32, i32); N] {
    let left = places.iter().map(|p| p.0).min().unwrap_or(0).min(0);
    let top = places.iter().map(|p| p.1).min().unwrap_or(0).min(0);
    for place in &mut places {
        *place = (place.0 - left, place.1 - top);
    }
    places
}

/// A walk through one equation.
struct Walk<'a> {
    equations: &'a Parts,
    fonts: &'a ScreenFonts,
    unit: Unit,
    seen: HashSet<u16>,
    pieces: Vec<Piece>,
}

impl Equations {
    /// Those of the later form, which have a segment of their own.
    pub fn later(segments: &[(u16, &[u8])]) -> Equations {
        Equations::Later(Parts { words: segments.iter().find(|s| s.0 != PAGES && s.1.starts_with(&SEAL)).map_or(Vec::new(), |s| words(s.1)) })
    }

    /// What an equation is drawn with when its corner is at a pixel.
    pub fn pieces(&self, at: u16, corner: Point, unit: Unit, fonts: &ScreenFonts) -> Vec<Piece> {
        match self {
            Equations::Older(words, maker) => {
                let mut pieces = older::pieces(words, at, corner, fonts);
                if (*maker, unit) == (Maker::Star, Unit::Pixels) {
                    pieces.iter_mut().for_each(|piece| older::begin_in_room(piece, fonts));
                }
                pieces
            },
            Equations::Later(parts) => parts.pieces(at, unit.corner(corner), unit, fonts),
        }
    }
}

impl Parts {

    /// The words of a node after its length.
    fn node(&self, at: u16) -> Result<&[u16]> {
        const SEGMENT: usize = 8192;
        const HEAD: usize = 2;
        let segments = word(&self.words, 7)?;
        if !segments.is_power_of_two() {
            return Err(damaged());
        }
        let segment = at & (segments - 1);
        let start = usize::from(segment) * SEGMENT + usize::from((at - segment) >> 3);
        let len = usize::from(word(&self.words, start)?);
        self.words.get(start + HEAD..start + len).ok_or_else(damaged)
    }

    fn part(&self, at: u16) -> Result<Part<'_>> {
        let part = Part { kind: 0, data: self.node(at)?, width: 0, height: 0, axis: 0 };
        let kind = part.word(0)? >> 8;
        let (width, height) = (part.long(2)?, part.long(4)?);
        if width < 0 || height < 0 {
            return Err(damaged());
        }
        // The last bits of the axis are beside other things of each kind.
        let last = match kind {
            20 => part.word(13)? >> 7,
            23 => part.word(12)? >> 4,
            25 => part.word(12)? >> 8,
            26 => part.word(11)? >> 8,
            27 | 31..=33 => part.word(19)? >> 8,
            30 => part.word(22)? >> 8,
            34 => part.word(13)? >> 8,
            35 => part.word(16)? >> 8,
            _ => 0,
        } & 31;
        let share = if kind == 19 { WHOLE / 2 } else { i64::from(part.word(8)?) * 32 + i64::from(last) };
        let axis = ((share * i64::from(height) + WHOLE / 2) / WHOLE) as i32;
        Ok(Part { kind, width, height, axis, ..part })
    }

    fn pieces(&self, at: u16, corner: Point, unit: Unit, fonts: &ScreenFonts) -> Vec<Piece> {
        let mut walk = Walk { equations: self, fonts, unit, seen: HashSet::new(), pieces: Vec::new() };
        // What is damaged is left out.
        let _ = walk.part(at, corner, 0);
        walk.pieces
    }
}

impl<'a> Walk<'a> {
    fn measure(&self, symbol: Symbol, length: i32, weight: u16) -> Measure {
        Measure::new(symbol, length, weight, self.fonts)
    }

    /// The part a word names, if it names one.
    fn named(&self, part: &Part<'_>, at: usize) -> Result<Option<(u16, Part<'a>)>> {
        let name = part.word(at)?;
        if name == 0 { Ok(None) } else { Ok(Some((name, self.equations.part(name)?))) }
    }

    fn needed(&self, part: &Part<'_>, at: usize) -> Result<(u16, Part<'a>)> {
        self.named(part, at)?.ok_or_else(damaged)
    }

    fn part(&mut self, at: u16, corner: Point, depth: usize) -> Result<()> {
        if depth > DEEPEST || self.pieces.len() > MOST || !self.seen.insert(at) {
            return Err(damaged());
        }
        let part = self.equations.part(at)?;
        let unit = self.unit;
        let (deeper, moved) = (depth + 1, |(x, y): (i32, i32)| Point { x: corner.x + unit.of(x), y: corner.y + unit.of(y) });
        match part.kind {
            19 => match part.word(10)? {
                0 => Ok(()),
                inner => self.part(inner, corner, deeper),
            },
            20 if part.word(13)? & 0x8000 == 0 => {
                if unit == Unit::Pixels {
                    let [width, height] = [part.width, part.height].map(|size| (pixels(size) - 2).max(0));
                    self.pieces.push(Piece::Empty(Area { x: corner.x + 1, y: corner.y + 1, width, height }));
                }
                Ok(())
            }
            20 => self.row(&part, corner, deeper),
            23 => {
                let [(upper, over), (lower, under)] = [self.needed(&part, 10)?, self.needed(&part, 11)?];
                let looks = part.word(12)?;
                let width = over.width.max(under.width);
                let bar = self.measure(Symbol::Across, width, part.word(15)?);
                let places = [
                    (0, 0),
                    (aligned(looks >> 14, width - over.width), -(part.gap(13)? + over.height)),
                    (aligned(looks >> 12 & 3, width - under.width), part.gap(14)? + bar.down),
                ];
                let [line, over, under] = cornered(places).map(moved);
                self.part(upper, over, deeper)?;
                self.pieces.push(Piece::Symbol(bar, line));
                self.part(lower, under, deeper)
            }
            25 => {
                self.pieces.push(Piece::Text(Ref(part.word(10)?), corner));
                Ok(())
            }
            26 => self.bracketed(&part, corner, deeper),
            27 => self.block(&part, corner, deeper),
            30 => {
                let (base, of) = self.needed(&part, 18)?;
                let middle = of.height / 2;
                let mut places = [(0, 0); 5];
                let mut names = [0, 0, base, 0, 0];
                let first = self.named(&part, 10)?.map_or(0, |(_, p)| p.width);
                // Those above come first, then what they stand at.
                for (n, at, slot) in [(0, 10, 0), (1, 12, 3), (2, 14, 1), (3, 16, 4)] {
                    let Some((name, script)) = self.named(&part, at)? else { continue };
                    let gap = part.gap(at + 1)?;
                    // On the screen both at the left begin where the upper one does, on paper both
                    // end at what they stand at.
                    let out = if unit == Unit::Pixels { first } else { script.width };
                    let x = if n < 2 { -out - part.gap(19)? } else { part.gap(20)? + of.width };
                    let y = if n % 2 == 0 { middle - gap - script.height } else { middle + gap };
                    names[slot] = name;
                    places[slot] = (x, y);
                }
                for (name, place) in names.into_iter().zip(cornered(places).map(moved)) {
                    if name != 0 {
                        self.part(name, place, deeper)?;
                    }
                }
                Ok(())
            }
            31..=33 => self.summed(&part, corner, deeper),
            34 => self.root(&part, corner, deeper),
            35 => {
                /// Above and below the higher of the two.
                const BEYOND: i32 = 106;
                let [(first, left), (last, right)] = [self.needed(&part, 10)?, self.needed(&part, 11)?];
                let axis = left.axis.max(right.axis) + BEYOND;
                let high = left.below().max(right.below()) + axis + BEYOND;
                let h = high.min(28000) as f32;
                let wide = (h * (0.4 - 0.2 * (h / 28000.0))).round().max(1.0) as i32;
                let places = [(0, 0), (-(part.gap(12)? + left.width), axis - left.axis), (part.gap(13)? + wide, axis - right.axis)];
                let [slash, left, right] = cornered(places).map(moved);
                self.part(first, left, deeper)?;
                let area = Area { x: slash.x, y: corner.y, width: unit.of(wide), height: unit.of(high) };
                self.pieces.push(Piece::Slash { area, thick: part.word(14)?.into() });
                self.part(last, right, deeper)
            }
            _ => Ok(()),
        }
    }

    /// Parts beside each other, their axes in one line.
    fn row(&mut self, row: &Part<'_>, corner: Point, depth: usize) -> Result<()> {
        let mut parts = Vec::new();
        let mut next = row.word(10)?;
        while next != 0 {
            let part = self.equations.part(next)?;
            parts.push((next, part));
            next = part.word(7)?;
            if parts.len() > usize::from(u16::MAX) >> 3 {
                return Err(damaged());
            }
        }
        let above = parts.iter().map(|(_, p)| self.unit.whole(p.axis)).max().unwrap_or(0);
        let mut x = 0;
        for (name, part) in parts {
            self.part(name, Point { x: corner.x + self.unit.of(x), y: corner.y + above - self.unit.whole(part.axis) }, depth)?;
            x = near(x + pixels(part.width) * MICAS + row.gap(14)?)?;
        }
        Ok(())
    }

    /// A part with signs at its left and right, above and below it.
    fn bracketed(&mut self, part: &Part<'_>, corner: Point, depth: usize) -> Result<()> {
        let (name, held) = self.needed(part, 10)?;
        let unit = self.unit;
        let inner = Point { x: corner.x + unit.of(part.gap(12)?), y: corner.y + unit.of(part.gap(13)?) };
        self.part(name, inner, depth)?;
        let (high, middle) = if part.word(11)? >> 13 == 1 {
            (held.axis.max(held.below()) * 2, unit.of(held.axis))
        } else {
            (held.height, unit.of(held.height) / 2)
        };
        for (n, length) in [high, high, held.width, held.width].into_iter().enumerate() {
            let sign = part.word(14 + 2 * n)?;
            let Some(symbol) = Symbol::numbered(sign >> 8 & 31) else { continue };
            let sign = self.measure(symbol, length, sign >> 6);
            let (width, height) = unit.size(&sign);
            let edge = unit.of(part.gap(22 + n)?);
            let x = inner.x + (unit.of(held.width) - width) / 2;
            let y = inner.y + middle - height / 2;
            let place = match n {
                0 => Point { x: corner.x + edge, y },
                1 => Point { x: corner.x + unit.of(part.width) - edge - width, y },
                2 => Point { x, y: corner.y + edge },
                _ => Point { x, y: corner.y + unit.of(part.height) - edge - height },
            };
            self.pieces.push(Piece::Symbol(sign, place));
        }
        Ok(())
    }

    /// Rows and columns.
    fn block(&mut self, block: &Part<'_>, corner: Point, depth: usize) -> Result<()> {
        /// No row or column is thinner.
        const LEAST: i32 = 70;
        let (columns, rows) = (usize::from(block.word(10)?), usize::from(block.word(11)?));
        let table = self.equations.node(block.word(16)?)?;
        // The columns and the first row itself, then each row's parts and the row after it.
        let entry = |row: usize, column: usize| word(table, (row * (columns + 1) + column) * 2);
        let mut cells = Vec::new();
        for row in 1..=rows {
            for column in 0..columns {
                let name = entry(row, column)?;
                cells.push((name, self.equations.part(name)?));
            }
        }
        let widths: Vec<i32> = (0..columns).map(|c| cells.iter().skip(c).step_by(columns).map(|(_, p)| p.width).max().unwrap_or(0).max(LEAST)).collect();
        let mut top = 0;
        for row in 0..rows {
            let of = &cells[row * columns..(row + 1) * columns];
            let looks = entry(row, columns)?;
            let on_axis = looks & 0x8000 != 0;
            let above = of.iter().map(|(_, p)| p.axis).max().unwrap_or(0);
            let high = if on_axis { above + of.iter().map(|(_, p)| p.below()).max().unwrap_or(0) } else { of.iter().map(|(_, p)| p.height).max().unwrap_or(0).max(LEAST) };
            let mut left = 0;
            for (column, (name, part)) in of.iter().enumerate() {
                let x = left + aligned(entry(0, column)? & 7, widths[column] - part.width);
                let y = top + if on_axis { above - part.axis } else { aligned(looks & 7, high - part.height) };
                self.part(*name, Point { x: corner.x + self.unit.of(x), y: corner.y + self.unit.of(y) }, depth)?;
                left = near(left + widths[column] + block.long(12)?)?;
            }
            top = near(top + high + block.long(14)?)?;
        }
        Ok(())
    }

    /// A sum, a product or an integral with its limits.
    fn summed(&mut self, part: &Part<'_>, corner: Point, depth: usize) -> Result<()> {
        let [(upper, over), (lower, under), (body, of)] = [self.needed(part, 10)?, self.needed(part, 11)?, self.needed(part, 12)?];
        let number = part.word(17)?;
        let symbol = Symbol::numbered(number).ok_or_else(damaged)?;
        // An integral has its limits at its right, a sum above and below.
        let beside = !matches!(symbol, Symbol::Sum | Symbol::Product);
        let (first, half, high) = if part.word(19)? >> 13 == 1 {
            let half = of.axis.max(of.below());
            (of.axis, half, half * 2)
        } else {
            (of.height / 2, of.height / 2, of.height)
        };
        let high = if high == 0 { 212 } else { high };
        let length = if beside { high + 353 + (over.height + under.height) / 2 } else { high * 3 / 2 };
        let symbol = self.measure(symbol, length, part.word(16)?);
        let hidden = high > symbol.down;
        let along = symbol.down / 2 - if hidden { half } else { first };
        let (over, under) = if beside {
            ((part.gap(13)? + symbol.across, -over.height / 2), (part.gap(14)? + symbol.across, symbol.down - under.height / 2))
        } else {
            (((symbol.across - over.width) / 2, -(part.gap(13)? + over.height)), ((symbol.across - under.width) / 2, part.gap(14)? + symbol.down))
        };
        let [sign, over, under, mut inner] = cornered([(0, 0), over, under, (part.gap(15)? + symbol.across, along)]);
        if hidden {
            inner.1 += half - first;
        }
        let [sign, over, under, inner] = [sign, over, under, inner].map(|(x, y)| Point { x: corner.x + self.unit.of(x), y: corner.y + self.unit.of(y) });
        self.part(upper, over, depth)?;
        self.part(lower, under, depth)?;
        self.part(body, inner, depth)?;
        self.pieces.push(Piece::Symbol(symbol, sign));
        Ok(())
    }

    fn root(&mut self, part: &Part<'_>, corner: Point, depth: usize) -> Result<()> {
        /// No root is lower on the screen.
        const LEAST: i32 = 282;
        /// How thick its line is, by its weight.
        const THICK: [i32; 4] = [18, 36, 71, 141];
        let (radicand, of) = self.needed(part, 10)?;
        let looks = part.word(12)?;
        let weight = looks & 0x7FFF;
        let thick = THICK[usize::from(weight & 3)];
        let gap = part.long(14)?;
        let needed = thick + (gap + of.height).max(0);
        let sign = self.measure(Symbol::Root, if self.unit == Unit::Pixels { needed.max(LEAST) } else { needed }, weight);
        let degree = if looks & 0x8000 != 0 { Some(self.needed(part, 11)?) } else { None };
        let inside = part.long(16)?;
        let place = match &degree {
            None => (0, 0),
            Some((_, degree)) => {
                let above = match sign.down {
                    ..210 => 0,
                    210..=1270 => sign.down - sign.down / 2,
                    _ => 576,
                };
                (-(part.long(20)? + degree.width), sign.down - (above + part.long(18)? + degree.height))
            }
        };
        let [hook, inner, place] = cornered([(-sign.across, 0), (inside, thick + gap), place]);
        let unit = self.unit;
        let moved = |(x, y): (i32, i32)| Point { x: corner.x + unit.of(x), y: corner.y + unit.of(y) };
        if let Some((name, _)) = degree {
            self.part(name, moved(place), depth)?;
        }
        let from = moved(hook);
        self.pieces.push(Piece::Symbol(sign, from));
        match unit {
            Unit::Pixels => {
                let nearest = |at: i32| (at + MICAS / 2).div_euclid(MICAS);
                let begin = from.x + sign.width - 1;
                self.pieces.push(Piece::Over(Area { x: begin, y: from.y, width: corner.x + pixels(part.width) - begin, height: pixels(thick) }));
                self.part(radicand, Point { x: corner.x + nearest(inner.0), y: corner.y + nearest(inner.1) }, depth)
            }
            Unit::Micas => {
                /// The line begins in the hook, and what is under it goes along.
                const IN: i32 = 16;
                self.pieces.push(Piece::Over(Area { x: from.x + sign.across - IN, y: from.y, width: inside + of.width + IN, height: thick }));
                self.part(radicand, moved((inner.0 - IN, inner.1)), depth)
            }
        }
    }
}
