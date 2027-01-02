//! Where everything on a page goes: the tree of its columns, blocks,
//! frames and tables turned into blocks of text and filled areas.

use super::beside::Edition;
use super::frame::{Border, Edge, Inside, Looks, Rule, NO_COLOR};
use super::layout::Layout;
use super::grid::Grid;
use super::illustration::Artist;
use super::image::{Framed, IMAGE_COLOR};
use super::shape::{Point, Shape};
use super::sheets::Part;
use super::stroke::{Area, Direction, Pattern, Stroke, WHITE};
use super::text::Form;
use super::vertical::Orientation;
use super::zone::{Content, Kind, Node, Ref, Zone};
use super::{DocumentError, Result, Size};
use std::collections::HashSet;

/// Deeper than this no editor nests a page.
pub(super) const DEEPEST: usize = 64;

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
    /// If a new page or column begins after it.
    pub breaks: Option<Break>,
    /// Whether its first lines keep the indent of a paragraph tab in the
    /// block before.
    pub hung: bool,
    /// Whether it is as wide or as high as its text.
    pub fits_width: bool,
    pub fits_height: bool,
    /// Whether it is a table's, which gives it its width.
    pub in_table: bool,
    pub holder: Holder,
    /// Whether its text prints: some of it is in view.
    pub prints: bool,
    pub orientation: Orientation,
}

/// What a text stands in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Holder {
    /// The page itself, as its headings do; only these show its number.
    Page,
    Frame,
    Other,
}

/// Why a new page or column begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Break {
    /// The text says so.
    Asked,
    /// The frame of its last anchor had no room, and a space is before that.
    Moved,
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
        const DOWN: u16 = 1;
        let looks = node.word(13)?;
        let orientation = if looks & DOWN == 0 { Orientation::Across } else { Orientation::Down };
        Ok(Block { at: node.at, x, y, size: node.size()?, lines: node.word(4)?.into(), left, right, top, flows: true, breaks: None, hung: looks & STOP != 0, fits_width: looks & FITS_WIDTH != 0, fits_height: looks & FITS_HEIGHT != 0, in_table: matches!(node.kind, Kind::Cell | Kind::Heading), holder: Holder::Other, prints: true, orientation })
    }
}

/// Something on a page, in the order it is drawn.
#[derive(Debug, Clone)]
pub(super) enum Item {
    Text(Block),
    /// A frame in the text begins or ends; what is in it prints above the
    /// rest.
    Begins,
    Ends,
    /// The background of a frame with this border, in a color of the
    /// document's table. With its captions the frame is the whole, and its
    /// corner is what figures count from.
    Background { area: Area, whole: Area, from: (i32, i32), border: Option<Border>, color: u16 },
    /// The area of a caption in graphics. Only printers show it.
    Caption(Area),
    /// What ViewPoint prints white again before a picture.
    White(Area),
    /// What ViewPoint prints white around a picture, even where there is
    /// nothing of it, and what its places count from.
    Strips([Area; 4], (i32, i32)),
    Border(Border),
    /// A line of a table.
    Rule(Rule),
    /// What the screen shows between the dots of a table's thin line, also
    /// where it crosses another.
    Ground(Area, u16),
    /// A pixel the screen has where a dotted table and its frame meet.
    Corner(Point, u16),
    /// A drawn shape with its box's corner. The screen keeps it in `shown`.
    Shape { shape: Shape, x: i32, y: i32, shown: Area },
    Image(Framed),
    /// A file the printer has, by its name, in this area and color.
    Inserted { name: Ref, area: Area, color: u16 },
    /// A drawing with its number.
    Illustration { area: Area, drawn: (Artist, u16) },
    /// An equation with its number and its corner.
    Equation(u16, Point),
    /// The grid of a frame with this corner, and the area it is shown in.
    Grid(Point, Area, Grid),
    /// The dots the screen has all over a button that is out of use.
    OutOfUse(Area),
}

/// The same items in the order the screen has them: in every table the lines
/// below rows and divided headings come after the others.
pub(super) fn as_shown(mut items: Vec<(Item, Area)>) -> Vec<(Item, Area)> {
    let is_line = |item: &Item| matches!(item, Item::Rule(_) | Item::Border(Border { edge: Edge::Table | Edge::DottedTable, .. }));
    for lines in items.chunk_by_mut(|(one, _), (next, _)| is_line(one) && is_line(next)) {
        lines.sort_by_key(|(item, _)| matches!(item, Item::Rule(Rule { shows_last: true, .. })));
    }
    items
}

/// How the nodes under a node follow each other.
#[derive(Clone, Copy)]
enum Flow {
    Down,
    Across,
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

/// The lines of a table, in the order they are drawn.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    /// Under a heading that is divided.
    Headings,
    Rows,
    /// Under all headings.
    Header,
    Columns,
}

/// What the lines of a table have in common.
struct Table {
    columns: Vec<Column>,
    /// Where the lines between columns end.
    bottom: i32,
    color: u16,
    /// Where the lines print, if its frame has a border and stands in text.
    framed: Option<Area>,
    lines: Vec<(Layer, Rule)>,
    /// What is between the dots of thin lines.
    ground: Option<u16>,
    /// The part of the page that shows it. In graphics all of its text
    /// prints, however little of the table the frame shows.
    view: Option<Area>,
}

impl Table {
    fn line(&mut self, layer: Layer, stroke: Option<Stroke>, (x, y): (i32, i32), (direction, len): (Direction, i32), from: (i32, i32)) {
        self.lines.extend(stroke.map(|stroke| (layer, Rule { stroke, x, y, direction, len, from, framed: self.framed, ground: self.ground, shows_last: matches!(layer, Layer::Headings | Layer::Rows) })));
    }
}

pub(super) struct Placing<'a> {
    zone: &'a Zone,
    layout: &'a Layout<'a>,
    /// The nodes placed so far: one that comes up again is in a ring of links.
    seen: HashSet<Ref>,
    /// Each with the area nothing of it leaves.
    pub items: Vec<(Item, Area)>,
    /// The frame whose contents are being placed.
    clip: Area,
    /// The part of that the screen has for what is drawn.
    shown: Area,
    /// What is shown of the table being placed, if not all.
    pub part: Option<Part>,
}

fn damaged() -> DocumentError {
    DocumentError::Damaged("the page tree")
}

impl<'a> Placing<'a> {
    /// The things on a page, each at its place.
    pub fn page(zone: &'a Zone, layout: &'a Layout<'a>, page: Node<'a>, size: Size) -> Result<Vec<(Item, Area)>> {
        let mut placing = Placing::new(zone, layout, size);
        placing.flow(page, 0, 0, Flow::Down, DEEPEST)?;
        Ok(placing.items)
    }

    pub fn new(zone: &'a Zone, layout: &'a Layout<'a>, size: Size) -> Placing<'a> {
        let whole = Area { x: 0, y: 0, width: size.width, height: size.height };
        Placing { zone, layout, seen: HashSet::new(), items: Vec::new(), clip: whole, shown: whole, part: None }
    }

    /// The first column of a page with text or frames, and where they begin.
    pub fn column(&self, page: Node<'a>) -> Result<Option<(Node<'a>, i32, i32)>> {
        let (mut node, mut x, mut y) = (page, 0, 0);
        for _ in 0..DEEPEST {
            let across = node.kind == Kind::List && self.lists_columns(node)?;
            let mut inner = None;
            for part in self.beside(node)? {
                match part.kind {
                    Kind::List | Kind::Column => {
                        inner = Some(part);
                        break;
                    }
                    Kind::Anchored => return Ok(Some((node, x, y))),
                    Kind::Text if node.kind != Kind::Page => return Ok(Some((node, x, y))),
                    _ if across => x += part.size()?.width,
                    _ => y += part.size()?.height,
                }
            }
            let Some(inner) = inner else { return Ok(None) };
            node = inner;
        }
        Err(damaged())
    }

    /// How much lower the table being placed is without the rows left out.
    fn hidden(&self) -> i32 {
        self.part.as_ref().map_or(0, |part| part.hidden)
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
                Kind::Text | Kind::Anchored => self.put(child, x, y, deeper)?,
                Kind::Page | Kind::Column | Kind::List => self.flow(child, x, y, inside, deeper)?,
                Kind::Filler | Kind::TextFrame | Kind::GraphicsFrame | Kind::Button | Kind::TableFrame | Kind::Table | Kind::TableColumn
                | Kind::Heading | Kind::Columns | Kind::Row | Kind::Cell | Kind::Rows | Kind::Drawn(_) | Kind::Framed(_) | Kind::Chart | Kind::Label | Kind::Picture | Kind::Other(_) => {}
            }
            let size = match (child.kind, inside) {
                (Kind::List, Flow::Across) => {
                    let Size { width, height } = child.size()?;
                    Size { width: height, height: width }
                }
                _ => self.size(child)?,
            };
            match flow {
                Flow::Down => y += size.height,
                Flow::Across => x += size.width,
            }
        }
        Ok(())
    }

    /// The size of what stands in a column.
    pub fn size(&self, node: Node<'_>) -> Result<Size> {
        if node.kind == Kind::Text { Ok(self.layout.fitted(Block::read(node, 0, 0)?)?.size) } else { node.size() }
    }

    /// Places a text or the frames at an anchor in a column.
    pub fn put(&mut self, node: Node<'a>, x: i32, y: i32, depth: usize) -> Result<()> {
        if node.kind == Kind::Text {
            return self.text(node, x, y);
        }
        // A frame wider than its column is cut off at the margins.
        let Size { width, height } = node.size()?;
        let [left, right] = [node.points(10)?, node.points(11)?];
        let down = if self.part.is_some() { self.clip } else { Area { x, y, width, height } };
        self.within(Area { x: x + left, y: down.y, width: width - left - right, height: down.height }, |placing| {
            for frame in placing.children(node)? {
                placing.add(Item::Begins);
                placing.shape(frame, x, y, Inside::Text, depth)?;
                placing.add(Item::Ends);
            }
            Ok(())
        })
    }

    /// If a new page or column begins after a block, and why: it is the last of
    /// its column and ends with an anchor more than frames follow it. ViewPoint
    /// prints one before an equation the same way.
    fn breaks(&self, node: Node<'_>) -> Result<Option<Break>> {
        let is_viewpoint = self.layout.text.form.is_viewpoint();
        let above = node.link(0)?.map(|above| self.zone.node(above)).transpose()?;
        if above.is_none_or(|above| above.kind != Kind::List) {
            return Ok(None);
        }
        // One without a word begins a page only if text is on it.
        let on_page = |at| self.zone.node(at).ok()?.link(0).ok()?.and_then(|above| self.zone.node(above).ok()).filter(|above| above.kind == Kind::List);
        if self.layout.text.is_empty(node.at) && self.layout.text.following(node.at).and_then(on_page).is_none() {
            return Ok(None);
        }
        let mut frames = 0;
        let mut next = node.link(1)?;
        while let Some(after) = next.map(|next| self.zone.node(next)).transpose()? {
            if after.kind != Kind::Anchored {
                return Ok(None);
            }
            let held = after.child()?.map(|held| self.zone.node(held)).transpose()?;
            if is_viewpoint && held.is_some_and(|held| held.kind == Kind::Framed(Content::Equation)) {
                return Ok(Some(Break::Asked));
            }
            frames += 1;
            next = after.link(1)?;
        }
        let anchors = self.layout.text.anchors(node.at);
        let moved = |at: Ref| !is_viewpoint && self.layout.text.ends_with_space(node.at) && self.zone.node(at).is_ok_and(|frame| frame.kind == Kind::Anchored);
        Ok((anchors.len() > frames).then(|| if anchors.first().copied().flatten().is_some_and(moved) { Break::Moved } else { Break::Asked }))
    }

    pub fn text(&mut self, node: Node<'_>, x: i32, y: i32) -> Result<()> {
        let block = self.layout.fitted(self.read(node, x, y)?)?;
        let prints = !block.area().within(self.clip).is_empty();
        self.block(node, Block { prints, ..block })
    }

    /// A text's block, with what it stands in.
    fn read(&self, node: Node<'_>, x: i32, y: i32) -> Result<Block> {
        let holder = match node.link(0)?.map(|above| self.zone.node(above)).transpose()?.map(|above| above.kind) {
            Some(Kind::Page) => Holder::Page,
            Some(Kind::TextFrame) => Holder::Frame,
            _ => Holder::Other,
        };
        Ok(Block { holder, ..Block::read(node, x, y)? })
    }

    /// A text of a table, in a row that goes from `top` to `bottom`.
    fn cell(&mut self, node: Node<'_>, (x, y): (i32, i32), (top, bottom): (i32, i32), table: &Table) -> Result<()> {
        let block = self.layout.fitted(self.read(node, x, y)?)?;
        let prints = table.view.is_none_or(|view| top < view.y + view.height && view.y < bottom);
        self.block(node, Block { prints, ..block })
    }

    fn block(&mut self, node: Node<'_>, block: Block) -> Result<()> {
        let block = Block { breaks: self.breaks(node)?, ..block };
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
                let size = self.grown_text(node, &children)?;
                let x = x + self.centered(node, size.width)?;
                let (area, border) = self.frame(node, size, x, y, inside)?;
                // The space between the frame's edge and its text.
                const USUAL: i32 = 4;
                const OWN: u16 = 0x2000;
                let looks = node.word(15)?;
                // A name in place of an image that is elsewhere.
                const NAMES_IMAGE: u16 = 0x4000;
                let names_image = looks & NAMES_IMAGE != 0;
                let margin = match self.layout.text.form {
                    Form::Words | Form::Bytes if names_image => 0,
                    _ if looks & OWN != 0 => i32::from(looks >> 10 & 7),
                    _ => USUAL,
                };
                let unfilled = Looks::read(node, 20)?.unfilled;
                self.within(area, |placing| {
                    let mut y = area.y + margin;
                    for block in children {
                        let Size { width, height } = block.size()?;
                        if unfilled && !placing.layout.text.form.is_viewpoint() {
                            placing.add(Item::Caption(Area { x: area.x + margin, y, width, height }));
                        }
                        let from = placing.items.len();
                        placing.text(block, area.x + margin, y)?;
                        // It is not printed.
                        if names_image {
                            for (item, _) in &mut placing.items[from..] {
                                if let Item::Text(block) = item {
                                    block.prints = false;
                                }
                            }
                        }
                        y += height;
                    }
                    Ok(())
                })?;
                self.border(border);
            }
            Kind::GraphicsFrame | Kind::Button => {
                let (area, border) = self.frame(node, node.size()?, x, y, inside)?;
                // What is drawn in a frame counts from its corner with the captions.
                let children = self.children(node)?;
                // On Star's paper its lines may go into the captions.
                let size = node.size()?;
                let within = if matches!(self.layout.text.form, Form::Star) { Area { x, y, width: size.width, height: size.height } } else { area };
                self.within(within, |placing| {
                    placing.shown = area.within(placing.clip);
                    for &shape in &children {
                        placing.shape(shape, x, y, Inside::Frame, deeper)?;
                    }
                    Ok(())
                })?;
                self.border(border);
                if self.is_out_of_use(node)? {
                    self.add(Item::OutOfUse(area));
                }
                // ViewPoint shows none in a button.
                let is_bare = self.layout.text.form.is_viewpoint() && node.kind == Kind::Button;
                if let Some(mut grid) = Grid::read(node, self.layout.text.form)?.filter(|_| !is_bare) {
                    for child in children {
                        self.cover(child, x, y, &mut grid.hidden)?;
                    }
                    self.add(Item::Grid(Point { x, y }, area, grid));
                }
            }
            Kind::TableFrame => {
                let mut size = node.size()?;
                size.height -= self.hidden();
                let captions = self.items.len();
                let (area, border) = self.frame(node, size, x, y, inside)?;
                // On several sheets the border's lines above and below stand
                // on the frame's edges.
                let border = border.map(|border| if self.part.is_some() { border.higher() } else { border });
                // On several sheets what is in the table comes before its
                // captions and its lines.
                let captions = if self.part.is_some() { self.items.split_off(captions) } else { Vec::new() };
                let color = node.word(22)?;
                // ViewPoint lets what is below show between dots.
                let ground = Some(node.word(23)?).filter(|&color| color != NO_COLOR && !self.layout.text.form.is_viewpoint());
                let bordered = border.filter(|_| inside == Inside::Text);
                self.within(area, |placing| {
                    for table in placing.children(node)? {
                        // An older table is a little smaller than its frame,
                        // and what it shows of a border is its own.
                        const WITH_FRAME: u16 = 2;
                        const SIDES: u16 = 0xFFF0;
                        const DOTTED: u16 = 0x6DB0;
                        let mut size = table.size()?;
                        size.height -= placing.hidden();
                        let (x, y) = (area.x + (area.width - size.width).max(0) / 2, area.y + (area.height - size.height).max(0) / 2);
                        let look = table.word(8)?;
                        // A dotted border goes around the table's.
                        let aside = i32::from(look & (WITH_FRAME | SIDES) == DOTTED);
                        let edge = Area { x: x + aside, y: y + aside, width: size.width - 3 * aside, height: size.height - 3 * aside };
                        // Thin lines leave the frame's first line free, too.
                        const DOUBLE: u16 = 4;
                        let width = i32::from(look >> 13) + 1;
                        let width = if look >> 1 & 7 == DOUBLE { 3 * width } else { width };
                        let framed = bordered.map(|border| {
                            let free = i32::from(width.max(border.thickness()) < 2);
                            let Area { x, y, width, height } = border.area;
                            Area { x: x + free, y: y + free, width: width - 1 - free, height: height - 1 - free }
                        });
                        let is_viewpoint = placing.layout.text.form.is_viewpoint();
                        // ViewPoint lets all lines leave the frame by half of
                        // the border's width, or of the one it would have.
                        let more = width.max(border.map_or(0, |border| border.thickness()));
                        let print = Area { x: area.x - more / 2, y: area.y - more / 2, width: area.width + more, height: area.height + more };
                        let own = if look & WITH_FRAME == 0 {
                            // Without lines of its own a table has thin ones.
                            let width = match border {
                                _ if look & SIDES == 0 => 1,
                                Some(_) if aside > 0 => 1,
                                None if aside > 0 || is_viewpoint => node.points(20)?,
                                _ => i32::from(look >> 13) + 1,
                            };
                            let stroke = Stroke { width, pattern: Pattern::Solid, color };
                            // Half of the line may leave the frame, of one point
                            // the whole at its right and bottom. A wider border of
                            // the frame gives it that much more room, if it is not dotted.
                            let whole = match framed {
                                _ if is_viewpoint => print,
                                Some(area) => {
                                    const THIN: i32 = 2;
                                    let wider = if aside > 0 { THIN } else { more.max(THIN) };
                                    let (out, room) = (wider / 2 - 1, wider - 1);
                                    Area { x: area.x - out, y: area.y - out, width: area.width + room, height: area.height + room }
                                }
                                None => {
                                    let Area { x, y, width: across, height } = placing.clip;
                                    Area { x: x - width / 2, y: y - width / 2, width: across + width, height: height + width }
                                }
                            };
                            Some(Border { stroke, edge: if aside > 0 { Edge::DottedTable } else { Edge::Table }, inside: Inside::Frame, area: edge, whole })
                        } else {
                            None
                        };
                        // ViewPoint closes the last corner of a table's thin border.
                        let last = match (&own, border) {
                            (None, Some(Border { stroke: Stroke { width: 1, .. }, area, .. })) => Some(Point { x: area.x + area.width - 1, y: area.y + area.height - 1 }),
                            (Some(Border { stroke: Stroke { width: 1, .. }, edge: Edge::Table, .. }), None) => Some(Point { x: edge.x + edge.width, y: edge.y + edge.height }),
                            _ => None,
                        };
                        if let Some(last) = last.filter(|_| is_viewpoint) {
                            placing.add(Item::Corner(last, color));
                        }
                        let begin = placing.items.len();
                        // In graphics they go to the edge of the border's own.
                        let framed = framed.or(border.map(|border| border.higher().area));
                        let framed = if is_viewpoint { Some(print) } else { framed };
                        let mut lines = Table { columns: Vec::new(), bottom: y + size.height, color, framed, lines: Vec::new(), ground, view: (inside == Inside::Text).then_some(placing.clip) };
                        placing.within(edge, |placing| placing.table(table, x, y, &mut lines, deeper))?;
                        // Its lines are drawn before its text.
                        lines.lines.sort_by_key(|(layer, _)| *layer);
                        let after = lines.lines.partition_point(|(layer, _)| *layer < Layer::Columns);
                        let (outer, within) = (placing.clip, edge.within(placing.clip));
                        let mut lines: Vec<_> = lines.lines.into_iter().map(|(_, rule)| (Item::Rule(rule), within)).collect();
                        lines.splice(after..after, own.map(|own| (Item::Border(own), outer)));
                        let begin = if placing.part.is_some() { placing.items.len() } else { begin };
                        placing.items.splice(begin..begin, lines);
                        // Within a dotted border both last corners are there.
                        let corners = if border.is_none() { 0 } else { 2 * aside };
                        for out in 0..corners {
                            placing.add(Item::Corner(Point { x: edge.x + edge.width + out, y: edge.y + edge.height + out }, color));
                        }
                    }
                    Ok(())
                })?;
                self.items.extend(captions);
                if let (Some(border), Some(ground)) = (border, ground) {
                    border.grounds(self.layout.text.form).into_iter().for_each(|area| self.add(Item::Ground(area, ground)));
                }
                self.border(border);
            }
            Kind::Framed(content) => {
                let (area, border) = self.frame(node, node.size()?, x, y, inside)?;
                self.within(area, |placing| {
                    match content {
                        Content::Image => {
                            if let Some(framed) = Framed::read(node, area)? {
                                placing.add(Item::Image(framed));
                            }
                            if let Some(name) = Framed::on_printer(node)? {
                                placing.add(Item::Inserted { name, area, color: node.word(IMAGE_COLOR)? });
                            }
                        }
                        Content::Illustration(artist) => placing.add(Item::Illustration { area, drawn: (artist, node.word(14)?) }),
                        Content::Equation => {
                            let corner = Point { x: area.x + i32::from(node.word(20)? as i16), y: area.y + i32::from(node.word(21)? as i16) };
                            placing.add(Item::Equation(node.word(18)?, corner));
                        }
                    }
                    Ok(())
                })?;
                self.border(border);
            }
            Kind::Chart => {
                for part in self.children(node)? {
                    self.shape(part, x, y, inside, deeper)?;
                }
            }
            Kind::Drawn(figure) => {
                if let (Inside::Frame, Some(shape)) = (inside, Shape::read(figure, node)?) {
                    self.add(Item::Shape { shape, x, y, shown: self.shown });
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

    fn border(&mut self, border: Option<Border>) {
        self.items.extend(border.map(|border| (Item::Border(border), self.clip)));
    }

    /// Places what is in a frame, none of which leaves its area.
    fn within(&mut self, area: Area, place: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let outer = (self.clip, self.shown);
        self.clip = area.within(outer.0);
        self.shown = self.clip;
        place(self)?;
        (self.clip, self.shown) = outer;
        Ok(())
    }

    /// The areas that frames in another frame hide, those in a group too.
    /// What shows what is below hides nothing.
    fn cover(&self, node: Node<'a>, x: i32, y: i32, hidden: &mut Vec<Area>) -> Result<()> {
        if node.kind == Kind::Chart {
            const HIDES: u16 = 0x4000;
            if node.word(9)? & HIDES == 0 {
                return Ok(());
            }
            let (x, y) = Self::corner(node, x, y)?;
            for part in self.beside(node)? {
                self.cover(part, x, y, hidden)?;
            }
            return Ok(());
        }
        let Some((captions, looks)) = node.frame() else { return Ok(()) };
        // On Star the grid stays out of one that shows what is below, too.
        if !matches!(self.layout.text.form, Form::Star) && Looks::read(node, looks)?.background.is_none() {
            return Ok(());
        }
        let size = if node.kind == Kind::TextFrame { self.grown_text(node, &self.beside(node)?)? } else { node.size()? };
        let (x, y) = Self::corner(node, x, y)?;
        let captions = self.captions(node.link(captions)?)?;
        hidden.push(Area { x: x + captions.left, y: y + captions.top, width: size.width - captions.left - captions.right, height: size.height - captions.top - captions.bottom });
        Ok(())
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

    /// How far a frame in the text that was measured again moves to stay in
    /// the middle of its column.
    fn centered(&self, frame: Node<'_>, width: i32) -> Result<i32> {
        const CENTERED: u16 = 0x4000;
        let Some(above) = frame.link(0)? else { return Ok(0) };
        let above = self.zone.node(above)?;
        let is_centered = above.kind == Kind::Anchored && above.word(6)? & CENTERED != 0;
        Ok(if is_centered { (frame.size()?.width - width) / 2 } else { 0 })
    }

    /// ViewPoint shows such a button like the others.
    fn is_out_of_use(&self, node: Node<'_>) -> Result<bool> {
        const WORKS: u16 = 1;
        Ok(node.kind == Kind::Button && !self.layout.text.form.is_viewpoint() && node.word(31)? & WORKS == 0)
    }

    /// Where something in a frame has its corner; it may lie outside.
    fn corner(node: Node<'_>, x: i32, y: i32) -> Result<(i32, i32)> {
        let at = |i: usize| Ok(i32::from(node.word(i)?.cast_signed()));
        Ok((x + at(4)?, y + at(5)?))
    }

    /// Fills a frame's background and puts out its captions. What is left
    /// is the area between the captions, and the border to draw last.
    fn frame(&mut self, node: Node<'_>, Size { width, height }: Size, x: i32, y: i32, inside: Inside) -> Result<(Area, Option<Border>)> {
        let (captions, looks) = node.frame().ok_or_else(damaged)?;
        let captions = self.captions(node.link(captions)?)?;
        let area = Area { x: x + captions.left, y: y + captions.top, width: width - captions.left - captions.right, height: height - captions.top - captions.bottom };
        let looks = Looks::read(node, looks)?;
        let whole = Area { x, y, width, height };
        // GlobalView for X lets a table on several sheets reach farther right.
        let whole = if self.part.is_some() && matches!(self.layout.text.form, Form::Bytes) { Area { width: width + 1, ..whole } } else { whole };
        let border = looks.border.map(|stroke| Border { stroke, edge: Edge::of(node.kind), inside, area, whole });
        // Star prints white below every text frame, also one that shows what is
        // under it.
        let star = matches!(self.layout.text.form, Form::Star) && node.kind == Kind::TextFrame;
        let background = looks.background.or_else(|| star.then_some(WHITE));
        // White paper stays as it is below a table on several sheets.
        if let Some(color) = background.filter(|&color| self.part.is_none() || color != WHITE) {
            self.add(Item::Background { area, whole, from: whole.corner(), border, color });
        }
        let is_viewpoint = self.layout.text.form.is_viewpoint();
        let is_picture = is_viewpoint && matches!(node.kind, Kind::Framed(Content::Image));
        if is_picture && looks.background.is_none() {
            self.add(Item::Strips(area.around(whole), whole.corner()));
        }
        let (above, below) = self.part.as_ref().map_or((true, true), |part| (part.above, part.below));
        for (text, x, y) in [
            (captions.texts[0], x, area.y),
            (captions.texts[1], x + width - captions.right, area.y),
            (captions.texts[2].filter(|_| above), area.x, y),
            (captions.texts[3].filter(|_| below), area.x, y + height - captions.bottom),
        ] {
            if let Some(text) = text {
                let block = self.node(text)?;
                // Before GlobalView those have it that say so.
                const EMPTY: u16 = 2;
                let text = self.layout.text;
                let left_out = match text.form {
                    Form::Star => false,
                    _ if text.form == Form::Short || text.edition == Edition::Xws => block.word(13)? & EMPTY != 0,
                    Form::Short | Form::Words | Form::Bytes => inside == Inside::Frame,
                };
                if left_out {
                    let Size { width, height } = block.size()?;
                    self.add(Item::Caption(Area { x, y, width, height }));
                }
                self.text(block, x, y)?;
            }
        }
        if is_picture && looks.background.is_some() {
            self.add(Item::White(area));
        }
        Ok((area, border))
    }

    fn captions(&self, record: Option<Ref>) -> Result<Captions> {
        let Some(at) = record else {
            return Ok(Captions::default());
        };
        let record = self.zone.node(at)?;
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

    fn table(&mut self, node: Node<'a>, x: i32, y: i32, table: &mut Table, depth: usize) -> Result<()> {
        let Size { width, .. } = node.size()?;
        let mut y = y;
        for part in self.children(node)? {
            match part.kind {
                Kind::TableColumn => {
                    // The column all others are divided from shows no heading,
                    // only the room for it.
                    let (items, lines) = (self.items.len(), table.lines.len());
                    for columns in self.children(part)?.into_iter().filter(|c| c.kind == Kind::Columns) {
                        self.columns(columns, x, y + part.size()?.height - Self::high(columns)?, table, depth)?;
                    }
                    if self.part.as_ref().is_some_and(|part| !part.heading) {
                        // The lines between the columns begin with the rows.
                        self.items.truncate(items);
                        let below = table.lines.split_off(lines).into_iter().filter(|(layer, _)| *layer == Layer::Columns);
                        let len = table.bottom - y;
                        table.lines.extend(below.map(|(layer, rule)| (layer, Rule { y, len, ..rule })));
                        continue;
                    }
                    let from = (x, y);
                    y += part.size()?.height;
                    table.line(Layer::Header, Self::stroke(node, 10, table.color)?, (x, y), (Direction::Across, width), from);
                }
                Kind::Rows => self.rows(part, x, y, width, table, depth)?,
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
            if i + 1 < count {
                table.line(Layer::Columns, Self::stroke(column, 20, table.color)?, (x + width, y), (Direction::Down, table.bottom - y), (x + if divided.is_some() { 0 } else { before }, y));
            }
            for heading in parts.iter().filter(|p| p.kind == Kind::Heading) {
                let [above, _] = heading.bytes(18)?;
                self.cell(*heading, (x + before, y + room + above + heading.points(16)?), (y, y + height), table)?;
                if let Some(columns) = divided {
                    let from = (x, y);
                    let y = y + height - Self::high(columns)?;
                    table.line(Layer::Headings, Self::stroke(*heading, 18, table.color)?, (x, y), (Direction::Across, width), from);
                    self.columns(columns, x, y, table, deeper)?;
                }
            }
            x += width;
        }
        Ok(())
    }

    /// The rows of a table, or of a divided column within a row.
    fn rows(&mut self, node: Node<'a>, x: i32, y: i32, width: i32, table: &mut Table, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let rows = self.children(node)?;
        let shown = self.part.as_ref().filter(|part| part.list == node.at).map_or(0..rows.len(), |part| part.rows.clone());
        let mut y = y;
        // On Star all their lines come before those in divided columns.
        let is_star = matches!(self.layout.text.form, Form::Star);
        let mut within = Vec::new();
        for (i, row) in rows.into_iter().enumerate().skip(shown.start).take(shown.len()) {
            let [above, _] = row.bytes(8)?;
            let next = y + self.row_with_margins(row)?;
            if i + 1 < shown.end {
                table.line(Layer::Rows, Self::stroke(row, 8, table.color)?, (x, next), (Direction::Across, width), (x, y + above));
            }
            if is_star {
                within.push((row, y + above));
            } else {
                self.row(row, y + above, table, deeper)?;
            }
            y = next;
        }
        within.into_iter().try_for_each(|(row, y)| self.row(row, y, table, deeper))
    }

    /// The nodes under a node, looked at before they are placed. One that
    /// names another node above it ends them, so that each is looked at only
    /// for its own.
    pub fn beside(&self, above: Node<'_>) -> Result<Vec<Node<'a>>> {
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

    pub fn row_with_margins(&self, row: Node<'a>) -> Result<i32> {
        let [above, below] = row.bytes(8)?;
        Ok(above + row.size()?.height + below)
    }

    /// What one row has in each column; `y` is below its margin.
    fn row(&mut self, row: Node<'a>, y: i32, table: &mut Table, depth: usize) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or_else(damaged)?;
        let height = row.size()?.height;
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
                    let at = (column.x + column.margin, y + lead(size.height)?);
                    let [above, _] = row.bytes(8)?;
                    self.cell(part, at, (y - above, y + height), table)?;
                }
                // A divided column with one row of parts, or with several.
                Kind::Row => {
                    let [above, below] = part.bytes(8)?;
                    self.row(part, y + lead(above + size.height + below)? + above, table, deeper)?;
                }
                Kind::Rows => {
                    let column = named(8)?;
                    // Star has them at the top.
                    let lead = if matches!(self.layout.text.form, Form::Star) { 0 } else { lead(size.height)? };
                    self.rows(part, column.x, y + lead, size.width, table, deeper)?;
                }
                _ => return Err(damaged()),
            }
        }
        Ok(())
    }
}
