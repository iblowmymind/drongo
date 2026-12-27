//! Cards on the screen, and which of them a stack shows.
use super::stack::{Content, Frame, Stack, DOCUMENT, FIRST, LINEAR, PENDING, ROOT, SPATIAL, TABLE, TRASH};
use super::made::system;
use crate::{Cards, DocumentError, Picture, ScreenFonts};

const SOLID: u16 = 1;
/// The height of what a card has its name in.
const BAR: i32 = 23;

fn read(stack: Stack) -> Cards {
    let (kind, bytes) = stack.stored();
    assert!(Cards::holds(kind));
    Cards::read(kind, &bytes).unwrap()
}

fn fonts() -> ScreenFonts {
    let mut fonts = ScreenFonts::default();
    fonts.add(&system(10)).unwrap();
    fonts
}

fn link(to: u16) -> Frame {
    Frame { area: [10, 10, 80, 20], border: SOLID, content: Content::Link { to, kind: 1 } }
}

/// The black dots of a part of a picture, a row a string.
fn dots(picture: &Picture, [x, y, width, height]: [i32; 4]) -> Vec<String> {
    let row = |y: i32| (x..x + width).map(|x| if picture.pixels[(y * picture.size.width + x) as usize] == [0; 3] { '#' } else { '.' }).collect();
    (y..y + height).map(row).collect()
}

/// What is written on a card.
fn texts(cards: &Cards, card: usize) -> Vec<String> {
    cards.text(&fonts(), card).unwrap().into_iter().map(|line| line.text).collect()
}

/// A stack with one card, and its picture.
fn shown(kind: u16, bodies: &[Frame]) -> Picture {
    let mut stack = Stack::new();
    stack.card(FIRST, kind, "ab", bodies);
    read(stack).draw(&fonts(), 0).unwrap()
}

#[test]
fn cards_come_box_by_box_each_before_those_it_leads_to_and_none_from_the_trash() {
    let [a, b, c, d, gone] = [FIRST, FIRST + 1, FIRST + 2, FIRST + 3, FIRST + 4];
    let mut stack = Stack::default();
    stack.card(ROOT, LINEAR, "Root", &[link(c)]);
    stack.card(PENDING, LINEAR, "Pending", &[link(b)]);
    stack.card(TRASH, LINEAR, "Trash", &[link(gone)]);
    stack.card(a, SPATIAL, "a", &[]);
    stack.card(b, SPATIAL, "b", &[]);
    // They lead to each other.
    stack.card(c, LINEAR, "c", &[link(d), link(gone)]);
    stack.card(d, LINEAR, "d", &[link(c)]);
    stack.card(gone, LINEAR, "gone", &[]);
    let cards = read(stack);
    assert_eq!((0..cards.len()).filter_map(|card| cards.name(card)).collect::<Vec<_>>(), ["c", "d", "b", "a"]);
    assert!(cards.draw(&fonts(), 4).is_err_and(|e| e == DocumentError::NoSuchPage));
}

#[test]
fn a_picture_on_a_card_is_cut_at_its_frame_and_stands_under_the_border() {
    let rows = vec!["01010", "11110", "00011", "11111"];
    let picture = shown(SPATIAL, &[Frame { area: [4, 2, 4, 3], border: 0, content: Content::Raster { rows: rows.clone(), colors: vec![[10_000, 0, 0], [0, 0, 0]] } }]);
    assert_eq!(dots(&picture, [3, BAR + 1, 6, 5]), ["......", "..#.#.", ".####.", "....#.", "......"]);
    // Without colors of its own a picture has the one of its frame.
    let picture = shown(SPATIAL, &[Frame { area: [4, 2, 6, 5], border: SOLID, content: Content::Raster { rows, colors: Vec::new() } }]);
    let color = |x, y| picture.pixels[((BAR + 2 + y) * picture.size.width + 4 + x) as usize];
    assert_eq!([color(0, 0), color(1, 1), color(4, 1), color(4, 2)], [[0; 3], [167, 163, 0], [255; 3], [167, 163, 0]]);
}

/// Two cards that a document takes in, the second by a link that stays out of
/// its table of contents.
pub fn outlined() -> Stack {
    const CONTENTS: u16 = 0x0200;
    const ASIDE: u16 = 0x0100;
    const ALL: u16 = 10 << 8;
    const NUMBERED: u16 = 0x8000;
    let [top, under, beside, below, own] = [FIRST, FIRST + 1, FIRST + 2, FIRST + 3, FIRST + 4];
    let mut stack = Stack::new();
    stack.card(top, LINEAR, "a", &[]);
    stack.card(under, LINEAR, "b", &[Frame { area: [10, 10, 80, 20], border: SOLID, content: Content::Link { to: below, kind: 1 } }]);
    stack.card(beside, LINEAR, "b", &[]);
    stack.card(below, LINEAR, "b", &[]);
    stack.card(own, DOCUMENT, "d", &[]);
    let aside = stack.unit(top, vec![2, 0, beside, 1]);
    let mut leads = vec![0; 30];
    leads[10] = aside[0];
    leads[11] = aside[1];
    leads[20] = 1;
    let aside = stack.unit(top, leads);
    let entry = |card, link: [u16; 2], depth, number| [card, 0, link[0], link[1], depth, number, 0, 0, 1 << 4, 12 << 8];
    let entries = [entry(top, [0; 2], 0, 1), entry(under, [0; 2], 1, 1), entry(beside, aside, 1, 2)].concat();
    let between = stack.string("-");
    stack.own(own, &[
        (0, [vec![0, 0, 0, 0, 3, 0], entries].concat()),
        (2, vec![0, 0, 1, 0, NUMBERED | 1 << 7, 4, between[0], between[1]]),
        (4, vec![0, 0, ALL, 2, 0, 0, 1, CONTENTS, 2, ASIDE]),
    ]);
    stack
}

#[test]
fn an_outline_numbers_its_cards_and_marks_those_that_lead_on_or_stay_out_of_the_contents() {
    let cards = read(outlined());
    let own = (0..cards.len()).find(|&card| cards.name(card).as_deref() == Some("d")).unwrap();
    assert_eq!(texts(&cards, own), ["d", "4", "a", "4-1", " b", "*", " b"]);
    // It leads to cards that are shown, to some that are not, and to none.
    let picture = cards.draw(&fonts(), own).unwrap();
    #[rustfmt::skip]
    assert_eq!(dots(&picture, [0, BAR, 24, 18]), [
        "........................",
        "........................",
        "...............######...",
        "....##..................",
        "..##.#..................",
        "##..##..##..##..##..##..",
        ".....#..................",
        ".....#..................",
        ".....#..................",
        "##...#........##........",
        "..##.#........####......",
        "##..##..##..##########..",
        "..............########..",
        "..........#############.",
        "..............########..",
        "..............######....",
        "..............####......",
        "##..##..##..######..##..",
    ]);
}

/// Two cards in a table of three items, one of them not shown.
pub fn tabled() -> Stack {
    const NAMED: u16 = 1;
    let mut stack = Stack::new();
    let (count, day) = (stack.item("n"), stack.item("day"));
    let hidden = stack.item("no");
    let own = FIRST + 2;
    stack.card(FIRST, LINEAR, "a", &[]);
    stack.card(FIRST + 1, SPATIAL, "b", &[]);
    stack.card(own, TABLE, "t", &[]);
    let word = stack.string("ab");
    let column = |item, width, place| [0, item, width, 0, 0, place];
    // -12.5, 3 April 1990, and a word.
    let number = [0, 2, 0x4000 | 0x201 << 4 | 1, 0x2500, 0, 0];
    let date = [0, 3, 1990, 3 << 12 | 2 << 7, 2, 0];
    let row = |next: u16, card, cells: [[u16; 6]; 3]| [vec![own, next, 0, 0, 0, 0, card, 1, 0, 0, 3], cells.concat()].concat();
    let second = stack.unit(own, row(4, FIRST + 1, [[0, 1, word[0], word[1], 0, 0], [0; 6], [0; 6]]));
    let first = stack.unit(own, row(second[1], FIRST, [number, date, number]));
    assert_eq!(first, [own, 4]);
    let options = [vec![1 << 4, 12 << 8, 0, NAMED, 60, 0, 3], [column(count, 80, 2), column(day, 150, 1), column(hidden, 80, 0)].concat()].concat();
    let own_unit = stack.unit(own, options);
    let parts = stack.unit(own, [vec![0, 0], own_unit.to_vec(), vec![0, 0], first.to_vec()].concat());
    stack.own_at(own, parts);
    stack
}

#[test]
fn a_table_shows_what_its_cards_have_for_each_item_and_the_columns_in_their_places() {
    let cards = read(tabled());
    let own = (0..cards.len()).find(|&card| cards.name(card).as_deref() == Some("t")).unwrap();
    assert_eq!(texts(&cards, own), ["t", "Name", "day", "n", "a", "April 3 1990", "-12.5", "b", "ab"]);
}

#[test]
fn a_stack_says_which_fonts_its_cards_lack() {
    let mut stack = Stack::new();
    stack.card(FIRST, SPATIAL, "a", &[Frame { area: [0, 0, 40, 20], border: 0, content: Content::Text("ab") }]);
    let cards = read(stack);
    let missing = |fonts: &ScreenFonts| cards.missing(fonts).iter().map(|font| (font.family.clone(), font.size)).collect::<Vec<_>>();
    assert_eq!(missing(&ScreenFonts::default()), [("Modern".into(), 12)]);
    assert_eq!(missing(&fonts()), []);
}
