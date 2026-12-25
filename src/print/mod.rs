//! What a printer produces, independent of where it goes: a [`Job`] of
//! pages at a paper size, made into a PDF; and the printers whose output
//! a print server renders (the 4045 Laser CP's bitmap mode, and a true
//! color printer).
//!
//! A [`Sink`] takes each finished job: the emulator's print queue (the
//! system print dialog, or the Desktop), or a standalone server's output
//! folder.

pub mod interpress;
pub mod laser4045;
pub mod pages;
pub mod paper;
pub mod pdf;
pub mod settings;
pub mod spooler;
pub mod text;

pub use paper::Paper;
use std::sync::Arc;

/// Where finished jobs go.
pub type Sink = Arc<dyn Fn(Job) + Send + Sync>;

/// The most pages one job holds.  A guest that prints without ever
/// pausing (or sends a printer nonsense) would otherwise build a job, in
/// memory, for as long as it ran; past this the job goes out and the
/// pages that follow start another.
pub const MAX_JOB_PAGES: usize = 500;

/// One printed page.
#[derive(Clone, Debug)]
pub enum Page {
    /// A bilevel raster image covering the sheet: `width` x `height` pixels at
    /// `dpi`, rows of `(width + 7) / 8` bytes, most significant bit first,
    /// 1 = black.
    Raster { width: u32, height: u32, dpi: f32, bits: Vec<u8> },
    /// A color raster image, laid out as `Raster`: rows of red, green and
    /// blue bytes (sRGB), deflated (a sheet at 300 dpi is 25 MB).
    Color { width: u32, height: u32, dpi: f32, rgb: Vec<u8> },
    /// Lines of text in a fixed-pitch face at `cpi` characters per inch and
    /// `lpi` lines per inch, starting at the top-left margin.
    Text { lines: Vec<String>, cpi: f32, lpi: f32 },
    /// Characters placed one by one (a printer that positions its print
    /// head, such as the 4045 in Diablo 630 emulation).
    Glyphs { glyphs: Vec<Glyph> },
}

/// One character on a [`Page::Glyphs`] page, in a fixed-pitch face.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    /// Left edge and baseline, in points from the sheet's top-left corner.
    pub x: f32,
    pub y: f32,
    pub ch: char,
    /// Point size (Courier: the character pitch is 0.6 of it).
    pub size: f32,
    pub bold: bool,
    pub underline: bool,
}

/// A finished print job.
#[derive(Clone, Debug)]
pub struct Job {
    /// Shown in the print dialog and used for the file name.
    pub title: String,
    pub paper: Paper,
    pub pages: Vec<Page>,
}

impl Job {
    pub fn to_pdf(&self) -> Vec<u8> {
        pdf::write(self)
    }
}
