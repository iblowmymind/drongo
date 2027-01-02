//! Star, ViewPoint and GlobalView documents: opened read only and drawn as
//! the workstation shows them. docs/DOCUMENTS.md lists what is covered.
//!
//! A stored document is an NSFile with segments: a page of (segment,
//! length) pairs, then each segment, padded to whole pages. Segment 0 is
//! the tree of pages and blocks (`zone`), segment 1 the text with its
//! styles (`text`).

mod accent;
mod arabic;
mod arc;
mod beside;
mod breaks;
mod canvas;
mod cards;
mod dictionary;
mod direction;
mod draw;
mod equation;
mod extract;
mod family;
mod frame;
mod grid;
mod gvx_screen;
mod hyphenation;
pub mod icon;
mod illustration;
mod image;
mod imager;
mod interim;
mod interpress;
mod layout;
mod letters;
mod lexicon;
mod nib;
mod older;
mod older_illustration;
mod palette;
mod pen;
mod page_text;
mod place;
pub mod reading;
mod records;
mod screen_font;
mod shape;
mod sheet;
mod sheets;
mod star;
pub mod store;
mod stroke;
mod symbols;
mod text;
mod trace;
pub mod unicode;
mod vertical;
pub mod x860;
pub mod xchar;
mod zone;

#[cfg(test)]
mod robustness;
#[cfg(test)]
mod tests;

pub use beside::Beside;
pub use cards::{Cards, STACK};
pub use canvas::{Canvas, CANVAS, COLOR_CANVAS};
pub use draw::{Picture, View};
pub use interpress::{bound, Colors, Printing};
pub use dictionary::{Dictionary, Language};
pub use lexicon::Lexicon;
pub use records::{Records, BASE_VIEW, VIEW, VIEW_NUMBER};
pub use sheet::{Purpose, Sheet, SPREADSHEET};
pub use screen_font::{Face, ScreenFonts};
pub use accent::Accents;
pub use symbols::Points;

use beside::Edition;
use equation::{Equations, Piece, Slope, Unit};
use frame::Edge;
use illustration::{Held, Illustrations};
use image::{Framed, Images};
use layout::{Layout, Sizes};
use place::{Block, Item, Placing};
use shape::{End, Point, Shape};
use stroke::{Area, Stroke};
use text::{Form, Text, WHITE};
use trace::Tracer;
use zone::{Node, Page, Zone};

/// Why a document cannot be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentError {
    /// Not a stored document at all.
    NotADocument,
    /// A length, pointer or count in it leads nowhere.
    Damaged(&'static str),
    /// Larger than any workstation could make.
    TooLarge,
    /// A record file whose fields have not been set up.
    NoFields,
    /// No page of that number.
    NoSuchPage,
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocumentError::NotADocument => write!(f, "This is not a document."),
            DocumentError::Damaged(what) => write!(f, "The document is damaged ({what})."),
            DocumentError::TooLarge => write!(f, "The document is too large to show."),
            DocumentError::NoFields => write!(f, "The record file has no fields yet."),
            DocumentError::NoSuchPage => write!(f, "The document has no such page."),
        }
    }
}

/// Red, green and blue of a color given by Xerox's Y, E and S, all as
/// parts of 1 (Cedar's `matRGBFromYES`). A color no screen can show leads
/// outside of 0 to 1.
pub fn rgb_from_yes([y, e, s]: [f64; 3]) -> [f64; 3] {
    [y + 1.431 * e + 0.126 * s, y - 0.569 * e + 0.126 * s, y + 0.431 * e - 1.874 * s]
}

type Result<T> = std::result::Result<T, DocumentError>;

/// The bytes of a page of a file.
const PAGE: usize = 512;
/// A picture is no larger than a square with this side, in points: more than an
/// A0 sheet.
const LARGEST: i32 = 4000;

/// Big-endian words, read with every index checked.
fn word(words: &[u16], at: usize) -> Result<u16> {
    words.get(at).copied().ok_or(DocumentError::Damaged("it ends early"))
}

/// Two words, the low one first.
fn long(words: &[u16], at: usize) -> Result<usize> {
    Ok(usize::from(word(words, at)?) | usize::from(word(words, at + 1)?) << 16)
}

fn words(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|&b| u16::from_be_bytes(b)).collect()
}

/// The segments of a stored file.
fn segments(bytes: &[u8]) -> Result<Vec<(u16, &[u8])>> {
    const MOST: usize = 85;
    let index = bytes.get(..PAGE).ok_or(DocumentError::NotADocument)?;
    let count = usize::from(u16::from_be_bytes([index[0], index[1]]));
    if count == 0 || count > MOST {
        return Err(DocumentError::NotADocument);
    }
    let mut at = PAGE;
    index[2..].as_chunks::<6>().0.iter().take(count).map(|e| {
        let len = u32::from_be_bytes([e[2], e[3], e[4], e[5]]) as usize;
        let end = at.checked_add(len).ok_or(DocumentError::NotADocument)?;
        let segment = bytes.get(at..end).ok_or(DocumentError::Damaged("a segment is cut off"))?;
        at = end.next_multiple_of(PAGE);
        Ok((u16::from_be_bytes([e[0], e[1]]), segment))
    }).collect()
}

/// A size in points; on the screen a point is a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// What the workstation's software gives a document to be drawn with.
#[derive(Default)]
pub struct Resources {
    pub fonts: ScreenFonts,
    /// To hyphenate by, one for a language.
    pub dictionaries: Vec<Dictionary>,
    pub icons: icon::Icons,
    /// The small points of illustrations.
    pub points: Points,
}

impl Resources {
    fn take(&mut self, kind: extract::Kind, file: &[u8]) {
        match kind {
            // A damaged file adds nothing.
            extract::Kind::Font => drop(self.fonts.add(file)),
            extract::Kind::Dictionary => self.dictionaries.extend(Dictionary::open(file)),
            extract::Kind::Icons => drop(self.icons.add(file)),
            extract::Kind::Points => self.points.add(file),
            extract::Kind::Accents => self.fonts.accents.add(file),
        }
    }

    /// Whether a file has nothing that is not here.
    fn has(&self, kind: extract::Kind, file: &[u8]) -> bool {
        match kind {
            extract::Kind::Font => {
                let mut fonts = ScreenFonts::default();
                fonts.add(file).is_ok() && self.fonts.cover(&fonts)
            }
            extract::Kind::Points => !self.points.is_empty(),
            extract::Kind::Accents => self.fonts.accents.has(file),
            extract::Kind::Dictionary => Dictionary::open(file).is_some_and(|new| self.dictionaries.iter().any(|d| d.language() == new.language())),
            extract::Kind::Icons => {
                let mut icons = icon::Icons::default();
                icons.add(file).is_ok() && self.icons.cover(&icons)
            }
        }
    }
}

/// A font a document uses and nobody installed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Missing {
    pub family: String,
    pub size: u8,
    pub style: store::FontStyle,
}

/// An open document.
pub struct Document {
    zone: Zone,
    text: Text,
    images: Images,
    illustrations: Illustrations,
    equations: Equations,
    pages: Vec<Page>,
    sizes: Sizes,
}


impl Document {
    pub fn open(bytes: &[u8]) -> Result<Document> {
        let segments = segments(bytes)?;
        let segment = |id| segments.iter().find(|s| s.0 == id).map(|s| words(s.1)).ok_or(DocumentError::NotADocument);
        let (zone, pages) = Zone::open(segment(0)?)?;
        let text = Text::open(segment(1)?, &zone)?;
        let illustrations = Illustrations::new(&segments, text.form);
        let equations = zone.equations(&segments);
        Ok(Document { zone, text, images: Images::new(&segments), illustrations, equations, pages, sizes: Sizes::AsStored })
    }

    /// How it is shown, by what the software keeps beside it.
    pub fn with(mut self, beside: &Beside) -> Document {
        self.illustrations.detail = beside.detail();
        self.sizes = beside.sizes();
        self.text.edition = beside.edition();
        self.illustrations.edition = self.text.edition;
        self.text.scale = beside.scale().unwrap_or(self.text.scale);
        self
    }

    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    fn page(&self, n: usize) -> Result<Node<'_>> {
        self.zone.node(self.pages.get(n).ok_or(DocumentError::NoSuchPage)?.at)
    }

    pub fn page_size(&self, n: usize) -> Result<Size> {
        let size = self.page(n)?.size()?;
        if size.width.saturating_mul(size.height) > LARGEST * LARGEST {
            return Err(DocumentError::TooLarge);
        }
        Ok(size)
    }

    /// The fonts to install so that no character is a black box.
    pub fn missing(&self, resources: &Resources) -> Vec<Missing> {
        let mut missing: Vec<_> = Layout::new(&self.text, resources, String::new(), self.sizes).missing().into_iter().map(Face::describe).collect();
        missing.sort();
        missing.dedup();
        missing
    }

    /// The block of a text in an illustration, and the part of it that shows.
    fn held_text(&self, layout: &Layout<'_>, node: zone::Ref, (x, y): (i32, i32), clip: Area) -> Result<Option<(Block, Area)>> {
        let Some(node) = self.zone.node(node)?.child()? else { return Ok(None) };
        let block = layout.fitted(Block { flows: false, ..Block::read(self.zone.node(node)?, x, y)? })?;
        let clip = block.area().within(clip);
        Ok(Some((block, clip)))
    }

    /// Shows a text or a picture in an illustration.
    fn held(&self, picture: &mut Picture, layout: &Layout<'_>, held: Held, view: View) -> Result<()> {
        match held {
            Held::Text { node, x, y, .. } => {
                let outer = picture.shown();
                let Some((block, clip)) = self.held_text(layout, node, (x, y), outer)? else { return Ok(()) };
                picture.cut(clip);
                for line in layout.shown(&block)? {
                    picture.line(&line, view);
                }
                picture.cut(outer);
            }
            Held::Image { node, area } => {
                let Some(node) = self.zone.node(node)?.child()? else { return Ok(()) };
                if let Some(framed) = Framed::read(self.zone.node(node)?, area)? {
                    self.images.draw(picture, framed, self.text.color(framed.color));
                }
            }
        }
        Ok(())
    }

    /// The block of a text in an equation, if it is there.
    fn equation_text(&self, layout: &Layout<'_>, node: zone::Ref, Point { x, y }: Point) -> Result<Block> {
        layout.fitted(Block { flows: false, ..Block::read(self.zone.node(node)?, x, y)? })
    }

    /// Page `n`, from 0, as the workstation's screen shows it.
    pub fn draw(&self, n: usize, resources: &Resources, view: View) -> Result<Picture> {
        let size = self.page_size(n)?;
        let mut picture = Picture::new(size);
        let layout = Layout::new(&self.text, resources, self.pages[n].number.to_string(), self.sizes);
        for (item, clip) in place::as_shown(Placing::page(&self.zone, &layout, self.page(n)?, size)?) {
            picture.cut(clip);
            match item {
                Item::Text(block) => {
                    for line in layout.shown(&block)? {
                        picture.line(&line, view);
                    }
                }
                Item::Begins | Item::Ends | Item::Caption(_) | Item::White(_) | Item::Strips(..) | Item::Inserted { .. } => {}
                Item::Background { area, color, .. } => picture.fill(area, self.text.color(color)),
                Item::Border(border) if border.edge == Edge::Button && !self.text.form.is_viewpoint() => {
                    let (stroke @ Stroke { pattern, color, .. }, lines) = border.around_button();
                    let width = stroke.thickness();
                    for [from, to] in lines {
                        let side = Shape::Line { from, to, line: shape::Line { width, pattern, color }, ends: [End::Round; 2] };
                        Tracer { picture: &mut picture, origin: Point { x: 0, y: 0 }, color: &|n| self.text.color(n), form: self.text.form, edition: self.text.edition }.draw(&side);
                    }
                }
                Item::Border(border) => picture.areas(border.areas(self.text.form), self.text.color(border.stroke.color)),
                Item::Rule(rule) => {
                    if let Some((area, color)) = rule.ground() {
                        picture.fill(area, self.text.color(color));
                    }
                    picture.areas(rule.areas(self.text.form), self.text.color(rule.stroke.color));
                }
                Item::Ground(area, color) => picture.fill(area, self.text.color(color)),
                Item::Corner(Point { x, y }, color) => picture.set(x, y, self.text.color(color)),
                Item::Image(framed) => self.images.draw(&mut picture, framed, self.text.color(framed.color)),
                Item::Illustration { area, drawn } => self.illustrations.draw(&mut picture, &resources.points, area, drawn, &mut |picture, held| {
                    // What is not there leaves its place empty.
                    let _ = self.held(picture, &layout, held, view);
                }),
                Item::Equation(number, corner) => {
                    // Not looked at in GlobalView for X.
                    let slope = if self.text.form == Form::Words && self.text.edition != Edition::Xws { Slope::Behind } else { Slope::Even };
                    for piece in self.equations.pieces(number, corner, Unit::Pixels, &resources.fonts) {
                        match piece {
                            Piece::Text(node, at) => {
                                // What is not there leaves its place empty.
                                let Ok(block) = self.equation_text(&layout, node, at) else { continue };
                                picture.cut(block.area().within(clip));
                                // It lies on top of what its equation has shown before.
                                picture.fill(block.area(), WHITE);
                                for line in layout.shown(&block)? {
                                    picture.line(&line, view);
                                }
                                picture.cut(clip);
                            }
                            other => other.draw(&mut picture, &resources.fonts, slope),
                        }
                    }
                }
                Item::Grid(corner, area, grid) => grid.draw(corner, area, &mut picture),
                Item::OutOfUse(area) => grid::dot(area, &mut picture),
                Item::Shape { shape, x, y, shown } => {
                    picture.cut(shown);
                    Tracer { picture: &mut picture, origin: Point { x, y }, color: &|n| self.text.color(n), form: self.text.form, edition: self.text.edition }.draw(&shape);
                }
            }
        }
        Ok(picture)
    }
}
