use super::super::tests::made;
use super::super::{Document, Resources};
use super::master::op;
use super::Printing;

/// What a master says, an operator and what it takes on each line. A vector
/// of pixels is shown as its bytes.
fn said(master: &[u8]) -> Vec<String> {
    let mut rest = master.strip_prefix(b"Interpress/Xerox/3.0 ").unwrap();
    let mut take = |n: usize| {
        let (taken, after) = rest.split_at(n);
        rest = after;
        taken
    };
    let (mut lines, mut line) = (Vec::new(), String::new());
    let mut left = master.len() - 21;
    while left > 0 {
        let first = take(1)[0];
        left -= 1;
        let mut more = |n: usize| {
            left -= n;
            take(n).iter().fold(0usize, |all, &byte| all << 8 | usize::from(byte))
        };
        let operator = match first {
            0..0x80 => {
                line += &format!("{} ", (i32::from(first) << 8 | more(1) as i32) - 4000);
                continue;
            }
            0x80..0xA0 => usize::from(first & 31),
            0xA0..0xC0 => usize::from(first & 31) << 8 | more(1),
            _ => {
                let len = if first < 0xE0 { more(1) } else { more(3) };
                left -= len;
                let bytes = take(len);
                line += &match (first & 31, len) {
                    (1 | 5, _) => format!("{:?} ", String::from_utf8_lossy(bytes)),
                    (4, 4) => format!("{}/{} ", i16::from_be_bytes([bytes[0], bytes[1]]), i16::from_be_bytes([bytes[2], bytes[3]])),
                    _ => format!("{bytes:02x?} "),
                };
                continue;
            }
        };
        const NAMES: [(u16, &str); 8] = [
            (op::SHOW, "SHOW"), (op::SETXY, "SETXY"), (op::LINETO, "LINETO"), (op::MOVETO, "MOVETO"),
            (op::MASKPIXEL, "MASKPIXEL"), (op::MASKUNDERLINE, "MASKUNDERLINE"), (op::TRANSLATE, "TRANSLATE"), (op::MAKEPIXELARRAY, "MAKEPIXELARRAY"),
        ];
        let name = NAMES.iter().find(|(number, _)| usize::from(*number) == operator).map_or("", |(_, name)| name);
        lines.push(std::mem::take(&mut line) + name);
    }
    lines
}

/// The lines of a document's master that end with one of these.
fn lines(document: &[u8], ends: &[&str]) -> Vec<String> {
    let master = Document::open(document).unwrap().interpress(&Resources::default(), Printing { name: "a", sender: "b" }).unwrap();
    said(&master).into_iter().filter(|line| ends.iter().any(|end| line.ends_with(end))).collect()
}

#[test]
fn text_is_shown_at_its_place_in_micas() {
    assert_eq!(lines(&made::document("|ab", made::LEFT, 1), &["SETXY", "SHOW"]), ["352 670 SETXY", "\"ab\" SHOW"]);
}

#[test]
fn text_of_one_look_is_underlined_at_once() {
    assert_eq!(lines(&made::styled(&[(1, "|ab "), (2, "cd ef"), (1, "gh")], 0, [0, 1 << 14, 0, 0]), &["SHOW", "MASKUNDERLINE"]), ["\"ab \" SHOW", "\"cd ef\" SHOW", "-80 30 MASKUNDERLINE", "-130 30 MASKUNDERLINE", "\"gh\" SHOW"]);
}

#[test]
fn a_picture_is_printed_with_its_own_dots_and_no_more_than_its_frame_shows() {
    assert_eq!(lines(&made::picture(0), &["MAKEPIXELARRAY", "TRANSLATE", "MASKPIXEL"]), ["[00, 01, 00, 04, 90, 00, 00, 00, 60, 00, 00, 00] MAKEPIXELARRAY", "352 352 TRANSLATE", "MASKPIXEL"]);
}

#[test]
fn lines_of_a_table_stop_a_point_before_the_last_corner_of_its_border() {
    // The frame is 80 points wide, from 15 on.
    assert_eq!(lines(&made::table("|ab", false, made::NONE), &["MOVETO", "LINETO"])[..2], ["529 705 MOVETO", "3316 705 LINETO"]);
}
