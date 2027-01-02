use super::*;
use crate::Size;

/// A zone of equations. A part is named by where it begins.
struct Zone(Vec<u16>);

const HEAD: usize = 8;

impl Zone {
    fn new() -> Zone {
        let mut words = vec![0; HEAD + 8];
        words[..2].copy_from_slice(&[0xA72E, 0x0300]);
        words[HEAD - 1] = 1;
        Zone(words)
    }

    /// Adds a part of a kind, its size, its axis halfway down, and its words
    /// from the tenth on.
    fn part(&mut self, kind: u16, (width, height): (u16, u16), own: &[u16]) -> u16 {
        let head = [kind << 8, 0, width, 0, height, 0, 0, 0, (WHOLE / 2 / 32) as u16, 0];
        self.node(&[&head, own].concat())
    }

    fn node(&mut self, data: &[u16]) -> u16 {
        let at = self.0.len();
        self.0.extend([data.len() as u16 + 2, 0]);
        self.0.extend(data);
        (at << 3) as u16
    }

    fn text(&mut self, size: (u16, u16), named: u16) -> u16 {
        self.part(25, size, &[named, 0, 0, 0])
    }

    /// Puts a part beside another.
    fn follow(&mut self, part: u16, next: u16) {
        self.0[usize::from(part >> 3) + 2 + 7] = next;
    }

    fn equations(&self) -> Equations {
        Equations::Later(Parts { words: self.0.clone() })
    }

    fn pieces(&self, at: u16, unit: Unit) -> Vec<Piece> {
        self.equations().pieces(at, Point { x: 0, y: 0 }, unit, &ScreenFonts::default())
    }
}

/// An equation with every kind of part, whose name stands behind the head.
pub(in super::super) fn every_part() -> Vec<u16> {
    let mut zone = Zone::new();
    let mut texts = (1..=20).map(|n| zone.text((350, 700), n)).collect::<Vec<_>>().into_iter();
    let mut text = || texts.next().unwrap();
    let mut parts = vec![
        zone.part(23, (700, 1500), &[text(), text(), 0x5000, 40, 40, 1]),
        zone.part(35, (900, 1500), &[text(), text(), 40, 40, 35, 0, 0]),
        zone.part(30, (900, 1500), &[text(), 9, text(), 9, text(), 9, text(), 9, text(), 20, 20, 0, 0]),
        zone.part(34, (900, 1500), &[text(), text(), 0x8001, 0, 40, 0, 200, 0, 30, 0, 30, 0]),
        zone.part(26, (900, 2500), &[text(), 0x2000, 200, 200, 0x0701, 0, 0x0801, 0, 0x0F01, 0, 0x1001, 0, 40, 40, 40, 40]),
    ];
    for number in [1, 2, 3, 4, 5] {
        let limits = [zone.text((100, 200), 30), zone.text((100, 200), 31), zone.text((100, if number < 4 { 2200 } else { 200 }), 32)];
        parts.push(zone.part(31, (900, 2500), &[limits[0], limits[1], limits[2], 20, 20, 20, 1, number, 0, 0x2000]));
    }
    let table = zone.node(&[0, 1, 0, 0, 0x8000, 0, text(), 0, text(), 0]);
    parts.push(zone.part(27, (900, 1500), &[2, 1, 100, 0, 100, 0, table, 0, 0, 0]));
    for pair in parts.windows(2) {
        zone.follow(pair[0], pair[1]);
    }
    let row = zone.part(20, (9000, 2500), &[parts[0], 0, 0, 0x8000, 10, 0]);
    let all = zone.part(19, (9000, 2500), &[row]);
    zone.0[HEAD] = all;
    zone.0
}

fn texts(pieces: &[Piece]) -> Vec<(u16, i32, i32)> {
    pieces.iter().filter_map(|piece| if let Piece::Text(Ref(name), at) = piece { Some((*name, at.x, at.y)) } else { None }).collect()
}

#[test]
fn an_equation_with_every_part_draws_each_of_its_texts_once() {
    let words = every_part();
    let equations = Equations::Later(Parts { words: words.clone() });
    for unit in [Unit::Pixels, Unit::Micas] {
        let mut names: Vec<u16> = texts(&equations.pieces(words[HEAD], Point { x: 0, y: 0 }, unit, &ScreenFonts::default())).iter().map(|t| t.0).collect();
        names.sort_unstable();
        let limits = [30, 31, 32].map(|n| [n; 5]);
        assert_eq!(names, [&(1..=14).collect::<Vec<u16>>(), limits.as_flattened()].concat());
    }
}

#[test]
fn a_fraction_has_its_shorter_part_in_the_middle_of_a_line_as_wide_as_the_longer() {
    let mut zone = Zone::new();
    let (over, under) = (zone.text((350, 700), 1), zone.text((1050, 700), 2));
    let fraction = zone.part(23, (1050, 1505), &[over, under, 0x5000, 35, 35, 0]);
    let pieces = zone.pieces(fraction, Unit::Pixels);
    assert_eq!(texts(&pieces), [(1, 10, 0), (2, 0, 23)]);
    assert!(matches!(pieces[1], Piece::Symbol(Measure { symbol: Symbol::Across, width: 30, height: 1, .. }, Point { x: 0, y: 21 })));
}

#[test]
fn places_are_rounded_to_pixels_on_the_screen_and_kept_in_micas_on_paper() {
    let mut zone = Zone::new();
    let (over, under) = (zone.text((100, 101), 1), zone.text((200, 100), 2));
    let fraction = zone.part(23, (200, 300), &[over, under, 0x5000, 3, 4, 0]);
    assert_eq!(texts(&zone.pieces(fraction, Unit::Pixels)), [(1, 2, 0), (2, 0, 5)]);
    assert_eq!(texts(&zone.pieces(fraction, Unit::Micas)), [(1, 50, 0), (2, 0, 143)]);
}

#[test]
fn both_scripts_at_the_left_begin_together_on_the_screen_and_end_together_on_paper() {
    let mut zone = Zone::new();
    let [base, upper, lower] = [(350, 1), (353, 2), (106, 3)].map(|(width, name)| zone.text((width, 353), name));
    let script = zone.part(30, (900, 1500), &[upper, 0, lower, 0, 0, 0, 0, 0, base, 0, 0, 0, 0]);
    let across = |unit| texts(&zone.pieces(script, unit)).into_iter().map(|(name, x, _)| (name, x)).collect::<Vec<_>>();
    assert_eq!(across(Unit::Pixels), [(2, 0), (1, 11), (3, 0)]);
    assert_eq!(across(Unit::Micas), [(2, 0), (1, 353), (3, 247)]);
}

#[test]
fn parts_in_a_row_have_their_axes_in_one_line() {
    let mut zone = Zone::new();
    let (low, high) = (zone.text((350, 350), 1), zone.text((350, 1400), 2));
    zone.follow(low, high);
    let row = zone.part(20, (770, 1400), &[low, high, 2, 0x8000, 70, 0]);
    assert_eq!(texts(&zone.pieces(row, Unit::Pixels)), [(1, 0, 15), (2, 12, 0)]);
}

#[test]
fn a_part_that_is_in_itself_ends_the_equation() {
    let mut zone = Zone::new();
    let text = zone.text((350, 350), 1);
    let row = zone.part(20, (350, 350), &[text, 0, 0, 0x8000, 0, 0]);
    zone.follow(text, row);
    assert_eq!(texts(&zone.pieces(row, Unit::Pixels)), [(1, 0, 0)]);
}

#[test]
fn a_high_bracket_is_put_together_from_its_top_on_the_screen_and_from_its_foot_on_paper() {
    let bracket = Measure::new(Symbol::Upright(2), 2100, 0, &ScreenFonts::default());
    assert_eq!((bracket.width, bracket.height), (3, 60));
    let shown: Vec<_> = bracket.pieces().iter().map(|p| (p.0, p.2)).collect();
    assert_eq!(shown.first(), Some(&(0xEBFB, 0)));
    assert_eq!(shown.last().unwrap().0, 0xEBFC);
    let printed = bracket.printed();
    assert_eq!(printed[0], (0xEBFC, 0, bracket.down - 1));
    assert_eq!(printed.last().unwrap().0, 0xEBFB);
    assert!(printed.windows(2).all(|p| p[0].2 > p[1].2));
}

#[test]
fn the_line_of_a_root_goes_on_over_all_that_is_under_it() {
    let mut zone = Zone::new();
    let text = zone.text((700, 353), 1);
    let root = zone.part(34, (1000, 423), &[text, 0, 0, 0, 35, 0, 70, 0, 0, 0, 0, 0]);
    let line = |unit| zone.pieces(root, unit).iter().find_map(|piece| if let Piece::Over(area) = piece { Some((area.x + area.width, area.height)) } else { None }).unwrap();
    assert_eq!(line(Unit::Pixels), (29, 1));
    // The hook is as wide as the fonts say, which are not there.
    assert_eq!(line(Unit::Micas), (770, 18));
}

#[test]
fn a_block_has_all_its_rows_and_each_is_laid_out_by_the_word_before_it() {
    let mut zone = Zone::new();
    let texts_of = [(1, 350), (2, 700), (3, 700), (4, 350)].map(|(n, height)| zone.text((350, height), n));
    let [a, b, c, d] = texts_of;
    // The first row has its axes in one line, the second its tops.
    let table = zone.node(&[0, 0, 0, 0, 0x8000, 0, a, 0, b, 0, 0, 0, c, 0, d, 0]);
    let block = zone.part(27, (770, 1470), &[2, 2, 70, 0, 70, 0, table, 0, 0, 0]);
    assert_eq!(texts(&zone.pieces(block, Unit::Micas)), [(1, 0, 175), (2, 420, 0), (3, 0, 770), (4, 420, 770)]);
}

#[test]
fn a_field_with_nothing_in_it_is_gray_on_the_screen_only() {
    let mut zone = Zone::new();
    let field = zone.part(20, (280, 280), &[0, 0, 0, 0x1000, 0, 0]);
    assert!(matches!(zone.pieces(field, Unit::Pixels)[..], [Piece::Empty(Area { x: 1, y: 1, width: 6, height: 6 })]));
    assert!(zone.pieces(field, Unit::Micas).is_empty());
}

#[test]
fn a_line_of_even_slope_stays_a_step_before_it_rises() {
    let mut picture = Picture::new(Size { width: 10, height: 6 });
    thin(&mut picture, Point { x: 1, y: 5 }, Point { x: 9, y: 1 }, Slope::Even);
    let rows: Vec<usize> = (1..=9).map(|x| (0..6).find(|&y| picture.pixels[y * 10 + x] == BLACK).unwrap()).collect();
    assert_eq!(rows, [5, 5, 4, 4, 3, 3, 2, 2, 1]);
}

#[test]
fn a_flat_line_lies_a_pixel_back_from_its_first_step_up_in_gvwin() {
    let drawn = |slope| {
        let mut picture = Picture::new(Size { width: 9, height: 5 });
        thin(&mut picture, Point { x: 0, y: 4 }, Point { x: 8, y: 0 }, slope);
        picture.pixels.chunks(9).map(|row| row.iter().map(|&pixel| if pixel == BLACK { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>()
    };
    assert_eq!(drawn(Slope::Even), ["........#", "......##.", "....##...", "..##.....", "##......."]);
    assert_eq!(drawn(Slope::Behind), [".......#.", ".....##..", "...##....", ".##......", "##......."]);
}
