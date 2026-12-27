//! Files drawn to be read: Star, ViewPoint and GlobalView documents as the
//! workstation's screen shows them, canvases, spreadsheets, record files,
//! stacks of cards, and documents of the 860 word processor as they print
//! (all `xerox_documents`), Interpress masters as they print, pictures and
//! plain text.  The web client and the Manager
//! both show what is drawn here.
//!
//! Pages leave here as pictures and text as text, so nothing in a file can
//! do anything where it is shown.
//!
//! What a file is, is decided in [`Kind::of`] and nowhere else.  A new kind
//! is a variant there, and an arm in [`Contents::open`], [`Contents::page`],
//! [`Contents::text`] and [`Contents::master`].

use crate::api::methods::base64;
use crate::client::letters;
use crate::mail::old::FILE_860;
use crate::pcfa;
use crate::print::spooler::{picture, NoPreview};
use crate::print::text::Texts;
use crate::server::Server;
use crate::xns::filing::attributes::{T_TEXT, T_UNSPECIFIED};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use xerox_documents::{x860, Beside, Canvas, Cards, Document, DocumentError, Picture, Printing, Purpose, Records, Sheet, Size, View, BASE_VIEW, CANVAS, COLOR_CANVAS, SPREADSHEET, STACK};

/// The file types that say what is in a file.
pub const DOCUMENT: u32 = 4353;
pub const INTERPRESS: u32 = 4361;
pub const MAIL_NOTE: u32 = 4;
/// Books and shared books of ViewPoint and of GlobalView, and the shared
/// ones as they stand in a drawer.
pub const BOOKS: [u32; 5] = [4444, 4534, 4531, 5152, 5640];
/// What an Interpress master starts with.
const MASTER: &[u8] = b"Interpress/Xerox/";
/// The most text shown, in bytes.
const MAX_TEXT: usize = 1 << 20;
/// How much of a file is looked at to tell whether it is text.
const LOOKED_AT: usize = 1 << 16;
/// The longest side of a picture shown, in pixels.
const MAX_SIDE: usize = 8192;
/// The width of a small picture of a page, in pixels at least.
const SMALL: usize = 360;

/// Why a file cannot be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Nothing here draws what it is.
    UnknownType,
    Damaged,
    TooLarge,
    /// Of a record file: its fields have not been set up.
    NoFields,
    NoSuchPage,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Problem::UnknownType => "There is no preview of this kind of file.",
            Problem::Damaged => "The file is damaged.",
            Problem::TooLarge => "The file is too large to show.",
            Problem::NoFields => "The record file has no fields yet.",
            Problem::NoSuchPage => "There is no such page.",
        })
    }
}

impl From<DocumentError> for Problem {
    fn from(e: DocumentError) -> Problem {
        match e {
            DocumentError::NotADocument | DocumentError::Damaged(_) => Problem::Damaged,
            DocumentError::TooLarge => Problem::TooLarge,
            DocumentError::NoFields => Problem::NoFields,
            DocumentError::NoSuchPage => Problem::NoSuchPage,
        }
    }
}

impl From<NoPreview> for Problem {
    fn from(p: NoPreview) -> Problem {
        match p {
            NoPreview::Missing => Problem::NoSuchPage,
            NoPreview::Held | NoPreview::NotKept | NoPreview::UnknownFont => Problem::UnknownType,
            NoPreview::Empty(_) | NoPreview::Failed(_) => Problem::Damaged,
        }
    }
}

type Result<T> = std::result::Result<T, Problem>;

/// A width and a height, in points; a picture's in pixels.
pub type PageSize = (usize, usize);

/// What can be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    /// A document of the Xerox 860 word processor.
    Document860,
    /// A picture painted dot by dot, or scanned.
    Canvas,
    Spreadsheet,
    /// The records of a record file as one of its views shows them, 0 for
    /// the Base View.
    Records { view: usize },
    Interpress,
    /// A PNG or a JPEG of this size.
    Picture(PageSize),
    Text,
    /// The cards of a ViewCards stack, from the file of this type in it.
    Cards { file_type: u32 },
    /// What a book holds, one after another.
    Book,
}

impl Kind {
    /// What a file is: by its type, and where that says nothing by what is
    /// in it.
    pub fn of(file_type: u32, data: &[u8]) -> Option<Kind> {
        match file_type {
            DOCUMENT => return Some(Kind::Document),
            CANVAS | COLOR_CANVAS => return Some(Kind::Canvas),
            SPREADSHEET => return Some(Kind::Spreadsheet),
            BASE_VIEW => return Some(Kind::Records { view: 0 }),
            INTERPRESS => return Some(Kind::Interpress),
            FILE_860 => return Some(Kind::Document860),
            T_TEXT => return Some(Kind::Text),
            // One made by a workstation has its words elsewhere.
            MAIL_NOTE if !data.is_empty() => return Some(Kind::Text),
            _ => {}
        }
        // A black and white canvas is a kind of master.
        if Canvas::is_one(data) {
            return Some(Kind::Canvas);
        }
        if data.starts_with(MASTER) {
            return Some(Kind::Interpress);
        }
        if let Some(size) = png_size(data).or_else(|| jpeg_size(data)) {
            return Some(Kind::Picture(size));
        }
        if file_type == T_UNSPECIFIED && x860::Document::is_one(data) {
            return Some(Kind::Document860);
        }
        if file_type == T_UNSPECIFIED && Document::open(data).is_ok_and(|d| d.pages() > 0) {
            return Some(Kind::Document);
        }
        is_text(data).then_some(Kind::Text)
    }
}

fn be(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |n, b| n << 8 | usize::from(*b))
}

fn png_size(data: &[u8]) -> Option<PageSize> {
    let head = data.get(..24).filter(|h| h.starts_with(b"\x89PNG\r\n\x1a\n") && h[12..16] == *b"IHDR")?;
    Some((be(&head[16..20]), be(&head[20..24])))
}

fn jpeg_size(data: &[u8]) -> Option<PageSize> {
    let mut rest = data.strip_prefix(b"\xFF\xD8")?;
    loop {
        let [0xFF, marker, a, b, ..] = *rest else { return None };
        if marker == 0xFF {
            rest = &rest[1..];
            continue;
        }
        let segment = rest.get(2..2 + be(&[a, b]))?;
        // A frame's head: its precision, its height and its width.
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some((be(segment.get(5..7)?), be(segment.get(3..5)?)));
        }
        if segment.len() < 2 {
            return None;
        }
        rest = &rest[2 + segment.len()..];
    }
}

/// Whether a file nobody gave a type is text to be read: words and line
/// ends, in ASCII, UTF-8 or Xerox's characters, and nothing that text never
/// has.
fn is_text(data: &[u8]) -> bool {
    let start = data.get(..LOOKED_AT).unwrap_or(data);
    let (mut plain, mut all) = (0usize, 0usize);
    let mut bytes = start.iter();
    while let Some(b) = bytes.next() {
        all += 1;
        match b {
            // A change of Xerox's character set, and the set.
            0xFF => drop(bytes.next()),
            b'\t' | b'\n' | b'\r' | 0x0C | b' '..=b'~' => plain += 1,
            // The end of a file's text, before what an editor keeps there.
            0x1A if plain > 0 => break,
            0..=0x1F | 0x7F => return false,
            0x80..=0xFE => {}
        }
    }
    let utf8 = match std::str::from_utf8(start) {
        Ok(_) => true,
        // The last character looked at may be cut.
        Err(e) => e.error_len().is_none() && start.len() < data.len(),
    };
    plain > 0 && (utf8 || plain * 4 >= all * 3)
}

/// Text as it is read: UTF-8 where it is that, or a workstation's.
fn text(data: &[u8]) -> String {
    let start = data.get(..MAX_TEXT).unwrap_or(data);
    let utf8 = match std::str::from_utf8(start) {
        Ok(t) => Some(t),
        Err(e) if e.error_len().is_none() && start.len() < data.len() => std::str::from_utf8(&start[..e.valid_up_to()]).ok(),
        Err(_) => None,
    };
    match utf8 {
        Some(t) => t.trim_start_matches('\u{FEFF}').replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect(),
        None => letters::read(&start.iter().map(|b| char::from(*b)).collect::<String>().replace("\r\n", "\r")),
    }
}

/// How a file is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// The width and the height of each page; `prints` when it can go to a
    /// printer.
    Pages { sizes: Vec<PageSize>, prints: bool },
    Picture(PageSize),
    Text(String),
}

/// A picture of a page, counted from 1: a PNG, or the JPEG the file is.
pub struct Page {
    pub page: usize,
    pub pages: usize,
    pub png: Vec<u8>,
}

impl Opened {
    pub fn json(&self) -> Value {
        match self {
            Opened::Pages { sizes, prints } => json!({"pages": sizes, "prints": prints}),
            Opened::Picture(size) => json!({"picture": size}),
            Opened::Text(text) => json!({"text": text}),
        }
    }
}

impl Page {
    pub fn json(&self) -> Value {
        json!({"page": self.page, "pages": self.pages, "png": base64(&self.png)})
    }
}

fn whole(size: Size) -> PageSize {
    (size.width.unsigned_abs() as usize, size.height.unsigned_abs() as usize)
}

/// The size of each of a document's pages.
fn sizes(pages: usize, size: impl Fn(usize) -> std::result::Result<Size, DocumentError>) -> Result<Vec<PageSize>> {
    Ok((0..pages).map(|n| size(n).map(whole)).collect::<std::result::Result<_, _>>()?)
}

/// What the documents' own pages are counted by, from 0.
fn index(page: usize) -> Result<usize> {
    page.checked_sub(1).ok_or(Problem::NoSuchPage)
}

/// A page as a PNG.
fn drawn(p: &Picture, small: bool) -> Vec<u8> {
    let (w, h) = whole(p.size);
    // Whole pixels are averaged, so a small page has soft gray text and no
    // broken lines.
    let k = if small { (w / SMALL).max(1) } else { 1 };
    let at = |x: usize, y: usize| p.pixels.get(y * w + x).copied().unwrap_or([255; 3]);
    picture(w.div_ceil(k), h.div_ceil(k), |x, y| {
        let block = (y * k..((y + 1) * k).min(h)).flat_map(|y| (x * k..((x + 1) * k).min(w)).map(move |x| (x, y)));
        let (sum, n) = block.fold(([0usize; 3], 0usize), |(s, n), (x, y)| (std::array::from_fn(|i| s[i] + usize::from(at(x, y)[i])), n + 1));
        sum.map(|s| (s / n.max(1)) as u8)
    })
}

/// What is in a file, to be shown.
pub struct Contents {
    kind: Kind,
    data: Vec<u8>,
    /// What a document's software keeps beside it.
    beside: Beside,
    /// The documents of a book, each with its pages counted.
    chapters: Vec<(Contents, usize)>,
}

/// What a book shows of all it holds, each with its position, its name and
/// its version: the newest version of each, in the book's own order. The
/// workstation keeps the order as Filing positions.
pub fn chapters<T>(mut all: Vec<(Option<Vec<u16>>, String, u16, T)>) -> Vec<T> {
    let mut newest: HashMap<String, u16> = HashMap::new();
    for (_, name, version, _) in &mut all {
        *name = name.to_lowercase();
        let last = newest.entry(name.clone()).or_default();
        *last = (*version).max(*last);
    }
    all.retain(|(_, name, version, _)| newest.get(name) == Some(version));
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all.into_iter().map(|(.., of)| of).collect()
}

impl Contents {
    /// Of a book, by what it holds in order. What has no pages is left out.
    pub fn book(all: impl Iterator<Item = Contents>, server: &Server) -> Result<Contents> {
        let pages = |c: Contents| match c.open(server) {
            Ok(Opened::Pages { sizes, .. }) => Some((c, sizes.len())),
            Ok(Opened::Picture(_) | Opened::Text(_)) | Err(_) => None,
        };
        let chapters: Vec<_> = all.filter_map(pages).collect();
        if chapters.is_empty() {
            return Err(Problem::UnknownType);
        }
        Ok(Contents { kind: Kind::Book, data: Vec::new(), beside: Beside::default(), chapters })
    }

    /// The document of a book that page `page` is of, and which of its own
    /// it is.
    fn chapter(&self, mut page: usize) -> Result<(&Contents, usize)> {
        for (chapter, pages) in &self.chapters {
            if page <= *pages {
                return Ok((chapter, page));
            }
            page -= pages;
        }
        Err(Problem::NoSuchPage)
    }

    fn book_sizes(&self, server: &Server) -> Result<Vec<PageSize>> {
        let mut all = Vec::new();
        for (chapter, _) in &self.chapters {
            if let Opened::Pages { sizes, .. } = chapter.open(server)? {
                all.extend(sizes);
            }
        }
        Ok(all)
    }

    fn bytes(&self) -> usize {
        self.data.len() + self.chapters.iter().map(|(c, _)| c.data.len()).sum::<usize>()
    }

    /// Of a file of this type; one wrapped for PC File Access is what is in
    /// it.
    pub fn of(file_type: u32, data: Vec<u8>, beside: Beside) -> Result<Contents> {
        let (file_type, data, beside) = match pcfa::parse(&data) {
            Ok(item) if item.is_dir && item.file_type == STACK => {
                return Contents::stack(item.children.into_iter().map(|c| (c.file_type, c.created, c.data)));
            }
            Ok(item) if item.is_dir => return Err(Problem::UnknownType),
            Ok(mut item) => {
                let beside = Beside::read(|number| item.extended.remove(&number));
                (item.file_type, item.data, beside)
            },
            Err(_) => (file_type, data, beside),
        };
        Ok(Contents { kind: Kind::of(file_type, &data).ok_or(Problem::UnknownType)?, data, beside, chapters: Vec::new() })
    }

    /// Of a view of a record file, whose own file is empty: the Base View's
    /// file has everything. `number` is the value of the view's
    /// [`xerox_documents::VIEW_NUMBER`].
    pub fn view(base_view: Vec<u8>, number: Option<Vec<u16>>) -> Result<Contents> {
        let view = number.and_then(|words| words.first().copied()).ok_or(Problem::Damaged)?.into();
        Ok(Contents { kind: Kind::Records { view }, data: base_view, beside: Beside::default(), chapters: Vec::new() })
    }

    /// Of a stack of cards, which is a folder of two files: its software
    /// writes the older one and then clears the type of the other. `all` has
    /// the type of each, when it was made and what is in it.
    pub fn stack(all: impl Iterator<Item = (u32, u32, Vec<u8>)>) -> Result<Contents> {
        let newest = all.filter(|(file_type, ..)| Cards::holds(*file_type)).max_by_key(|(_, created, _)| *created);
        let (file_type, _, data) = newest.ok_or(Problem::Damaged)?;
        Ok(Contents { kind: Kind::Cards { file_type }, data, beside: Beside::default(), chapters: Vec::new() })
    }

    fn document(&self) -> Result<Document> {
        Ok(Document::open(&self.data)?.with(&self.beside))
    }

    pub fn open(&self, server: &Server) -> Result<Opened> {
        match self.kind {
            Kind::Document => {
                let d = self.document()?;
                server.web.note_missing(d.missing(&server.web.fonts.resources()));
                Ok(Opened::Pages { sizes: sizes(d.pages(), |n| d.page_size(n))?, prints: true })
            }
            Kind::Canvas => Ok(Opened::Pages { sizes: vec![whole(Canvas::open(&self.data)?.size())], prints: true }),
            Kind::Spreadsheet => Ok(Opened::Pages { sizes: vec![whole(Sheet::read(&self.data, Purpose::Window)?.size())], prints: true }),
            Kind::Records { view } => {
                let records = Records::read(&self.data)?;
                Ok(Opened::Pages { sizes: vec![whole(records.size(&server.web.fonts.resources().fonts, view)?)], prints: records.prints(view) })
            }
            Kind::Cards { file_type } => {
                let cards = Cards::read(file_type, &self.data)?;
                let fonts = &server.web.fonts.resources().fonts;
                server.web.note_missing(cards.missing(fonts));
                Ok(Opened::Pages { sizes: sizes(cards.len(), |n| cards.size(fonts, n))?, prints: true })
            }
            Kind::Document860 => {
                let d = x860::Document::open(&self.data)?;
                Ok(Opened::Pages { sizes: sizes(d.pages(), |n| d.page_size(n))?, prints: false })
            }
            Kind::Interpress => {
                let pages = server.spool.master_texts(&self.data).map_err(|e| match Problem::from(e) {
                    // No printer to image it as.
                    Problem::NoSuchPage => Problem::UnknownType,
                    p @ (Problem::UnknownType | Problem::Damaged | Problem::TooLarge | Problem::NoFields) => p,
                })?;
                Ok(Opened::Pages { sizes: pages.iter().map(|((w, h), _)| (w.round() as usize, h.round() as usize)).collect(), prints: true })
            }
            Kind::Picture((w, h)) if w == 0 || h == 0 => Err(Problem::Damaged),
            Kind::Picture((w, h)) if w.max(h) > MAX_SIDE => Err(Problem::TooLarge),
            Kind::Picture(size) => Ok(Opened::Picture(size)),
            Kind::Text => Ok(Opened::Text(text(&self.data))),
            Kind::Book => Ok(Opened::Pages { sizes: self.book_sizes(server)?, prints: false }),
        }
    }

    /// What a printer is given, as the workstation would make it.
    pub fn master(self, server: &Server, printing: Printing<'_>) -> Result<Vec<u8>> {
        match self.kind {
            Kind::Interpress => Ok(self.data),
            Kind::Document => Ok(self.document()?.interpress(&server.web.fonts.resources(), printing)?),
            Kind::Canvas => Ok(Canvas::open(&self.data)?.interpress(printing)),
            Kind::Spreadsheet => Ok(Sheet::read(&self.data, Purpose::Paper)?.interpress(&server.web.fonts.resources().fonts)),
            Kind::Records { view } => Ok(Records::read(&self.data)?.interpress(&server.web.fonts.resources().fonts, view)?),
            Kind::Cards { file_type } => {
                let cards = Cards::read(file_type, &self.data)?;
                Ok(cards.interpress(&server.web.fonts.resources().fonts, 0..cards.len())?)
            }
            Kind::Document860 | Kind::Picture(_) | Kind::Text | Kind::Book => Err(Problem::UnknownType),
        }
    }

    /// A picture of page `page`, counted from 1; `small` is for a row of
    /// them.
    pub fn page(&self, server: &Server, page: usize, small: bool) -> Result<Page> {
        match self.kind {
            Kind::Document => {
                let d = self.document()?;
                let p = d.draw(index(page)?, &server.web.fonts.resources(), View::Printed)?;
                Ok(Page { page, pages: d.pages(), png: drawn(&p, small) })
            }
            Kind::Canvas if page == 1 => Ok(Page { page, pages: 1, png: drawn(&Canvas::open(&self.data)?.draw()?, small) }),
            Kind::Spreadsheet if page == 1 => Ok(Page { page, pages: 1, png: drawn(&Sheet::read(&self.data, Purpose::Window)?.draw(&server.web.fonts.resources().fonts)?, small) }),
            Kind::Records { view } if page == 1 => Ok(Page { page, pages: 1, png: drawn(&Records::read(&self.data)?.draw(&server.web.fonts.resources().fonts, view)?, small) }),
            Kind::Cards { file_type } => {
                let cards = Cards::read(file_type, &self.data)?;
                Ok(Page { page, pages: cards.len(), png: drawn(&cards.draw(&server.web.fonts.resources().fonts, index(page)?)?, small) })
            }
            Kind::Document860 => {
                let d = x860::Document::open(&self.data)?;
                Ok(Page { page, pages: d.pages(), png: drawn(&d.draw(index(page)?)?, small) })
            }
            Kind::Interpress => {
                let v = server.spool.preview_master(&self.data, page)?;
                Ok(Page { page, pages: v.pages, png: v.png })
            }
            Kind::Book => {
                let (chapter, of) = self.chapter(page)?;
                Ok(Page { page, pages: self.chapters.iter().map(|(_, n)| n).sum(), ..chapter.page(server, of, small)? })
            }
            Kind::Picture(_) if page == 1 => Ok(Page { page, pages: 1, png: self.data.clone() }),
            Kind::Canvas | Kind::Spreadsheet | Kind::Records { .. } | Kind::Picture(_) | Kind::Text => Err(Problem::NoSuchPage),
        }
    }

    /// What the pages from `page` on say, counted from 1, as many as go in
    /// an answer; a page without text says nothing.
    pub fn text(&self, server: &Server, page: usize) -> Result<Texts> {
        let points = |(w, h): PageSize| (w as f32, h as f32);
        let texts = match self.kind {
            Kind::Document => {
                let d = self.document()?;
                Texts::from(sizes(d.pages(), |n| d.page_size(n))?.into_iter().map(points).collect(), page, |n| d.text(n - 1, &server.web.fonts.resources()).unwrap_or_default())
            }
            Kind::Document860 => {
                let d = x860::Document::open(&self.data)?;
                Texts::from(sizes(d.pages(), |n| d.page_size(n))?.into_iter().map(points).collect(), page, |n| d.text(n - 1).unwrap_or_default())
            }
            Kind::Interpress => {
                let (sizes, mut texts): (Vec<_>, Vec<_>) = server.spool.master_texts(&self.data)?.into_iter().unzip();
                Texts::from(sizes, page, |n| texts.get_mut(n - 1).map(std::mem::take).unwrap_or_default())
            }
            Kind::Canvas => Texts::from(vec![points(whole(Canvas::open(&self.data)?.size()))], page, |_| Vec::new()),
            Kind::Spreadsheet => {
                let sheet = Sheet::read(&self.data, Purpose::Window)?;
                Texts::from(vec![points(whole(sheet.size()))], page, |_| sheet.text(&server.web.fonts.resources().fonts))
            }
            Kind::Records { view } => {
                let records = Records::read(&self.data)?;
                let resources = server.web.fonts.resources();
                Texts::from(vec![points(whole(records.size(&resources.fonts, view)?))], page, |_| records.text(&resources.fonts, view).unwrap_or_default())
            }
            Kind::Cards { file_type } => {
                let cards = Cards::read(file_type, &self.data)?;
                let fonts = &server.web.fonts.resources().fonts;
                Texts::from(sizes(cards.len(), |n| cards.size(fonts, n))?.into_iter().map(points).collect(), page, |n| cards.text(fonts, n - 1).unwrap_or_default())
            }
            Kind::Picture(size) => Texts::from(vec![points(size)], page, |_| Vec::new()),
            Kind::Text => None,
            // As far as its document goes.
            Kind::Book => {
                let (chapter, of) = self.chapter(page)?;
                Some(Texts { pages: self.book_sizes(server)?.into_iter().map(points).collect(), ..chapter.text(server, of)? })
            }
        };
        texts.ok_or(Problem::NoSuchPage)
    }
}

/// How many opened files are kept, and how many bytes of them.
const MOST_KEPT: usize = 16;
const MOST_BYTES: usize = 64 << 20;

/// The files Managers have opened to look at, while they turn the pages: a
/// file of the Manager's own computer is sent once.  The oldest go first.
#[derive(Default)]
pub struct Kept(Mutex<VecDeque<(String, Arc<Contents>)>>);

impl Kept {
    /// Keep an opened file; what `get` finds it by, which nobody can guess.
    pub fn add(&self, contents: Contents) -> std::io::Result<String> {
        let id: String = crate::prefix::secret::random::<16>()?.iter().map(|b| format!("{b:02x}")).collect();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push_back((id.clone(), Arc::new(contents)));
        while all.len() > MOST_KEPT || (all.len() > 1 && all.iter().map(|(_, c)| c.bytes()).sum::<usize>() > MOST_BYTES) {
            all.pop_front();
        }
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Option<Arc<Contents>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = all.iter().position(|(i, _)| i == id)?;
        // The one looked at last goes last.
        let found = all.remove(at)?;
        let contents = found.1.clone();
        all.push_back(found);
        Some(contents)
    }
}

/// A canvas of two dots, the left one black.
#[cfg(test)]
pub const CANVAS_OF_TWO: &[u8] = b"Interpress/Xerox/2.1/RasterEncoding/1.0 \xA0\x66\xC4\x04\0\x01\x0B\xB8\xA0\xB5\x0F\xA2\xA1\x1B\x0F\xA2\x0F\xA1\xC9\x08\0\x01\0\x02\x80\0\0\0\xA0\x67";

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../documents/src/tests/stack.rs"]
pub mod stack;

/// The type and the file of a stack of so many blank cards.
#[cfg(test)]
pub fn cards(count: u16) -> (u32, Vec<u8>) {
    let mut stack = stack::Stack::new();
    for card in 0..count {
        stack.card(stack::FIRST + card, stack::SPATIAL, "", &[]);
    }
    stack.stored()
}
