use super::*;

/// Files made for these tests; none of it comes from Xerox's software.
pub(crate) mod made {
    /// The characters of a test, with `|` for a new paragraph, `/` for a
    /// tab and `#` for the page number.
    fn text(s: &str) -> Vec<u8> {
        s.bytes().map(|b| match b {
            b'|' => 0x1D,
            b'/' => 0x09,
            b'#' => 0x87,
            other => other,
        }).collect()
    }

    fn long(at: usize) -> [u16; 2] {
        [at as u16, (at >> 16) as u16]
    }

    /// Paragraphs of the look given by their byte 13, with a right tab at
    /// 50 points.
    pub const LEFT: u8 = 0;
    pub const JUSTIFIED: u8 = 4;
    pub const CENTERED: u8 = 8;

    /// A description of a 10 point face of a family with serifs.
    pub const fn face(family: u16) -> [u16; 4] {
        [0x0A40, 0x6000 | family << 1, 0x4000, 0]
    }

    /// A document with one block of 100 points by 60, 10 points from the
    /// top and left of a page of 120 by 80 numbered 7.
    pub fn document(content: &str, look: u8, family: u16) -> Vec<u8> {
        let node = |words: &mut Vec<u16>, class: u16, data: &[u16]| {
            let at = words.len() as u16;
            words.push(data.len() as u16 + 2);
            words.push(class << 1);
            words.extend(data);
            at << 3
        };
        let mut zone = vec![0xA72E, 0, 0, 0, 0, 0, 0, 1, 0, 0];
        let block = node(&mut zone, 53, &[0, 0, 0, 0, 5, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0]);
        let column = node(&mut zone, 2, &[0, 0, 0, 0, 100, 60, block]);
        let side = node(&mut zone, 3, &[0, column, 0, 0, 10, 60, 0]);
        let body = node(&mut zone, 4, &[0, 0, 0, 0, 60, 120, side]);
        let top = node(&mut zone, 3, &[0, body, 0, 0, 120, 10, 0]);
        let page = node(&mut zone, 6, &[0, 0, 0, 0, 120, 80, top]);
        zone[5] = node(&mut zone, 0, &[0, 0, 0, 0, 0, 0, 1, 0, page, 7]);

        // The header and tables take the first page, the text the second.
        let mut words = vec![0; 512];
        let content = text(content);
        let shape: [u8; 20] = [19, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, look, 0, 0, 160, 1, 0x92, 0];
        let mut style = [0; 16];
        style[..4].copy_from_slice(&face(family));
        let mut at = 32;
        let mut table = |header: usize, content: &[u16]| {
            words[header..header + 2].copy_from_slice(&long(at));
            words[at..at + content.len()].copy_from_slice(content);
            at += content.len();
            words[header + 2..header + 4].copy_from_slice(&long(at));
        };
        table(8, &[0, 10]);
        table(10, &shape.chunks(2).map(|b| u16::from(b[0]) << 8 | u16::from(b[1])).collect::<Vec<_>>());
        table(14, &style);
        table(20, &[1, 0, 0, 0]);
        words[0] = 0x4475;
        words[2] = 1;
        for (i, b) in content.chunks(2).enumerate() {
            words[256 + i] = u16::from(b[0]) << 8 | u16::from(*b.get(1).unwrap_or(&0));
        }
        let end = content.len() as u16;
        words[256 + 250..256 + 254].copy_from_slice(&[0, 7, block, 0]);
        words[256 + 246..256 + 250].copy_from_slice(&[end, 0, 1, 1]);
        words[256 + 242..256 + 246].copy_from_slice(&[end, 2, 0, 0]);
        words[256 + 254] = 242;
        stored(&[(0, &zone), (1, &words)])
    }

    fn stored(segments: &[(u16, &[u16])]) -> Vec<u8> {
        let mut out = vec![segments.len() as u16];
        for (id, words) in segments {
            let len = words.len() * 2;
            out.extend([*id, (len >> 16) as u16, len as u16]);
        }
        out.resize(256, 0);
        for (_, words) in segments {
            out.extend(*words);
            out.resize(out.len().next_multiple_of(256), 0);
        }
        out.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    fn font(family: u16, set: &[u16]) -> Vec<u8> {
        let mut words = vec![0; 14];
        words[3] = 1;
        words[12] = 14;
        // The font: one character set, then its description.
        let font = words.len();
        words.resize(font + 14, 0);
        words[font + 3] = 1;
        words[font + 12] = 19;
        words.push(0);
        words.extend(face(family));
        words.extend(set);
        words.into_iter().flat_map(u16::to_be_bytes).collect()
    }

    /// A font whose characters are `width` pixels and `mica` micas wide.
    /// Their picture is one row of four pixels less than the width, just
    /// above the baseline; the space's is empty, and `~` is not there.
    pub fn pictures(family: u16, width: u8, mica: u16) -> Vec<u8> {
        let mut set = vec![0, 0, 0x200, 0, 0, 1, 1, 0, 0, 0, 0, 0];
        set.extend((0..256).map(|c| if c == 0x20 { 2 } else { 1 }));
        set.extend((0..256).map(|c| if c == 0x7E { 0xFFFF } else { mica }));
        set.extend([u16::from_be_bytes([width; 2]); 128]);
        set.extend([0, !(0xFFFF_u32 >> (width - 4)) as u16, 0]);
        font(family, &set)
    }

    /// A font with the widths on paper only.
    pub fn widths(family: u16, mica: u16) -> Vec<u8> {
        let mut set = vec![0, 0, 0x2FF, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        set.extend([mica; 256]);
        font(family, &set)
    }
}

use made::{document, pictures, widths, CENTERED, JUSTIFIED, LEFT};

/// The columns where characters begin, for each line of the page.
fn drawn(document: &[u8], fonts: &[Vec<u8>]) -> Vec<Vec<i32>> {
    let mut at_hand = ScreenFonts::default();
    for font in fonts {
        at_hand.add(font).unwrap();
    }
    let picture = Document::open(document).unwrap().draw(0, &at_hand, View::Printed).unwrap();
    let black = |x: i32, y: i32| x >= 0 && picture.pixels[(y * picture.size.width + x) as usize] == [0; 3];
    (0..picture.size.height)
        .map(|y| (0..picture.size.width).filter(|&x| black(x, y) && !black(x - 1, y)).collect::<Vec<_>>())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Ten pixels on the screen, on paper about as wide.
const TEN: u16 = 352;

#[test]
fn a_line_is_broken_at_the_last_space_that_fits() {
    let lines = drawn(&document("|abcd efgh ij", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 30, 40, 60, 70, 80, 90], vec![10, 20]]);
}

#[test]
fn the_width_on_paper_breaks_a_line_and_the_width_on_the_screen_places_it() {
    let lines = drawn(&document("|abc def", LEFT, 1), &[pictures(1, 10, 2 * TEN)]);
    assert_eq!(lines, [vec![10, 20, 30], vec![10, 20, 30]]);
}

#[test]
fn a_justified_line_reaches_the_right_limit_and_the_last_one_does_not() {
    let lines = drawn(&document("|ab cd ef gh ij", JUSTIFIED, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 50, 60, 90, 100], vec![10, 20, 40, 50]]);
}

#[test]
fn a_centered_line_stands_in_the_middle() {
    let lines = drawn(&document("|abcd", CENTERED, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![39, 49, 59, 69]]);
}

#[test]
fn text_after_a_right_tab_ends_at_its_stop() {
    let lines = drawn(&document("|a/bc", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 40, 50]]);
}

#[test]
fn the_page_number_is_drawn_in_its_place() {
    let lines = drawn(&document("|a#b", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert_eq!(lines, [vec![10, 20, 30]]);
}

#[test]
fn a_font_of_widths_only_borrows_the_widest_pictures_that_are_no_wider() {
    let paper = widths(1, 340);
    let fonts = [pictures(2, 6, 200), paper.clone(), pictures(3, 8, 330), pictures(4, 12, 400)];
    let lines = drawn(&document("|ab", LEFT, 1), &fonts);
    assert_eq!(lines, [vec![10, 18]]);
    let narrower_only = [paper, pictures(5, 14, 500), pictures(4, 12, 400)];
    assert_eq!(drawn(&document("|ab", LEFT, 1), &narrower_only), [vec![10, 22]]);
}

#[test]
fn pictures_of_a_font_come_before_its_widths_in_either_order() {
    let [paper, own] = [widths(1, TEN), pictures(1, 10, TEN)];
    let other = pictures(2, 8, TEN);
    for fonts in [[other.clone(), paper.clone(), own.clone()], [own, other, paper]] {
        assert_eq!(drawn(&document("|ab", LEFT, 1), &fonts), [vec![10, 20]]);
    }
}

#[test]
fn a_character_no_font_has_is_a_black_box() {
    let lines = drawn(&document("|a~", LEFT, 1), &[pictures(1, 10, TEN)]);
    assert!(lines.len() > 1, "{lines:?}");
    assert!(lines.iter().all(|line| line.contains(&21)), "{lines:?}");
}

#[test]
fn a_document_that_is_cut_off_or_leads_in_a_ring_is_refused() {
    let whole = document("|ab", LEFT, 1);
    assert_eq!(Document::open(&whole[..100]).err(), Some(DocumentError::NotADocument));
    assert_eq!(Document::open(&whole[..600]).err(), Some(DocumentError::Damaged("a segment is cut off")));
    let mut ring = whole;
    // The column's child becomes the column itself.
    let column = PAGE + 2 * (10 + 17);
    let own = (27_u16 << 3).to_be_bytes();
    ring[column + 2 * 8..column + 2 * 9].copy_from_slice(&own);
    let drawn = Document::open(&ring).unwrap().draw(0, &ScreenFonts::default(), View::Printed);
    assert_eq!(drawn.err(), Some(DocumentError::Damaged("the page tree")));
}

#[test]
fn a_page_that_is_not_there_is_refused() {
    let document = Document::open(&document("|ab", LEFT, 1)).unwrap();
    assert_eq!(document.pages(), 1);
    assert_eq!(document.page_size(1).err(), Some(DocumentError::NoSuchPage));
}
