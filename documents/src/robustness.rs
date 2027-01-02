//! No file can make the renderer panic, stall or run out of memory. The
//! inputs are pseudo-random but fixed, so a failure repeats.
use super::gvx_screen::GvxScreen;
use super::imager::{Imager, Ink, Shade, Window};
use super::pen::{Cap, Join, Line, Path, Step};
use super::stroke::Area;
use super::{extract::extract, tests::{cards::{outlined, tabled}, made, stack::{self, Content, Frame, Stack}, star}, Beside, Canvas, Cards, Colors, Dictionary, Document, DocumentError, Picture, Points, Printing, Purpose, Records, Resources, Sheet, Size, View};

/// A fixed sequence of pseudo-random numbers (xorshift).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u32
    }
}

#[test]
fn damaged_documents_and_screen_fonts_are_refused_or_drawn_and_printed_never_a_panic() {
    let mut random = Random(0x3c6e_f372_fe94_f82b);
    let whole = [made::pictures(1, 10, 352), made::widths(2, 300), made::lexicon("fg-hi=jklm"), made::program(0, 3), made::document("|ab c#|d/e fghijklm", made::JUSTIFIED | made::HYPHENATED, 1), made::document("|\u{628}\u{64E}\u{627} 12, a (\u{5D0}/b)\u{3042}\u{3044}", made::JUSTIFIED | made::FROM_THE_RIGHT, 1), made::down("|a\u{3041}^n/\u{3042}\u{628}|b c", made::JUSTIFIED), made::table("|ab", true, 0), made::shapes(), made::footnote(), made::in_bytes(&made::footnote()), made::row_in_row("|ab"), made::bordered(0x6DB0), made::picture(1 << 12), made::picture_from_a_file("LIB>Seal", true), made::below_a_frame("|a>b;c"), made::older("|ab c"), made::every_form(), made::in_bytes(&made::every_form()), made::long_table(false), made::equation(), star::of_star(&made::older("|ab c")), star::unpaginated(&star::of_star(&made::older("|ab c|d"))), star::table(b"\x1Dab\xFF\xFF\x0A\xFD\x0C\x40\x40\x02\x40\x00\x00\x00c")];
    for _ in 0..3000 {
        let [pictures, widths, lexicon, program, documents @ ..] = whole.clone().map(|mut file| {
            for _ in 0..random.next() % 6 {
                // Half of the damage hits the tables at the beginning.
                let len = if random.next() % 2 == 0 { file.len() } else { file.len().min(1100) };
                let at = random.next() as usize % len;
                file[at] = random.next() as u8;
            }
            file
        });
        let mut resources = Resources { dictionaries: Dictionary::open(if random.next() % 2 == 0 { &lexicon } else { &program }).into_iter().collect(), ..Resources::default() };
        let _ = resources.fonts.add(&pictures);
        let _ = resources.fonts.add(&widths);
        for document in documents {
            if let Ok(document) = Document::open(&document) {
                let _ = document.draw(0, &resources, View::Printed);
                let _ = document.text(0, &resources);
                for colors in [Colors::Black, Colors::All] {
                    let _ = document.interpress(&resources, Printing { name: b"", sender: b"", colors });
                }
            }
        }
    }
}

#[test]
fn a_damaged_stack_of_cards_is_refused_or_drawn_and_printed_never_a_panic() {
    let mut random = Random(0x1f83_d9ab_fb41_bd6b);
    let fonts = {
        let mut resources = Resources::default();
        resources.fonts.add(&made::system(10)).unwrap();
        resources.fonts
    };
    let frame = |content| Frame { area: [10, 20, 60, 40], border: 5, content };
    let shapes = vec![
        (1, vec![5, 5, 3, 0, 0, 0, 0]),
        (2, vec![0, 0, 0, 0, 30, 20, 0x4000, 0, 2, 2 << 8, 0, 0, 0]),
        (3, vec![0, 0, 0, 0, 20, 0, 0x4000, 0, 10, 10, 1, 0, 3, 3 << 8, 0, 0, 0]),
        (5, [vec![2, 2, 30, 20, 0, 0, 2, 5 << 8, 0, 0, 0, 0, 2 << 8, 0, 0xF800], vec![0; 24]].concat()),
        (6, [vec![2, 2, 30, 20, 9, 30, 2, 1 << 8, 0, 0, 0, 0, 4 << 8, 0, 0], vec![0; 24]].concat()),
        (7, [vec![2, 2, 30, 20, 2, 4 << 8, 0, 0, 0, 0, 1 << 8, 0, 0x8000], vec![0; 24]].concat()),
    ];
    let pictures = || [vec![], vec![[10_000, 0, 0], [0; 3]]].map(|colors| frame(Content::Raster { rows: vec!["0101", "1100"], colors }));
    let mut stack = Stack::new();
    let (first, second) = (stack::FIRST, stack::FIRST + 1);
    let [bits, bytes] = pictures();
    stack.card(first, stack::SPATIAL, "ab", &[frame(Content::Text("ab c")), frame(Content::Graphics(shapes)), frame(Content::Link { to: second, kind: 1 }), bits, bytes]);
    stack.card(second, stack::BROWSER, "b", &[frame(Content::Link { to: first, kind: 1 })]);
    let edge = [0x4001, 10, 10, 72, 40, 1, 0, 0, 0, 0, 0, 0].to_vec();
    stack.own(second, &[(0, [vec![0, 0, 0, 1], edge].concat()), (4, vec![0, 0, 0, 0, 0, 0, 0, 1, 1, 0x4000, 0, 0, 0, 0])]);
    let stacks = [stack, outlined(), tabled()].map(Stack::stored);
    for turn in 0..900 {
        let (kind, mut file) = stacks[turn % stacks.len()].clone();
        for _ in 0..1 + random.next() % 6 {
            let at = random.next() as usize % file.len();
            file[at] = random.next() as u8;
        }
        let Ok(cards) = Cards::read(kind, &file) else { continue };
        for card in 0..cards.len() {
            let _ = cards.draw(&fonts, card);
            let _ = cards.text(&fonts, card);
        }
        let _ = cards.interpress(&fonts, 0..cards.len());
    }
}

#[test]
fn a_small_stack_of_cards_that_says_it_holds_huge_pictures_is_refused_at_once() {
    let picture = || Frame { area: [10, 20, 60, 40], border: 5, content: Content::Raster { rows: vec!["0000000000000000"; 2], colors: vec![] } };
    let (height, width, line) = (2_u16, 16_u16, 16_u16);
    let words = [height, width, line, 1].map(u16::to_be_bytes).concat();
    let said = |height: u16, width: u16, line: u16, frames: usize| {
        let mut stack = Stack::new();
        stack.card(stack::FIRST, stack::SPATIAL, "ab", &std::iter::repeat_with(picture).take(frames).collect::<Vec<_>>());
        let (kind, mut file) = stack.stored();
        for at in (0..file.len() - words.len()).filter(|&at| file[at..].starts_with(&words)).collect::<Vec<_>>() {
            file[at..at + 6].copy_from_slice(&[height, width, line].map(u16::to_be_bytes).concat());
        }
        Cards::read(kind, &file).map(|cards| cards.len())
    };
    assert_eq!(said(2, 16, 16, 1), Ok(1));
    assert_eq!(said(u16::MAX, 16, 0, 1), Err(DocumentError::Damaged("a picture on a card")), "every row is the same one");
    assert_eq!(said(2, u16::MAX, 16, 1), Err(DocumentError::Damaged("a picture on a card")));
    assert_eq!(said(u16::MAX, u16::MAX, u16::MAX, 1), Err(DocumentError::Damaged("a picture on a card")));
}

#[test]
fn a_small_stack_whose_cards_all_name_the_same_long_text_is_refused_at_once() {
    let stack = |cards: u16| {
        let mut stack = Stack::new();
        let name = "a".repeat(20_000);
        stack.card(stack::FIRST, stack::SPATIAL, &name, &[]);
        let links = || Frame { area: [10, 20, 60, 40], border: 5, content: Content::Link { to: stack::FIRST, kind: 1 } };
        stack.card(stack::FIRST + 1, stack::SPATIAL, "b", &(0..cards).map(|_| links()).collect::<Vec<_>>());
        let (kind, file) = stack.stored();
        Cards::read(kind, &file).map(|cards| cards.len())
    };
    assert_eq!(stack(10), Ok(2));
    assert_eq!(stack(1000), Err(DocumentError::TooLarge));
}

#[test]
fn a_damaged_canvas_is_refused_or_drawn_and_printed_never_a_panic() {
    let mut random = Random(0xbb67_ae85_84ca_a73b);
    let colors = [[10_000, 0, 0], [0, 0, 0], [9300, 20, 4900]];
    let colored = |held| made::color_canvas(40, 9, &colors, held, |x, y| (x * y % 3) as u8);
    let wholes = [made::canvas(40, 9, |x, y| x == y), colored(made::Dots::Bytes), colored(made::Dots::Bits(2))];
    for turn in 0..60_000 {
        let mut file = wholes[turn % wholes.len()].clone();
        for _ in 0..random.next() % 4 {
            let at = random.next() as usize % file.len();
            file[at] = random.next() as u8;
        }
        file.truncate(file.len().saturating_sub((random.next() % 4 * (random.next() % 100)) as usize));
        if let Ok(canvas) = Canvas::open(&file) {
            let _ = canvas.draw();
            for colors in [Colors::Black, Colors::All] {
                let _ = canvas.interpress(Printing { name: b"", sender: b"", colors });
            }
        }
    }
}

/// Its formulas are a language of their own, and can look at every cell.
#[test]
fn a_damaged_spreadsheet_is_refused_or_drawn_and_printed_never_a_panic() {
    let mut random = Random(0x3c6e_f372_fe94_f82b);
    let mut fonts = super::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    let whole = b">CU999:A:+@SUM(A1...CU999)*@NPV(.1,A1...A9)\xFF\0\r>B2:A:/VR/$O02/FT/AH$\\+((A1^2)-@LOOKUP(3,A1...B9))/7\xFF\0\r\
        >B1:/FW2968\xFF\0\r>A1:LVA1:LHSD6\xFF\0\r>A1:A:\"words\xFF\0\r/GOR\xFF\0\r";
    for _ in 0..4000 {
        let mut file = whole.to_vec();
        for _ in 0..random.next() % 5 {
            let at = random.next() as usize % file.len();
            file[at] = whole[random.next() as usize % whole.len()] ^ (random.next() % 8 == 0) as u8;
        }
        file.truncate(file.len().saturating_sub((random.next() % 4 * (random.next() % 60)) as usize));
        if let Ok(sheet) = Sheet::read(&file, Purpose::Window) {
            sheet.text(&fonts);
            if random.next() % 16 == 0 {
                let _ = sheet.draw(&fonts);
                sheet.interpress(&fonts);
            }
        }
    }
    // Formulas inside of formulas, and formulas that look at everything.
    let deep = [b">A1:A:+".to_vec(), vec![b'('; 100_000]].concat();
    assert!(Sheet::read(&deep, Purpose::Window).is_ok());
    let wide: Vec<u8> = (1..=999).flat_map(|row| format!(">A{row}:A:+@SUM(A1...CU999)\r").into_bytes()).collect();
    assert!(Sheet::read(&wide, Purpose::Window).is_ok());
}

/// Its blocks, items, texts and sorted orders are places in the file, which
/// can all be the same place.
#[test]
fn a_damaged_record_file_is_refused_or_drawn_and_never_a_panic() {
    use super::records::{tests::payments, Form};
    let mut random = Random(0x9b05_688c_2b3e_6c1f);
    let mut fonts = super::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    for whole in [Form::Words, Form::Pairs].map(payments).iter().cycle().take(6000) {
        let mut file = whole.clone();
        for _ in 0..random.next() % 6 {
            // Each block's beginning says where the rest of it is.
            let at = 512 + 1024 * (random.next() as usize % 4) + random.next() as usize % 400;
            file[at] = random.next() as u8 >> (random.next() % 8);
        }
        if let Ok(records) = Records::read(&file) {
            for view in 0..4 {
                let _ = records.text(&fonts, view);
                let _ = records.interpress(&fonts, view);
                if random.next() % 8 == 0 {
                    let _ = records.draw(&fonts, view);
                }
            }
        }
    }
}

/// A filter's parts may name themselves, each other or nothing.
#[test]
fn a_damaged_filter_leaves_out_something_or_nothing_and_never_panics() {
    use super::records::tests::{filtered_payments, some_filter};
    let mut random = Random(0x1f83_d9ab_fb41_bd6b);
    let filter = some_filter();
    for _ in 0..20_000 {
        let mut words = filter.clone();
        for _ in 0..1 + random.next() % 4 {
            let at = random.next() as usize % words.len();
            words[at] = random.next() as u16 >> (random.next() % 16);
        }
        let records = Records::read(&filtered_payments(&words)).unwrap();
        assert!(records.prints(1));
    }
}

/// Its parts name one another by the words they begin at.
#[test]
fn a_damaged_older_equation_is_drawn_as_far_as_it_is_whole_and_never_a_panic() {
    use super::equation::{older_tests::every_part, Equations, Slope, Unit};
    use super::older::Maker;
    use super::{shape::Point, Picture, Size};
    let mut random = Random(0xbb67_ae85_84ca_a73b);
    let (whole, at) = every_part();
    let mut fonts = super::ScreenFonts::default();
    fonts.add(&made::pictures(0, 10, 352)).unwrap();
    for _ in 0..3000 {
        let mut words = whole.clone();
        for _ in 0..1 + random.next() % 6 {
            let at = random.next() as usize % words.len();
            words[at] = random.next() as u16 >> (random.next() % 16);
        }
        let mut picture = Picture::new(Size { width: 612, height: 792 });
        for piece in Equations::Older(words, Maker::Star).pieces(at, Point { x: 100, y: 100 }, Unit::Pixels, &fonts) {
            piece.draw(&mut picture, &fonts, Slope::Behind);
        }
    }
}

/// Its parts name one another by numbers, and each says how large it is.
#[test]
fn a_damaged_equation_is_drawn_as_far_as_it_is_whole_and_never_a_panic() {
    use super::equation::{tests::every_part, Equations, Piece, Slope, Unit};
    use super::{shape::Point, Picture, Size};
    let mut random = Random(0x6a09_e667_f3bc_c908);
    let whole = every_part();
    let mut fonts = super::ScreenFonts::default();
    fonts.add(&made::pictures(212, 10, 352)).unwrap();
    for _ in 0..1200 {
        let mut words = whole.clone();
        for _ in 0..1 + random.next() % 6 {
            let at = 2 + random.next() as usize % (words.len() - 2);
            words[at] = random.next() as u16;
        }
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
        let equations = Equations::later(&[(1, &bytes)]);
        let mut picture = Picture::new(Size { width: 612, height: 792 });
        for piece in equations.pieces(whole[8], Point { x: 100, y: 100 }, Unit::Pixels, &fonts) {
            piece.draw(&mut picture, &fonts, Slope::Behind);
        }
        for piece in equations.pieces(whole[8], Point { x: 100, y: 100 }, Unit::Micas, &fonts) {
            if let Piece::Symbol(symbol, _) = piece {
                symbol.printed();
            }
        }
    }
}

/// Its numbers place lines anywhere at any width, so it is damaged more often.
#[test]
fn a_damaged_drawing_is_drawn_as_far_as_it_is_whole_and_never_a_panic() {
    let mut random = Random(0x510e_527f_ade6_82d1);
    // By how each begins.
    let point = made::Form::Point { dark: 0, at: [20.0, 30.0], width: 5.0 };
    let corners = [10.0, 40.0, 50.0, 40.0, 50.0, 0.0];
    let older = [
        made::Form::Outline { corners, width: 3.0 },
        made::Form::Line { ends: [10.0, 10.0, 200.0, 20.0], width: 2.0, tip: 0, dash: 9.0 },
        made::Form::Point { dark: 23, at: [50.0, 30.0], width: 20.0 },
        made::Form::Arc { corners, from: [10.0, 20.0], to: [30.0, 40.0], dash: 4.0 },
    ];
    let whole = [(made::every_form(), [0x04, 0x2A, 0, 3]), (made::diagram(&[point]), [0x04, 0x2A, 0, 3]), (made::older_illustration(made::Grid::Axes), [0xA7, 0x2E, 2, 0]), (made::older_drawing(&older, made::Grid::None), [0xA7, 0x2E, 2, 0])];
    let whole = whole.map(|(file, seal)| (file.windows(4).position(|w| w == seal).unwrap(), file));
    for (begins, whole) in whole.iter().cycle().take(6000) {
        let mut file = whole.clone();
        for _ in 0..1 + random.next() % 6 {
            let at = begins + random.next() as usize % (file.len() - begins);
            file[at] = random.next() as u8;
        }
        let kept: Vec<u16> = (0..random.next() % 80).map(|_| random.next() as u16 & 0x800F).collect();
        if let Ok(document) = Document::open(&file) {
            let document = document.with(&Beside::read(|_| Some(kept.clone())));
            let _ = document.draw(0, &Resources::default(), View::Printed);
            let _ = document.interpress(&Resources::default(), Printing { name: b"a", sender: b"b", colors: Colors::Black });
        }
    }
}

#[test]
fn globalview_for_x_draws_lines_and_areas_with_any_numbers_and_never_a_panic() {
    let mut random = Random(0x9b05_688c_2b3e_6c1f);
    let (mut picture, points) = (Picture::new(Size { width: 60, height: 40 }), Points::default());
    let area = Area { x: 4, y: 5, width: 50, height: 30 };
    for _ in 0..300 {
        let mut number = || match random.next() % 8 {
            0 => 1.0e30,
            1 => 0.0,
            2 => f32::MIN_POSITIVE,
            _ => f32::from(random.next() as i16) / 256.0,
        };
        let mut spot = || GvxScreen::spot([number(), number()], [0.0; 2]);
        let steps = vec![Step::Line(spot()), Step::Conic(spot(), spot(), spot()[0].abs() % 1.0), Step::Bezier(spot(), spot(), spot()), Step::Line(spot())];
        let mut path = Path { start: spot(), steps, closed: false };
        let (width, dashes) = (spot()[0], [spot()[0], spot()[1]]);
        let mut screen = GvxScreen::new(&mut picture, area, &points);
        for (cap, join, dashes) in [(Cap::Flat, Join::Cut, &dashes[..]), (Cap::Round, Join::Corner, &[]), (Cap::Square, Join::Cut, &[])] {
            screen.stroke(&path, Line { width, cap, join, dashes }, Ink::Line(Shade::BLACK));
            path.closed = !path.closed;
        }
        screen.fill(&path, Ink::White);
        screen.end(path.start, width, Ink::White);
    }
}

#[test]
fn a_damaged_disc_gives_up_what_is_whole_on_it_and_never_a_panic() {
    let mut random = Random(0x1f83_d9ab_fb41_bd6b);
    let mut packed = b"SZDD\x88\xF0'3A\0\0\x10\0\0".to_vec();
    packed.extend((0..2000).map(|_| random.next() as u8));
    let whole = [made::pictures(1, 10, 352), made::lexicon("fg-hi"), made::program(3, 2), packed, made::points(), made::widths(2, 300), made::icons(&[1, 2])].concat();
    assert_eq!(extract(&whole).len(), 5);
    for _ in 0..300 {
        let mut disc = whole.clone();
        for _ in 0..random.next() % 20 {
            let at = random.next() as usize % disc.len();
            disc[at] = random.next() as u8;
        }
        assert!(extract(&disc).len() <= 5);
    }
}

#[test]
fn a_file_of_nothing_but_beginnings_is_searched_in_a_moment() {
    let font = made::pictures(1, 10, 352);
    let begun = std::time::Instant::now();
    let mut heads = font[..28].repeat(100_000);
    // Each says that a million words are its own, and leads nowhere.
    for head in heads.as_chunks_mut::<28>().0 {
        head[20..24].copy_from_slice(&[0, 0, 0, 0x10]);
        head[26..].copy_from_slice(&[0x7F, 0xFF]);
    }
    assert!(extract(&heads).is_empty());
    assert!(extract(&b"SZDD\x88\xF0'3A\0\xFF\xFF\xFF\xFF".repeat(100_000)).is_empty());
    let icons = made::icons(&[1; 200]);
    assert!(extract(&icons[..1024].repeat(2000)).is_empty());
    assert!(begun.elapsed().as_secs() < 20);
}

#[test]
fn damaged_documents_of_the_860_are_refused_or_drawn_never_a_panic() {
    use super::x860::{tests::made, Document};
    let mut random = Random(0x510e_527f_ade6_82d1);
    let made = made::Made { tabs: &[(20, false), (30, true), (40, true)], justified: true, pitch: made::PROPORTIONAL, header: b"H \x88\x97", trailer: b"\x91#\x91T", ..made::PLAIN };
    let whole = made::page(made, b"a b\xA1\x96\x84c\x991\xAC2\x89\x85\x97\x91\"\x91d\x99e\x95\x91%\x91f\x9D2\x9C\x9F\x9E\x97");
    for _ in 0..400 {
        let mut file = [whole.as_slice(), &whole].concat();
        for _ in 0..random.next() % 12 {
            let at = random.next() as usize % file.len();
            file[at] = random.next() as u8;
        }
        if let Ok(document) = Document::open(&file) {
            for n in 0..document.pages() {
                let _ = document.text(n);
            }
            let _ = document.draw(random.next() as usize % document.pages());
        }
    }
}

#[test]
fn an_860_file_of_nothing_but_beginnings_is_opened_in_a_moment() {
    use super::x860::{tests::made, Document};
    let begun = std::time::Instant::now();
    let head = made::format(made::Made { header: &b"\x97".repeat(300_000), ..made::PLAIN });
    let files = [
        [head.as_slice(), &b"\x94".repeat(300_000)].concat(),
        [head.as_slice(), &b"\x900`@\xFD\x90a\x97".repeat(60_000)].concat(),
        made::page(made::PLAIN, &b"\x900`@\xFD".repeat(120_000)),
        made::page(made::PLAIN, &b"\x9C".repeat(600_000)),
        made::page(made::PLAIN, &b"\x97".repeat(600_000)),
        made::page(made::PLAIN, &b"\x99\x89\xA1".repeat(200_000)),
        made::page(made::Made { tabs: &[(20, true)], ..made::PLAIN }, &b"\x89".repeat(600_000)),
    ];
    for file in files {
        let document = Document::open(&file).unwrap();
        for n in [0, document.pages() - 1] {
            assert!(document.draw(n).is_ok() && document.text(n).is_ok());
        }
    }
    assert!(begun.elapsed().as_secs() < 20);
}
