//! The documents are made here; what they are expected to look like was
//! printed by an 860.
use super::super::DocumentError;
use super::code::Code;
use super::*;
use format::{Pitch, Stop};
use line::{Rule, Shown};
use made::{format, page, Made, PLAIN, PROPORTIONAL, TEN, TWELVE};

pub(in super::super) mod made {
    /// The characters of a number.
    fn number(n: u16) -> [u8; 2] {
        [0x40 | (n >> 6) as u8, 0x40 | (n & 0x3F) as u8]
    }

    pub const TEN: u8 = b'L';
    pub const TWELVE: u8 = b'J';
    pub const PROPORTIONAL: u8 = b'j';

    /// A format block, as the 860 writes it.
    #[derive(Clone, Copy)]
    pub struct Made<'a> {
        pub margins: (u16, u16),
        /// Columns, and whether each is a stop for numbers.
        pub tabs: &'a [(usize, bool)],
        /// Eighths of a line.
        pub spacing: u8,
        pub justified: bool,
        pub pitch: u8,
        /// Lines: the top and bottom margin, and the paper.
        pub lines: (u16, u16, u16),
        pub number: u16,
        pub header: &'a [u8],
        pub trailer: &'a [u8],
    }

    pub const PLAIN: Made = Made { margins: (10, 75), tabs: &[], spacing: 8, justified: false, pitch: TEN, lines: (6, 6, 66), number: 1, header: b"", trailer: b"" };

    pub fn format(m: Made) -> Vec<u8> {
        let mut stops = [0u8; 288];
        for &(column, numbers) in m.tabs {
            stops[column] = 1 + u8::from(numbers);
        }
        let mut block = b"\x900`@\xFD1".to_vec();
        block.extend([number(m.margins.0), number(m.margins.1)].concat());
        block.extend(b"\xFD2");
        block.extend(stops.as_chunks::<3>().0.iter().map(|g| match g {
            [0, 0, 0] => b'0',
            [a, b, c] => 0x40 | a << 4 | b << 2 | c,
        }));
        block.extend([0xFD, b'3', 0x40 | m.spacing, 0xFD, b'4', b'X' | u8::from(m.justified), m.pitch]);
        block.extend(b"@K@@@\xFD8");
        block.extend([number(m.lines.0 * 8), number(m.lines.1 * 8), number(m.lines.2 * 8)].concat());
        block.extend(b"@@@@\xFD9@");
        block.extend(number(m.number - 1));
        block.extend([b"@", m.header, b"\xFB\xFC", m.trailer, b"\xFB\xFC\xFD\x90"].concat());
        block
    }

    /// A document of one format.
    pub fn page(m: Made, text: &[u8]) -> Vec<u8> {
        [&format(m), text].concat()
    }
}

/// Page `n`, each line as how far down it is, in lines, and its words with
/// the columns they begin in.
fn lines(bytes: &[u8], n: usize) -> Vec<String> {
    let document = Document::open(bytes).unwrap();
    let cell = f64::from(document.format(document.sheet(n).unwrap()).cell);
    let mut lines: Vec<(i32, Vec<String>)> = Vec::new();
    let mut end = 0;
    for c in document.set(n).unwrap().cells {
        let Shown::Character(shown) = c.shown else { continue };
        if lines.last().is_none_or(|l| l.0 != c.y) {
            lines.push((c.y, Vec::new()));
            end = i32::MIN;
        }
        let words = &mut lines.last_mut().unwrap().1;
        if c.x != end {
            words.push(format!("{}:", f64::from(c.x) / cell));
        }
        words.last_mut().unwrap().push(shown);
        end = c.x + c.width;
    }
    lines.into_iter().map(|(y, words)| format!("{}| {}", f64::from(y) / 8.0, words.join(" "))).collect()
}

const COLUMNS: &[(usize, bool)] = &[(20, false), (30, true), (40, false), (48, true), (55, true)];

#[test]
fn a_format_block_gives_margins_tabs_spacing_paper_and_what_stands_around_the_text() {
    let made = Made { margins: (12, 84), tabs: &[(15, false), (18, true), (60, false)], spacing: 12, justified: true, pitch: PROPORTIONAL, lines: (4, 5, 84), number: 7, header: b"Top", trailer: b"\x88" };
    let bytes = format(made);
    let (format, length) = Format::open(&bytes).unwrap();
    assert_eq!(length, bytes.len());
    assert_eq!((format.left, format.right, format.spacing, format.justified, format.pitch, format.cell), (12, 84, 12, true, Pitch::Proportional, 10));
    assert_eq!(format.tabs.iter().map(|t| (t.column, t.stop)).collect::<Vec<_>>(), [(15, Stop::Plain), (18, Stop::Number), (60, Stop::Plain)]);
    let page = format.page.unwrap();
    assert_eq!((page.top, page.bottom, page.paper, page.number), (4, 5, 84, 7));
    assert_eq!((page.header.len(), page.trailer.as_slice()), (3, &[Code::PageNumber][..]));
}

#[test]
fn tabs_skip_up_to_sixteen_groups_of_three_columns_at_once() {
    let bytes = b"\x900`@\xFD1@LAT\xFD24A??????\xFD\x90";
    let (format, _) = Format::open(bytes).unwrap();
    assert_eq!(format.tabs.iter().map(|t| t.column).collect::<Vec<_>>(), [17]);
}

#[test]
fn text_starts_under_the_top_margin_at_the_left_margin() {
    let text = b"One line\x97another\x96\x97last";
    assert_eq!(lines(&page(PLAIN, text), 0), ["7| 10:One 14:line", "8| 10:another", "10| 10:last"]);
    assert_eq!(lines(&page(Made { spacing: 12, pitch: TWELVE, ..PLAIN }, text), 0), ["7| 10:One 14:line", "8.5| 10:another", "11.5| 10:last"]);
}

#[test]
fn proportional_characters_are_as_wide_as_on_the_print_wheel() {
    assert_eq!(lines(&page(Made { pitch: PROPORTIONAL, ..PLAIN }, b"im i"), 0), ["7| 10:im 12.8:i"]);
}

#[test]
fn a_page_end_begins_a_page_with_its_number_in_the_header() {
    let made = Made { header: b"Draft \x88\x97", trailer: b"One\x97Two", number: 4, ..PLAIN };
    let bytes = page(made, b"a\x94b\x95");
    assert_eq!(Document::open(&bytes).unwrap().pages(), 3);
    assert_eq!(lines(&bytes, 0), ["7| 10:Draft 16:4", "9| 10:a", "59| 10:One", "60| 10:Two"]);
    assert_eq!(lines(&bytes, 1), ["7| 10:Draft 16:5", "9| 10:b", "59| 10:One", "60| 10:Two"]);
    assert_eq!(lines(&bytes, 2).len(), 3);
}

#[test]
fn a_header_is_single_spaced_whatever_the_text_is() {
    let made = Made { header: b"\x97H", spacing: 24, lines: (2, 2, 66), ..PLAIN };
    assert_eq!(lines(&page(made, b"b\x97c"), 0), ["4| 10:H", "5| 10:b", "8| 10:c"]);
}

#[test]
fn a_page_end_at_the_end_of_a_document_adds_no_empty_page() {
    assert_eq!(Document::open(&page(PLAIN, b"a\x94")).unwrap().pages(), 1);
}

#[test]
fn a_block_within_a_page_changes_the_lines_after_it_and_keeps_the_page() {
    let within = b"\x900`@\xFD1@T@j\xFD3P\xFD4XL@K@@@\xFD\x90";
    let made = Made { header: b"H", ..PLAIN };
    let bytes = [&page(made, b"a\x97"), &within[..], b"b\x97c\x94d"].concat();
    assert_eq!(lines(&bytes, 0), ["7| 10:H", "8| 10:a", "9| 20:b", "11| 20:c"]);
    assert_eq!(lines(&bytes, 1), ["7| 20:H", "8| 20:d"]);
}

#[test]
fn text_longer_than_its_paper_runs_on_to_a_sheet_without_a_header() {
    let made = Made { lines: (1, 1, 8), header: b"H", ..PLAIN };
    let bytes = page(made, b"1\x972\x973\x974\x975\x976\x977\x978\x97");
    assert_eq!(lines(&bytes, 0).len(), 7);
    assert_eq!(lines(&bytes, 1), ["1| 10:7", "2| 10:8"]);
}

#[test]
fn numbers_end_or_have_their_point_at_the_stop_of_their_column() {
    let bytes = page(Made { tabs: COLUMNS, ..PLAIN }, b"x\x991\xAC234\x99123\xAE456\x97y\x9956\x991\xAE5\x97\x99-5\x99word\x97\x9912%\x99(3)\x97\x99$1\xAC250\xAE00\x99up 12\x97");
    assert_eq!(lines(&bytes, 0), ["7| 10:x 25:1,234 45:123.456", "8| 10:y 28:56 47:1.5", "9| 28:-5 40:word", "10| 28:12% 46:(3)", "11| 20:$ 22:1,250.00 40:up 46:12"]);
}

#[test]
fn figures_in_a_column_are_a_column_wide_on_the_proportional_wheel_too() {
    let bytes = page(Made { tabs: COLUMNS, pitch: PROPORTIONAL, ..PLAIN }, b"\x99(1.5\x99-2\x97");
    assert_eq!(lines(&bytes, 0), ["7| 26:(1.5 46:-2"]);
}

#[test]
fn a_heading_is_centered_in_each_column_of_numbers() {
    let bytes = page(Made { tabs: COLUMNS, ..PLAIN }, b"\x91\"\x91a\x99Name\x99Sum\x97");
    assert_eq!(lines(&bytes, 0), ["7| 10:a 23:Name 46:Sum"]);
}

#[test]
fn a_column_is_ruled_off_once_or_twice() {
    let bytes = page(Made { tabs: COLUMNS, ..PLAIN }, b"\x991\x89\x992\x89\x89\x97");
    assert_eq!(Document::open(&bytes).unwrap().set(0).unwrap().rules, [Rule { x: 240..360, y: 56 }, Rule { x: 480..660, y: 56 }, Rule { x: 480..660, y: 58 }]);
}

#[test]
fn a_line_is_centered_between_the_margins_or_set_flush_right() {
    let bytes = page(Made { tabs: &[(20, false)], ..PLAIN }, b"\x91#\x91mid\x97ab\x99\x91%\x91rim\x97\x91%\x91much too long for it\x97");
    assert_eq!(lines(&bytes, 0), ["7| 41:mid", "8| 10:ab 18:rim", "9| 0:much 5:too 9:long 14:for 18:it"]);
}

#[test]
fn only_lines_the_860_ended_itself_are_justified_and_not_a_paragraphs_last() {
    let bytes = page(Made { tabs: &[(15, false)], margins: (10, 30), justified: true, pitch: TWELVE, ..PLAIN }, b"a b c\x96d\xA0e f\xA1\x85\x96\x9Ag h\x96i j\x96\x97k l\x97m n\x96\x94");
    assert_eq!(lines(&bytes, 0), ["7| 10:a 20:b 30:c", "8| 10:d 12:e 14:f-", "9| 15:g 30:h", "10| 10:i 12:j", "12| 10:k 12:l", "13| 10:m 30:n"]);
}

#[test]
fn a_line_that_is_a_little_too_long_has_narrower_spaces() {
    let bytes = page(Made { margins: (10, 13), justified: true, pitch: TWELVE, ..PLAIN }, b"a b c\x96");
    assert_eq!(lines(&bytes, 0), ["7| 10:a 11.5:b 13:c"]);
}

#[test]
fn marks_end_with_their_line_and_an_underline_goes_on_through_tabs() {
    let bytes = page(Made { tabs: &[(20, false)], ..PLAIN }, b"\x84ab\x99c\x85\x82d\x83\x80e\x97f\x97");
    let document = Document::open(&bytes).unwrap();
    let Setter { cells, rules, .. } = document.set(0).unwrap();
    assert_eq!(rules, [Rule { x: 120..252, y: 56 }]);
    assert_eq!(cells.iter().map(|c| (c.marks.bold, c.marks.overstruck)).collect::<Vec<_>>(), [(false, false), (false, false), (false, false), (true, false), (false, true), (false, false)]);
}

#[test]
fn an_index_moves_the_rest_of_the_page() {
    assert_eq!(lines(&page(PLAIN, b"a\x9D2\x9Cb\x9C\x97c"), 0), ["7| 10:a", "6.75| 11:2", "7| 12:b", "8.25| 10:c"]);
}

#[test]
fn backspaces_put_characters_over_one_another() {
    assert_eq!(lines(&page(Made { pitch: TWELVE, ..PLAIN }, b"a\x9F/b\x9Ec"), 0), ["7| 10:a 10:/b 11.9:c"]);
}

#[test]
fn switch_codes_and_codes_nobody_knows_print_nothing() {
    assert_eq!(lines(&page(PLAIN, b"a\x8F \x8F\x8B\x00\x91 \x91\xEBb"), 0), ["7| 10:ab"]);
}

#[test]
fn a_page_is_a_picture_of_the_paper_at_120_dots_to_the_inch() {
    let document = Document::open(&page(PLAIN, b"\x84I\x85")).unwrap();
    assert_eq!(document.page_size(0), Ok(Size { width: 612, height: 792 }));
    let picture = document.draw(0).unwrap();
    assert_eq!(picture.size, Size { width: 1020, height: 1320 });
    let black: Vec<i32> = (0..).zip(&picture.pixels).filter(|(_, p)| **p == [0; 3]).map(|(n, _)| n).collect();
    assert!(black.iter().all(|n| (120..132).contains(&(n % 1020)) && (120..140).contains(&(n / 1020))), "the character is in its place");
    assert_eq!(black.iter().filter(|n| *n / 1020 == 137).count(), 12, "the underline is as wide as the character");
    assert_eq!(document.draw(1).err(), Some(DocumentError::NoSuchPage));
}

#[test]
fn a_wide_line_gets_wide_paper() {
    let size = |right, pitch| Document::open(&page(Made { margins: (10, right), pitch, ..PLAIN }, b"a")).unwrap().page_size(0).unwrap().width;
    assert_eq!([size(84, TEN), size(100, TEN), size(130, TEN)], [612, 792, 1008]);
}

/// The text of a made page.
fn text(m: Made, bytes: &[u8]) -> Vec<Line> {
    Document::open(&page(m, bytes)).unwrap().text(0).unwrap()
}

/// The texts alone.
fn words(m: Made, bytes: &[u8]) -> Vec<String> {
    text(m, bytes).into_iter().map(|l| l.text).collect()
}

#[test]
fn a_pages_text_is_read_where_it_is_drawn() {
    // Ten characters to the inch are 7.2 points each; the paper's top margin
    // is an inch.
    let lines = text(Made { tabs: COLUMNS, ..PLAIN }, b"To\xA0be \x99filed\x97soon\x97");
    assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["To be", "filed", "soon"]);
    assert_eq!(lines[0].at, (72.0, 81.0));
    assert_eq!(lines[0].ends, [7.2, 14.4, 21.6, 28.8, 36.0]);
    assert_eq!((lines[1].at, lines[2].at), ((144.0, 81.0), (72.0, 93.0)));
}

#[test]
fn a_page_is_read_from_its_header_to_its_trailer() {
    assert_eq!(words(Made { header: b"Memo\x97", trailer: b"Page \x88", ..PLAIN }, b"Text\x97"), ["Memo", "Text", "Page 1"]);
}

#[test]
fn a_number_stays_with_the_word_before_it_if_its_column_moves_it_by_no_more_than_a_space() {
    let read = |column| text(Made { tabs: &[(20, false), (column, true)], ..PLAIN }, b"\x99Page 1\x97");
    assert_eq!(read(26).iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Page 1"]);
    let moved = read(27);
    assert_eq!((moved.len(), moved[0].text.as_str(), moved[0].ends.as_slice()), (1, "Page 1", &[7.2, 14.4, 21.6, 36.0, 43.2, 50.4][..]));
    assert_eq!(read(29).iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Page", "1"]);
}

#[test]
fn raised_and_overstruck_characters_are_read_in_their_line() {
    let lines = text(PLAIN, b"x\x9D2\x9C a\x9F/b\x97");
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].text.as_str(), lines[0].ends.as_slice()), ("x2 a/b", &[7.2, 14.4, 21.6, 28.8, 28.8, 36.0][..]));
}

#[test]
fn special_characters_are_read_as_unicode() {
    let coded = |c: u8| c | 0x80;
    let bytes = [b'`', coded(b'4'), coded(b';'), coded(b'='), coded(b'A')];
    assert_eq!(words(PLAIN, &bytes), ["¢©¼½\u{FFFD}"]);
}

#[test]
fn anything_else_is_not_a_document_of_the_860() {
    for other in [&b""[..], b"\x90", b"plain text", b"\x900`@\xFD1@LAT", &[0; 600]] {
        assert!(!Document::is_one(other));
        assert_eq!(Document::open(other).err(), Some(DocumentError::NotADocument));
    }
}
