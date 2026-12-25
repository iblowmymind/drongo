//! A page that a long table makes higher than its paper prints on several
//! sheets. Each has the page's heading and footing, and the table goes on
//! where the last sheet's rows ended.

use super::layout::Layout;
use super::place::{Item, Placing, DEEPEST};
use super::stroke::Area;
use super::zone::{Kind, Node, Ref, Zone};
use super::{DocumentError, Result, Size};
use std::ops::Range;

/// The rows of a table that one sheet shows.
pub(super) struct Part {
    /// Its list of rows.
    pub list: Ref,
    pub rows: Range<usize>,
    /// If the headings of its columns stand above them.
    pub heading: bool,
    /// How much lower the table is without the others.
    pub hidden: i32,
    /// If the captions above and below it are shown.
    pub above: bool,
    pub below: bool,
}

/// The paper of a page, and how much of it the headings and footings take.
struct Paper {
    size: Size,
    heading: i32,
    footing: i32,
}

impl Paper {
    fn of(zone: &Zone, page: Node<'_>) -> Result<Option<Paper>> {
        // A page that names no paper is as large as it is.
        let Some(style) = page.link(12).ok().flatten() else { return Ok(None) };
        let Some(layout) = zone.node(style)?.link(2)? else { return Ok(None) };
        let layout = zone.node(layout)?;
        Ok(Some(Paper { size: Size { width: layout.points(3)?, height: layout.points(4)? }, heading: layout.points(8)?, footing: layout.points(9)? }))
    }
}

/// The sheets of a page while they are placed.
struct Sheets<'a> {
    zone: &'a Zone,
    layout: &'a Layout<'a>,
    page: Node<'a>,
    paper: Paper,
    done: Vec<Sheet>,
    now: Placing<'a>,
    /// Where on the sheet the next thing stands.
    x: i32,
    y: i32,
}

/// What is on one sheet, each with the area nothing of it leaves.
pub(super) type Sheet = Vec<(Item, Area)>;

/// The sheets of a page, and their size.
pub(super) fn sheets<'a>(zone: &'a Zone, layout: &'a Layout<'a>, page: Node<'a>, size: Size) -> Result<(Size, Vec<Sheet>)> {
    let whole = || Ok((size, vec![Placing::page(zone, layout, page, size)?]));
    if zone.is_older() {
        return whole();
    }
    let Some(paper) = Paper::of(zone, page)?.filter(|paper| size.height > paper.size.height) else { return whole() };
    let now = Placing::new(zone, layout, paper.size);
    let Some((column, x, y)) = now.column(page)? else { return whole() };
    let size = paper.size;
    let mut sheets = Sheets { zone, layout, page, paper, done: Vec::new(), now, x, y };
    let Some(long) = sheets.long_table(column)? else { return whole() };
    sheets.ends()?;
    for node in sheets.now.beside(column)? {
        if node.at == long.anchor.at {
            sheets.table(&long)?;
            continue;
        }
        let height = sheets.now.size(node)?.height;
        if sheets.y + height > sheets.bottom() {
            sheets.turn()?;
        }
        sheets.now.put(node, sheets.x, sheets.y, DEEPEST)?;
        sheets.y += height;
    }
    sheets.done.push(sheets.now.items);
    Ok((size, sheets.done))
}

/// A table that goes on past the paper's end.
struct Long<'a> {
    anchor: Node<'a>,
    height: i32,
    /// The height of its columns' headings, and if each sheet has them.
    heading: i32,
    repeated: bool,
    /// The same of its captions.
    above: bool,
    below: bool,
    /// Its list of rows, and the height of each with its margins.
    list: Ref,
    rows: Vec<i32>,
}

impl<'a> Sheets<'a> {
    fn bottom(&self) -> i32 {
        self.paper.size.height - self.paper.footing
    }

    /// The first thing that leaves the paper, if it is a table.
    fn long_table(&self, column: Node<'a>) -> Result<Option<Long<'a>>> {
        let mut y = self.y;
        for anchor in self.now.beside(column)? {
            let height = self.now.size(anchor)?.height;
            y += height;
            if y <= self.bottom() {
                continue;
            }
            let first = |node: Node<'a>, kind: Kind| Ok(self.now.beside(node)?.into_iter().find(|n| n.kind == kind));
            let Some(frame) = Some(anchor).filter(|n| n.kind == Kind::Anchored).map_or(Ok(None), |n| first(n, Kind::TableFrame))? else { return Ok(None) };
            let Some(table) = first(frame, Kind::Table)? else { return Ok(None) };
            let Some(list) = first(table, Kind::Rows)? else { return Ok(None) };
            const REPEATED: u16 = 1 << 6;
            const ABOVE_ONCE: u16 = 1 << 3;
            const BELOW_ONCE: u16 = 1 << 2;
            let looks = table.word(9)?;
            return Ok(Some(Long {
                anchor,
                height,
                heading: first(table, Kind::TableColumn)?.map_or(Ok(0), |column| column.size().map(|size| size.height))?,
                repeated: looks & REPEATED != 0,
                above: looks & ABOVE_ONCE == 0,
                below: looks & BELOW_ONCE == 0,
                list: list.at,
                rows: self.now.beside(list)?.into_iter().map(|row| self.now.row_with_margins(row)).collect::<Result<_>>()?,
            }));
        }
        Ok(None)
    }

    /// Goes on to the next sheet.
    fn turn(&mut self) -> Result<()> {
        const MOST: usize = 1000;
        if self.done.len() == MOST {
            return Err(DocumentError::TooLarge);
        }
        let next = Placing::new(self.zone, self.layout, self.paper.size);
        self.done.push(std::mem::replace(&mut self.now, next).items);
        self.y = self.paper.heading;
        self.ends()
    }

    /// The heading and the footing of a sheet.
    fn ends(&mut self) -> Result<()> {
        let mut heading = true;
        for node in self.now.beside(self.page)? {
            match node.kind {
                Kind::Text if heading => self.now.text(node, 0, 0)?,
                Kind::Text => self.now.text(node, 0, self.paper.size.height - node.size()?.height)?,
                Kind::List | Kind::Column => heading = false,
                _ => {}
            }
        }
        Ok(())
    }

    fn table(&mut self, long: &Long<'a>) -> Result<()> {
        let all: i32 = long.rows.iter().sum();
        let mut from = 0;
        loop {
            let heading = from == 0 || long.repeated;
            let around = long.height - all - if heading { 0 } else { long.heading };
            let room = self.bottom() - self.y - around;
            let mut shown = 0;
            // One row stands on a sheet however high it is.
            let fit = long.rows[from..].iter().take_while(|&&row| {
                shown += row;
                shown <= room
            }).count().max(1);
            let rows = from..(from + fit).min(long.rows.len());
            let last = rows.end == long.rows.len();
            let height = around + long.rows[rows.clone()].iter().sum::<i32>();
            self.now.part = Some(Part { list: long.list, rows: rows.clone(), heading, hidden: long.height - height, above: long.above || from == 0, below: long.below || last });
            self.now.put(long.anchor, self.x, self.y, DEEPEST)?;
            self.now.part = None;
            self.y += height;
            if last {
                return Ok(());
            }
            from = rows.end;
            self.turn()?;
        }
    }
}
