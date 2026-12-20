//! What a printer produces, independent of where it goes: a [`Job`] of
//! pages at a paper size, made into a PDF; and the printers whose output
//! a print server renders (the 4045 Laser CP's bitmap mode, the 4850
//! Highlight Color Laser Printing System's black and highlight pages).
//!
//! A [`Sink`] takes each finished job: the emulator's print queue (the
//! system print dialog, or the Desktop), or a standalone server's output
//! folder.

pub mod highlight4850;
pub mod interpress;
pub mod laser4045;
pub mod pages;
pub mod pdf;
pub mod spooler;

use std::sync::Arc;

/// Where finished jobs go.
pub type Sink = Arc<dyn Fn(Job) + Send + Sync>;

/// A sheet size in PDF points (1/72 inch), portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub name: &'static str,
    pub width: f32,
    pub height: f32,
}

impl Paper {
    pub const LETTER: Paper = Paper { name: "Letter", width: 612.0, height: 792.0 };
    pub const LEGAL: Paper = Paper { name: "Legal", width: 612.0, height: 1008.0 };
    pub const A4: Paper = Paper { name: "A4", width: 595.28, height: 841.89 };
    pub const A3: Paper = Paper { name: "A3", width: 841.89, height: 1190.55 };
    pub const LEDGER: Paper = Paper { name: "Ledger", width: 792.0, height: 1224.0 };
    pub const B4: Paper = Paper { name: "B4", width: 728.5, height: 1031.8 };

    pub const ALL: [Paper; 6] = [Paper::LETTER, Paper::LEGAL, Paper::A4, Paper::A3, Paper::LEDGER, Paper::B4];

    pub fn by_name(name: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.name.eq_ignore_ascii_case(name.trim()))
    }

    /// The sheet nearest to `width` x `height` inches.
    pub fn nearest(width_in: f32, height_in: f32) -> Paper {
        let (w, h) = (width_in * 72.0, height_in * 72.0);
        let (w, h) = if w > h { (h, w) } else { (w, h) };
        Paper::ALL
            .into_iter()
            .min_by(|a, b| {
                let da = (a.width - w).abs() + (a.height - h).abs();
                let db = (b.width - w).abs() + (b.height - h).abs();
                da.partial_cmp(&db).unwrap()
            })
            .unwrap()
    }
}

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
    /// A highlight color page: two such rasters, the black dots and the
    /// highlight dots (never both at one dot), and the highlight toner's
    /// color as red, green and blue.
    Highlight { width: u32, height: u32, dpi: f32, black: Vec<u8>, highlight: Vec<u8>, ink: [u8; 3] },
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
