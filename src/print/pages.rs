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

/// The banner page: who sent what, when, to which Print Service.
pub fn banner(document: &str, sender: &str, when: &str, printer: &str) -> Vec<u8> {
    page(|m| {
        let m = rect(m, 75, 950, 700, 6);
        let m = text(m, "Modern", 36, 100, 850, if sender.is_empty() { "Unknown sender" } else { sender });
        let m = text(m, "Modern", 14, 100, 760, &format!("Document: {document}"));
        let m = text(m, "Modern", 14, 100, 720, &format!("Printed: {when}"));
        let m = text(m, "Modern", 14, 100, 680, &format!("Print Service: {printer}"));
        rect(m, 75, 640, 700, 6)
    })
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
    use crate::print::interpress::{font::FontLibrary, render, Medium};

    #[test]
    fn the_banner_and_every_test_pattern_image_as_one_page_with_ink_on_it() {
        let fonts = FontLibrary::default();
        let mut masters: Vec<Vec<u8>> = TEST_PATTERNS.iter().map(|n| test_pattern(n).unwrap()).collect();
        masters.push(banner("Memo", "Smith:PARC:Xerox", "6-Apr-87 14:01:51", "Daisy"));
        for m in masters {
            let r = render(&m, &fonts, Medium::LETTER).unwrap();
            assert_eq!(r.pages.len(), 1);
            assert!(r.pages[0].bits.iter().any(|b| *b != 0));
        }
    }
}
