//! Documents as Interpress masters, written as GlobalView writes them.
//! Unlike the screen's, all places are in micas, and text is as wide as the
//! printer's own fonts.
mod conic;
mod dashes;
mod figure;
mod image;
mod master;
mod press;
mod shape;
#[cfg(test)]
mod tests;
mod typeface;

use super::layout::{Layout, Line, Role};
use super::place::{Item, Placing};
use super::text::{Style, Underline};
use super::{Document, Resources, Result};
use press::{Correct, Press};

/// What a master says of itself, and which pages it has.
#[derive(Debug, Clone, Copy)]
pub struct Printing<'a> {
    pub name: &'a str,
    /// Who prints it, with domain and organization.
    pub sender: &'a str,
}

/// Micas from the page's edge, for whole points.
pub(super) fn micas(points: i32) -> i32 {
    (i64::from(points) * 35_277 / 1000) as i32
}

impl Document {
    /// The whole document as an Interpress master.
    pub fn interpress(&self, resources: &Resources, printing: Printing<'_>) -> Result<Vec<u8>> {
        let mut press = Press::new(printing.name, printing.sender, self.text.styles.iter().map(|s| s.face));
        for n in 0..self.pages() {
            let size = self.page_size(n)?;
            press.page(size.width, size.height);
            let layout = Layout::new(&self.text, resources, self.pages[n].number.to_string(), self.zone.is_older());
            for (item, clip) in Placing::page(&self.zone, &layout, self.page(n)?, size)? {
                match item {
                    // A block without any height does not even give a place.
                    Item::Text(block) if block.size.height == 0 => {}
                    Item::Text(block) => {
                        for line in layout.block(&block)? {
                            press.line(&line, micas(block.x));
                        }
                    }
                    Item::Begins => press.above(true),
                    Item::Ends => press.above(false),
                    Item::Background { area, border, color } => press.background(area, border, clip, self.text.gray(color)),
                    Item::Caption(area) => press.caption(area),
                    Item::Border(border) => press.border(&border, clip),
                    Item::Rule(rule) => press.table_rule(&rule, clip),
                    Item::Shape { shape, x, y } => press.shape(&shape, (x, y), clip, &|n| self.text.gray(n)),
                    Item::Image(framed) => {
                        if let Some(standing) = self.images.find(framed) {
                            press.image(&standing, self.text.gray(framed.color));
                        }
                    }
                    Item::Corner(..) | Item::Illustration { .. } | Item::Grid(..) => {}
                }
            }
            press.end_page();
        }
        Ok(press.finish())
    }
}

impl Press {
    fn line(&mut self, line: &Line<'_>, x: i32) {
        let paper = &line.paper;
        self.place(x + paper.begin, micas(line.baseline));
        let after = line.characters.iter().rposition(|c| matches!(c.role, Role::Tab { .. })).map_or(0, |i| i + 1);
        self.characters(line, 0..after, x);
        match paper.width {
            Some(width) => self.correct(Correct { width, spaces: paper.spaces }, |press| press.characters(line, after..usize::MAX, x)),
            None => self.characters(line, after..usize::MAX, x),
        }
    }

    fn characters(&mut self, line: &Line<'_>, part: std::ops::Range<usize>, x: i32) {
        let mut looks = line.paper.looks.iter().filter(|(before, _)| part.contains(before)).peekable();
        let end = part.end.min(line.characters.len());
        let mut next = part.start;
        while next < end {
            while let Some((_, style)) = looks.next_if(|(before, _)| *before <= next) {
                self.look(style.face);
            }
            let first = &line.characters[next];
            if let Role::Tab { .. } = first.role {
                self.ruled(&first.style, |press| press.place(x + first.paper, micas(line.baseline)));
                next += 1;
                continue;
            }
            // Characters that look the same have their lines drawn at once.
            let run = line.characters[next..end].iter().take_while(|c| !matches!(c.role, Role::Tab { .. }) && c.style == first.style);
            next += run.clone().count();
            self.ruled(&first.style, |press| run.for_each(|c| press.character(super::layout::shown(c.code))));
        }
        for (_, style) in looks {
            self.look(style.face);
        }
    }

    /// Puts out what has this style with the lines under and through it.
    fn ruled(&mut self, style: &Style, put: impl FnOnce(&mut Press)) {
        let ruled = style.underline != Underline::None || style.strikeout;
        if ruled {
            self.begin_rule();
        }
        put(self);
        if ruled {
            self.end_rule(style.face.size, style.underline, style.strikeout);
        }
    }
}
