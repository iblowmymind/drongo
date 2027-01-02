use super::super::Canvas;
use super::super::tests::stack::{self, Content, Frame, Stack};
use super::super::beside::Edition;
use super::super::tests::{changed, made, opened, star, stored_by};
use super::super::imager::{Imager, Shade};
use super::super::screen_font::Face;
use super::super::nib;
use super::super::stroke::Area;
use super::super::{Cards, Document, Resources, ScreenFonts};
use super::flat::{self, Flat};
use super::master::op;
use super::super::accent::tests::tables;
use super::super::letters::Letters;
use super::plain::Plain;
use super::press::{Press, Writer};
use super::{bound, typeface, Colors, Printing};

/// What a master says, an operator and what it takes on each line. A vector
/// of pixels is shown as its bytes.
fn said(master: &[u8]) -> Vec<String> {
    let (header, mut rest) = master.split_at(21);
    assert!(header.starts_with(b"Interpress/Xerox/") && header.ends_with(b" "));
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
                    (1 | 5 | 11, _) => format!("{:?} ", String::from_utf8_lossy(bytes)),
                    (4, 4) => format!("{}/{} ", i16::from_be_bytes([bytes[0], bytes[1]]), i16::from_be_bytes([bytes[2], bytes[3]])),
                    (4, 8) => format!("{}/{} ", i32::from_be_bytes(bytes[..4].try_into().unwrap()), i32::from_be_bytes(bytes[4..].try_into().unwrap())),
                    _ => format!("{bytes:02x?} "),
                };
                continue;
            }
        };
        const NAMES: [(u16, &str); 32] = [
            (op::SHOW, "SHOW"), (op::SETXY, "SETXY"), (op::LINETO, "LINETO"), (op::MOVETO, "MOVETO"),
            (op::MASKPIXEL, "MASKPIXEL"), (op::STARTUNDERLINE, "STARTUNDERLINE"), (op::SETGRAY, "SETGRAY"), (op::MASKUNDERLINE, "MASKUNDERLINE"), (op::TRANSLATE, "TRANSLATE"), (op::MAKEPIXELARRAY, "MAKEPIXELARRAY"),
            (op::SETYREL, "SETYREL"), (op::SETXREL, "SETXREL"), (op::SETXYREL, "SETXYREL"), (op::MASKFILL, "MASKFILL"), (op::MASKRECTANGLE, "MASKRECTANGLE"), (op::CONICTO, "CONICTO"),
            (op::MASKSTROKE, "MASKSTROKE"), (op::SETFONT, "SETFONT"), (op::ERROR, "ERROR"),
            (op::ISET, "ISET"), (op::SETCORRECTMEASURE, "SETCORRECTMEASURE"), (op::MASKDASHEDSTROKE, "MASKDASHEDSTROKE"), (op::MAKESAMPLEDBLACK, "MAKESAMPLEDBLACK"),
            (op::DO, "DO"), (op::DOSAVEALL, "DOSAVEALL"), (op::MAKESIMPLECO, "MAKESIMPLECO"), (op::MAKESAMPLEDCOLOR, "MAKESAMPLEDCOLOR"), (op::GETCP, "GETCP"), (op::FSET, "FSET"), (op::FGET, "FGET"), (op::MASKVECTOR, "MASKVECTOR"), (op::MAKEOUTLINE, "MAKEOUTLINE"),
        ];
        let name = NAMES.iter().find(|(number, _)| usize::from(*number) == operator).map_or("", |(_, name)| name);
        lines.push(std::mem::take(&mut line) + name);
    }
    lines
}

/// The lines of a document's master that end with one of these.
fn lines(document: &[u8], ends: &[&str]) -> Vec<String> {
    lines_in(Colors::Black, document, ends)
}

fn lines_in(colors: Colors, document: &[u8], ends: &[&str]) -> Vec<String> {
    let master = opened(document).interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors }).unwrap();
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
fn a_picture_from_a_file_is_taken_from_the_printer_by_its_name_or_left_out() {
    let on_printer = lines(&made::picture_from_a_file("LIB>Seal", true), &[""]);
    let begin = on_printer.iter().position(|line| line.contains("LIB>Seal")).unwrap() - 8;
    assert_eq!(on_printer[begin..][..12], ["0 ", "0 -1 TRANSLATE", "1 -1 ", "", "705 423 ", "", "352 352 TRANSLATE", "", "\"LIB>Seal\" \"LIB>ILF\" ", "", "", ""]);
    assert!(lines(&made::picture_from_a_file("Seal", false), &[""]).iter().all(|line| !line.contains("MASKPIXEL") && !line.contains("Seal")));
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

#[test]
fn text_after_raised_text_is_back_on_its_line() {
    const SUPER: u16 = 4;
    assert_eq!(lines(&made::styled(&[(1, "|a"), (2, "b"), (1, "c")], 0, [SUPER, 0, 0, 0]), &["SHOW", "SETYREL"]), ["\"a\" SHOW", "-70 SETYREL", "\"b\" SHOW", "70 SETYREL", "\"c\" SHOW"]);
}

/// The strings of a document's master and how it goes to them, with a font
/// whose characters are 353 micas wide.
fn moves(document: &[u8]) -> Vec<String> {
    let mut resources = Resources::default();
    resources.fonts.add(&made::pictures(1, 10, 353)).unwrap();
    let master = Document::open(document).unwrap().interpress(&resources, Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    said(&master).into_iter().filter(|line| ["SHOW", "SETXREL", "SETXYREL", "SETYREL"].iter().any(|end| line.ends_with(end))).collect()
}

#[test]
fn a_letter_prints_before_its_accent_and_the_text_goes_on_behind_both() {
    // They are as wide as each other here, and `^` is a tilde.
    assert_eq!(moves(&made::styled(&[(1, "|a^bc")], made::LEFT, [0; 4])), ["\"ab\" SHOW", "-353 SETXREL", "\"�c\" SHOW"]);
}

#[test]
fn an_accent_over_what_is_no_letter_prints_before_it_and_goes_back() {
    assert_eq!(moves(&made::styled(&[(1, "|a^1c")], made::LEFT, [0; 4])), ["\"a�\" SHOW", "-353 0 SETXYREL", "\"1c\" SHOW"]);
}

#[test]
fn a_text_in_a_drawing_prints_over_its_border() {
    let printed = drawn(&[made::Form::Framed([30.0, 40.0, 70.0, 20.0])]);
    let [last_border, text] = ["MASKRECTANGLE", "SHOW"].map(|end| printed.iter().rposition(|line| line.ends_with(end)).unwrap());
    assert!(last_border < text, "{printed:?}");
}

fn drawn(forms: &[made::Form]) -> Vec<String> {
    lines(&made::illustration(4, forms, made::Grid::None), &["MOVETO", "LINETO", "CONICTO", "MASKRECTANGLE", "SHOW"])
}

#[test]
fn a_drawing_prints_its_shapes_as_far_as_they_touch_its_frame() {
    let square = |x: f32| made::Form::Area { dark: made::BLACK, corners: [x, 40.0, x + 20.0, 40.0, x + 20.0, 20.0] };
    assert_eq!(drawn(&[square(10.0)])[1..], ["705 1057 705 705 MASKRECTANGLE"]);
    assert_eq!(drawn(&[square(90.0)])[1..], ["3528 1057 353 705 MASKRECTANGLE"]);
    assert_eq!(drawn(&[square(120.0)]).len(), 1);
}

#[test]
fn an_outline_begins_after_its_highest_straight_line() {
    let corners = [20.0, 40.0, 60.0, 40.0, 60.0, 20.0];
    assert_eq!(drawn(&[made::Form::Half { corners, from: [20.0, 30.0], to: [60.0, 30.0], turned: false, line: 0.0 }])[1..], ["1058 1410 MOVETO", "1058 1057 1764 1057 27145/65536 CONICTO", "2469 1057 2469 1410 27145/65536 CONICTO", "1058 1410 LINETO"]);
}

#[test]
fn an_area_whose_corners_are_nearly_upright_is_a_rectangle() {
    let area = |y: f32| drawn(&[made::Form::Area { dark: made::BLACK, corners: [10.0, 40.0, 30.0, y, 30.0, 20.0] }]);
    assert_eq!(area(40.02).len(), 2);
    assert!(area(40.02)[1].ends_with("MASKRECTANGLE"));
    assert!(area(40.5).len() > 2);
}

fn line(ends: [f32; 4], tip: u8, dash: f32) -> Vec<String> {
    let form = made::Form::Line { ends, width: 2.0, tip, dash };
    lines(&made::illustration(4, &[form], made::Grid::None), &["MOVETO", "LINETO", "MASKSTROKE", "MASKSTROKEDASHED", "MASKFILL", "MAKEVEC", "MAKESAMPLEDBLACK"])
}

#[test]
fn a_line_that_its_frame_cuts_is_printed_as_a_shape() {
    let strokes = |lines: Vec<String>| lines.iter().filter(|line| line.ends_with("MASKSTROKE")).count();
    assert_eq!(strokes(line([10.0, 30.0, 60.0, 30.0], 0, 0.0)), 1);
    let cut = line([10.0, 30.0, 160.0, 30.0], 0, 0.0);
    assert_eq!((strokes(cut.clone()), cut.iter().filter(|line| line.ends_with("MASKFILL")).count()), (0, 2));
}

/// Like `lines`, of a document that XWS stored.
fn lines_of_xws(document: &[u8], ends: &[&str]) -> Vec<String> {
    let document = opened(document).with(&stored_by(5, Some(0x40)));
    let master = document.interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    said(&master).into_iter().filter(|line| ends.iter().any(|end| line.ends_with(end))).collect()
}

#[test]
fn xws_prints_each_dash_as_a_line_of_its_own() {
    let form = made::Form::Line { ends: [10.0, 30.0, 60.0, 30.0], width: 2.0, tip: 0, dash: 5.0 };
    let document = made::illustration(4, &[form], made::Grid::None);
    let strokes = [lines(&document, &["MASKSTROKE"]), lines_of_xws(&document, &["MASKSTROKE"])];
    assert_eq!(strokes.map(|lines| lines.len()), [0, 6]);
}

#[test]
fn xws_leaves_out_a_line_that_leads_too_far() {
    let lines = |to: f32| lines_of_xws(&made::illustration(4, &[made::Form::Line { ends: [10.0, 30.0, 10.0, to], width: 2.0, tip: 0, dash: 0.0 }], made::Grid::None), &["MASKFILL", "MASKSTROKE"]).len();
    assert_eq!([500.0, 500_000.0].map(lines), [1, 0]);
}

#[test]
fn xws_leaves_out_an_area_that_only_touches_its_drawings_frame() {
    let document = |x: f32| made::illustration(4, &[made::Form::Area { dark: made::BLACK, corners: [x, 40.0, x + 20.0, 40.0, x + 20.0, 20.0] }], made::Grid::None);
    let areas = |document: &[u8]| lines_of_xws(document, &["MASKRECTANGLE", "MASKFILL"]).len();
    assert_eq!([90.0, 120.0].map(|x| areas(&document(x))), [2, 1]);
}

#[test]
fn xws_leaves_out_a_text_higher_than_its_drawings_frame_without_a_warning() {
    let printed = |corners| lines_of_xws(&made::illustration(4, &[made::Form::Text(corners)], made::Grid::None), &["ERROR", "SHOW"]).len();
    assert_eq!([[30.0, 40.0, 70.0, 20.0], [80.0, 40.0, 130.0, 20.0], [30.0, 120.0, 70.0, 20.0]].map(printed), [1, 1, 0]);
}

#[test]
fn text_outside_of_its_drawings_frame_leaves_a_warning() {
    let warnings = |corners| lines(&made::illustration(4, &[made::Form::Text(corners)], made::Grid::None), &["ERROR"]).len();
    assert_eq!(warnings([30.0, 40.0, 70.0, 20.0]), 0);
    assert_eq!(warnings([80.0, 40.0, 130.0, 20.0]), 1);
}

/// The lines of one drawn shape, without the frame's background.
fn shape(class: u16, record: &[u16]) -> Vec<String> {
    lines(&made::drawing(&[(class, record.to_vec())]), &["MOVETO", "LINETO", "MASKFILL", "TRANSLATE", "MASKSTROKE"])
}

const MARK: u16 = 39;
const HOLLOW: u16 = 1 << 8;

#[test]
fn a_hollow_round_mark_is_a_small_circle() {
    let circle = shape(MARK, &[8, 8, 1, 1, 6, HOLLOW, 1]);
    assert_eq!(circle[..3], ["76 80 TRANSLATE", "0 10 MOVETO", "1 10 LINETO"]);
}

#[test]
fn a_triangular_mark_begins_at_its_top() {
    const TRIANGLE: u16 = 2;
    assert_eq!(shape(MARK, &[8, 10, 1, 1, 6, TRIANGLE, 1])[..4], ["635 670 MOVETO", "564 846 LINETO", "740 846 LINETO", "MASKFILL"]);
}

#[test]
fn a_mark_is_black_whatever_its_color() {
    const SQUARE: u16 = 1;
    let grays = |color| lines(&made::drawing(&[(MARK, vec![8, 10, 1, 1, 6, SQUARE, color])]), &["SETGRAY"]);
    assert_eq!(grays(4), grays(1));
}

/// What a filled slice of a circle of 38 points around its center prints, by
/// the places of its box and of its arc's ends and middle.
fn slice(size: [u16; 2], [center, from, to, middle]: [[u16; 2]; 4]) -> Vec<String> {
    const SLICE: u16 = 38;
    const BLACK_FILL: [u16; 6] = [1, 0x1000, 0x80, 1, 1, 1];
    let record = [&[2, 2], &size[..], &BLACK_FILL, &center, &from, &to, &[38], &middle, &[0]].concat();
    lines(&made::drawing(&[(SLICE, record)]), &["LINETO", "MOVETO", "MASKFILL", "MASKSTROKE"])
}

#[test]
fn a_slice_is_filled_in_as_many_parts_as_it_has_quarters_begun() {
    let fills = |lines: Vec<String>| lines.iter().filter(|line| line.ends_with("MASKFILL")).count();
    assert_eq!(fills(slice([13, 38], [[0, 38], [0, 0], [13, 2], [7, 1]])), 1);
    assert_eq!(fills(slice([38, 60], [[38, 22], [35, 60], [7, 0], [4, 38]])), 2);
    assert_eq!(fills(slice([76, 76], [[38, 38], [38, 0], [0, 38], [65, 65]])), 4);
}

#[test]
fn a_slice_smaller_than_a_quarter_goes_along_its_arc_and_back() {
    let slice = slice([13, 38], [[0, 38], [0, 0], [13, 2], [7, 1]]);
    let places: Vec<[i32; 2]> = slice.iter().map_while(|line| line.strip_suffix("MOVETO").or(line.strip_suffix("LINETO")))
        .map(|place| place.split_whitespace().map(|n| n.parse().unwrap()).collect::<Vec<_>>().try_into().unwrap()).collect();
    let from_center: Vec<_> = places.iter().map(|[x, y]| (x - places[0][0], y - places[0][1])).collect();
    // GVWin 2.2 prints this one of our own so, a dot less at 56 where it stands.
    assert_eq!(from_center, [(0, 0), (0, -158), (16, -157), (32, -155), (48, -152), (56, -150), (0, 0)]);
}

#[test]
fn highlighted_text_is_begun_like_underlined_text() {
    let begun = |highlight| lines(&made::styled(&[(2, "|ab")], made::RIGHT_TAB, [0, 0, 0, highlight]), &["STARTUNDERLINE"]).len();
    assert_eq!([begun(0), begun(0x8001)], [0, 1]);
}

#[test]
fn a_curve_as_good_as_straight_is_printed_as_a_line() {
    const CURVE: u16 = 33;
    assert_eq!(shape(CURVE, &[10, 10, 41, 1, 1, 4672, 0, 1, 0, 0, 20, 0, 40, 0, 32767, 0]), ["688 740 MOVETO", "2133 740 LINETO", "MASKSTROKE"]);
}

#[test]
fn a_tables_own_border_is_as_wide_as_its_look_says() {
    const THREE_POINTS: u16 = 2 << 13;
    const WIDTH: &str = "15 ISET";
    let widths = |border| lines(&made::bordered_within_a_line(border, 2), &[WIDTH])[1..2].to_vec();
    assert_eq!([widths(0), widths(THREE_POINTS)], [["35 15 ISET"], ["105 15 ISET"]]);
}

/// What begins a page.
const PAGE: &str = "90 ";

/// Where the lines below a long table's rows and headings are on each
/// sheet, from the top border on.
fn sheets(document: &[u8]) -> Vec<Vec<String>> {
    let mut sheets = Vec::new();
    for line in lines(document, &[PAGE, " MOVETO"]) {
        match line.strip_prefix("0 ").and_then(|line| line.strip_suffix(" MOVETO")) {
            _ if line == PAGE => sheets.push(Vec::new()),
            Some(y) => sheets.last_mut().unwrap().push(y.to_string()),
            None => {}
        }
    }
    sheets
}

#[test]
fn a_table_longer_than_its_paper_goes_on_with_its_heading_on_the_next_sheet() {
    // A row's line, the heading's, and the border's above, below and left.
    assert_eq!(sheets(&made::long_table(false)), [["1234", "705", "352", "1763", "352"]; 3]);
}

#[test]
fn rows_take_the_room_of_a_heading_that_is_not_repeated() {
    assert_eq!(sheets(&made::long_table(true)), [vec!["1234", "705", "352", "1763", "352"], vec!["881", "1411", "352", "1940", "352"], vec!["352", "881", "352"]]);
}

#[test]
fn a_dotted_border_of_a_table_is_a_line_four_points_wide() {
    const DOTTED: u16 = 0x6DB0;
    assert_eq!(lines(&made::bordered_within_a_line(DOTTED, 2), &["15 ISET"])[1..5], ["141 15 ISET"; 4]);
}

/// A quarter of a circle in a drawing, from its left to its top.
fn quarter(dash: f32) -> Vec<String> {
    let arc = made::Form::Arc { corners: [10.0, 40.0, 50.0, 40.0, 50.0, 0.0], from: [10.0, 20.0], to: [30.0, 40.0], dash };
    lines(&made::illustration(4, &[arc], made::Grid::None), &["MOVETO", "LINETO", "CONICTO", "MASKSTROKE", "MASKDASHEDSTROKE"])
}

#[test]
fn an_arc_from_axis_to_axis_is_one_curve() {
    assert_eq!(quarter(0.0), ["705 1763 MOVETO", "705 1057 1411 1057 27145/65536 CONICTO", "MASKSTROKE"]);
}

#[test]
fn a_dashed_arc_is_printed_as_lines_and_its_square_ends_go_on_aslant() {
    let lines = quarter(4.0);
    assert_eq!(lines[..3], ["693 1775 MOVETO", "705 1763 LINETO", "719 1625 LINETO"]);
    assert_eq!(lines[lines.len() - 3..], ["1411 1057 LINETO", "1423 1045 LINETO", "0 0 MASKDASHEDSTROKE"]);
    assert_eq!(lines.len(), 12);
}

#[test]
fn the_inside_of_a_hollow_tip_is_a_white_pattern() {
    const HOLLOW_TIP: u8 = 9;
    let patterns = |tip| line([10.0, 30.0, 60.0, 30.0], tip, 0.0).iter().filter(|line| *line == "0 MAKESAMPLEDBLACK").count();
    assert_eq!([patterns(3), patterns(HOLLOW_TIP)], [0, 1]);
}

#[test]
fn a_triangle_ends_at_its_frames_edge_and_has_no_line_there() {
    let triangle = |x| shape(42, &[x, 10, 41, 36, 3, 4096, 8192, 1, 1, 1, 0, 0, 0, 0, 0, 40, 0, 5, 0, 10, 0, 35]);
    let count = |lines: &[String], end: &str| lines.iter().filter(|line| line.ends_with(end)).count();
    assert_eq!(triangle(8)[1..4], ["635 740 MOVETO", "2046 917 LINETO", "987 1975 LINETO"]);
    let cut = triangle(80);
    assert_eq!(cut[1..5], ["3175 740 MOVETO", "3880 828 LINETO", "3880 1623 LINETO", "3527 1975 LINETO"]);
    assert_eq!([count(&triangle(8), "MASKSTROKE"), count(&cut, "MASKSTROKE")], [3, 3]);
}

#[test]
fn a_line_of_text_is_one_string_whatever_its_length() {
    let content = "a".repeat(300);
    assert_eq!(lines(&made::styled_in(3000, &[(1, &format!("|{content}"))], 0, [0; 4]), &["SHOW"]), [format!("{content:?} SHOW")]);
}

/// What sets the widths of justified text, and the text.
fn fitted(document: &[u8]) -> Vec<String> {
    lines(document, &["18 ISET", "SETCORRECTMEASURE", "SHOW"])
}

#[test]
fn a_full_line_says_how_wide_its_spaces_are() {
    assert_eq!(fitted(&made::document("|ab cd ef gh ij kl", made::JUSTIFIED, 1)), ["3527 0 SETCORRECTMEASURE", "1077/980 18 ISET", "\"ab cd ef gh ij\" SHOW", "490 0 SETCORRECTMEASURE", "\"kl\" SHOW"]);
}

#[test]
fn gvwin_1_leaves_the_width_of_spaces_to_the_printer() {
    let document = opened(&made::document("|ab cd ef gh ij kl", made::JUSTIFIED, 1)).with(&stored_by(6, Some(0x40)));
    let master = document.interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    let lines: Vec<_> = said(&master).into_iter().filter(|line| ["18 ISET", "SHOW"].iter().any(|end| line.ends_with(end))).collect();
    assert_eq!(lines, ["\"ab cd ef gh ij\" SHOW", "\"kl\" SHOW"]);
}

#[test]
fn a_word_between_a_tab_and_a_full_lines_end_is_as_wide_as_its_room() {
    assert_eq!(fitted(&made::document("|ab/cdefghijklm no", made::JUSTIFIED, 1))[..3], ["\"ab\" SHOW", "3037 0 SETCORRECTMEASURE", "\"cdefghijklm\" SHOW"]);
}

#[test]
fn a_word_alone_on_a_full_line_is_as_wide_as_its_room_only_if_it_could_be_divided() {
    let first = |look| fitted(&made::document("|abcdefghijklm no", look, 1))[0].clone();
    assert_eq!(first(made::JUSTIFIED | made::HYPHENATED), "3527 0 SETCORRECTMEASURE");
    assert_eq!(first(made::JUSTIFIED), "3185 0 SETCORRECTMEASURE");
}

#[test]
fn the_box_for_a_character_no_font_has_is_35_micas_wide_for_each_point_on_paper() {
    // Five boxes of 7 points.
    assert_eq!(fitted(&made::document("|abcde", made::AT_THE_RIGHT, 1))[0], "1225 0 SETCORRECTMEASURE");
}

#[test]
fn text_that_begins_below_its_block_is_not_printed() {
    let printed = |height| fitted(&made::high(height, "|ab|cd|ef|gh", made::LEFT, 1)).len();
    assert_eq!([printed(60), printed(25)], [4, 3]);
}

#[test]
fn a_space_before_an_anchor_stays_when_a_space_follows_it_and_keeps_its_width() {
    let first = |next| fitted(&made::flowing_with_an_anchor("|ab cd ", 1, next)).into_iter().take_while(|line| !line.contains("ef")).collect::<Vec<_>>();
    assert_eq!(first("ef")[1..3], ["2547/245 18 ISET", "\"ab cd\" SHOW"]);
    assert_eq!(first(" ef")[1..5], ["2302/245 18 ISET", "\"ab cd\" SHOW", "1 18 ISET", "\" \" SHOW"]);
}

#[test]
fn a_space_before_an_anchor_whose_frame_is_on_the_next_page_leaves_its_paragraph_open() {
    let printed = |content, lines| fitted(&made::before_a_moved_frame(content, lines));
    assert_eq!(printed("|ab cd", 1), ["\"ab cd\" SHOW"]);
    assert_eq!(printed("|ab cd ", 1), ["1470 0 SETCORRECTMEASURE", "\"ab cd \" SHOW"]);
    assert_eq!(printed("|ab cd ", 2), ["3527 0 SETCORRECTMEASURE", "2547/245 18 ISET", "\"ab cd\" SHOW", "0 0 SETCORRECTMEASURE"]);
}

#[test]
fn a_picture_in_colors_is_a_color_on_paper_that_has_them_and_black_dots_where_it_is_dark_on_one_that_has_not() {
    let picture = made::color_picture(0, [[10_000, 0, 0], [4999, 7, 8], [5000, 0, 0], [0, 0, 0]]);
    assert_eq!(lines(&picture, &["MAKEPIXELARRAY"]), ["[00, 01, 00, 04, 40, 00, 00, 00, 80, 00, 00, 00] MAKEPIXELARRAY"]);
    let in_colors = lines_in(Colors::All, &picture, &["MAKEPIXELARRAY", "MASKPIXEL", "MASKRECTANGLE"]);
    assert_eq!(in_colors[1..], ["[00, 02, 00, 04, 90, 00, 00, 00, 60, 00, 00, 00] MAKEPIXELARRAY", "352 352 141 70 MASKRECTANGLE"]);
}

#[test]
fn a_frame_has_its_color_only_on_paper_that_has_colors() {
    const PINK: u16 = 2;
    let frame = made::drawing(&[(35, vec![8, 8, 40, 40, 0, 0, 0, 0, 0, 0, 0, 0, 1, PINK, 0x8000, 8, 0, 0])]);
    let grays = |colors| lines_in(colors, &frame, &["SETGRAY"]).len();
    assert!(lines(&frame, &["SETGRAY"]).iter().all(|line| ["0 SETGRAY", "1 SETGRAY"].contains(&line.as_str())));
    assert!(grays(Colors::All) < grays(Colors::Black));
}

#[test]
fn text_in_place_of_an_image_is_not_printed() {
    let printed = |looks| lines(&made::text_frame(looks, "|ab"), &["SHOW"]).len();
    assert_eq!([0, 0x4000].map(printed), [1, 0]);
}

#[test]
fn raised_text_begins_anew_with_every_character_set() {
    const SUPER: u16 = 4;
    let printed = |size| lines(&made::styled(&[(2, "|ab\u{3042}c")], made::RIGHT_TAB, [size, 0, 0, 0]), &["SHOW"]).len();
    assert_eq!([0, SUPER].map(printed), [1, 3]);
}

#[test]
fn what_a_revision_took_out_is_struck_through_and_what_it_put_in_has_two_lines_under_it() {
    const STRUCK: u16 = 8;
    let printed = |look, marks| lines(&made::styled(&[(2, "|ab")], made::RIGHT_TAB, [look, marks, 0, 0]), &[""]);
    assert_eq!(printed(0, 0x2000), printed(STRUCK, 0));
    assert_eq!(printed(0, 0x8000), printed(0, 0x4000));
    assert_ne!(printed(0, 0x8000), printed(0, 0));
}

#[test]
fn a_full_line_of_spaces_keeps_them_unless_it_begins_a_paragraph() {
    // Two characters of 7 points fit in a line.
    let printed = |spaces: usize| lines(&made::narrow(&format!("|{}ab", " ".repeat(spaces))), &["SHOW"]);
    assert_eq!(printed(2), ["\"ab\" SHOW"]);
    assert_eq!(printed(6), ["\"  \" SHOW", "\"  \" SHOW", "\"ab\" SHOW"]);
}

#[test]
fn a_family_has_the_name_printers_know_it_by() {
    let name = |number: u16| super::typeface::name(Face::read(&[0x0A40, 0x4000 | number << 1, 0x4000, 0]).unwrap()).1;
    assert_eq!([2, 17, 195, 500].map(name), ["Titan-Printwheel", "Classic-Thin", "ModernMedium", "UnknownFont"]);
}

#[test]
fn hebrew_prints_with_each_word_to_the_left_of_the_one_before_it() {
    // A letter without a font is 7 points wide, which are 246 micas.
    let hebrew = "\"\u{FFFD}\u{FFFD}A@\" SHOW";
    // From left to right the place goes to its right end and comes back there.
    let strings = |content, look| lines(&made::document(content, look, 1), &["SHOW", "SETXREL"]);
    assert_eq!(strings("|a \u{5D0}\u{5D1}", made::LEFT), ["\"a \" SHOW", "490 SETXREL", "-490 SETXREL", hebrew, "-490 SETXREL", "490 SETXREL"]);
    assert_eq!(strings("|\u{5D0}\u{5D1}12", made::FROM_THE_RIGHT), ["-490 SETXREL", hebrew, "-490 SETXREL", "-490 SETXREL", "\"12\" SHOW", "-490 SETXREL"]);
}

#[test]
fn text_that_runs_down_prints_each_character_in_its_own_place() {
    let printed = |content, look| lines(&made::down(content, look), &["SHOW", "SETXY"]);
    // The boxes for a font that is missing stand a little higher.
    assert_eq!(printed("|ab|c", made::LEFT), ["3511 632 SETXY", "\"a\" SHOW", "3511 982 SETXY", "\"b\" SHOW", "3088 632 SETXY", "\"c\" SHOW"]);
    // A full line is spread.
    assert_eq!(printed("|\u{3042}\u{3042}\u{3042}\u{3042}\u{3042}\u{3042}\u{3042}", made::JUSTIFIED).iter().step_by(2).map(String::as_str).collect::<Vec<_>>(), ["3511 632 SETXY", "3511 985 SETXY", "3511 1338 SETXY", "3511 1691 SETXY", "3511 2044 SETXY", "3511 2397 SETXY", "3088 632 SETXY"]);
    // Arabic does not run down.
    assert_eq!(printed("|\u{628}a", made::LEFT), ["3511 632 SETXY", "\"a\" SHOW"]);
}

#[test]
fn a_full_line_of_japanese_is_printed_as_wide_as_its_column() {
    let printed = fitted(&made::document(&format!("|{}", "\u{3042}".repeat(20)), made::JUSTIFIED, 1));
    // All but the last of 14 characters are spread.
    assert_eq!([&printed[0], &printed[1], &printed[3]], ["3527 0 SETCORRECTMEASURE", "3282/3185 18 ISET", "1 18 ISET"]);
}

#[test]
fn a_line_that_ends_with_a_tab_before_an_anchor_is_not_stretched() {
    assert_eq!(fitted(&made::flowing_with_an_anchor("|ab cd/", 1, "ef"))[0], "\"ab cd\" SHOW");
}

#[test]
fn a_font_is_named_with_its_width_and_the_heaviest_weight_has_no_name() {
    let named = |look, width: u16| {
        let [size, family, serifs, _] = made::face(1);
        typeface::name(Face::read(&[size & 0xFF1F | look, family, serifs, width << 10]).unwrap()).1
    };
    let plain = named(0x40, 0);
    let bold = named(0x80, 0);
    assert_eq!(bold, format!("{plain}-Bold"));
    assert_eq!([named(0xC0, 0), named(0x40, 3), named(0x80, 5)], [plain.clone(), format!("{plain}-Half"), format!("{plain}-Full-Bold")]);
}

#[test]
fn a_font_named_by_two_numbers_is_made_once() {
    let face = |family| Face::read(&[0x0A40, family, 0x4000, 0]).unwrap();
    let press = Press::new(Writer::Windows(Edition::Later), Printing { name: b"a", sender: b"b", colors: Colors::Black }, Vec::new(), [0x4000, 0x6000, 0x4002].map(|family| (face(family), 0)).into_iter());
    assert_eq!(said(&press.finish()).iter().filter(|line| line.ends_with(" FSET")).count(), 2);
}

#[test]
fn an_equations_texts_stand_at_whole_points_and_its_lines_at_micas() {
    // The frame is at 10, 10 and its equation at 15, 12.
    let ends = ["SETXY", "SHOW", "MOVETO", "LINETO"];
    let printed = lines(&made::equation(), &ends);
    assert_eq!(printed[printed.len() - 4..], ["529 740 SETXY", "\"ab\" SHOW", "529 793 MOVETO", "1528 793 LINETO"]);
}

#[test]
fn an_equation_stands_at_the_next_whole_point_where_its_micas_are_a_little_more() {
    let across = |right| lines(&made::equation_at([right, 2]), &["SETXY"]).pop().unwrap();
    // 208 points are 7337.8 micas, and 245 are 8643.1.
    assert_eq!([198, 235].map(across), ["7337 740 SETXY", "8678 740 SETXY"]);
}

#[test]
fn a_place_between_two_points_of_a_drawing_goes_to_the_even_one_from_its_top() {
    let mut press = Press::new(Writer::Windows(Edition::Later), Printing { name: b"a", sender: b"b", colors: Colors::Black }, Vec::new(), std::iter::empty());
    let mut place = |height| {
        let mut found = (0, 0);
        press.illustration(Area { x: 20, y: 40, width: 572, height }, &mut |imager| found = imager.point([0.0; 2], [202.5, 640.5]));
        found
    };
    assert_eq!([721, 720].map(&mut place), [(222, 120), (222, 120)]);
}

/// The end of a line that makes a color.
const TONE: &str = " 0 3 ";
const PINK: &str = "8000 1500 0 3 ";
const GRAY: &str = "5000 0 0 3 ";
const MARKED: [u16; 4] = [0, 0, 0, 0x8002];

fn colored(document: &[u8], ends: &[&str]) -> Vec<String> {
    // The lines before the first page's are the same in every document.
    let lines = lines_in(Colors::All, document, &[&[PAGE], ends].concat());
    lines.into_iter().skip_while(|line| *line != PAGE).skip(1).collect()
}

#[test]
fn text_says_its_color_where_it_changes() {
    let text = made::styled(&[(1, "|ab"), (2, "cd"), (1, "e")], 0, [0, 0, 1, 0]);
    assert_eq!(colored(&text, &[TONE, "SETGRAY", "SHOW"]), ["\"ab\" SHOW", PINK, "\"cd\" SHOW", "1 SETGRAY", "\"e\" SHOW"]);
    assert!(lines(&text, &[TONE, "DO"]).is_empty());
}

#[test]
fn raised_text_says_its_color_after_it_leaves_its_line() {
    const SUPER: u16 = 4;
    let text = made::styled(&[(1, "|a"), (2, "b")], 0, [SUPER, 0, 1, 0]);
    assert_eq!(colored(&text, &[TONE, "SETYREL", "SHOW"]), ["\"a\" SHOW", "-70 SETYREL", PINK, "\"b\" SHOW", "70 SETYREL"]);
}

#[test]
fn highlighted_text_lies_on_a_line_as_high_as_its_own() {
    let text = made::styled(&[(2, "|ab"), (1, "c"), (2, "d")], 0, MARKED);
    // The color is made once, and taken from where it was kept after that.
    assert_eq!(colored(&text, &[TONE, "SHOW", "MASKUNDERLINE", "DOSAVEALL"]), [
        PINK, "\"ab\" SHOW", "-105 423 MASKUNDERLINE", "DOSAVEALL", "\"ab\" SHOW", "\"c\" SHOW",
        "\"d\" SHOW", "-105 423 MASKUNDERLINE", "DOSAVEALL", "\"d\" SHOW",
    ]);
    assert!(lines(&text, &["MASKUNDERLINE", "DOSAVEALL"]).is_empty());
}

#[test]
fn a_highlighted_tab_is_marked_as_far_as_its_stop() {
    let text = made::styled(&[(2, "|\u{9}g")], made::RIGHT_TAB, MARKED);
    let marked = colored(&text, &["GETCP", TONE, "SETXY", "MASKUNDERLINE", "SHOW"]);
    let place = &marked[3];
    assert_eq!([&marked[1], &marked[2], &marked[4]], ["GETCP", PINK, "-105 423 MASKUNDERLINE"]);
    assert_eq!([&marked[5], &marked[6]], ["SETXY", place]);
}

#[test]
fn a_mark_has_its_color_where_colors_are_printed() {
    const SQUARE: u16 = 1;
    assert_eq!(colored(&made::drawing(&[(MARK, vec![8, 10, 1, 1, 6, SQUARE, 2])]), &[PINK, "MASKRECTANGLE"])[1..], [PINK, "740 846 -176 -176 MASKRECTANGLE"]);
}

#[test]
fn a_pattern_on_a_ground_is_one_pattern_of_two_colors() {
    const RECTANGLE: u16 = 40;
    let drawing = made::drawing(&[(RECTANGLE, vec![2, 2, 20, 20, 2, 0x1000, 0x4080, 1, 3, 2])]);
    let made = |colors| lines_in(colors, &drawing, &["MAKESAMPLEDCOLOR", "MAKESAMPLEDBLACK"]);
    assert_eq!([made(Colors::All), made(Colors::Black)], [vec!["MAKESAMPLEDCOLOR"], vec!["1 MAKESAMPLEDBLACK"]]);
    assert_eq!(colored(&drawing, &[PINK, GRAY])[..2], [PINK, GRAY]);
}

#[test]
fn a_drawing_sets_a_color_once_and_even_before_a_text_that_waits() {
    let point = |x| made::Form::Point { dark: made::GRAY, at: [x, 30.0], width: 5.0 };
    let forms = [made::Form::Text([30.0, 40.0, 70.0, 20.0]), point(10.0), point(80.0)];
    let drawing = made::illustration(4, &forms, made::Grid::None);
    const BLACK: &str = "0 0 0 3 ";
    assert_eq!(colored(&drawing, &[TONE, "1 SETGRAY", "SHOW"]), [BLACK, GRAY, "1 SETGRAY", "\"ab\" SHOW", GRAY]);
}

/// What is said of a canvas's place and size, without its dots.
fn placed(width: u16, height: u16) -> Vec<String> {
    let master = Canvas::open(&made::canvas(width, height, |x, y| (x, y) == (0, 0))).unwrap().interpress(Printing { name: b"a", sender: b"b", colors: Colors::All });
    let lines = said(&master);
    let from = lines.iter().position(|line| line == "254/3000000 254/720000 ").unwrap();
    lines[from + 1..].iter().filter(|line| !line.is_empty() && !line.contains('[')).cloned().collect()
}

#[test]
fn a_tall_canvas_prints_upright_and_a_wide_one_on_its_side() {
    assert_eq!(placed(20, 40), ["20 64 1 1 1 1 ", "MASKPIXEL"]);
    assert_eq!(placed(40, 20), ["0 0 TRANSLATE", "20 64 1 1 1 180 ", "20 40 TRANSLATE", "MASKPIXEL"]);
}

#[test]
fn a_canvas_of_more_dots_than_one_picture_takes_prints_in_parts_side_by_side() {
    assert_eq!(placed(136, 4064), ["128 4064 1 1 1 1 ", "MASKPIXEL", "128 0 TRANSLATE", "8 4064 1 1 1 1 ", "MASKPIXEL"]);
    assert_eq!(placed(4064, 136), ["8 0 TRANSLATE", "128 4064 1 1 1 180 ", "128 4064 TRANSLATE", "MASKPIXEL", "-8 0 TRANSLATE", "8 4064 1 1 1 180 ", "8 4064 TRANSLATE", "MASKPIXEL"]);
}

#[test]
fn the_first_dot_of_a_canvas_is_at_its_top_left_on_paper_and_at_the_bottom_left_on_its_side() {
    let dots = |width, height| {
        let master = Canvas::open(&made::canvas(width, height, |x, y| (x, y) == (0, 0))).unwrap().interpress(Printing { name: b"a", sender: b"b", colors: Colors::Black });
        said(&master).into_iter().find(|line| line.ends_with("MAKEPIXELARRAY")).unwrap()
    };
    // Each line of the paper's goes up from its lower edge, or down from the upper.
    assert_eq!(dots(2, 8), "[00, 01, 00, 20, 01, 00, 00, 00, 00, 00, 00, 00] MAKEPIXELARRAY");
    assert_eq!(dots(8, 2), "[00, 01, 00, 20, 00, 00, 00, 00, 01, 00, 00, 00] MAKEPIXELARRAY");
}

fn printed_canvas(width: u16, height: u16, printing: Colors, number: impl Fn(u16, u16) -> u8) -> Vec<String> {
    const COLORS: [[i16; 3]; 4] = [[10_000, 0, 0], [9300, 20, 4900], [968, -549, -1568], [9310, 0, 4950]];
    let canvas = Canvas::open(&made::color_canvas(width, height, &COLORS, made::Dots::Bits(2), number)).unwrap();
    let lines = said(&canvas.interpress(Printing { name: b"a", sender: b"b", colors: printing }));
    let from = lines.iter().position(|line| line == "254/720000 254/720000 ").unwrap();
    lines[from + 1..].iter().filter(|line| !line.is_empty()).cloned().collect()
}

#[test]
fn a_canvas_prints_the_colors_it_shows_numbered_as_they_come() {
    // Two of its colors are shown as the same yellow, and one is not used.
    let printed = printed_canvas(2, 3, Colors::All, |x, y| [1, 3, 0, 1, 3, 0][usize::from(y * 2 + x)]);
    let dots = "[00, 01, 00, 02, 00, 00, 00, 00, 80, 00, 00, 00, 40, 00, 00, 00] MAKEPIXELARRAY";
    let yellow = "9370 0 5000 3 ";
    let made = [yellow, "0 FGET", "DO", "10000 0 0 3 ", "0 FGET", "DO", "2 ", "\"Xerox\" \"Map\" 2 ", "DO", "1 FSET"];
    let drawn = ["3 2 1 1 0 -90 ", "0 3 TRANSLATE", dots, "4 ", "1 FGET", "MAKESAMPLEDCOLOR", "13 ISET", "0 0 2 3 MASKRECTANGLE"];
    assert_eq!(printed, [&made[..], &drawn].concat());
}

#[test]
fn a_page_as_wide_as_it_is_high_lies_on_its_side_too() {
    // One of 120 points by 80.
    let on_its_side = |height| {
        let document = opened(&changed(made::document("a", 1, 1), &[0, 0, 0, 120, 0, 80], 5, height));
        let master = document.interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
        master.windows(2).any(|bytes| bytes == [0xA0, op::ROTATE as u8])
    };
    assert_eq!([80, 120, 121].map(on_its_side), [true, true, false]);
}

#[test]
fn a_wide_canvas_in_color_lies_on_its_side() {
    let printed = printed_canvas(3, 2, Colors::All, |_, _| 0);
    assert!(printed.contains(&"2 3 1 0 0 1 ".to_string()) && printed.contains(&"0 0 2 3 MASKRECTANGLE".to_string()), "{printed:?}");
}

#[test]
fn a_dark_color_prints_as_few_white_dots_without_colors() {
    let printed = printed_canvas(8, 9, Colors::Black, |_, _| 2);
    let dots = printed.iter().find(|line| line.ends_with("MAKEPIXELARRAY")).unwrap();
    let columns: Vec<u16> = dots[1..].split(']').next().unwrap().split(", ").skip(4).map(|byte| u16::from_str_radix(byte, 16).unwrap()).collect();
    // As GVWin prints it: columns, each from the bottom up.
    let expected = [[0xFF, 0x80], [0xFF, 0x80], [0xFF, 0x80], [0xFF, 0x80], [0xDF, 0x80], [0xEF, 0x80], [0xF7, 0x80], [0xFF, 0x80]];
    assert_eq!(columns.chunks(4).map(|column| [column[0], column[1]]).collect::<Vec<_>>(), expected);
}

/// What GlobalView for X says of a document, after its fonts and paper.
fn x_said(document: &[u8]) -> Vec<String> {
    let master = Document::open(&made::in_bytes(document)).unwrap().interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    let said: Vec<_> = said(&master).into_iter().filter(|line| !line.is_empty()).collect();
    assert_eq!(said[..7], ["\"Xerox\" \"XC1-1-1\" \"Modern\" 3 ", "352 -352 ", "0 FSET", "1/100000 ", "90 ", "1 -1 ", said[6].as_str()]);
    said[6..].to_vec()
}

/// The same of a drawing, after its white ground.
fn x_drawn(form: made::Form) -> Vec<String> {
    let mut said = x_said(&made::illustration(4, &[form], made::Grid::None));
    let ground = said.iter().rposition(|line| line == "353 388 3528 2081 MASKRECTANGLE").unwrap();
    assert_eq!(said.pop().unwrap(), "0 5 ISET");
    said.split_off(ground + 1)
}

#[test]
fn on_globalview_for_x_a_font_is_set_where_its_text_begins() {
    assert_eq!(x_said(&made::document("|ab", made::LEFT, 1)), ["352 670 SETXY", "0 SETFONT", "\"ab\" SHOW"]);
}

#[test]
fn on_globalview_for_x_the_lines_under_text_are_drawn_twice_where_more_follows() {
    let said = x_said(&made::styled(&[(1, "|ab "), (2, "cd"), (1, "e")], 0, [0, 1 << 14, 0, 0]));
    assert_eq!(said[3..], ["STARTUNDERLINE", "\"cd\" SHOW", "-80 30 MASKUNDERLINE", "-130 30 MASKUNDERLINE", "-80 30 MASKUNDERLINE", "-130 30 MASKUNDERLINE", "\"e\" SHOW"]);
}

#[test]
fn on_globalview_for_x_an_area_is_cut_at_the_corners_of_its_frame() {
    let area = x_drawn(made::Form::Area { dark: made::GRAY, corners: [10.0, 40.0, 30.0, 42.0, 120.0, 20.0] });
    let [from, .., fill] = &area[area.len() - 8..] else { panic!("{area:?}") };
    assert_eq!([from, fill], ["6352/9 9521/9 MOVETO", "MASKFILL"]);
    assert_eq!(area[area.len() - 7..area.len() - 2], ["4234/3 2962/3 LINETO", "3881 54095/34 LINETO", "3881 82529/45 LINETO", "34927/9 1834 LINETO", "6352/9 9521/9 LINETO"]);
}

#[test]
fn on_globalview_for_x_a_curve_is_printed_as_lines_to_whole_micas() {
    let half = x_drawn(made::Form::Half { corners: [20.0, 50.0, 60.0, 50.0, 60.0, 10.0], from: [40.0, 10.0], to: [60.0, 30.0], turned: false, line: 3.0 });
    let from = half.iter().rposition(|line| line == "15877/9 19046/9 MOVETO").unwrap();
    assert_eq!(half[from + 1..from + 4], ["1694 2113 LINETO", "1626 2103 LINETO", "1559 2086 LINETO"]);
    assert_eq!(half[half.len() - 2..], ["15877/9 19046/9 LINETO", "MASKSTROKE"]);
}

#[test]
fn on_globalview_for_x_a_line_stops_at_its_frame_and_each_dash_is_one() {
    let line = |ends, dash| x_drawn(made::Form::Line { ends, width: 2.0, tip: 0, dash });
    assert_eq!(line([10.0, 10.0, 130.0, 40.0], 0.0), ["635/9 15 ISET", "1 SETGRAY", "0 16 ISET", "6352/9 19046/9 3881 15869/12 MASKVECTOR"]);
    let dashes = ["1341/2 19046/9 MOVETO", "2865/2 19046/9 LINETO", "MASKSTROKE", "4389/2 19046/9 MOVETO", "5913/2 19046/9 LINETO", "MASKSTROKE"];
    assert_eq!(line([10.0, 10.0, 90.0, 10.0], 30.0)[3..], dashes);
}

#[test]
fn on_globalview_for_x_a_side_outside_of_the_frame_is_printed_without_a_width() {
    let outline = |right: f32, left: f32| x_drawn(made::Form::Outline { corners: [left, 10.0, right, 10.0, right, 40.0], width: 2.0 });
    let sides = outline(110.0, 10.0);
    assert_eq!(sides[sides.len() - 2..], ["1341/2 18407/18 635/9 10160/9 MASKRECTANGLE", "3881 18407/18 0 10160/9 MASKRECTANGLE"]);
    // One that is not seen at all is left out.
    assert_eq!(outline(130.0, 110.0), [""; 0]);
}

#[test]
fn on_globalview_for_x_a_text_outside_of_its_drawings_frame_is_left_out() {
    let text = |left: f32| x_drawn(made::Form::Text([left, 40.0, left + 40.0, 20.0]));
    assert_eq!(text(30.0), ["1 SETGRAY", "1552 1516 SETXY", "0 SETFONT", "\"ab\" SHOW"]);
    assert_eq!(text(130.0), [""; 0]);
}

#[test]
fn on_globalview_for_x_an_accent_stands_apart_between_two_moves() {
    assert_eq!(moves(&made::in_bytes(&made::styled(&[(1, "|a^bc")], made::LEFT, [0; 4]))), ["\"a\" SHOW", "0 SETXREL", "\"b\" SHOW", "-353 SETXREL", "\"\u{fffd}\" SHOW", "0 SETXREL", "\"c\" SHOW"]);
}

/// A press of GlobalView for X with these fonts, by their size and family,
/// each with the language of its text.
fn x_press(fonts: impl Iterator<Item = (u16, u16, u16)>) -> Press {
    let fonts = fonts.map(|(look, family, spoken)| (Face::read(&[look, family, 0x4000, 0]).unwrap(), spoken));
    Press::new(Writer::X(Flat::default()), Printing { name: b"a", sender: b"b", colors: Colors::Black }, Vec::new(), fonts)
}

#[test]
fn on_globalview_for_x_a_font_of_classic_is_made_for_each_language() {
    const CLASSIC: u16 = 0x2000;
    const MODERN: u16 = 0x4002;
    let made = |family| said(&x_press([0, 10].map(|spoken| (0x0A40, family, spoken)).into_iter()).finish()).iter().filter(|line| line.ends_with(" FSET")).count();
    assert_eq!([CLASSIC, MODERN].map(made), [2, 1]);
}

#[test]
fn on_globalview_for_x_the_font_not_used_the_longest_makes_way_for_the_fifty_first() {
    let font = |n: u16| (Face::read(&[(1 + n) << 8 | 0x40, 0x4000, 0x4000, 0]).unwrap(), 0);
    let mut press = x_press(std::iter::empty());
    (0..49).for_each(|n| assert_eq!(press.font(font(n)), usize::from(n)));
    let numbers = [60, 0, 61, 60].map(|n| {
        press.set_font(font(n));
        press.font(font(n))
    });
    // The first takes the last room, the next is there, and 61 goes where the
    // second was.
    assert_eq!(numbers, [49, 0, 1, 49]);
}

#[test]
fn on_globalview_for_x_a_line_across_a_corner_of_the_window_is_cut_twice() {
    let window = [[0.0; 2], [10.0; 2]];
    assert_eq!(flat::vector([[-5.0, 5.0], [15.0, 5.0]], window), Some([[0.0, 5.0], [10.0, 5.0]]));
    assert_eq!(flat::vector([[2.0, 3.0], [4.0, 5.0]], window), Some([[2.0, 3.0], [4.0, 5.0]]));
    assert_eq!(flat::vector([[-5.0, 20.0], [-5.0, 30.0]], window), None);
}

#[test]
fn a_square_root_of_globalview_for_x_is_off_in_its_last_places() {
    let off = |x: f32| (nib::root(x) - x.sqrt()).abs() / x.sqrt();
    let worst = (1..5000).map(|n| off(n as f32 * 0.37)).fold(0.0, f32::max);
    assert!((1e-7..1e-5).contains(&worst), "{worst}");
    assert_eq!([0.0, -1.0, f32::MAX].map(nib::root).map(f32::is_finite), [true; 3]);
}

#[test]
fn viewpoint_writes_an_older_kind_of_master() {
    let master = Document::open(&made::older("|ab")).unwrap().interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    assert!(master.starts_with(b"Interpress/Xerox/2.2 "));
    assert_eq!(said(&master)[2], "\"XEROX\" \"XC1-1-1\" \"Modern\" 3 ");
}

#[test]
fn viewpoint_drops_two_spaces_at_the_end_of_a_block_and_no_more() {
    assert_eq!(["|ab ", "|ab  ", "|ab   "].map(|text| lines(&made::older(text), &["SHOW"])), [["\"ab\" SHOW"], ["\"ab\" SHOW"], ["\"ab \" SHOW"]]);
}

/// What a document has on paper besides its text.
fn figures(document: &[u8]) -> Vec<String> {
    lines(document, &["MASKRECTANGLE", "MOVETO", "LINETO"])
}

#[test]
fn viewpoint_makes_a_frame_white_before_its_border_and_counts_from_its_corner() {
    let printed = figures(&made::older_fitted("|ab", true));
    assert_eq!(printed[..3], ["1128 1057 -776 -705 MASKRECTANGLE", "352 387 MOVETO", "1127 387 LINETO"]);
}

#[test]
fn a_frame_that_viewpoint_measures_again_stays_in_the_middle_of_its_column() {
    // Of 108 points it keeps 22, 43 from either side.
    assert_eq!(figures(&made::older_in_the_middle("|ab"))[0], "2645 1057 -776 -705 MASKRECTANGLE");
}

#[test]
fn the_lines_of_a_table_leave_viewpoints_frame_by_half_of_their_width() {
    let printed = figures(&made::older_table("|ab"));
    assert_eq!(printed[1..3], ["335 352 MOVETO", "3191 352 LINETO"]);
}

#[test]
fn a_last_space_takes_the_word_before_it_along_in_viewpoint_if_that_ends_with_its_line() {
    // The line has 3528 micas.
    let shown = |mica| {
        let mut resources = Resources::default();
        resources.fonts.add(&made::letters(1, 25, mica)).unwrap();
        let master = opened(&made::older("|a bc ")).interpress(&resources, Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
        said(&master).into_iter().filter(|line| line.ends_with("SHOW")).collect::<Vec<_>>()
    };
    assert_eq!(shown(882), ["\"a\" SHOW", "\"bc\" SHOW"]);
    assert_eq!(shown(881), ["\"a bc\" SHOW"]);
}

/// What GlobalView for X says in color of a drawing with these shapes, after
/// its white ground.
fn x_painted(forms: &[made::Form]) -> Vec<String> {
    let drawing = made::in_bytes(&made::illustration(4, forms, made::Grid::None));
    let master = Document::open(&drawing).unwrap().interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::All }).unwrap();
    let mut said: Vec<_> = said(&master).into_iter().filter(|line| !line.is_empty()).collect();
    let ground = said.iter().rposition(|line| line == "353 388 3528 2081 MASKRECTANGLE").unwrap();
    // The frame cuts the drawing in the master, and white is a color as well.
    assert_eq!(said[ground - 7..ground], ["353 388 3528 2081 ", "10000 0 0 3 ", "1 FGET", "DO", "2 FSET", "2 FGET", "13 ISET"]);
    said.split_off(ground + 1)
}

const X_BLACK: [&str; 6] = ["0 0 0 3 ", "1 FGET", "DO", "3 FSET", "3 FGET", "13 ISET"];

fn half(line: f32) -> made::Form {
    made::Form::Half { corners: [20.0, 50.0, 60.0, 50.0, 60.0, 10.0], from: [40.0, 10.0], to: [60.0, 30.0], turned: false, line }
}

#[test]
fn on_globalview_for_x_the_kind_of_colors_is_kept_behind_the_fonts() {
    let master = Document::open(&made::in_bytes(&made::document("|ab", made::LEFT, 1))).unwrap().interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::All }).unwrap();
    let kept: Vec<_> = said(&master).into_iter().filter(|line| line.ends_with("FSET") || line.contains("YESLinear")).collect();
    assert_eq!(kept, ["0 FSET", "\"Xerox\" \"YESLinear\" 2 ", "1 FSET"]);
}

#[test]
fn on_globalview_for_x_a_drawing_makes_each_color_once() {
    let line = |down| made::Form::Line { ends: [10.0, down, 90.0, down], width: 2.0, tip: 0, dash: 0.0 };
    let printed = x_painted(&[line(10.0), line(20.0)]);
    assert_eq!(printed[1..7], X_BLACK);
    assert_eq!(printed.iter().filter(|line| *line == X_BLACK[0]).count(), 1);
    assert_eq!(printed.iter().filter(|line| line.ends_with("MASKVECTOR")).count(), 2);
}

#[test]
fn on_globalview_for_x_a_drawing_in_color_keeps_its_curves_and_its_far_ends() {
    let printed = x_painted(&[half(3.0)]);
    let from = printed.iter().rposition(|line| line == "2 23 ISET").unwrap();
    assert_eq!(printed[from + 1..], [
        "15877/9 19046/9 MOVETO", "9527/9 19046/9 9527/9 4232/3 2279/5502 CONICTO", "9527/9 6346/9 15877/9 6346/9 2279/5502 CONICTO",
        "7409/3 6346/9 7409/3 4232/3 2279/5502 CONICTO", "15877/9 19046/9 LINETO", "MASKSTROKE", "0 5 ISET",
    ]);
    let line = x_painted(&[made::Form::Line { ends: [10.0, 10.0, 130.0, 40.0], width: 2.0, tip: 0, dash: 0.0 }]);
    assert_eq!(line[line.len() - 2], "6352/9 19046/9 44452/9 9521/9 MASKVECTOR");
}

#[test]
fn on_globalview_for_x_dashes_in_color_are_one_stroke_and_longer_by_a_hundredth() {
    let printed = x_painted(&[made::Form::Line { ends: [10.0, 10.0, 90.0, 10.0], width: 2.0, tip: 0, dash: 30.0 }]);
    assert_eq!(printed[printed.len() - 5..printed.len() - 1], ["1341/2 19046/9 MOVETO", "64139/18 ", "25400/33 25400/33 2 ", "0 0 MASKDASHEDSTROKE"]);
}

#[test]
fn on_globalview_for_x_the_kind_of_colors_is_made_again_when_it_made_way() {
    let mut press = Press::new(Writer::X(Flat::default()), Printing { name: b"a", sender: b"b", colors: Colors::All }, Vec::new(), std::iter::empty());
    // There is room for fifty things.
    (0..50).for_each(|n| _ = press.font((Face::read(&[(1 + n) << 8 | 0x40, 0x4000, 0x4000, 0]).unwrap(), 0)));
    press.shaded(Shade::WHITE);
    assert_eq!(said(&press.finish()).iter().filter(|line| line.contains("YESLinear")).count(), 2);
}

#[test]
fn viewpoint_makes_the_place_of_a_picture_white_and_says_its_colors_as_numbers() {
    let master = opened(&made::older_picture(1 << 12)).interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black }).unwrap();
    let said = said(&master);
    let white = said.iter().position(|line| line == "0 SETGRAY").unwrap();
    assert_eq!(said[white + 1..white + 3], ["1058 776 -706 -424 MASKRECTANGLE", "1 SETGRAY"]);
    // It counts pictures in points of its own, and not in micas.
    assert!(said.contains(&"25400000/144000 25400000/144000 ".to_owned()));
}

/// What ViewPoint prints of a drawing of one shape, after its ground: every
/// area by its corners, and every line.
fn older_drawn(form: made::Form) -> Vec<String> {
    let said = lines(&made::older_drawing(&[form], made::Grid::None), &["MOVETO", "LINETO", "MASKSTROKE", "MASKFILL", "MASKRECTANGLE", "MAKESAMPLEDBLACK", " SETGRAY"]);
    let mut pieces = vec![String::new()];
    for line in &said[4..said.len() - 1] {
        let piece = pieces.last_mut().unwrap();
        match line.strip_suffix("MOVETO").or_else(|| line.strip_suffix("LINETO")) {
            Some(place) => piece.push_str(&format!("{}, ", place.trim_end())),
            None => {
                piece.push_str(line);
                pieces.push(String::new());
            }
        }
    }
    pieces.pop();
    pieces
}

/// A triangle whose corners are upright and aslant.
const TRIANGLE: [f32; 6] = [10.0, 40.0, 30.0, 45.0, 30.0, 20.0];

#[test]
fn viewpoint_prints_a_line_around_a_shape_from_its_top_and_fills_each_notch() {
    let printed = older_drawn(made::Form::Outline { corners: TRIANGLE, width: 1.0 });
    // Each side is 8 micas longer at both ends.
    assert_eq!(printed[..2], ["1428 1763, 1428 1776, 1415 1780, 1411 1763, 1428 1763, MASKFILL", "1411 873, 1411 1771, MASKSTROKE"]);
    assert_eq!(printed.len(), 8);
}

#[test]
fn viewpoint_prints_a_line_wider_than_512_micas_as_areas() {
    let count = |width, end| older_drawn(made::Form::Outline { corners: TRIANGLE, width }).iter().filter(|piece| piece.ends_with(end)).count();
    assert_eq!([14.0, 15.0].map(|width| [count(width, "MASKSTROKE"), count(width, "MASKFILL")]), [[4, 4], [0, 8]]);
}

#[test]
fn viewpoint_cuts_a_shape_at_its_frame_and_leaves_one_without_a_size_outside() {
    let area = |x: f32| older_drawn(made::Form::Area { dark: made::GRAY, corners: [x, 40.0, x + 20.0, 45.0, x + 20.0, 20.0] });
    assert_eq!(area(10.0), ["1411 881, 1411 1763, 705 1939, 705 1057, 1411 881, MASKFILL"]);
    assert_eq!(area(210.0), ["3881 881, 3881 1763, 3881 1939, 3881 1057, 3881 881, MASKFILL"]);
}

#[test]
fn viewpoint_makes_a_line_that_leaves_its_frame_an_area_with_longer_ends() {
    let line = |right| older_drawn(made::Form::Line { ends: [10.0, 10.0, right, 20.0], width: 2.0, tip: 0, dash: 0.0 });
    assert_eq!(line(60.0).len(), 1);
    assert!(line(60.0)[0].ends_with("MASKSTROKE"));
    assert_eq!(line(200.0)[0], "3881 1725, 3881 1796, 3881 1984, 664 2153, 660 2083, 3881 1913, 3881 1725, MASKFILL");
}

#[test]
fn viewpoint_prints_a_point_with_a_hole_as_a_white_shape_on_a_black_one() {
    const HOLLOW_DIAMOND: u16 = 9;
    let printed = older_drawn(made::Form::Point { dark: HOLLOW_DIAMOND, at: [50.0, 30.0], width: 20.0 });
    let diamond = "2116 1004, 2523 1410, 2116 1817, 1710 1410, 2116 1004, MASKFILL";
    assert_eq!(printed, [diamond, "0 MAKESAMPLEDBLACK", "2116 1169, 2358 1410, 2116 1651, 1875 1410, 2116 1169, MASKFILL"]);
}

#[test]
fn viewpoint_prints_every_dash_of_an_arc_apart_and_its_square_ends_go_on_around() {
    let printed = older_drawn(made::Form::Arc { corners: [10.0, 40.0, 50.0, 40.0, 50.0, 0.0], from: [10.0, 20.0], to: [30.0, 40.0], dash: 14.0 });
    let strokes: Vec<_> = printed.iter().filter(|piece| piece.ends_with("MASKSTROKE")).collect();
    // It begins at 705 1763, half of a point and 8 micas further on.
    assert_eq!((strokes[0].as_str(), strokes.len()), ("706 1789, 705 1755, MASKSTROKE", 8));
}

#[test]
fn an_equation_of_star_is_printed_further_from_its_frames_corner_than_it_is_shown() {
    let document = made::older_equation();
    let [star, viewpoint] = [&star::of_star(&document), &document].map(|document| lines(document, &["SETXY"]));
    // By four points, less the half that ViewPoint's stand in the middle of theirs.
    assert_eq!((&star[..1], &viewpoint[..1]), (&["1552 1023 SETXY".to_string()][..], &["1428 899 SETXY".to_string()][..]));
}

#[test]
fn only_the_sides_of_a_table_of_star_go_around_its_corners() {
    let printed = lines(&star::table(b"\x1Dab"), &["MOVETO", "LINETO", "MASKRECTANGLE"]);
    // The upper line's half beyond the sheet, the lower one, and both sides.
    assert_eq!(printed[1..6], ["0 0 2822 18 MASKRECTANGLE", "0 846 MOVETO", "2822 846 LINETO", "2805 0 35 863 MASKRECTANGLE", "0 0 18 863 MASKRECTANGLE"]);
}

/// The lines of the master of a stack's first card that end with one of these.
fn carded(stack: Stack, ends: &[&str]) -> Vec<String> {
    let (kind, bytes) = stack.stored();
    let master = Cards::read(kind, &bytes).unwrap().interpress(&ScreenFonts::default(), 0..1).unwrap();
    said(&master).into_iter().filter(|line| ends.iter().any(|end| line.ends_with(end))).collect()
}

#[test]
fn a_picture_on_a_card_is_printed_whole_a_column_at_a_time_from_below() {
    let mut stack = Stack::new();
    let content = Content::Raster { rows: vec!["10", "01", "11"], colors: Vec::new() };
    stack.card(stack::FIRST, stack::SPATIAL, "", &[Frame { area: [0, 0, 2, 2], border: 0, content }]);
    assert_eq!(carded(stack, &["MAKEPIXELARRAY"]), ["[00, 01, 00, 20, a0, 00, 00, 00, c0, 00, 00, 00] MAKEPIXELARRAY"]);
}

#[test]
fn the_lines_beside_another_in_a_browser_are_printed_without_arrowheads_too() {
    const SHOWN: u16 = 0x4000;
    const BARE: u16 = 2 << 12;
    let mut stack = Stack::new();
    stack.card(stack::FIRST, stack::BROWSER, "", &[]);
    let edge = |beside| [SHOWN | beside, 0, 0, 72, 0, 1, 0, 0, 0, 0, 0, 0];
    let edges = [vec![0, 0, 0, 2], edge(0).to_vec(), edge(1).to_vec()].concat();
    stack.own(stack::FIRST, &[(0, edges), (4, vec![0, 0, BARE, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0])]);
    assert_eq!(carded(stack, &["LINETO"]), ["2540 141 LINETO", "1270 494 LINETO", "2540 141 LINETO"]);
}

#[test]
fn a_curve_on_a_card_leaves_its_frame_as_it_is() {
    let mut stack = Stack::new();
    // From 0,0 to 20,0, drawn toward 10,10, three pixels wide.
    let curve = vec![0, 0, 0x8000, 0, 20, 0, 0x8000, 0, 10, 10, 1, 0, 3, 1 << 8, 0, 0, 0];
    stack.card(stack::FIRST, stack::SPATIAL, "", &[Frame { area: [0, 0, 30, 30], border: 1, content: Content::Graphics(vec![(3, curve)]) }]);
    // The curve is drawn large and made smaller.
    assert_eq!(carded(stack, &["15 ISET"]), ["35 15 ISET", "35 15 ISET", "35 15 ISET", "35 15 ISET", "801 15 ISET"]);
}

#[test]
fn a_books_master_is_that_of_each_document_in_turn_without_what_it_says_of_itself() {
    let printing = Printing { name: b"One", sender: b"Tom", colors: Colors::Black };
    let canvas = Canvas::open(&made::canvas(3, 2, |x, y| (x, y) == (0, 0))).unwrap().interpress(printing);
    let document = Document::open(&made::older("|ab")).unwrap().interpress(&Resources::default(), printing).unwrap();
    let operator = |number: u16| (0xA000 | number).to_be_bytes();
    let block = |master: &[u8]| master[master.windows(2).position(|w| w == operator(op::BEGIN)).unwrap()..].to_vec();
    let book = bound(&[canvas.clone(), document.clone()]).unwrap();
    let shared = [op::BEGIN, op::LBRACE, op::RBRACE].map(operator).concat();
    assert_eq!(book, [b"Interpress/Xerox/3.0 ".to_vec(), shared, block(&canvas), block(&document), operator(op::END).to_vec()].concat());
    for len in 0..canvas.len() {
        assert_eq!(bound(&[document.clone(), canvas[..len].to_vec()]), None);
    }
}

#[test]
fn each_line_of_a_buttons_double_border_is_as_wide_as_all_of_it() {
    const DOUBLE: u16 = 4 << 12;
    let button = (29, vec![8, 8, 40, 40, 0, 0, 0, 0, 0, 0, 3, DOUBLE, 1, 0, 0x8000, 8, 0, 0, 0, 0, 0, 1]);
    assert_eq!(lines(&made::drawing(&[button]), &["15 ISET"]), vec!["105 15 ISET"; 8]);
}

#[test]
fn a_frame_beside_the_one_it_is_in_prints_its_border_without_setting_black() {
    const SOLID: u16 = 1 << 12;
    let frame = |x| made::drawing(&[(35, vec![x, 8, 40, 40, 0, 0, 0, 0, 0, 0, 2, SOLID, 1, 0, 0x8000, 8, 0, 0])]);
    let printed = |x| lines(&frame(x), &["SETGRAY", "15 ISET"]);
    const WHITENED: [&str; 2] = ["0 SETGRAY", "1 SETGRAY"];
    assert_eq!(printed(99), [&WHITENED[..], &WHITENED, &["1 SETGRAY", "70 15 ISET"]].concat());
    assert_eq!(printed(100), [&WHITENED[..], &["70 15 ISET"]].concat());
    assert_eq!(printed(102), WHITENED);
}

#[test]
fn a_tables_own_border_has_more_room_in_a_frame_with_a_wider_one() {
    const TWO_POINTS: u16 = 1 << 13;
    let above = |thickness| lines(&made::bordered_within_a_line(TWO_POINTS, thickness), &["MOVETO", "LINETO"])[2..4].to_vec();
    assert_eq!([1, 3, 4].map(above), [["529 352 MOVETO", "3351 352 LINETO"], ["529 352 MOVETO", "3386 352 LINETO"], ["494 352 MOVETO", "3386 352 LINETO"]]);
}

#[test]
fn in_plain_text_a_letter_with_accents_is_a_string_and_goes_back_for_each() {
    let mut fonts = crate::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    // The middle of an acute goes over a quarter of the letter's width.
    fonts.accents = tables(&[0xC1, 0, 0, 0, 0, 0xC2, 512, 0, 0, 0], &[0x77, 0x0101, 256, 102]);
    let shown = |text: &[u16]| {
        let mut plain = Plain::new(Letters::new(&fonts), (100, 1));
        plain.show(text);
        let lines = said(&plain.finish()).join(" ").replace('"', "'").replace('\u{FFFD}', "_");
        lines.split_once("FSET  ").unwrap().1.replace("SETXYREL", "GO").replace(" SHOW", "").trim_end().to_string()
    };
    assert_eq!(shown(&[0x78, 0xC2, 0x77, 0x78]), "'x' 'w' -375 30 GO '_' 75 -30 GO 'x'");
    // An accent before a space stands alone, and what is between two is said
    // even if it is nothing.
    assert_eq!(shown(&[0xC2, 0x20, 0xC2, 0x77]), "'' '_' '' 'w' -375 30 GO '_' 75 -30 GO ''");
    // What follows a letter that has its accent in it begins in its set.
    assert_eq!(shown(&[0xC2, 0x65, 0x78]), "'' '__' '___\\0x'");
}
