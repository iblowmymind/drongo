//! A Xerox 4850 Highlight Color Laser Printing System: black and one
//! highlight color, the highlight in a developer housing the customer
//! changes.  It took Interpress masters over XNS, and it is the color
//! printer GlobalView's Remote Printing knows: "Siena" in its code, a
//! printer whose Clearinghouse entry says it has color (property 20037,
//! [`COLOR_CAPABILITIES`]).
//!
//! A page is imaged as the Interpress interpreter does on a highlight
//! printer (`interpress::render_on`), each dot white, black or
//! highlight, and the job keeps those pages.

use super::interpress::color::Ink;
use super::interpress::raster::Raster;
use super::{Job, Page, Paper};

/// The printer's resolution.
pub const DPI: f32 = 300.0;

/// The value of the Clearinghouse's Print Service Extended Support
/// property ([`crate::chs::property::PRINT_SERVICE_EXTENDED_SUPPORT`])
/// for a printer with color: GlobalView's Printer Registration Tool
/// offers None, Extended, Color and Extended and Color, and stores the
/// three but None as 0, 1 and 2; Remote Printing's back end
/// (`BackEndImpl`, GVX 1.0 and 2.1) reads 1 or 2 as color.
pub const COLOR_CAPABILITIES: u16 = 1;

/// The highlight toner loaded.  GlobalView's Remote Printing names three
/// (`PrintingInstructionsImpl.WriteColorAttributes`: Blue, Red, Green),
/// as do its Highlight Printer Colors palettes (`SienaColors`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightColor {
    Red,
    Green,
    Blue,
}

impl HighlightColor {
    pub const ALL: [HighlightColor; 3] = [HighlightColor::Red, HighlightColor::Green, HighlightColor::Blue];

    pub fn text(self) -> &'static str {
        match self {
            HighlightColor::Red => "Red",
            HighlightColor::Green => "Green",
            HighlightColor::Blue => "Blue",
        }
    }

    pub fn parse(s: &str) -> Option<HighlightColor> {
        HighlightColor::ALL.into_iter().find(|c| c.text().eq_ignore_ascii_case(s.trim()))
    }

    /// The toner's color: the Color Encoding Standard's solid colors
    /// (Drongo's choice; no measurement of the 4850's toners was found).
    pub fn rgb(self) -> [f64; 3] {
        match self {
            HighlightColor::Red => [1.0, 0.0, 0.0],
            HighlightColor::Green => [0.0, 1.0, 0.0],
            HighlightColor::Blue => [0.0, 0.0, 1.0],
        }
    }

    pub fn ink(self) -> Ink {
        Ink::new(self.rgb())
    }
}

/// A page as the 4850 prints it.
pub fn page(r: &Raster, color: HighlightColor) -> Page {
    Page::Highlight {
        width: r.width as u32,
        height: r.height as u32,
        dpi: DPI,
        black: r.bits.clone(),
        highlight: r.highlight.clone().unwrap_or_else(|| vec![0; r.bits.len()]),
        ink: color.rgb().map(|c| (c * 255.0).round() as u8),
    }
}

/// A job of `pages` on `paper`.
pub fn job(title: &str, paper: Paper, pages: &[&Raster], color: HighlightColor) -> Job {
    Job { title: title.to_string(), paper, pages: pages.iter().take(super::MAX_JOB_PAGES).map(|r| page(r, color)).collect() }
}
