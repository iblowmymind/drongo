//! Documents of Star 5, made from those of ViewPoint 1: the same nodes with
//! Star's classes, and a text whose marks have records.
use super::{drawn, inked, made, pictures, sketched, TEN, THIN};
use crate::shape::{End, Line, Point, Shape};
use crate::stroke::{Direction, Pattern, Stroke};
use crate::text::Form;
use crate::{interim, Document, Resources};

fn words(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)).collect()
}

/// Star's class for one of ViewPoint's.
fn class(viewpoint: u16) -> u16 {
    match viewpoint {
        2 => 6,
        3 => 19,
        4 => 23,
        6 => 24,
        7 => 10,
        10 => 41,
        11 => 15,
        13 => 43,
        25 => 48,
        43 => 28,
        53 => 9,
        54 => 20,
        other => panic!("{other} is not made"),
    }
}

/// The page tree, which has its pages in a ring of links, and no table.
fn tree(mut zone: Vec<u16>) -> Vec<u16> {
    let root = usize::from(zone[1]);
    let page = zone[root + 7];
    let mut at = 3;
    while zone[at] != 0 {
        zone[at + 1] = class(zone[at + 1]);
        at += usize::from(zone[at]) / 2;
    }
    zone[usize::from(page) + 13] = zone[root + 8];
    zone[root..root + 9].copy_from_slice(&[8, 0, 0, 0, 0, 0, page, 0, 0]);
    zone
}

/// The text, whose runs Star has two of for every block.
fn text(mut words: Vec<u16>) -> Vec<u16> {
    const LAST: usize = 256 + 255;
    let content: Vec<u8> = words[256..].iter().flat_map(|w| w.to_be_bytes()).collect();
    let (mut bytes, mut runs, mut begin) = (Vec::new(), Vec::new(), 0);
    let first = 256 + usize::from(words[LAST]);
    let mut add = |kind: u16, look: u16, paragraph: u16, run: &[u8]| {
        bytes.extend(run);
        runs.push([kind << 10 | bytes.len() as u16, look, paragraph]);
    };
    for run in words[first..LAST].as_chunks::<3>().0.iter().rev() {
        let end = usize::from(run[0] & 0x3FF);
        match run[0] >> 10 {
            7 => {
                add(7, 0, 1, &[0x11]);
                add(0, 0, 0, &run[1].to_be_bytes());
                add(31, 0, 0, &[0x11]);
            }
            2 => {
                add(8, 0, 1, &[0x11]);
                add(2, 0, 1, &[0x11]);
            }
            kind => add(kind, run[1], run[2], &content[begin..end]),
        }
        begin = end;
    }
    words[1] = 4;
    words[256..].fill(0);
    for (word, b) in words[256..].iter_mut().zip(bytes.chunks(2)) {
        *word = u16::from_be_bytes([b[0], *b.get(1).unwrap_or(&0)]);
    }
    let first = LAST - 3 * runs.len();
    words[LAST] = first as u16 - 256;
    for (n, run) in runs.iter().enumerate() {
        words[LAST - 3 * (n + 1)..][..3].copy_from_slice(run);
    }
    words
}

/// The same document as Star has it.
pub fn of_star(older: &[u8]) -> Vec<u8> {
    let segments = crate::segments(older).unwrap();
    made::stored(&[(0, &tree(words(segments[0].1))[..]), (1, &text(words(segments[1].1))[..])])
}

/// A table with one cell, 80 points wide and 24 high, with a text of Star's:
/// its characters and, after two bytes 255, their looks.
pub fn table(content: &[u8]) -> Vec<u8> {
    const ROOT: u16 = 400;
    let mut zone = vec![0, ROOT, 0xA57E];
    let mut node = |class: u16, data: &[u16]| {
        let at = zone.len() as u16 + 1;
        zone.extend([(data.len() as u16 + 2) * 2, class]);
        zone.extend(data);
        at
    };
    let len = content.len() as u16;
    let string: Vec<u16> = content.chunks(2).map(|b| u16::from_be_bytes([b[0], *b.get(1).unwrap_or(&0)])).collect();
    let string = node(string[0], &string[1..]);
    let column = node(34, &[0, 0, 0, 80, 0, 0, 0, 0, 0, 0, 0xA000]);
    let cell = node(38, &[0, 0, 0, 1, 0, 0, 0, 0, 80, 24, 0, 0, 0, 0, 0, 0, 0xA000, column, 1, string, len, len, 0]);
    let row = node(37, &[0, 0, 0, 24, 80, cell, 0, 0, 0, 0, 0xA000, 0]);
    let rows = node(39, &[0, 0, 0, 80, 24, row, 0, 0, 0, 0, 0, 0]);
    let columns = node(36, &[0, 0, 0, 0, 80, column, 0, 0, 0, 0, 0, 1]);
    let whole = node(34, &[0, rows, 0, 80, 0, columns, 0, 0, 0, 0, 0xA000]);
    let table = node(33, &[0, 0, 0, 80, 24, whole, 0, 0, 0, 0, 0xA000, 0, 0, 0]);
    let frame = node(55, &[0, 0, 0, 0, 0, 80, 24, 0, 0, 0, 0, table, 0, 0, 0, 2, 0x1100]);
    let anchored = node(20, &[0, 0, 0, 0, 0, 0, 100, 60, 0, 0, 0, 0, 0, 0, 0, 0, frame, 0]);
    let inside = node(6, &[0, 0, 0, 100, 60, anchored]);
    let page = node(24, &[0, 0, 0, 120, 80, inside, 0, 0, 0, 0, 0, 0, 7]);
    for (below, above) in [(cell, row), (row, rows), (rows, table), (whole, table), (table, frame), (frame, anchored)] {
        zone[usize::from(below) + 1] = above;
    }
    zone.resize(ROOT.into(), 0);
    zone.extend([8, 0, 0, 0, 0, 0, page, 0, 0]);
    let segments = made::older("|");
    let segments = crate::segments(&segments).unwrap();
    made::stored(&[(0, &zone[..]), (1, &text(words(segments[1].1))[..])])
}

/// A look of a text in the tree.
fn look(kind: u8, rest: &[u8]) -> Vec<u8> {
    [&[0xFF, 0xFF, rest.len() as u8 + 2, kind], rest].concat()
}

/// A font as Star has it, with each character's picture and mica together.
fn of_star_too(font: &[u8]) -> Vec<u8> {
    let mut words = words(font);
    let set = words.windows(3).position(|w| w == [0, 0, 0x200]).unwrap();
    words[set + 2] = 0x100;
    let (pictures, micas) = (set + 12, set + 12 + 256);
    let pairs: Vec<u16> = (0..256).flat_map(|c| [words[pictures + c], words[micas + c]]).collect();
    words[pictures..pictures + 512].copy_from_slice(&pairs);
    words.into_iter().flat_map(u16::to_be_bytes).collect()
}

/// The look of the font 6 pixels wide.
const NARROW: [u8; 8] = {
    let face = made::face(0);
    let [a, b] = face[0].to_be_bytes();
    let [c, d] = face[1].to_be_bytes();
    let [e, f] = face[2].to_be_bytes();
    let [g, h] = face[3].to_be_bytes();
    [a, b, c, d, e, f, g, h]
};

#[test]
fn a_document_of_star_reads_as_one_of_viewpoint() {
    let fonts = [pictures(1, 10, TEN)];
    for older in [made::older("|ab c#|de fghijklm"), made::older_above_a_frame("|ab;cd"), made::older_footnote("|ab")] {
        assert_eq!(drawn(&of_star(&older), &fonts), drawn(&older, &fonts));
    }
}

#[test]
fn a_hyphen_at_the_end_of_a_line_of_star_is_the_same_in_every_font() {
    let fonts = [pictures(1, 10, TEN)];
    let document = made::older("|d/e fghijklm");
    let [here, there] = [of_star(&document), document].map(|document| drawn(&document, &fonts));
    assert_eq!((&here[0], &there[0]), (&vec![10, 20], &vec![10, 19]));
}

#[test]
fn an_equation_of_star_is_shown_as_one_of_viewpoint() {
    let fonts = [pictures(0, 10, 352)];
    let older = made::older_equation();
    assert!(inked(&older).len() > 2);
    assert_eq!(drawn(&of_star(&older), &fonts), drawn(&older, &fonts));
}

#[test]
fn a_font_of_star_has_the_same_pictures() {
    let font = pictures(1, 10, TEN);
    let document = made::older("|ab c|d");
    assert_eq!(drawn(&document, &[of_star_too(&font)]), drawn(&document, &[font]));
}

#[test]
fn a_table_of_star_has_its_text_and_its_looks_in_the_tree() {
    let fonts = [made::system(10), pictures(0, 6, 212)];
    // Where a second letter begins, and a first one that is not at the edge.
    let line = |looks: &[Vec<u8>]| {
        let lines = drawn(&table(&[&looks.concat(), &b"\x1Dab"[..]].concat()), &fonts);
        lines.into_iter().max_by_key(Vec::len).unwrap()
    };
    let at_the_right = [0, 0, 0, 0, 12, 0, 0, 0, 0, made::AT_THE_RIGHT, 0, 0, 0x90];
    assert_eq!(line(&[]), [0, 10, 78]);
    assert_eq!(line(&[look(0xFD, &NARROW)]), [0, 6, 78]);
    assert_eq!(line(&[look(0xFE, &at_the_right)]), [0, 60, 70, 78]);
}

/// The look of a paragraph that stands or is spread like this.
fn paragraph(behavior: u8) -> Vec<u8> {
    look(0xFE, &[0, 0, 0, 0, 12, 0, 0, 0, 0, behavior, 0, 0, 0x90])
}

/// Where the letters of a table's text begin that go on in its `line`th line.
fn letters(content: &[u8], line: usize) -> Vec<i32> {
    let lines = drawn(&table(content), &[made::system(10), pictures(0, 6, 212)]);
    let mut lines: Vec<_> = lines.into_iter().map(|line| line.into_iter().filter(|x| (1..78).contains(x)).collect::<Vec<_>>()).filter(|line| !line.is_empty()).collect();
    lines.dedup();
    lines.swap_remove(line)
}

#[test]
fn a_paragraphs_look_in_the_tree_is_that_of_the_paragraph_right_behind_it() {
    let right = paragraph(made::AT_THE_RIGHT);
    assert_eq!(letters(&[&right[..], b"\x1Dab"].concat(), 0), [60, 70]);
    assert_eq!(letters(&[&right[..], &look(0xFD, &NARROW), b"\x1Dab"].concat(), 0), [68, 74]);
    // Within a paragraph it says nothing.
    assert_eq!(letters(&[b"\x1Da", &right[..], b"b"].concat(), 0), letters(b"\x1Dab", 0));
}

#[test]
fn text_of_star_at_the_right_or_in_the_middle_is_a_pixel_further_right_than_viewpoints() {
    let fonts = [pictures(1, 10, TEN)];
    for older in [made::older_at_the_right("|ab"), made::older_fitted("|ab;cd", true)] {
        let [here, there] = [drawn(&of_star(&older), &fonts), drawn(&older, &fonts)];
        let moved = here.concat().into_iter().zip(there.concat()).filter(|(a, b)| a != b);
        assert!(here.concat().len() == there.concat().len());
        assert_eq!(moved.map(|(a, b)| a - b).max(), Some(1));
    }
}

#[test]
fn a_dotted_line_of_star_is_laid_from_the_corner_of_the_screen() {
    let dots = |form| Stroke { width: 1, pattern: Pattern::Dotted, color: 1 }.line(4, 2, Direction::Across, 5, form).into_iter().map(|dot| dot.x).collect::<Vec<_>>();
    assert_eq!([dots(Form::Short), dots(Form::Star)], [vec![4, 6, 8], vec![5, 7]]);
}

#[test]
fn a_slanted_line_of_star_leans_toward_its_middle_where_viewpoints_leans_down() {
    let line = Shape::Line { from: Point { x: 0, y: 0 }, to: Point { x: 4, y: 4 }, line: THIN, ends: [End::Flush; 2] };
    assert_eq!(sketched(Form::Star, line)[1..5], [".#..........", "..#.........", "...#........", "....#......."]);
    assert_eq!(sketched(Form::Short, line)[1..5], [".##.........", "..##........", "...##.......", "....##......"]);
}

#[test]
fn a_dashed_line_of_star_that_is_too_short_for_a_gap_is_no_longer_than_it_is() {
    let line = Line { pattern: Pattern::Dashed, width: 2, ..THIN };
    let short = Shape::Line { from: Point { x: 0, y: 2 }, to: Point { x: 6, y: 2 }, line, ends: [End::Flush; 2] };
    assert_eq!([Form::Star, Form::Short].map(|form| sketched(form, short)[2].clone()), [".######.....", ".#######...."]);
}

#[test]
fn a_tab_of_star_has_no_line_under_it_on_the_screen() {
    let mut under = NARROW;
    under[1] |= 0x10;
    let rows = |font: &[u8]| {
        let lines = drawn(&table(&[&look(0xFD, font)[..], b"\x1Da\tb"].concat()), &[made::system(10), pictures(0, 6, 212)]);
        lines.into_iter().filter(|line| line.len() == 3).count()
    };
    // The line has a gap where the tab is, like the letters above it.
    assert_eq!(rows(&under), rows(&NARROW) + 1);
}

#[test]
fn star_spreads_the_characters_of_japanese_sets_as_it_does_spaces() {
    let line = |characters: &[u8]| letters(&[&paragraph(made::JUSTIFIED)[..], b"\x1Da", characters, b"b abcdefg"].concat(), 0);
    let [katakana, greek] = [line(b"\xFF\x25!!\xFF\x00"), line(b"\xFF\x26!!\xFF\x00")];
    assert_eq!(katakana[0], greek[0]);
    assert!(katakana[1] > greek[1], "{katakana:?} {greek:?}");
}

/// A text whose tables are on pages of their own, as Star has it until the
/// document is paginated.
fn loosened(finished: &[u16]) -> Vec<u16> {
    const PAGE: usize = 256;
    let table = |at: usize| &finished[usize::from(finished[at])..usize::from(finished[at + 1])];
    let (begins, shapes, styles, order) = (table(17), table(18), table(19), table(22));
    let lens: Vec<u16> = begins.windows(2).map(|two| two[1] - two[0]).collect();
    let mut tables = vec![0; 16];
    for (n, part) in [(3, &lens[..]), (4, shapes), (5, styles), (7, order)] {
        tables[n] = tables.len() as u16;
        tables.extend(part);
        tables[n + 1] = tables.len() as u16;
    }
    tables.resize(PAGE, 0);

    let page = &finished[PAGE..];
    let first = usize::from(page[PAGE - 1]);
    let runs: Vec<&[u16; 3]> = page[first..PAGE - 1].as_chunks::<3>().0.iter().rev().collect();
    let ends = runs.iter().map(|run| (run[0] & 0x3FF) << 7 | if run[1] == 0 { 0x40 } else { run[1] - 1 });
    let mut paragraphs: Vec<u16> = runs.iter().zip(1..).map(|(run, n)| n << 8 | run[2]).collect();
    paragraphs.reverse();
    let mut kinds = Vec::new();
    for (run, n) in runs.iter().zip(1_u16..) {
        match run[0] >> 10 {
            7 => kinds.extend([n << 8 | (n + 2), 6 << 10]),
            8 => kinds.extend([n << 8 | (n + 1), 7 << 10]),
            _ => {}
        }
    }
    let mut last: Vec<u16> = ends.collect();
    last.reverse();
    let (second, third) = (last.len(), last.len() + paragraphs.len());
    let fourth = third + kinds.len();
    let begin = PAGE - 3 - fourth;
    let mut loose = page[..begin].to_vec();
    loose.extend([last, paragraphs, kinds].concat());
    let at = |n: usize| (begin + n) as u16;
    loose.extend([at(0), at(second) << 8 | at(third), at(fourth) << 8]);

    let mut words = vec![0; PAGE];
    words[..5].copy_from_slice(&[0x3033, 0, 1, 0, 2]);
    [words, loose, tables].concat()
}

/// A document of Star's before it is paginated.
pub fn unpaginated(star: &[u8]) -> Vec<u8> {
    let segments = crate::segments(star).unwrap();
    made::stored(&[(0, &words(segments[0].1)[..]), (1, &loosened(&words(segments[1].1))[..])])
}

#[test]
fn a_text_of_star_that_is_not_paginated_yet_reads_as_it_will() {
    let fonts = [pictures(1, 10, TEN)];
    for older in [made::older("|ab c|d"), made::older_above_a_frame("|ab;cd"), made::older_at_the_right("|ab")] {
        let star = of_star(&older);
        assert_eq!(drawn(&unpaginated(&star), &fonts), drawn(&star, &fonts));
    }
}

#[test]
fn the_codes_star_had_before_xerox_settled_them_become_the_later_ones() {
    // A letter, the keyboard's hyphen, a letter with its accent, and none.
    assert_eq!([0x0061, 0x002D, 0x2031, 0x2023].map(interim::later), [0x0061, 0x213E, 0xF128, 0xFF00]);
}

#[test]
fn a_cut_look_is_damage_and_not_text() {
    assert!(Document::open(&table(b"\x1Dab\xFF\xFF\x20\xFD")).is_err());
    assert!(Document::open(&table(b"\x1Dab")).unwrap().draw(0, &Resources::default(), crate::View::Printed).is_ok());
}
