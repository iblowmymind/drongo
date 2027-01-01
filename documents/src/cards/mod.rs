//! ViewCards, GlobalView's stacks of cards: a database (`file`) of cards that
//! hold frames of text and graphics and links to each other, drawn and
//! printed as ViewCards does.

mod draw;
mod file;
mod lists;
mod print;
mod walk;

use super::screen_font::{Face, ScreenFonts};
use super::stroke::Area;
use super::{unicode, DocumentError, Missing, Result, Size};
use file::{File, Place, Unit};
use lists::{Edges, Entry, Table};
use std::collections::{BTreeMap, HashMap};
use walk::{Spot, Style};

/// The type of a stack's icon.
pub const STACK: u32 = 6120;
/// The type of the file in it that holds the cards. The pages of its table of
/// areas are added to this.
const CARDS: u32 = 100_000;

/// A color's yellow, E and S, in parts of 10000.
type Yes = [i16; 3];

/// What a line is drawn with.
#[derive(Debug, Clone, Copy)]
struct Pen {
    width: i32,
    style: Style,
    color: Yes,
}

impl Pen {
    fn read(unit: Unit, at: usize) -> Result<Pen> {
        const WIDEST: i32 = 1000;
        let width = unit.number(at)?;
        if !(1..=WIDEST).contains(&width) {
            return Err(DocumentError::Damaged("a line on a card"));
        }
        Ok(Pen { width, style: Style::of(unit.word(at + 1)? >> 8), color: color(unit, at + 2)? })
    }
}

fn color(unit: Unit, at: usize) -> Result<Yes> {
    Ok([unit.number(at)?, unit.number(at + 1)?, unit.number(at + 2)?].map(|part| part as i16))
}

/// The ways an area can be hatched, any of them together.
const HATCHES: usize = 5;

/// What fills an area.
#[derive(Debug, Clone, Copy)]
struct Fill {
    /// From 0, which lets through what is behind it, to 4.
    gray: u8,
    hatches: [bool; HATCHES],
    behind: Yes,
    front: Yes,
}

impl Fill {
    fn read(unit: Unit) -> Result<Fill> {
        const HATCHED: usize = 2;
        const BEHIND: usize = 18;
        const FRONT: usize = 22;
        let hatched = unit.word(HATCHED)?;
        let hatches = std::array::from_fn(|at| hatched << at & 0x8000 != 0);
        Ok(Fill { gray: (unit.word(0)? >> 8).min(4) as u8, hatches, behind: color(unit, BEHIND)?, front: color(unit, FRONT)? })
    }

    fn is_clear(&self) -> bool {
        self.gray == 0 && self.hatches == [false; HATCHES]
    }
}

/// An arrowhead of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tip {
    None,
    Middle,
    End,
}

impl Tip {
    fn of(word: u16) -> Tip {
        match word >> 14 {
            0 => Tip::Middle,
            1 => Tip::End,
            _ => Tip::None,
        }
    }
}

/// What is drawn in a graphics frame, reckoned from the frame's corner.
#[derive(Debug, Clone, Copy)]
enum Shape {
    Point { at: Spot, width: i32, color: Yes },
    Line { ends: [Spot; 2], tips: [Tip; 2], pen: Pen },
    /// From the first spot to the last, drawn toward the second.
    Curve { spots: [Spot; 3], pull: u16, tips: [Tip; 2], pen: Pen },
    /// A circle or an ellipse, by its middle and half its size, which is up to
    /// a pixel more on the screen.
    Round { middle: Spot, across: i32, down: i32, shown: Spot, pen: Pen, fill: Fill },
    Triangle { corners: [Spot; 3], pen: Pen, fill: Fill },
    Rectangle { area: Area, pen: Pen, fill: Fill },
}

impl Shape {
    fn read(kind: u16, unit: Unit) -> Result<Option<Shape>> {
        Ok(Some(match kind {
            1 => Shape::Point { at: unit.spot(0)?, width: unit.number(2)?, color: color(unit, 4)? },
            2 => Shape::Line { ends: [unit.spot(0)?, unit.spot(4)?], tips: [Tip::of(unit.word(2)?), Tip::of(unit.word(6)?)], pen: Pen::read(unit, 8)? },
            3 => Shape::Curve { spots: [unit.spot(0)?, unit.spot(8)?, unit.spot(4)?], pull: unit.word(10)?, tips: [Tip::of(unit.word(2)?), Tip::of(unit.word(6)?)], pen: Pen::read(unit, 12)? },
            4 => {
                let (middle, edge) = (unit.spot(0)?, unit.number(2)?);
                let radius = edge - middle.0;
                Shape::Round { middle, across: radius, down: radius, shown: (radius, radius), pen: Pen::read(unit, 4)?, fill: Fill::read(unit.from(10)?)? }
            }
            5 => {
                let ((x, y), (width, height)) = (unit.spot(0)?, unit.spot(2)?);
                Shape::Round { middle: (x + width / 2, y + height / 2), across: width / 2, down: height / 2, shown: (width - width / 2, height - height / 2), pen: Pen::read(unit, 6)?, fill: Fill::read(unit.from(12)?)? }
            }
            6 => Shape::Triangle { corners: [unit.spot(0)?, unit.spot(2)?, unit.spot(4)?], pen: Pen::read(unit, 6)?, fill: Fill::read(unit.from(12)?)? },
            7 => {
                let ((x, y), (width, height)) = (unit.spot(0)?, unit.spot(2)?);
                Shape::Rectangle { area: Area { x, y, width, height }, pen: Pen::read(unit, 4)?, fill: Fill::read(unit.from(10)?)? }
            }
            _ => return Ok(None),
        }))
    }
}

/// Everything in a graphics frame, the hindmost first.
fn shapes(file: &File, place: Place) -> Result<Vec<Shape>> {
    const DATA: usize = 9;
    const FIRST: usize = 16;
    const ENTRIES: usize = 18;
    const ENTRY: usize = 10;
    const NEXT: usize = 9;
    const NONE: u16 = 0xFFFF;
    /// The most words of a shape.
    const SHAPE: usize = 40;
    /// The words before the shapes themselves.
    const HEAD: usize = 4;
    let list = file.unit(place)?;
    let Some(data) = list.place(DATA)? else { return Ok(Vec::new()) };
    let data = file.unit(data)?;
    let mut next = list.word(FIRST)?;
    let mut shapes = Vec::new();
    while next != NONE {
        if shapes.len() > usize::from(u16::MAX) {
            return Err(DocumentError::Damaged("a graphics frame"));
        }
        file.take(SHAPE)?;
        let entry = list.from(ENTRIES + ENTRY * usize::from(next))?;
        shapes.extend(Shape::read(entry.word(0)?, data.from(HEAD + entry.long(2)?)?)?);
        next = entry.word(NEXT)?;
    }
    Ok(shapes)
}

/// The font of a text, as it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Font {
    family: u16,
    bold: bool,
    italic: bool,
    size: u8,
}

impl Font {
    const SYSTEM: Font = Font { family: 1, bold: false, italic: false, size: 12 };

    fn face(self) -> Face {
        Face::of_card(self.family, self.size, self.bold, self.italic)
    }

    fn read(unit: Unit, at: usize) -> Result<Font> {
        const BOLD: u16 = 0x8;
        const ITALIC: u16 = 0x4;
        let [name, size] = [unit.word(at)?, unit.word(at + 1)?];
        Ok(Font { family: name >> 4, bold: name & BOLD != 0, italic: name & ITALIC != 0, size: (size >> 8) as u8 })
    }
}

#[derive(Debug, Clone)]
struct Text {
    text: Vec<u16>,
    font: Font,
    color: Yes,
}

/// Where in its frame a link's words stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Middle,
    Right,
}

/// A link to another card.
#[derive(Debug, Clone)]
struct Link {
    /// The number of the card in the stack.
    to: Option<u16>,
    /// It has been followed before.
    is_known: bool,
    /// The card's icon is shown, or its name.
    icon: Option<Kind>,
    name: Text,
    side: Side,
}

#[derive(Debug, Clone)]
enum Content {
    Text(Text),
    Graphics(Vec<Shape>),
    Link(Link),
    Raster(Raster),
    /// One this does not know.
    Other,
}

/// A picture of pixels, each a number: 0, 1, or a color's among its own.
#[derive(Debug, Clone)]
struct Raster {
    width: usize,
    numbers: Vec<u8>,
    /// What marks it if it has no colors of its own, and on paper.
    color: Yes,
    colors: Option<Vec<Yes>>,
}

/// A frame on a card.
#[derive(Debug, Clone)]
struct Body {
    area: Area,
    border: Pen,
    /// What is behind it, unless it lets that through.
    behind: Option<Yes>,
    content: Content,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Spatial,
    Linear,
    Box,
    Search,
    Browser,
    Document,
    Table,
}

#[derive(Debug, Clone)]
struct Card {
    kind: Kind,
    name: Vec<u16>,
    /// The paper it prints on, and what is left free above, below, left and
    /// right.
    paper: Size,
    margins: [i32; 4],
    bodies: Vec<Body>,
    more: More,
    /// The color of its name.
    color: Yes,
}

/// What a card has besides the frames on it.
#[derive(Debug, Clone)]
enum More {
    None,
    Edges(Edges),
    Table(Table),
    Outline(Vec<Entry>),
}

/// The part of a card's area that describes it.
const NODE: u16 = 1;
/// Where that has the frames on the card, and the color of its name.
const BODIES: usize = 24;
const NAME_COLOR: usize = 34;
/// Where a link has its card.
const TARGET: usize = 2;

/// The boxes every stack has.
const ROOT: u16 = 33;
const PENDING: u16 = 34;
const TRASH: u16 = 35;

/// A stack of cards, opened read only.
pub struct Cards {
    cards: Vec<Card>,
}

impl Card {
    fn read(file: &File, area: u16, names: &HashMap<u16, Vec<u16>>) -> Result<Card> {
        const PAPER: usize = 22;
        const MARGINS: usize = 48;
        const LARGEST: i32 = 32_000;
        /// What is left of a sheet between its margins, half an inch at least.
        const LEAST: i32 = 36;
        let node = file.unit((area, NODE))?;
        let kind = kind(file, area)?;
        let (width, height) = node.spot(PAPER)?;
        let margins = [node.number(MARGINS)?, node.number(MARGINS + 1)?, node.number(MARGINS + 2)?, node.number(MARGINS + 3)?];
        let [above, below, left, right] = margins.map(i32::saturating_abs);
        let is_room = |size: i32, free: i32| size <= LARGEST && size - free >= LEAST;
        if !is_room(width, left + right) || !is_room(height, above + below) || margins.iter().any(|margin| !(0..=LARGEST).contains(margin)) {
            return Err(DocumentError::Damaged("a card's paper"));
        }
        let bodies = file.list(node.place(BODIES)?)?.into_iter().map(|body| Body::read(file, body, names)).collect::<Result<_>>()?;
        let more = match kind {
            Kind::Browser => More::Edges(Edges::read(file, node)?),
            Kind::Table => More::Table(Table::read(file, node, names)?),
            Kind::Document => More::Outline(lists::outline(file, node, names)?),
            Kind::Spatial | Kind::Linear | Kind::Box | Kind::Search => More::None,
        };
        let name = named(file, names, area)?;
        Ok(Card { kind, name, paper: Size { width, height }, margins, bodies, more, color: color(node, NAME_COLOR)? })
    }
}

fn kind(file: &File, area: u16) -> Result<Kind> {
    const KIND: u16 = 7;
    Ok(match file.unit((area, NODE))?.word(0)? & KIND {
        0 => Kind::Spatial,
        1 if (ROOT..=TRASH).contains(&area) => Kind::Box,
        1 => Kind::Linear,
        2 => Kind::Search,
        3 => Kind::Browser,
        4 => Kind::Document,
        5 => Kind::Table,
        _ => return Err(DocumentError::Damaged("a card")),
    })
}

/// What is in a frame, by the word that says it, and the one for a link.
const CONTENT_KIND: usize = 20;
const LINK: u16 = 0x0001;

/// The link of a frame, if it is one.
fn target(body: Unit) -> Result<Option<Place>> {
    const EXTRA: usize = 10;
    if body.word(CONTENT_KIND)? == LINK { body.place(EXTRA) } else { Ok(None) }
}

impl Body {
    fn read(file: &File, place: Place, names: &HashMap<u16, Vec<u16>>) -> Result<Body> {
        const AREA: usize = 2;
        const CONTENT: usize = 8;
        const BORDER: usize = 12;
        const BEHIND: usize = 16;
        const LINE: usize = 21;
        const LOOK: usize = 22;
        const TEXT: u16 = 0x4001;
        const GRAPHICS: u16 = 0x4003;
        const RASTER: u16 = 0x4000;
        let unit = file.unit(place)?;
        let ((x, y), (width, height)) = (unit.spot(AREA)?, unit.spot(AREA + 2)?);
        let look = unit.word(LOOK)?;
        let border = Pen { width: i32::from(unit.word(LINE)? >> 13) + 1, style: Style::of(look >> 8), color: color(unit, BORDER)? };
        let content = unit.place(CONTENT)?.ok_or(DocumentError::Damaged("a frame"))?;
        let content = match unit.word(CONTENT_KIND)? {
            TEXT => Content::Text(text(file, file.unit(content)?)?),
            GRAPHICS => Content::Graphics(shapes(file, content)?),
            RASTER => raster(file.unit(content)?)?.map_or(Content::Other, Content::Raster),
            LINK => Content::Link(link(file, file.unit(content)?, target(unit)?, names)?),
            _ => Content::Other,
        };
        Ok(Body { area: Area { x, y, width, height }, border, behind: (look & 0xFF == 0).then(|| color(unit, BEHIND)).transpose()?, content })
    }
}

/// The picture in a frame, unless the frame only names a symbol.
fn raster(unit: Unit) -> Result<Option<Raster>> {
    const HEIGHT: usize = 6;
    const WIDTH: usize = 7;
    const LINE: usize = 8;
    const BITS: usize = 9;
    const REST: usize = 10;
    const COLORS: usize = 256;
    let kind = unit.word(BITS)?;
    if kind & 0x8000 != 0 {
        return Ok(None);
    }
    let [height, width, line] = [HEIGHT, WIDTH, LINE].map(|at| unit.word(at).map(usize::from));
    let (height, width, line) = (height?, width?, line?);
    let colors = (kind == 8).then(|| (0..COLORS).map(|number| Ok([0, 1, 2].map(|part| unit.number(REST + number + part * COLORS)))).map(|color| color.and_then(|[y, e, s]| Ok([y?, e?, s?].map(|part| part as i16)))).collect::<Result<Vec<Yes>>>()).transpose()?;
    let bits = match kind {
        1 => 1,
        8 => 8,
        _ => return Err(DocumentError::Damaged("a picture on a card")),
    };
    let dots = unit.from(REST + colors.as_ref().map_or(0, |_| 3 * COLORS))?;
    let needed = height.saturating_sub(1) * line + width;
    if width > line || needed * bits > dots.words().len() * 16 {
        return Err(DocumentError::Damaged("a picture on a card"));
    }
    let mut numbers = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let at = (y * line + x) * bits;
            numbers.push((dots.word(at / 16)? >> (16 - bits - at % 16)) as u8 & (0xFF >> (8 - bits)));
        }
    }
    Ok(Some(Raster { width, numbers, color: color(unit, 0)?, colors }))
}

fn text(file: &File, unit: Unit) -> Result<Text> {
    Ok(Text { text: file.string(unit.place(0)?)?, font: Font::read(unit, 2)?, color: color(unit, 6)? })
}

fn link(file: &File, unit: Unit, target: Option<Place>, names: &HashMap<u16, Vec<u16>>) -> Result<Link> {
    const KNOWN: u16 = 0x4000;
    const NAME: u16 = 0x2000;
    const ICON: u16 = 0x1000;
    let look = unit.word(0)?;
    let to = target.map(|target| file.unit(target)?.place(TARGET)).transpose()?.flatten().map(|(area, _)| area);
    let name = to.filter(|_| look & NAME != 0).map(|to| named(file, names, to)).transpose()?.unwrap_or_default();
    Ok(Link {
        to,
        is_known: look & KNOWN != 0,
        icon: to.filter(|_| look & ICON != 0).map(|to| kind(file, to)).transpose()?,
        name: Text { text: name, font: Font::read(unit, 1)?, color: color(unit, 4)? },
        side: match look >> 7 & 3 {
            1 => Side::Middle,
            2 => Side::Right,
            _ => Side::Left,
        },
    })
}

/// The name of a card, for one that shows it.
fn named(file: &File, names: &HashMap<u16, Vec<u16>>, card: u16) -> Result<Vec<u16>> {
    let name = names.get(&card).cloned().unwrap_or_default();
    file.take(name.len())?;
    Ok(name)
}

/// The names of the cards, by their areas: a table of places, each the
/// first of the lists of names that share it.
fn names(file: &File) -> Result<HashMap<u16, Vec<u16>>> {
    const TABLES: Place = (1, 1);
    const CARDS: u16 = 1;
    const FIRST: usize = 2;
    const ENTRY: usize = 4;
    let tables = file.unit(TABLES)?;
    let own = (0..usize::from(tables.word(0)?)).map(|n| Ok((tables.word(FIRST + 2 * n)?, tables.word(FIRST + 2 * n + 1)?))).collect::<Result<Vec<_>>>()?;
    let own = own.iter().find(|table| table.0 == CARDS).ok_or(DocumentError::Damaged("the names of its cards"))?.1;
    let table = file.unit((TABLES.0, own))?.place(FIRST)?.ok_or(DocumentError::Damaged("the names of its cards"))?;
    let mut names = HashMap::new();
    let mut lists = 0;
    for mut list in file.unit(table)?.words().iter().copied() {
        while list != 0 {
            lists += 1;
            if lists > usize::from(u16::MAX) {
                return Err(DocumentError::Damaged("the names of its cards"));
            }
            let unit = file.unit((table.0, list))?;
            for entry in 0..usize::from(unit.word(0)?) {
                let entry = unit.from(FIRST + ENTRY * entry)?;
                if let Some((area, _)) = entry.place(2)? {
                    names.insert(area, file.string(entry.place(0)?)?);
                }
            }
            list = unit.word(1)?;
        }
    }
    Ok(names)
}

impl Cards {
    /// Whether a file of this type in a stack holds its cards.
    pub fn holds(kind: u32) -> bool {
        kind > CARDS && kind - CARDS < 1 << 12
    }

    pub fn read(kind: u32, bytes: &[u8]) -> Result<Cards> {
        let pages = kind.checked_sub(CARDS).ok_or(DocumentError::NotADocument)?;
        let file = File::read(bytes, pages as usize)?;
        let names = names(&file)?;
        let mut cards = file.cards().map(|area| Ok((area, Card::read(&file, area, &names)?))).collect::<Result<BTreeMap<_, _>>>()?;
        let root = Card::read(&file, ROOT, &names)?;
        let pending = Card::read(&file, PENDING, &names)?;
        let trash = Card::read(&file, TRASH, &names)?;
        for card in trash.links() {
            cards.remove(&card);
        }
        // Those filed in a box, each with those it leads to behind it, and
        // then those that nothing leads to.
        let mut waiting: Vec<u16> = cards.keys().rev().copied().chain(pending.links().rev()).chain(root.links().rev()).collect();
        let mut order = Vec::new();
        while let Some(area) = waiting.pop() {
            if let Some(card) = cards.remove(&area) {
                waiting.extend(card.links().rev());
                order.push(card);
            }
        }
        if order.is_empty() {
            return Err(DocumentError::NoSuchPage);
        }
        Ok(Cards { cards: order })
    }

    #[expect(clippy::len_without_is_empty, reason = "a stack without cards is refused")]
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    /// The fonts to install so that all of the text is there.
    pub fn missing(&self, fonts: &ScreenFonts) -> Vec<Missing> {
        let all = self.cards.iter().flat_map(Card::fonts).chain([Font::SYSTEM]).map(Font::face);
        let mut missing: Vec<_> = all.filter(|&face| !fonts.shows(face, 0)).map(Face::describe).collect();
        missing.sort();
        missing.dedup();
        missing
    }

    /// The name of a card, from 0 on.
    pub fn name(&self, card: usize) -> Option<String> {
        Some(self.cards.get(card)?.name.iter().filter_map(|&code| unicode::character(code)).collect())
    }

    fn card(&self, card: usize) -> Result<&Card> {
        self.cards.get(card).ok_or(DocumentError::NoSuchPage)
    }
}

impl Card {
    /// The fonts of its texts, in their order.
    fn fonts(&self) -> Vec<Font> {
        let bodies = self.bodies.iter().filter_map(|body| match &body.content {
            Content::Text(text) => Some(text.font),
            Content::Link(link) => Some(link.name.font),
            Content::Graphics(_) | Content::Raster(_) | Content::Other => None,
        });
        let more: Vec<Font> = match &self.more {
            More::None | More::Edges(_) => Vec::new(),
            More::Table(table) => vec![table.font],
            More::Outline(entries) => entries.iter().map(|entry| entry.name.font).collect(),
        };
        bodies.chain(more).collect()
    }

    fn links(&self) -> impl DoubleEndedIterator<Item = u16> + '_ {
        self.bodies.iter().filter_map(|body| match &body.content {
            Content::Link(link) => link.to,
            _ => None,
        })
    }
}
