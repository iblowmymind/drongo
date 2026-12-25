//! What a document, or a file in one of a printer's folders, looks like: a
//! picture of one page, small enough for a screen, for the Manager's
//! Preview, and what its pages say, to find and select text in.
//!
//! A document done is read from the PDF it left; one waiting is imaged from
//! its master, as it will print.  A file that is a master is imaged as a
//! page.  One that is part of a page (a form, a logo, an image) has the
//! place and size its document gives it, so it is made to fill the sheet
//! instead.  A font is shown as a sheet of its characters.

use super::render::{request, Imaging};
use super::{Detail, Document, Error, Folder, Spooler, Status, MAX_DATA_FILE};
use crate::print::interpress::op::{BEGIN, CONCAT, CONCATT, END, FINDFONT, FSET, LBRACE, MAKEVEC, MODIFYFONT, RBRACE, SCALE, SETFONT, SETXY, SHOW, TRANSLATE};
use crate::print::interpress::raster::Raster;
use crate::print::interpress::{self, instructions::About, font, writer::Master, CanvasPixels, Class, Medium, Warning};
use crate::print::pages::{self, Sheet};
use crate::print::pdf;
use crate::print::text::Line;

/// A picture of a page.
pub struct Preview {
    /// How many pages there are, and which this is, counted from 1.
    pub pages: usize,
    pub page: usize,
    pub png: Vec<u8>,
}

/// What pages say, one after the other from the one asked for.
pub struct Texts {
    /// Every page's width and height in points.
    pub pages: Vec<(f32, f32)>,
    pub texts: Vec<Vec<Line>>,
}

impl Texts {
    /// As the Manager and the client read them.
    pub fn json(&self) -> serde_json::Value {
        let texts: Vec<Vec<_>> = self.texts.iter().map(|page| page.iter().map(Line::json).collect()).collect();
        serde_json::json!({"pages": self.pages, "texts": texts})
    }
}

/// The most characters of an answer, but for its first page.
const MOST_TEXT: usize = 60_000;

/// The pages from `page` on that go in one answer.
fn some(pages: Vec<(f32, f32)>, page: usize, mut text: impl FnMut(usize) -> Option<Vec<Line>>) -> std::result::Result<Texts, NoPreview> {
    if page == 0 || page > pages.len() {
        return Err(NoPreview::Missing);
    }
    let (mut texts, mut long) = (Vec::new(), 0);
    for n in page..=pages.len() {
        let lines = text(n).unwrap_or_default();
        long += lines.iter().map(|l| l.ends.len()).sum::<usize>();
        if long > MOST_TEXT && !texts.is_empty() {
            break;
        }
        texts.push(lines);
    }
    Ok(Texts { pages, texts })
}

/// How fine a picture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fineness {
    /// For a screen that shows the page whole.
    Screen,
    /// Every dot of the printer's, to look at closely.
    Printer,
}

impl Fineness {
    /// As a call asks for it.
    pub fn asked(fine: Option<bool>) -> Fineness {
        if fine == Some(true) { Fineness::Printer } else { Fineness::Screen }
    }
}

/// Why there is nothing to show.
#[derive(Debug)]
pub enum NoPreview {
    /// A document that is held: only its password lets it be seen.
    Held,
    /// A document without a printed copy.
    NotKept,
    /// There is no such file or page.
    Missing,
    /// A font Drongo cannot draw.
    UnknownFont,
    /// Nothing in it draws; with it what went wrong, if anything.
    Empty(Option<String>),
    Failed(String),
}

impl std::fmt::Display for NoPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            NoPreview::Held => f.write_str("Held until its password is given"),
            NoPreview::NotKept => f.write_str("No printed copy"),
            NoPreview::Missing => f.write_str("No such page"),
            NoPreview::UnknownFont => f.write_str("Drongo can't draw this font yet"),
            NoPreview::Empty(None) => f.write_str("Nothing to draw in this file"),
            NoPreview::Empty(Some(why)) => write!(f, "Nothing to draw in this file: {why}"),
            NoPreview::Failed(why) => f.write_str(why),
        }
    }
}

impl From<Error> for NoPreview {
    fn from(e: Error) -> NoPreview {
        NoPreview::Failed(e.to_string())
    }
}

impl From<interpress::Error> for NoPreview {
    fn from(e: interpress::Error) -> NoPreview {
        match e {
            interpress::Error::NotInterpress | interpress::Error::Malformed(_) => NoPreview::Failed("Not a complete Interpress master".into()),
            e => NoPreview::Failed(e.to_string()),
        }
    }
}

type Answer = std::result::Result<Preview, NoPreview>;

/// A picture has at most this many dots along its longer side.
const MOST_DOTS: usize = 1700;
/// And one to look at closely: Legal's at 300 dots an inch.
const MOST_FINE_DOTS: usize = 4200;

const METERS_PER_POINT: f64 = 0.0254 / 72.0;

/// The names a preview's own master takes its two files by: the file shown,
/// and the utility that images a picture.  No file can have them.
const SHOWN: &str = "\u{1}";
const IMAGER: &str = "\u{2}";

/// The sheet a file that is part of a page fills: its longer side, and the
/// share of it left around the file.
const FILLED: f64 = 0.2;
const MARGIN: f64 = 0.04;

impl Spooler {
    /// Page `page` of a document.
    pub fn preview_document(&self, d: &Document, page: usize, fineness: Fineness) -> Answer {
        match d.status {
            Status::Held => Err(NoPreview::Held),
            Status::Pending | Status::InProgress => self.preview_waiting(d, page, fineness),
            Status::Completed | Status::CompletedWithWarning | Status::Unknown | Status::Aborted | Status::Canceled => {
                let kept = std::fs::read(self.history_file(d)).map_err(|_| NoPreview::NotKept)?;
                let p = pdf::Reader::open(&kept).and_then(|r| r.page(page)).ok_or(NoPreview::Missing)?;
                let picture = |w, h, dot: &dyn Fn(usize, usize) -> [u8; 3]| scaled(w, h, fineness, dot);
                let png = match p.image {
                    Some(i) if i.color => picture(i.width, i.height, &|x, y| {
                        let at = (y * i.width + x) * 3;
                        [i.rows[at], i.rows[at + 1], i.rows[at + 2]]
                    }),
                    Some(i) => picture(i.width, i.height, &|x, y| if i.rows[y * i.width.div_ceil(8) + x / 8] & (0x80 >> (x % 8)) != 0 { [0; 3] } else { [255; 3] }),
                    None => picture(p.paper.0 as usize, p.paper.1 as usize, &|_, _| [255; 3]),
                };
                Ok(Preview { pages: p.pages, page, png })
            }
        }
    }

    fn preview_waiting(&self, d: &Document, page: usize, fineness: Fineness) -> Answer {
        let p = self.printer(&d.printer)?.ok_or(NoPreview::Missing)?;
        let master = std::fs::read(self.spool_file(d)).map_err(|_| NoPreview::NotKept)?;
        let imaging = Imaging::of(self, &p)?;
        let files = |name: &str| imaging.file(name);
        let env = imaging.environment(Medium::from(p.settings.paper), d.options.canvas, &files, &|_, _| None);
        let (pages, raster, _) = interpress::print_page(&master, &env, &request(&p, d), page)?;
        let r = raster.ok_or(NoPreview::Missing)?;
        Ok(Preview { pages, page, png: scaled(r.width, r.height, fineness, |x, y| r.rgb(x, y)) })
    }

    /// What a document says from page `page` on, as many pages as go in one
    /// answer.  Pages printed before Drongo kept their text say nothing.
    pub fn document_text(&self, d: &Document, page: usize) -> std::result::Result<Texts, NoPreview> {
        match d.status {
            Status::Held => Err(NoPreview::Held),
            Status::Pending | Status::InProgress => {
                let p = self.printer(&d.printer)?.ok_or(NoPreview::Missing)?;
                let master = std::fs::read(self.spool_file(d)).map_err(|_| NoPreview::NotKept)?;
                let imaging = Imaging::of(self, &p)?;
                let files = |name: &str| imaging.file(name);
                let env = imaging.environment(Medium::from(p.settings.paper), d.options.canvas, &files, &|_, _| None);
                let (pages, mut texts): (Vec<_>, Vec<_>) = interpress::texts(&master, &env, &request(&p, d))?.into_iter().map(|(m, text)| (m.points(), text)).unzip();
                some(pages, page, |n| texts.get_mut(n - 1).map(std::mem::take))
            }
            Status::Completed | Status::CompletedWithWarning | Status::Unknown | Status::Aborted | Status::Canceled => {
                let kept = std::fs::read(self.history_file(d)).map_err(|_| NoPreview::NotKept)?;
                let pdf = pdf::Reader::open(&kept).ok_or(NoPreview::Missing)?;
                some((1..=pdf.pages()).map(|n| pdf.paper(n)).collect::<Option<_>>().ok_or(NoPreview::Missing)?, page, |n| pdf.text(n))
            }
        }
    }

    /// Page `page` of a master nobody has printed, as the first printer
    /// would print it.
    pub fn preview_master(&self, master: &[u8], page: usize) -> Answer {
        let p = self.printers()?.into_iter().next().ok_or(NoPreview::Missing)?;
        let imaging = Imaging::of(self, &p)?;
        let files = |name: &str| imaging.file(name);
        let env = imaging.environment(Medium::from(p.settings.paper), CanvasPixels::AsSent, &files, &|_, _| None);
        let (pages, raster, _) = interpress::one_page(master, &env, page)?;
        Ok(Preview { pages, page, png: png(&raster.ok_or(NoPreview::Missing)?) })
    }

    /// Page `page` of a file in a printer's folder; a font's sheet is
    /// `sheet` points wide and high.
    pub fn preview_file(&self, printer: &str, folder: Folder, name: &str, page: usize, sheet: (f64, f64)) -> Answer {
        if folder == Folder::Fonts {
            let file = self.data_files(printer, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(name)).ok_or(NoPreview::Missing)?;
            if file.bytes > MAX_DATA_FILE as u64 {
                return Err(NoPreview::Failed("The file is too large.".into()));
            }
            return font_sheet(std::fs::read(file.path).map_err(Error::Io)?, sheet);
        }
        let data = self.data_file(printer, folder, name).ok_or(NoPreview::Missing)?;
        let p = self.printer(printer)?.ok_or(NoPreview::Missing)?;
        let imaging = Imaging::of(self, &p)?;
        let sheet = p.settings.paper;
        // What a break page asks of its document, by example.
        let today = self.local(crate::store::now_unix()).date_string();
        let example = Sheet {
            document: "Document",
            sender: "Sender",
            recipient: "Recipient",
            message: "Message",
            about: About::default(),
            submitted: today.clone(),
            printed: today,
            printer: p.name.split(':').next().unwrap_or(""),
            copies: 1,
            pages: 1,
            warnings: &[],
            copy: 1,
            errors_apart: false,
            unreported: [0; Class::ALL.len()],
            detail: Detail::Verbose,
        };
        let values = |asked, name: &str| if folder == Folder::BreakPages { pages::value(&example, sheet, asked, name) } else { None };
        let files = |name: &str| match name {
            SHOWN => Some(data.clone()),
            IMAGER => Some(pages::image_utility()),
            name => imaging.file(name),
        };
        let env = |medium| imaging.environment(medium, CanvasPixels::AsSent, &files, &values);
        if !interpress::is_fragment(&data) {
            let (pages, raster, _) = interpress::one_page(&data, &env(Medium::from(sheet)), page)?;
            if let Some(r) = raster.filter(|r| pages > 1 || !r.is_blank()) {
                return Ok(Preview { pages, page, png: png(&r) });
            }
        }
        if page != 1 {
            return Err(NoPreview::Missing);
        }
        let Some(b) = interpress::painted(&placed(|m| m), &env(Medium::LETTER))? else {
            let (_, _, warnings) = interpress::one_page(&placed(|m| m), &env(Medium::LETTER), 1)?;
            return Err(NoPreview::Empty(why(&warnings)));
        };
        // A rule has no height of its own.
        let longest = (b.x1 - b.x0).max(b.y1 - b.y0);
        let (w, h) = ((b.x1 - b.x0).max(longest / 20.0), (b.y1 - b.y0).max(longest / 20.0));
        let around = longest * MARGIN;
        let scale = FILLED / (longest + 2.0 * around);
        let medium = Medium { width: (w + 2.0 * around) * scale, height: (h + 2.0 * around) * scale };
        let fitted = placed(|m| {
            let (x, y) = ((medium.width - (b.x1 - b.x0) * scale) / 2.0 - b.x0 * scale, (medium.height - (b.y1 - b.y0) * scale) / 2.0 - b.y0 * scale);
            m.real(scale).op(SCALE).real(x).real(y).op(TRANSLATE).op(CONCAT).op(CONCATT)
        });
        let (_, raster, warnings) = interpress::one_page(&fitted, &env(medium), 1)?;
        match raster.filter(|r| !r.is_blank()) {
            Some(r) => Ok(Preview { pages: 1, page: 1, png: png(&r) }),
            None => Err(NoPreview::Empty(why(&warnings))),
        }
    }
}

/// What kept a file from drawing.
fn why(warnings: &[Warning]) -> Option<String> {
    warnings.iter().find(|w| matches!(w.class, Class::MasterError | Class::AppearanceError)).map(|w| w.text.clone())
}

/// A page with the file shown in the place `place` gives it, as a document
/// takes it in: a transformation on the stack, the file, and the utility
/// that images what an image file leaves.
fn placed(place: impl FnOnce(Master) -> Master) -> Vec<u8> {
    let m = place(Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE));
    m.n(1).op(SCALE).insert(SHOWN).insert(IMAGER).op(RBRACE).op(END).0
}

/// The size a font's characters are shown in, in points, and the room each
/// has: a letter's two cases together, and a single character.
const SHOWN_POINTS: f64 = 22.0;
const PAIR: f64 = 2.1 * SHOWN_POINTS;
const SINGLE: f64 = 1.45 * SHOWN_POINTS;
const ROW: f64 = 1.5 * SHOWN_POINTS;
const EDGE: f64 = 12.0;

/// The rows of a font's sheet: its letters as Aa Bb Cc, its digits, then
/// every other character it has, lowest code first.
fn specimen(codes: &[u16], columns: impl Fn(f64) -> usize) -> Vec<(f64, Vec<Vec<u16>>)> {
    let has = |c: u8| codes.binary_search(&u16::from(c)).ok().map(|_| u16::from(c));
    let letters: Vec<Vec<u16>> = (b'A'..=b'Z').map(|c| [c, c.to_ascii_lowercase()].into_iter().filter_map(has).collect::<Vec<u16>>()).filter(|p| !p.is_empty()).collect();
    let digits: Vec<Vec<u16>> = (b'0'..=b'9').filter_map(has).map(|c| vec![c]).collect();
    // A space, and the codes below it, show nothing.
    let others: Vec<Vec<u16>> = codes.iter().filter(|c| **c > 0x20 && !u8::try_from(**c).is_ok_and(|c| c.is_ascii_alphanumeric())).map(|c| vec![*c]).collect();
    let mut rows = Vec::new();
    for (width, group) in [(PAIR, letters), (SINGLE, digits), (SINGLE, others)] {
        rows.extend(group.chunks(columns(width).max(1)).map(|r| (width, r.to_vec())));
    }
    rows
}

/// A sheet of a font's characters, as many as fit.
fn font_sheet(file: Vec<u8>, (width, height): (f64, f64)) -> Answer {
    let codes = font::characters(&file).ok_or(NoPreview::UnknownFont)?;
    let columns = |cell: f64| ((width - 2.0 * EDGE) / cell).floor().max(1.0) as usize;
    let rows = specimen(&codes, columns);
    if rows.is_empty() {
        return Err(NoPreview::Empty(None));
    }
    let mut fonts = font::FontLibrary::default();
    fonts.add("Drongo/Shown/Font", file);
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = m.id("Drongo").id("Shown").id("Font").n(3).op(MAKEVEC).op(FINDFONT);
    let mut m = m.real(SHOWN_POINTS * METERS_PER_POINT).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    for (n, (cell, row)) in rows.iter().enumerate() {
        let y = height - EDGE - ROW * n as f64 - SHOWN_POINTS;
        if y < EDGE {
            break;
        }
        let across = (width - 2.0 * EDGE) / columns(*cell) as f64;
        for (i, shown) in row.iter().enumerate() {
            m = m.real((EDGE + across * i as f64) * METERS_PER_POINT).real(y * METERS_PER_POINT).op(SETXY).codes(shown).op(SHOW);
        }
    }
    let master = m.op(RBRACE).op(END).0;
    let medium = Medium { width: width * METERS_PER_POINT, height: height * METERS_PER_POINT };
    let mut shown = None;
    interpress::render(&master, &fonts, medium, interpress::raster::Colors::Black, CanvasPixels::AsSent, &mut |r| shown = Some(r))?;
    Ok(Preview { pages: 1, page: 1, png: png(&shown.ok_or(NoPreview::Empty(None))?) })
}

fn png(r: &Raster) -> Vec<u8> {
    picture(r.width, r.height, |x, y| r.rgb(x, y))
}

/// The PNG of `width` by `height` dots, each square of dots averaged where
/// there are too many for a screen; gray when no dot has a color.
pub(crate) fn picture(width: usize, height: usize, dot: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    scaled(width, height, Fineness::Screen, dot)
}

fn scaled(width: usize, height: usize, fineness: Fineness, dot: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let (width, height) = (width.max(1), height.max(1));
    let k = width.max(height).div_ceil(match fineness {
        Fineness::Screen => MOST_DOTS,
        Fineness::Printer => MOST_FINE_DOTS,
    });
    let (w, h) = (width.div_ceil(k), height.div_ceil(k));
    let mut rgb = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = ([0usize; 3], 0usize);
            for dy in y * k..((y + 1) * k).min(height) {
                for dx in x * k..((x + 1) * k).min(width) {
                    dot(dx, dy).iter().zip(&mut sum).for_each(|(c, s)| *s += usize::from(*c));
                    n += 1;
                }
            }
            rgb.push(sum.map(|s| (s / n) as u8));
        }
    }
    let gray = rgb.iter().all(|[r, g, b]| r == g && g == b);
    let mut rows = Vec::with_capacity(h * (1 + w * 3));
    for row in rgb.chunks(w) {
        // No filter.
        rows.push(0);
        for c in row {
            rows.extend_from_slice(if gray { &c[..1] } else { c });
        }
    }
    let mut head = Vec::from((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, if gray { 0 } else { 2 }, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", head), (b"IDAT", pdf::deflate(&rows)), (b"IEND", Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(&data);
        out.extend_from_slice(kind);
        out.extend(data);
        out.extend(crc.sum().to_be_bytes());
    }
    out
}
