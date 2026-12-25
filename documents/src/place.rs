//! Where everything on a page goes: the tree of its columns, blocks,
//! frames and tables turned into blocks of text and filled areas.

use super::layout::Layout;
use super::grid::Grid;
use super::illustration::Artist;
use super::image::Framed;
use super::shape::{Point, Shape};
use super::stroke::{Area, Direction, Pattern, Stroke};
use super::zone::{Content, Kind, Node, Ref, Zone};
use super::{DocumentError, Result, Size};
use std::collections::HashSet;

/// Deeper than this no editor nests a page.
const DEEPEST: usize = 64;

/// Among the looks of a frame.
const TRANSPARENT: u16 = 0x100;

/// A block of text on a page: where its window is and what it shows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    pub at: Ref,
    pub x: i32,
    pub y: i32,
    pub size: Size,
    pub lines: usize,
    pub left: i32,
    pub right: i32,
    pub top: i32,
    /// If its text can go on in the next block.
    pub flows: bool,
    /// Whether its first lines keep the indent of a paragraph tab in the
    /// block before.
    pub hung: bool,
    /// Whether it is as wide or as high as its text.
    pub fits_width: bool,
    pub fits_height: bool,
    /// Whether it is a table's, which gives it its width.
    pub in_table: bool,
}

impl Block {
    /// The block a node is, at a place.
    pub fn read(node: Node<'_>, x: i32, y: i32) -> Result<Block> {
        let [left, right] = node.bytes(11)?;
        let [top, _] = node.bytes(12)?;
        /// The number of the stop that a paragraph tab before reached.
        const STOP: u16 = 0xFF << 5;
        const FITS_HEIGHT: u16 = 0x2000;
        const FITS_WIDTH: u16 = 0x4000;
        let looks = node.word(13)?;
        Ok(Block { at: node.at, x, y, size: node.size()?, lines: node.word(4)?.into(), left, right, top, flows: true, hung: looks & STOP != 0, fits_width: looks & FITS_WIDTH != 0, fits_height: looks & FITS_HEIGHT != 0, in_table: matches!(node.kind, Kind::Cell | Kind::Heading) })
    }
}

/// Something on a page, in the order it is drawn.
#[derive(Debug, Clone)]
pub(super) enum Item {
    Text(Block),
    /// An area filled with a color of the document's table.
    Fill(Area, u16),
    /// A drawn shape with its box's corner.
    Shape { shape: Shape, x: i32, y: i32 },
    Image(Framed),
    /// A drawing of Pro Illustrator, by its number.
    /// A drawing with its number.
    Illustration { area: Area, drawn: (Artist, u16) },
    /// The grid of a frame with this corner, and the area it is shown in.
    Grid(Point, Area, Grid),
}

/// How the nodes under a node follow each other.
#[derive(Clone, Copy)]
enum Flow {
    Down,
    Across,
}

/// Whether a frame stands in the text or in another frame. The border of
/// the first is inside its area, that of the second around its edge.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    Text,
    Frame,
}

/// The space on each side of a frame, for captions, and the captions.
#[derive(Default)]
struct Captions {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    texts: [Option<Ref>; 4],
}

/// A column of a table that is not divided further, or one that is.
struct Column {
    at: Ref,
    x: i32,
    margin: i32,
}

/// What the lines of a table have in common.
struct Table {
    columns: Vec<Column>,
    /// Where the lines between columns end.
    bottom: i32,
    color: u16,
}

pub(super) struct Placing<'a> {
    zone: &'a Zone,
    layout: &'a Layout<'a>,
    /// The nodes placed so far: one that comes up again is in a ring of links.
    seen: HashSet<Ref>,
    /// Each with the area nothing of it leaves.
    items: Vec<(Item, Area)>,
    /// The frame whose contents are being placed.
    clip: Area,
}

fn damaged() -> DocumentError {
    DocumentError::Damaged("the page tree")
}

impl<'a> Placing<'a> {
    /// The things on a page, each at its place.
    pub fn page(zone: &'a Zone, layout: &'a Layout<'a>, page: Node<'a>, size: Size) -> Result<Vec<(Item, Area)>> {
        let mut placing = Placing { zone, layout, seen: HashSet::new(), items: Vec::new(), clip: Area { x: 0, y: 0, width: size.width, height: size.height } };
        placing.flow(page, 0, 0, Flow::Down, DEEPEST)?;
        Ok(placing.items)
    }

    fn node(&mut self, at: Ref) -> Result<Node<'a>> {
        if !self.seen.insert(at) {
            return Err(damaged());
        }
        self.zone.node(at)
    }

    /// The nodes under a node, in their order.
    fn children(&mut self, node: Node<'_>) -> Result<Vec<Node<'a>>> {
        let mut children = Vec::new();
        let mut next = node.child()?;
        while let Some(at) = next {
            let child = self.node(at)?;
            next = child.link(1)?;
            children.push(child);
        }
        Ok(children)
    }

    /// If a list has columns in it, maybe after the page's margin.
    fn lists_columns(&self, list: Node<'a>) -> Result<bool> {
        let mut next = list.child()?;
        for _ in 0..DEEPEST {
            let Some(at) = next else { break };
            let child = self.zone.node(at)?;
            match child.kind {
                Kind::Column => return Ok(true),
                Kind::Filler => next = child.link(1)?,
                _ => break,
            }
        }
        Ok(false)
    }

    /// A page, column or list and what follows one another in it.
    fn flow(&mut self, node: Node<'a>, x: i32, y: i32, flow: Flow, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let (mut x, mut y) = (x, y);
        for child in self.children(node)? {
            // Columns stand in a list across, frames over several columns
            // and such a list in one down, as do a column's blocks. The size
            // of a list across is given height first.
            let inside = if child.kind == Kind::List && self.lists_columns(child)? { Flow::Across } else { Flow::Down };
            match child.kind {
                Kind::Text => self.text(child, x, y)?,
                Kind::Anchored => {
                    // A frame wider than its column is cut off at the margins.
                    let Size { width, height } = child.size()?;
                    let [left, right] = [child.points(10)?, child.points(11)?];
                    self.within(Area { x: x + left, y, width: width - left - right, height }, |placing| {
                        for frame in placing.children(child)? {
                            placing.shape(frame, x, y, Inside::Text, deeper)?;
                        }
                        Ok(())
                    })?;
                }
                Kind::Page | Kind::Column | Kind::List => self.flow(child, x, y, inside, deeper)?,
                Kind::Filler | Kind::TextFrame | Kind::GraphicsFrame | Kind::Button | Kind::TableFrame | Kind::Table | Kind::TableColumn
                | Kind::Heading | Kind::Columns | Kind::Row | Kind::Cell | Kind::Rows | Kind::Drawn(_) | Kind::Framed(_) | Kind::Chart | Kind::Label | Kind::Picture | Kind::Other(_) => {}
            }
            let size = match (child.kind, inside) {
                (Kind::List, Flow::Across) => {
                    let Size { width, height } = child.size()?;
                    Size { width: height, height: width }
                }
                (Kind::Text, _) => self.layout.fitted(Block::read(child, x, y)?)?.size,
                _ => child.size()?,
            };
            match flow {
                Flow::Down => y += size.height,
                Flow::Across => x += size.width,
            }
        }
        Ok(())
    }

    fn text(&mut self, node: Node<'_>, x: i32, y: i32) -> Result<()> {
        let block = self.layout.fitted(Block::read(node, x, y)?)?;
        let area = Area { x: block.x, width: block.size.width, ..self.clip };
        self.within(area, |placing| {
            placing.add(Item::Text(block));
            Ok(())
        })
    }

    /// A frame or drawn shape; its place counts from `x` and `y`.
    fn shape(&mut self, node: Node<'a>, x: i32, y: i32, inside: Inside, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let (x, y) = Self::corner(node, x, y)?;
        match node.kind {
            Kind::TextFrame => {
                let children = self.children(node)?;
                let (area, border) = self.frame(node, self.grown_text(node, &children)?, x, y, inside)?;
                // The space between the frame's edge and its text.
                const USUAL: i32 = 4;
                const OWN: u16 = 0x2000;
                let looks = node.word(15)?;
                let margin = if looks & OWN == 0 { USUAL } else { i32::from(looks >> 10 & 7) };
                self.within(area, |placing| {
                    let mut y = area.y + margin;
                    for block in children {
                        placing.text(block, area.x + margin, y)?;
                        y += block.size()?.height;
                    }
                    Ok(())
                })?;
                self.fill(border);
            }
            Kind::GraphicsFrame | Kind::Button => {
                let (area, border) = self.frame(node, node.size()?, x, y, inside)?;
                // What is drawn in a frame counts from its corner with the captions.
                let children = self.children(node)?;
                self.within(area, |placing| {
                    for &shape in &children {
                        placing.shape(shape, x, y, Inside::Frame, deeper)?;
                    }
                    Ok(())
                })?;
                self.fill(border);
                if let Some(mut grid) = Grid::read(node)? {
                    grid.hidden = children.into_iter().filter_map(|child| self.covered(child, x, y).transpose()).collect::<Result<_>>()?;
                    self.add(Item::Grid(Point { x, y }, area, grid));
                }
            }
            Kind::TableFrame => {
                let mut size = node.size()?;
                for table in self.beside(node)? {
                    size.height += self.grown(table)?;
                }
                let (area, border) = self.frame(node, size, x, y, inside)?;
                let color = node.word(22)?;
                self.within(area, |placing| {
                    for table in placing.children(node)? {
                        // An older table is a little smaller than its frame,
                        // and what it shows of a border is its own.
                        const WITH_FRAME: u16 = 2;
                        const SIDES: u16 = 0xFFF0;
                        const DOTTED: u16 = 0x6DB0;
                        let mut size = table.size()?;
                        size.height += placing.grown(table)?;
                        let (x, y) = (area.x + (area.width - size.width).max(0) / 2, area.y + (area.height - size.height).max(0) / 2);
                        let look = table.word(8)?;
                        // A dotted border goes around the table's.
                        let aside = i32::from(look & (WITH_FRAME | SIDES) == DOTTED);
                        let edge = Area { x: x + aside, y: y + aside, width: size.width - 3 * aside, height: size.height - 3 * aside };
                        placing.within(edge, |placing| placing.table(table, x, y, color, deeper))?;
                        if look & WITH_FRAME == 0 {
                            // Without lines of its own a table has thin ones.
                            let width = if look & SIDES != 0 && border.is_empty() { node.points(20)? } else { 1 };
                            let own = Stroke { width, pattern: Pattern::Solid, color };
                            placing.fill(own.around_table(edge).into_iter().map(|area| Item::Fill(area, color)).collect());
                        }
                        // Within a dotted border both last corners are there.
                        let corners = if border.is_empty() { 0 } else { 2 * aside };
                        placing.fill((0..corners).map(|out| {
                            let corner = Area { x: edge.x + edge.width + out, y: edge.y + edge.height + out, width: 1, height: 1 };
                            Item::Fill(corner, color)
                        }).collect());
                    }
                    Ok(())
                })?;
                self.fill(border);
            }
            Kind::Framed(content) => {
                let (area, border) = self.frame(node, node.size()?, x, y, inside)?;
                self.within(area, |placing| {
                    match content {
                        Content::Image => {
                            if let Some(framed) = Framed::read(node, area)? {
                                placing.add(Item::Image(framed));
                            }
                        }
                        Content::Illustration(artist) => placing.add(Item::Illustration { area, drawn: (artist, node.word(14)?) }),
                        Content::Equation => {}
                    }
                    Ok(())
                })?;
                self.fill(border);
            }
            Kind::Chart => {
                for part in self.children(node)? {
                    self.shape(part, x, y, inside, deeper)?;
                }
            }
            Kind::Drawn(figure) => {
                if let (Inside::Frame, Some(shape)) = (inside, Shape::read(figure, node)?) {
                    self.add(Item::Shape { shape, x, y });
                }
            }
            Kind::Column | Kind::Filler | Kind::List | Kind::Page | Kind::Text | Kind::Anchored | Kind::Table | Kind::TableColumn
            | Kind::Heading | Kind::Columns | Kind::Row | Kind::Cell | Kind::Rows | Kind::Label | Kind::Picture | Kind::Other(_) => {}
        }
        Ok(())
    }

    fn add(&mut self, item: Item) {
        self.items.push((item, self.clip));
    }

    fn fill(&mut self, areas: Vec<Item>) {
        let clip = self.clip;
        self.items.extend(areas.into_iter().map(|item| (item, clip)));
    }

    /// Places what is in a frame, none of which leaves its area.
    fn within(&mut self, area: Area, place: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let outer = self.clip;
        self.clip = area.within(outer);
        place(self)?;
        self.clip = outer;
        Ok(())
    }

    /// The area a frame in another frame hides, unless it is transparent.
    fn covered(&self, node: Node<'a>, x: i32, y: i32) -> Result<Option<Area>> {
        let Some((_, looks)) = node.frame() else { return Ok(None) };
        if node.word(looks + 1)? & TRANSPARENT != 0 {
            return Ok(None);
        }
        let size = if node.kind == Kind::TextFrame { self.grown_text(node, &self.beside(node)?)? } else { node.size()? };
        let (x, y) = Self::corner(node, x, y)?;
        Ok(Some(Area { x, y, width: size.width, height: size.height }))
    }

    /// The size of a text frame whose blocks may be measured again.
    fn grown_text(&self, frame: Node<'_>, blocks: &[Node<'_>]) -> Result<Size> {
        let mut size = frame.size()?;
        for &block in blocks {
            let stored = block.size()?;
            let fitted = self.layout.fitted(Block::read(block, 0, 0)?)?.size;
            size.width += fitted.width - stored.width;
            size.height += fitted.height - stored.height;
        }
        Ok(size)
    }

    /// Where something in a frame has its corner; it may lie outside.
    fn corner(node: Node<'_>, x: i32, y: i32) -> Result<(i32, i32)> {
        let at = |i: usize| Ok(i32::from(node.word(i)?.cast_signed()));
        Ok((x + at(4)?, y + at(5)?))
    }

    /// Fills a frame's background and puts out its captions. What is left
    /// is the area between the captions, and the border to draw last.
    fn frame(&mut self, node: Node<'_>, Size { width, height }: Size, x: i32, y: i32, inside: Inside) -> Result<(Area, Vec<Item>)> {
        let (captions, looks) = node.frame().ok_or_else(damaged)?;
        let captions = self.captions(node.link(captions)?)?;
        let area = Area { x: x + captions.left, y: y + captions.top, width: width - captions.left - captions.right, height: height - captions.top - captions.bottom };
        const NO_COLOR: u16 = 0x7FFF;
        let thickness = node.points(looks)?;
        let [color, background] = [node.word(looks + 2)?, node.word(looks + 3)?];
        let looks = node.word(looks + 1)?;
        if looks & TRANSPARENT == 0 && background != NO_COLOR {
            self.add(Item::Fill(area, background));
        }
        for (text, x, y) in [
            (captions.texts[0], x, area.y),
            (captions.texts[1], x + width - captions.right, area.y),
            (captions.texts[2], area.x, y),
            (captions.texts[3], area.x, y + height - captions.bottom),
        ] {
            if let Some(text) = text {
                let block = self.node(text)?;
                self.text(block, x, y)?;
            }
        }
        let pattern = match looks >> 12 {
            1 => Some(Pattern::Solid),
            2 => Some(Pattern::Dashed),
            3 => Some(Pattern::Dotted),
            4 => Some(Pattern::Double),
            5 => Some(Pattern::Broken),
            _ => None,
        };
        let border = pattern.filter(|_| thickness > 0).map(|pattern| {
            let width = if pattern == Pattern::Double { thickness / 3 } else { thickness };
            let line = match inside {
                _ if node.kind == Kind::Button => area,
                Inside::Frame => area,
                Inside::Text => Area { x: area.x + thickness / 2, y: area.y + thickness / 2, width: area.width - thickness, height: area.height - thickness },
            };
            (Stroke { width, pattern, color }, line)
        });
        let border = border.map_or(Vec::new(), |(stroke, line)| (match node.kind {
            Kind::Button => stroke.button(line),
            Kind::TableFrame => stroke.around_table(line),
            _ => stroke.around(line),
        }).into_iter().map(|area| Item::Fill(area, stroke.color)).collect());
        Ok((area, border))
    }

    fn captions(&mut self, record: Option<Ref>) -> Result<Captions> {
        let Some(at) = record else {
            return Ok(Captions::default());
        };
        let record = self.node(at)?;
        Ok(Captions {
            left: record.points(0)?,
            right: record.points(1)?,
            top: record.points(2)?,
            bottom: record.points(3)?,
            texts: [record.link(4)?, record.link(5)?, record.link(6)?, record.link(7)?],
        })
    }

    /// A line as a part of a table stores it: two margins in one word,
    /// then the look of the line after the part.
    fn stroke(part: Node<'_>, at: usize, color: u16) -> Result<Option<Stroke>> {
        let look = part.word(at + 1)?;
        let pattern = match look >> 13 {
            0 => Pattern::Solid,
            1 => Pattern::Dashed,
            2 => Pattern::Broken,
            3 => Pattern::Dotted,
            4 => Pattern::Double,
            _ => return Ok(None),
        };
        Ok(Some(Stroke { width: i32::from(look >> 10 & 7) + 1, pattern, color }))
    }

    fn line(&mut self, stroke: Option<Stroke>, x: i32, y: i32, direction: Direction, len: i32) {
        if let Some(stroke) = stroke {
            self.fill(stroke.line(x, y, direction, len).into_iter().map(|area| Item::Fill(area, stroke.color)).collect());
        }
    }

    fn table(&mut self, node: Node<'a>, x: i32, y: i32, color: u16, depth: usize) -> Result<()> {
        let Size { width, height } = node.size()?;
        let mut table = Table { columns: Vec::new(), bottom: y + height + self.grown(node)?, color };
        let mut y = y;
        for part in self.children(node)? {
            match part.kind {
                Kind::TableColumn => {
                    // The column all others are divided from shows no heading,
                    // only the room for it.
                    for columns in self.children(part)?.into_iter().filter(|c| c.kind == Kind::Columns) {
                        self.columns(columns, x, y + part.size()?.height - Self::high(columns)?, &mut table, depth)?;
                    }
                    y += part.size()?.height;
                    self.line(Self::stroke(node, 10, color)?, x, y, Direction::Across, width);
                }
                Kind::Rows => self.rows(part, x, y, width, &table, depth)?,
                _ => return Err(damaged()),
            }
        }
        Ok(())
    }

    /// How high columns are with the room above and below them.
    fn high(columns: Node<'a>) -> Result<i32> {
        Ok(columns.size()?.height + columns.points(9)? + columns.points(10)?)
    }

    /// The columns side by side under a heading, or in the whole table.
    fn columns(&mut self, node: Node<'a>, x: i32, y: i32, table: &mut Table, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let room = node.points(9)?;
        let columns = self.children(node)?;
        let count = columns.len();
        let mut x = x;
        for (i, column) in columns.into_iter().enumerate() {
            let [before, after] = column.bytes(20)?;
            let Size { width, height } = column.size()?;
            let parts = self.children(column)?;
            let divided = parts.iter().find(|p| p.kind == Kind::Columns).copied();
            let width = if divided.is_some() { width } else { before + width + after };
            table.columns.push(Column { at: column.at, x, margin: before });
            for heading in parts.iter().filter(|p| p.kind == Kind::Heading) {
                let [above, _] = heading.bytes(18)?;
                self.text(*heading, x + before, y + room + above + heading.points(16)?)?;
                if let Some(columns) = divided {
                    let y = y + height - Self::high(columns)?;
                    self.line(Self::stroke(*heading, 18, table.color)?, x, y, Direction::Across, width);
                    self.columns(columns, x, y, table, deeper)?;
                }
            }
            x += width;
            if i + 1 < count {
                self.line(Self::stroke(column, 20, table.color)?, x, y, Direction::Down, table.bottom - y);
            }
        }
        Ok(())
    }

    /// The rows of a table, or of a divided column within a row.
    fn rows(&mut self, node: Node<'a>, x: i32, y: i32, width: i32, table: &Table, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let rows = self.children(node)?;
        let count = rows.len();
        let mut y = y;
        for (i, row) in rows.into_iter().enumerate() {
            let [above, below] = row.bytes(8)?;
            let height = self.row_height(row)?;
            self.row(row, y + above, table, deeper)?;
            y += above + height + below;
            if i + 1 < count {
                self.line(Self::stroke(row, 8, table.color)?, x, y, Direction::Across, width);
            }
        }
        Ok(())
    }

    /// The nodes under a node, looked at before they are placed. One that
    /// names another node above it ends them, so that each is looked at only
    /// for its own.
    fn beside(&self, above: Node<'_>) -> Result<Vec<Node<'a>>> {
        const MOST: usize = 10_000;
        let mut nodes = Vec::new();
        let mut next = above.child()?;
        while let Some(at) = next {
            let node = self.zone.node(at)?;
            if node.link(0)? != Some(above.at) {
                break;
            }
            next = node.link(1)?;
            nodes.push(node);
            if nodes.len() > MOST {
                return Err(damaged());
            }
        }
        Ok(nodes)
    }

    /// GlobalView makes a row of ViewPoint 2 as high as its highest cell again.
    fn row_height(&self, row: Node<'a>) -> Result<i32> {
        let stored = row.size()?.height;
        let cells = if self.zone.is_older() { self.beside(row)? } else { Vec::new() };
        if cells.is_empty() || cells.iter().any(|c| c.kind != Kind::Cell) {
            return Ok(stored);
        }
        cells.into_iter().try_fold(0, |highest, cell| Ok(highest.max(self.layout.measured(&Block::read(cell, 0, 0)?)?)))
    }

    /// How much higher a table is than it was stored, by its rows.
    fn grown(&self, table: Node<'a>) -> Result<i32> {
        let mut grown = 0;
        for rows in self.beside(table)?.into_iter().filter(|part| part.kind == Kind::Rows) {
            for row in self.beside(rows)? {
                grown += self.row_height(row)? - row.size()?.height;
            }
        }
        Ok(grown)
    }

    /// What one row has in each column; `y` is below its margin.
    fn row(&mut self, row: Node<'a>, y: i32, table: &Table, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let height = self.row_height(row)?;
        let lead = |part: i32| Ok(match row.word(9)? >> 6 & 3 {
            0 => 0,
            1 => (height - part).max(0) / 2,
            _ => (height - part).max(0),
        });
        for part in self.children(row)? {
            let named = |at: usize| table.columns.iter().find(|c| Some(c.at) == part.link(at).ok().flatten()).ok_or_else(damaged);
            let size = part.size()?;
            match part.kind {
                Kind::Cell => {
                    let column = named(16)?;
                    self.text(part, column.x + column.margin, y + lead(self.layout.measured(&Block::read(part, 0, 0)?)?)?)?;
                }
                // A divided column with one row of parts, or with several.
                Kind::Row => {
                    let [above, below] = part.bytes(8)?;
                    self.row(part, y + lead(above + size.height + below)? + above, table, deeper)?;
                }
                Kind::Rows => {
                    let column = named(8)?;
                    self.rows(part, column.x, y + (height - size.height) / 2, size.width, table, deeper)?;
                }
                _ => return Err(damaged()),
            }
        }
        Ok(())
    }
}
