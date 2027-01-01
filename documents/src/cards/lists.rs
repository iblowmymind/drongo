//! What the other kinds of cards show: the lines between a browser's links,
//! a table of cards, and the outline of a document.

use super::super::{DocumentError, Result};
use super::file::{File, Place, Unit};
use super::walk::{Spot, Style};
use super::{color, kind, named, target, Font, Kind, Pen, Text, Tip, Yes, BODIES, NAME_COLOR, NODE, TARGET};
use std::collections::HashMap;

/// The names of the cards, by their areas.
type Names = HashMap<u16, Vec<u16>>;

/// The parts of a kind's own data, by their numbers in the unit that a card
/// names.
fn part(file: &File, node: Unit, at: usize) -> Result<Option<Place>> {
    const OWN: usize = 28;
    match node.place(OWN)? {
        Some(own) => file.unit(own)?.place(at),
        None => Ok(None),
    }
}

/// The name of a card and its color.
fn name(file: &File, card: u16, names: &Names) -> Result<(Vec<u16>, Yes)> {
    Ok((named(file, names, card)?, color(file.unit((card, NODE))?, NAME_COLOR)?))
}

/// The type of a link, by its frame, and the card it leads to.
fn link_of(file: &File, body: Place) -> Result<Option<(u16, u16)>> {
    let Some(target) = target(file.unit(body)?)? else { return Ok(None) };
    let target = file.unit(target)?;
    Ok(Some(target.word(0)?).zip(target.place(TARGET)?.map(|(to, _)| to)))
}

/// Those of every link on a card.
fn leads(file: &File, card: u16) -> Result<Vec<(u16, u16)>> {
    let bodies = file.list(file.unit((card, NODE))?.place(BODIES)?)?;
    bodies.into_iter().filter_map(|body| link_of(file, body).transpose()).collect()
}

/// A line from one link of a browser to another.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    pub ends: [Spot; 2],
    /// How many lines are between the same two before it.
    pub beside: i32,
    pub pen: Pen,
}

/// The lines of a browser, and where they have their arrowheads.
#[derive(Debug, Clone)]
pub(super) struct Edges {
    pub edges: Vec<Edge>,
    pub tip: Tip,
}

impl Edges {
    pub fn read(file: &File, node: Unit) -> Result<Edges> {
        const EDGES: usize = 0;
        const OPTIONS: usize = 4;
        const COUNT: usize = 3;
        const FIRST: usize = 4;
        const EDGE: usize = 12;
        const SHOWN: u16 = 0x4000;
        const BESIDE: u16 = 0x3FFF;
        const LOOK: usize = 2;
        const TYPES: usize = 7;
        const TYPE: usize = 6;
        const WIDTH: i32 = 1;
        let (Some(edges), Some(options)) = (part(file, node, EDGES)?, part(file, node, OPTIONS)?) else {
            return Ok(Edges { edges: Vec::new(), tip: Tip::None });
        };
        let (edges, options) = (file.unit(edges)?, file.unit(options)?);
        let types = (0..usize::from(options.word(TYPES)?))
            .map(|n| {
                let entry = options.from(TYPES + 1 + TYPE * n)?;
                let style = match entry.word(1)? >> 14 {
                    0 => Style::Solid,
                    1 => Style::Dashed,
                    2 => Style::Dotted,
                    _ => Style::DashedAndDotted,
                };
                Ok((entry.word(0)?, Pen { width: WIDTH, style, color: color(entry, 2)? }))
            })
            .collect::<Result<HashMap<_, _>>>()?;
        let edges = (0..usize::from(edges.word(COUNT)?))
            .map(|n| {
                let entry = edges.from(FIRST + EDGE * n)?;
                let look = entry.word(0)?;
                let pen = types.get(&entry.word(5)?).filter(|_| look & SHOWN != 0);
                let ends = [entry.spot(1)?, entry.spot(3)?];
                Ok(pen.map(|&pen| Edge { ends, beside: i32::from(look & BESIDE), pen }))
            })
            .filter_map(Result::transpose)
            .collect::<Result<_>>()?;
        let tip = match options.word(LOOK)? >> 12 & 3 {
            0 => Tip::Middle,
            1 => Tip::End,
            _ => Tip::None,
        };
        Ok(Edges { edges, tip })
    }
}

impl Edge {
    /// Where a line that isn't the only one between two links turns.
    pub fn turn(&self) -> Option<Spot> {
        const APART: i64 = 10;
        let [from, to] = self.ends;
        let (left, right) = if from.0 > to.0 { (to, from) } else { (from, to) };
        let (across, down) = (i64::from(right.0 - left.0), i64::from(right.1 - left.1));
        let len = ((across * across + down * down) as f64).sqrt().round() as i64;
        if self.beside == 0 {
            return None;
        }
        if len == 0 {
            return Some(from);
        }
        let by = match self.beside % 2 {
            0 => i64::from(self.beside / 2) * APART,
            _ => -i64::from((self.beside + 1) / 2) * APART,
        };
        Some(((from.0 + to.0) / 2 + (by * down / len) as i32, (from.1 + to.1) / 2 - (by * across / len) as i32))
    }
}

/// A table of cards, a row for each.
#[derive(Debug, Clone)]
pub(super) struct Table {
    pub font: Font,
    /// The first column has the cards' names.
    pub is_named: bool,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone)]
pub(super) struct Column {
    pub width: i32,
    pub title: Vec<u16>,
}

#[derive(Debug, Clone)]
pub(super) struct Row {
    /// The kind of card it is about.
    pub kind: Kind,
    pub cells: Vec<Vec<u16>>,
    pub color: Yes,
}

impl Table {
    pub fn read(file: &File, node: Unit, names: &Names) -> Result<Table> {
        const OPTIONS: usize = 2;
        const FIRST: usize = 6;
        const NAMED: usize = 3;
        const COUNT: usize = 6;
        const COLUMN: usize = 6;
        const NEXT: usize = 0;
        const CARD: usize = 6;
        const CELLS: usize = 10;
        const NAME: &str = "Name";
        const WIDEST: i64 = 32_000;
        let Some(options) = part(file, node, OPTIONS)? else { return Ok(Table { font: Font::SYSTEM, is_named: false, columns: Vec::new(), rows: Vec::new() }) };
        let options = file.unit(options)?;
        // Each with its place on the card, 0 for one that isn't shown.
        let mut shown = Vec::new();
        for n in 0..usize::from(options.word(COUNT)?) {
            let column = options.from(COUNT + 1 + COLUMN * n)?;
            let place = column.word(5)?;
            if place != 0 {
                shown.push((place, n, Column { width: column.number(2)?, title: file.item(column.word(1)?)? }));
            }
        }
        shown.sort_by_key(|&(place, ..)| place);
        if shown.iter().any(|(.., column)| column.width < 0) || shown.iter().map(|(.., column)| i64::from(column.width)).sum::<i64>() > WIDEST {
            return Err(DocumentError::Damaged("the columns of a table"));
        }
        let is_named = options.word(NAMED)? != 0;
        let mut rows = Vec::new();
        let first = part(file, node, FIRST)?;
        let mut next = first;
        while let Some(place) = next {
            if rows.len() > usize::from(u16::MAX) {
                return Err(DocumentError::Damaged("the rows of a table"));
            }
            let row = file.unit(place)?;
            if let Some((card, _)) = row.place(CARD)? {
                let (name, color) = name(file, card, names)?;
                let count = usize::from(row.word(CELLS)?);
                let cells = shown.iter().map(|&(_, n, _)| if n < count { cell(file, row.from(CELLS + 1 + COLUMN * n)?) } else { Ok(Vec::new()) });
                rows.push(Row { kind: kind(file, card)?, cells: is_named.then_some(Ok(name)).into_iter().chain(cells).collect::<Result<_>>()?, color });
            }
            next = row.place(NEXT)?.filter(|&next| Some(next) != first);
        }
        let named = is_named.then_some(Column { width: options.number(NAMED + 1)?, title: NAME.bytes().map(u16::from).collect() });
        Ok(Table { font: Font::read(options, 0)?, is_named, columns: named.into_iter().chain(shown.into_iter().map(|(.., column)| column)).collect(), rows })
    }
}

/// What a card has for an item.
fn cell(file: &File, cell: Unit) -> Result<Vec<u16>> {
    const KIND: usize = 1;
    const VALUE: usize = 2;
    let value = [cell.word(VALUE)?, cell.word(VALUE + 1)?, cell.word(VALUE + 2)?, cell.word(VALUE + 3)?];
    let text = match cell.word(KIND)? & 3 {
        1 => return file.string(cell.place(VALUE)?),
        2 => number(value),
        3 => date(value),
        _ => String::new(),
    };
    Ok(text.bytes().map(u16::from).collect())
}

/// A number in decimal digits: its sign, the power of ten of the first digit,
/// and 13 of them.
fn number([first, rest @ ..]: [u16; 4]) -> String {
    const MIDDLE: i32 = 0x200;
    const DIGITS: i32 = 13;
    let digits: String = [first & 0xF].into_iter().chain(rest.into_iter().flat_map(|word| [word >> 12, word >> 8 & 0xF, word >> 4 & 0xF, word & 0xF])).map(|digit| char::from(b'0' + digit.min(9) as u8)).collect();
    if first & 0xF == 0 {
        return "0".into();
    }
    let sign = if first & 0x4000 != 0 { "-" } else { "" };
    let power = i32::from(first >> 4 & 0x3FF) - MIDDLE;
    let (whole, rest) = digits.split_at(if (0..DIGITS).contains(&power) { power as usize + 1 } else { 1 });
    let rest = rest.trim_end_matches('0');
    if (0..DIGITS).contains(&power) {
        let point = if rest.is_empty() { "" } else { "." };
        return format!("{sign}{whole}{point}{rest}");
    }
    format!("{sign}{whole}.{}E{power}", if rest.is_empty() { "0" } else { rest })
}

/// A year, then a day, and a time, as far as they were given.
fn date([year, day, time, _]: [u16; 4]) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const NONE: u16 = 0x7FFF;
    if year == NONE {
        return String::new();
    }
    let month = MONTHS.get(usize::from(day >> 12)).copied().unwrap_or_default();
    let date = (day >> 7 & 0x1F) + 1;
    match time & 0xF {
        0 => format!("{year}"),
        1 => format!("{month} {year}"),
        2 => format!("{month} {date} {year}"),
        _ => format!("{month} {date} {year} {}:{:02}:{:02}", day & 0x7F, time >> 10, time >> 4 & 0x3F),
    }
}

/// A line of the outline that a document is made from.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    /// How many cards are above it.
    pub depth: i32,
    pub number: Vec<u16>,
    pub name: Text,
    pub mark: Mark,
}

/// What stands before a line of an outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// It leads to no other cards.
    None,
    /// Those it leads to are shown under it.
    Open,
    /// They are not.
    Closed,
    /// Its link is of a type that the table of contents leaves out.
    Aside,
}

/// What a document does with the cards that links of a type lead to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    None,
    Aside,
    Contents,
}

/// Which cards a document takes in.
struct Range {
    /// How many levels of them, if not all.
    deepest: Option<u16>,
    links: Vec<(u16, Use)>,
}

impl Range {
    fn read(unit: Unit) -> Result<Range> {
        const ALL: u16 = 10;
        const TYPES: usize = 6;
        let deepest = Some(unit.word(2)? >> 8).filter(|&deepest| deepest != ALL);
        let uses = |code| match code {
            0 => Use::None,
            1 => Use::Aside,
            _ => Use::Contents,
        };
        let links = (0..usize::from(unit.word(3)?)).map(|n| Ok((unit.word(TYPES + 2 * n)?, uses(unit.word(TYPES + 2 * n + 1)? >> 8)))).collect::<Result<_>>()?;
        Ok(Range { deepest, links })
    }

    fn of(&self, link: u16) -> Use {
        self.links.iter().find(|own| own.0 == link).map_or(Use::None, |own| own.1)
    }
}

/// How deep the outline can go and still be numbered.
const DEEPEST: u16 = 6;

pub(super) fn outline(file: &File, node: Unit, names: &Names) -> Result<Vec<Entry>> {
    const VIEW: usize = 0;
    const FORM: usize = 2;
    const RANGE: usize = 4;
    const COUNT: usize = 4;
    const FIRST: usize = 6;
    const ENTRY: usize = 10;
    const NUMBERED: u16 = 0x8000;
    const MOST: u16 = 1000;
    let (Some(view), Some(form), Some(range)) = (part(file, node, VIEW)?, part(file, node, FORM)?, part(file, node, RANGE)?) else { return Ok(Vec::new()) };
    let range = Range::read(file.unit(range)?)?;
    let (view, form) = (file.unit(view)?, file.unit(form)?);
    // Whether the first cards of all have a number too.
    let first = 1 - (form.word(2)? & 0xFF).min(1);
    let is_numbered = form.word(4)? & NUMBERED != 0;
    let spaces = usize::from(form.word(4)? >> 7 & 0xFF);
    let start = form.word(5)?;
    let between = file.string(form.place(6)?)?;
    let entries = (0..usize::from(view.word(COUNT)?)).map(|n| view.from(FIRST + ENTRY * n)).collect::<Result<Vec<_>>>()?;
    let mut numbers = Vec::new();
    let mut lines = Vec::new();
    // The card of the line, behind all those above it.
    let mut path = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let (card, depth) = (entry.word(0)?, entry.word(4)?);
        if depth > MOST {
            return Err(DocumentError::Damaged("an outline"));
        }
        numbers.resize(usize::from(depth) + 1, 0);
        numbers[usize::from(depth)] = entry.word(5)?;
        path.truncate(usize::from(depth));
        path.push(card);
        let is_aside = match entry.place(2)? {
            Some(link) if depth > 0 => link_of(file, link)?.is_some_and(|(link, _)| range.of(link) == Use::Aside),
            _ => false,
        };
        let has_number = is_numbered && !is_aside && depth < DEEPEST && first <= depth;
        let counted = numbers.iter().enumerate().skip(usize::from(first)).filter(|_| has_number);
        let counted = counted.map(|(at, &number)| number.wrapping_add(if at == usize::from(first) { start.wrapping_sub(1) } else { 0 }));
        let counted: Vec<Vec<u16>> = counted.map(|number| number.to_string().bytes().map(u16::from).collect()).collect();
        let (name, own) = name(file, card, names)?;
        let mark = if entries.get(at + 1).map(|next| next.word(4)).transpose()?.is_some_and(|next| next > depth) {
            Mark::Open
        } else if is_aside {
            Mark::Aside
        } else if range.deepest.is_none_or(|deepest| depth < deepest) && leads(file, card)?.into_iter().any(|(link, to)| range.of(link) != Use::None && !path.contains(&to)) {
            Mark::Closed
        } else {
            Mark::None
        };
        file.take(between.len() * counted.len() + spaces)?;
        lines.push(Entry {
            depth: i32::from(depth),
            number: counted.join(&between[..]),
            name: Text { text: vec![u16::from(b' '); if depth == 0 { 0 } else { spaces }].into_iter().chain(name).collect(), font: Font::read(*entry, 8)?, color: own },
            mark,
        });
    }
    Ok(lines)
}
