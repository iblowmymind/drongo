//! The pages the Print Service makes itself, as Interpress masters: the
//! banner page before a document, and the test patterns Print Test
//! Pattern prints.  They go through the same interpreter and 4045 as any
//! master.

use super::interpress::op::*;
use super::interpress::writer::Master;

/// Hundredths of an inch, in meters.
fn len(m: Master, hundredths: i32) -> Master {
    m.r(hundredths * 254, 1_000_000)
}

/// Text in Modern (or Classic), `points` high, at (`x`, `y`) hundredths
/// of an inch from the bottom left corner.
fn text(m: Master, face: &str, points: i32, x: i32, y: i32, s: &str) -> Master {
    let m = m.id("Xerox").id("XC1-1-1").id(face).n(3).op(MAKEVEC).op(FINDFONT);
    let m = m.r(points * 254, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = len(len(m, x), y).op(SETXY);
    m.string(s).op(SHOW)
}

/// A black rectangle: corner, width and height in hundredths of an inch.
fn rect(m: Master, x: i32, y: i32, w: i32, h: i32) -> Master {
    len(len(len(len(m, x), y), w), h).op(MASKRECTANGLE)
}

fn page(body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    body(m).op(RBRACE).op(END).0
}

/// The banner page: who sent what, when, to which Print Service, and the
/// message the sender gave.
pub fn banner(document: &str, sender: &str, message: &str, when: &str, printer: &str) -> Vec<u8> {
    page(|m| {
        let m = rect(m, 75, 950, 700, 6);
        let m = text(m, "Modern", 36, 100, 850, if sender.is_empty() { "Unknown sender" } else { sender });
        let m = text(m, "Modern", 14, 100, 760, &format!("Document: {document}"));
        let m = text(m, "Modern", 14, 100, 720, &format!("Printed: {when}"));
        let m = text(m, "Modern", 14, 100, 680, &format!("Print Service: {printer}"));
        let m = if message.is_empty() { m } else { text(m, "Modern", 14, 100, 590, message) };
        rect(m, 75, 640, 700, 6)
    })
}

/// A typewriter font of a terminal's text: its Xerox family and how
/// many characters an inch it sets (`points` = 120 / pitch, so a pitch
/// of 12 is 10 points).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFont {
    pub family: &'static str,
    pub points: i32,
}

/// Plain text as an Interpress master: one page per `lines_per_page`
/// lines, an inch margin at the top, three-quarters at the left; turned
/// a quarter for a horizontal (landscape) page.
pub fn text_pages(lines: &[String], font: TextFont, landscape: bool) -> Vec<u8> {
    let height = if landscape { 850 } else { 1100 };
    let leading = font.points * 100 / 72 * 6 / 5;
    let per_page = ((height - 175) / leading.max(1)).max(1) as usize;
    let pages: Vec<&[String]> = if lines.is_empty() { vec![&[][..]] } else { lines.chunks(per_page).collect() };
    let mut m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    for chunk in pages {
        m = m.op(LBRACE);
        if landscape {
            // Rotate a quarter, then move the page's width across.
            m = len(m.n(90).op(ROTATE), 850).n(0).op(TRANSLATE).op(CONCAT).op(CONCATT);
        }
        m = m.id("Xerox").id("XC1-1-1").id(font.family).n(3).op(MAKEVEC).op(FINDFONT);
        m = m.r(font.points * 254, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
        let mut y = height - 100 - leading;
        for l in chunk {
            m = len(len(m, 75), y).op(SETXY);
            let printable: String = l.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| (' '..='~').contains(c)).collect();
            m = m.string(&printable).op(SHOW);
            y -= leading;
        }
        m = m.op(RBRACE);
    }
    m.op(END).0
}

/// The test patterns every Print Service has, by name.
pub const TEST_PATTERNS: [&str; 3] = ["Alignment Grid", "Font Sample", "Solid Areas"];

pub fn test_pattern(name: &str) -> Option<Vec<u8>> {
    match name {
        "Alignment Grid" => Some(page(|mut m| {
            // A line every half inch, heavier every inch, inside the margins.
            for i in 0..=15 {
                let w = if i % 2 == 0 { 3 } else { 1 };
                m = rect(m, 50 + i * 50, 50, w, 1000);
            }
            for j in 0..=20 {
                let w = if j % 2 == 0 { 3 } else { 1 };
                m = rect(m, 50, 50 + j * 50, 750, w);
            }
            text(m, "Modern", 10, 60, 1060, "Alignment Grid")
        })),
        "Font Sample" => Some(page(|mut m| {
            let mut y = 1000;
            for face in ["Modern", "Classic"] {
                for points in [8, 10, 12, 18, 24] {
                    m = text(m, face, points, 100, y, &format!("{face} {points}: ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"));
                    y -= points * 2 + 20;
                }
            }
            m
        })),
        "Solid Areas" => Some(page(|m| {
            let m = rect(m, 50, 50, 750, 300);
            let m = rect(m, 50, 400, 350, 300);
            let m = rect(m, 450, 750, 350, 300);
            text(m, "Modern", 10, 60, 1060, "Solid Areas")
        })),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::interpress::{font::FontLibrary, raster::Colors, render, CanvasPixels, Medium};
    use crate::print::Page;

    /// How many pages a master makes, every one with ink on it.
    fn pages_with_ink(master: &[u8]) -> usize {
        let mut pages = Vec::new();
        render(master, &FontLibrary::default(), Medium::LETTER, Colors::Black, CanvasPixels::AsSent, &mut |r| pages.push(r.into_page(300.0))).unwrap();
        assert!(pages.iter().all(|p| matches!(p, Page::Raster { bits, .. } if bits.iter().any(|b| *b != 0))));
        pages.len()
    }

    #[test]
    fn the_sender_s_message_is_printed_on_the_banner_page() {
        let page = |message| banner("Memo", "Tom Sawyer", message, "today", "Dover");
        assert_ne!(page("Read this first"), page(""));
        assert_eq!(pages_with_ink(&page("Read this first")), 1);
        let has = |m: &[u8]| m.windows(15).any(|w| w == b"Read this first");
        assert!(has(&page("Read this first")));
    }

    #[test]
    fn text_makes_a_page_per_page_of_lines_upright_or_turned() {
        let lines: Vec<String> = (0..100).map(|i| format!("Line {i}")).collect();
        let font = TextFont { family: "Elite", points: 10 };
        for landscape in [false, true] {
            assert!(pages_with_ink(&text_pages(&lines, font, landscape)) >= 2);
        }
    }

    #[test]
    fn the_banner_and_every_test_pattern_image_as_one_page_with_ink_on_it() {
        let mut masters: Vec<Vec<u8>> = TEST_PATTERNS.iter().map(|n| test_pattern(n).unwrap()).collect();
        masters.push(banner("Memo", "Smith:PARC:Xerox", "", "6-Apr-87 14:01:51", "Daisy"));
        for m in masters {
            assert_eq!(pages_with_ink(&m), 1);
        }
    }
}
