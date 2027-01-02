use super::super::letters::Letters;
use super::super::tests::made;
use super::super::{ScreenFonts, PAGE};
use super::*;

const NONE: u16 = 0xFFFF;
/// The words of a block.
const BLOCK: usize = 512;
/// The parts' numbers, and what an item is.
const TABLES: u16 = 0;
const VIEWS: u16 = 1;
const RECORDS: u16 = 2;
const FIELDS: u16 = 0x4000;
const OTHER: u16 = 0x5000;

/// Numbers as a form writes them. In the later one the high words are
/// noise, as they often are in Xerox's files.
fn numbers(form: Form, numbers: &[usize]) -> Vec<u16> {
    numbers.iter().flat_map(|&number| [number as u16, 0x5A5A].into_iter().take(form.at(1))).collect()
}

fn text(text: &str) -> Vec<u16> {
    text.as_bytes().chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0xFF)])).collect()
}

/// A field: its name, what it is, the number of its text or where it is in
/// a record, and its format.
fn field(form: Form, name: &str, sort: u16, at: usize, format: u16) -> Vec<u16> {
    let name = text(name);
    let end = form.at(13) + name.len();
    let mut words = numbers(form, &[end, end, end, end + 1, end + 1, 0, 0, 0, 0, at, at, 0, 3]);
    match form {
        Form::Words => words[5] = sort << 6,
        Form::Pairs => words[11] = sort << 7,
    }
    [words, name, vec![format]].concat()
}

/// A block of a page with these items, each with what it is.
fn block(form: Form, part: u16, items: &[(u16, Vec<u16>)]) -> Vec<u16> {
    let (head, each, first) = match form {
        Form::Words => (5, 3, 0),
        Form::Pairs => (6, 4, 1),
    };
    let mut words = vec![0; head + each * items.len()];
    words[first + 1] = 1 << 12 | (items.len() as u16) << 4 | part;
    words[first + 3] = NONE;
    words[first + 4] = NONE;
    for (index, (flags, item)) in items.iter().enumerate() {
        let entry = head + each * index;
        words[entry] = *flags;
        words[entry + each - 2] = words.len() as u16;
        words[entry + each - 1] = item.len() as u16;
        words.extend(item);
    }
    words.resize(BLOCK, 0);
    words
}

/// The fields of the payments, behind the software's own.
fn fields(form: Form) -> Vec<u16> {
    let texts = form.at(2);
    let all = [
        field(form, "", kind::RECORD, 0, 0),
        field(form, "", 0, 0, 0),
        field(form, "", 0, 0, 0),
        field(form, "", 0, 0, 0),
        field(form, "", 0, 0, 0),
        field(form, "AutoNumberingExtraField", kind::AMOUNT, texts, 0),
        field(form, "Name", kind::TEXT, 1, 0),
        field(form, "Paid", kind::AMOUNT, texts + 4, 0),
        field(form, "On", kind::DATE, texts + 8, 1),
        field(form, "Note", kind::TEXT, 2, 0),
    ];
    let mut at = form.at(1 + all.len());
    let mut head = vec![all.len()];
    for field in &all {
        head.push(at);
        at += field.len();
    }
    [numbers(form, &[form.at(1)]), numbers(form, &head), all.concat()].concat()
}

fn record(form: Form, name: &str, paid: [u16; 4], on: [u16; 2], note: &str) -> Vec<u16> {
    let name = text(name);
    let begins = form.at(2) + 10;
    [numbers(form, &[begins, begins + name.len()]), vec![0x8001, 0, 0, 0], paid.to_vec(), on.to_vec(), name, text(note)].concat()
}

/// The blocks as a file of workstation software other than GlobalView for X.
fn file(blocks: &[Vec<u16>]) -> Vec<u8> {
    [vec![0; PAGE], blocks.concat().iter().flat_map(|word| word.to_be_bytes()).collect()].concat()
}

/// A record file of three payments. Its first view has all fields, the
/// second one is sorted by name and has only the number, the name and the
/// date, and nothing passes the third one's filter.
pub fn payments(form: Form) -> Vec<u8> {
    made_payments(form, true, None)
}

/// The third view has never been sorted and has this filter.
pub fn filtered_payments(filter: &[u16]) -> Vec<u8> {
    made_payments(Form::Pairs, true, Some(filter))
}

fn made_payments(form: Form, up: bool, filter: Option<&[u16]>) -> Vec<u8> {
    let records = [
        record(form, "Smith", [0x2011, 0x2500, 0, 0], [0x050F, 1990], "two\x1Dlines"),
        record(form, "Jones", [0x6002, 0, 0, 0], [0, 0], ""),
        record(form, "Baker", [0x8001, 0, 0, 0], [0x0B1F, 1989], "x"),
    ];
    // Sorted by the name, up or down; only the second one is.
    let view = |shown: [bool; 5], up: bool| {
        let list = form.at(4);
        let key = match form {
            Form::Words => vec![6, up.into()],
            Form::Pairs => vec![6, 0, 0x5A5A, up.into()],
        };
        let widths = [30, 60, 50, 150, 60];
        let columns = [false; 5].into_iter().zip([0; 5]).chain(shown.into_iter().zip(widths)).flat_map(|(shown, width)| match form {
            Form::Words => vec![u16::from(shown) << 15 | width],
            Form::Pairs => vec![shown.into(), width],
        });
        [numbers(form, &[0, 0, list, list + form.at(1) + 10 * form.at(1)]), numbers(form, &[10]), columns.collect(), numbers(form, &[1, form.at(2)]), key].concat()
    };
    let order = |count: u16, first: u16, place: [u16; 2]| {
        let mut words = numbers(form, &[22]);
        words.resize(22, 0);
        let (filter, at, block) = match form {
            Form::Words => (4, 8, 17),
            Form::Pairs => (6, 10, 20),
        };
        words[filter..filter + 2].copy_from_slice(&place);
        words[at] = count;
        words[block] = first;
        words
    };
    let orders = {
        let mut words = vec![0; form.at(match form { Form::Words => 29, Form::Pairs => 27 })];
        words[0] = 0x2200;
        [words, numbers(form, &[3]), order(3, NONE, [NONE; 2]), order(3, 3, [NONE; 2]), order(filter.is_some().into(), NONE, [2, 4])].concat()
    };
    // Baker, Jones, Smith: items 3, 2 and 1 of the records' block.
    let sorted = {
        let (count, begins, after) = match form {
            Form::Words => (4, 5, 3),
            Form::Pairs => (10, 12, 8),
        };
        let mut words = vec![0; begins + form.at(3)];
        words[after] = NONE;
        words[count] = 3;
        for (index, item) in [3, 2, 1].into_iter().enumerate() {
            words[begins + form.at(index)] = words.len() as u16;
            words.extend(match form {
                Form::Words => vec![0x0201, item, 0, 2, item],
                Form::Pairs => vec![2, 0, 4, 0, item, 0, 2, item],
            });
        }
        words
    };
    let blocks = [
        block(form, TABLES, &[(OTHER, orders)]),
        block(form, VIEWS, &[(OTHER, view([true; 5], true)), (OTHER, view([true, true, false, true, false], up)), (OTHER, view([true; 5], true))]),
        block(form, RECORDS, &[(FIELDS, fields(form)), (0, records[0].clone()), (0, records[1].clone()), (0, records[2].clone()), (0x2000, filter.unwrap_or_default().to_vec())]),
        block(form, RECORDS, &[(OTHER, sorted)]),
    ];
    file(&blocks)
}

/// The texts of a view, row by row.
fn shown(records: &Records, view: usize) -> Vec<Vec<String>> {
    let string = |codes: &[u16]| codes.iter().map(|&code| char::from(code as u8)).collect::<String>();
    let view = &records.views[view];
    let names = view.columns.iter().map(|column| string(&records.fields[column.field].name)).collect();
    let rows = view.rows.iter().zip(1..).map(|(&record, number)| view.columns.iter().map(|column| string(&records.shown(record, column.field, number))).collect());
    std::iter::once(names).chain(rows).collect()
}

#[test]
fn a_record_file_reads_the_same_in_both_forms() {
    for form in [Form::Words, Form::Pairs] {
        let records = Records::read(&payments(form)).unwrap();
        assert_eq!(shown(&records, 0), [
            ["No.", "Name", "Paid", "On", "Note"],
            ["1", "Smith", "12.5", "June 15, 1990", "two\x1Dlines"],
            ["2", "Jones", "-2", "", ""],
            ["3", "Baker", "", "December 31, 1989", "x"],
        ], "{form:?}");
    }
}

#[test]
fn a_sorted_view_has_its_own_order_and_numbers_and_a_filter_may_leave_nothing() {
    for form in [Form::Words, Form::Pairs] {
        let records = Records::read(&payments(form)).unwrap();
        assert_eq!(shown(&records, 1), [["No.", "Name", "On"], ["1", "Baker", "December 31, 1989"], ["2", "Jones", ""], ["3", "Smith", "June 15, 1990"]], "{form:?}");
        assert_eq!(shown(&records, 2).len(), 1, "{form:?}");
        assert_eq!(records.view(3), Err(DocumentError::NoSuchPage));
    }
}

#[test]
fn a_view_whose_first_key_goes_down_is_the_stored_order_backwards() {
    for form in [Form::Words, Form::Pairs] {
        let records = Records::read(&made_payments(form, false, None)).unwrap();
        let names: Vec<_> = shown(&records, 1).into_iter().map(|row| row[1].clone()).collect();
        assert_eq!(names, ["Name", "Smith", "Jones", "Baker"], "{form:?}");
    }
}

/// The parts of a filter as List Manager numbers them.
const BOTH: usize = 0;
const EITHER: usize = 1;
const NOT: usize = 2;
const ASKS: usize = 4;
/// The fields of the payments.
const NAME: u16 = 6;
const PAID: u16 = 7;
const ON: u16 = 8;
const NOTE: u16 = 9;
/// "Anything" within a text.
const ANY: &[u8] = b"\xFF\xF0\xE3\xFF\x00";

/// A filter that asks something of a field; `kind` is 2 for a text, 3 for an
/// amount and 4 for a date.
fn asks(field: u16, kind: usize, value: &[u16]) -> Vec<u16> {
    let form = Form::Pairs;
    [numbers(form, &[ASKS, 8, kind, 9]), vec![field], numbers(form, &[2 * value.len()]), value.to_vec()].concat()
}

fn asks_text(field: u16, flags: u16, low: &[u8], high: &[u8]) -> Vec<u16> {
    let mut bytes = [low, high].concat();
    bytes.resize(bytes.len().next_multiple_of(2), 0);
    let text = bytes.chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
    asks(field, 2, &[vec![flags, low.len() as u16, high.len() as u16], text].concat())
}

/// A filter made of others. Their places count from its own beginning.
fn joined(part: usize, filters: &[Vec<u16>]) -> Vec<u16> {
    let form = Form::Pairs;
    let mut at = form.at(1 + filters.len());
    let mut all = numbers(form, &[part]);
    let mut behind = Vec::new();
    for filter in filters {
        all.extend(numbers(form, &[at]));
        let mut filter = filter.clone();
        let places: &[usize] = if usize::from(filter[0]) == ASKS { &[1, 3] } else { &[1, 2] };
        places.iter().for_each(|&place| filter[2 * place] += at as u16);
        at += filter.len();
        behind.extend(filter);
    }
    [all, behind].concat()
}

/// The name begins with "b", or it was not paid in May 1990 between 1 and
/// 12.5.
pub fn some_filter() -> Vec<u16> {
    let paid = joined(BOTH, &[asks(PAID, 3, &[0, 0x2001, 0, 0, 0, 0x2011, 0x2500, 0, 0]), asks(ON, 4, &[0, 0x0501, 1990, 0x051F, 1990])]);
    joined(EITHER, &[asks_text(NAME, 0, &[b"b", ANY].concat(), b""), joined(NOT, &[paid])])
}

#[test]
fn a_view_that_was_never_sorted_leaves_out_what_its_filter_does() {
    const OUTSIDE: u16 = 0x8000;
    let names = |filter: &[u16]| {
        let records = Records::read(&filtered_payments(filter)).unwrap();
        shown(&records, 2)[1..].iter().map(|row| row[1].clone()).collect::<Vec<_>>()
    };
    let paid = |outside: u16| asks(PAID, 3, &[outside, 0x2001, 0, 0, 0, 0x2011, 0x2500, 0, 0]);
    let on = asks(ON, 4, &[0, 0x0501, 1990, 0x051E, 1990]);
    let like_b = asks_text(NAME, 0, &[b"b", ANY].concat(), b"");
    // Small and capital letters are the same, and both ends belong to it.
    assert_eq!(names(&asks_text(NAME, 0, b"jONES", b"")), ["Jones"]);
    assert_eq!(names(&asks_text(NAME, 1, b"baker", b"jones")), ["Jones", "Baker"]);
    assert_eq!(names(&asks_text(NAME, 1, b"k", b"")), ["Smith"]);
    assert_eq!(names(&like_b), ["Baker"]);
    assert_eq!(names(&asks_text(NAME, 0, &[ANY, b"e", ANY].concat(), b"")), ["Jones", "Baker"]);
    assert_eq!(names(&paid(0)), ["Smith"]);
    assert_eq!(names(&on), ["Smith"]);
    // What has nothing is outside of everything.
    assert_eq!(names(&paid(1)), ["Jones", "Baker"]);
    assert_eq!(names(&asks_text(NOTE, 0, b"", b"")), ["Smith", "Baker"]);
    assert_eq!(names(&asks_text(NOTE, OUTSIDE, b"", b"")), ["Jones"]);
    assert_eq!(names(&joined(EITHER, &[like_b.clone(), on.clone()])), ["Smith", "Baker"]);
    assert_eq!(names(&joined(BOTH, &[like_b.clone(), on])), [""; 0]);
    assert_eq!(names(&joined(NOT, &[like_b])), ["Smith", "Jones"]);
    // One that is not understood leaves nothing out.
    assert_eq!(names(&[9, 0]).len(), 3);
    assert_eq!(names(&[NOT as u16, 0, 0, 0]).len(), 3);
}

#[test]
fn a_file_of_globalview_for_x_has_no_page_before_its_blocks() {
    let file = payments(Form::Pairs);
    assert_eq!(Records::read(&file[PAGE..]), Records::read(&file));
}

#[test]
fn rows_are_as_high_as_their_longest_text_and_the_line_under_the_names_is_thick() {
    let mut fonts = ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    let records = Records::read(&payments(Form::Words)).unwrap();
    // Five columns, each with 6 pixels around its text; the names, the
    // empty row and three records, the first of them two lines high.
    let size = records.size(&fonts, 2).unwrap();
    assert_eq!((size.width, size.height), (350 + 5 * 6 + 2, 2 * 22 + 2));
    let picture = records.draw(&fonts, 0).unwrap();
    let black = |x: usize, y: usize| picture.pixels[y * picture.size.width as usize + x] == [0; 3];
    let lines: Vec<usize> = (0..picture.size.height as usize).filter(|&y| black(3, y)).collect();
    assert_eq!(lines[..6], [0, 1, 22, 23, 24, 25]);
    assert_eq!(lines[6..10], [44, 45, 82, 83]);
}

/// The operators of a view's master, without the numbers before them.
fn printed(records: &Records, view: usize) -> Vec<u8> {
    let mut fonts = ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    records.interpress(&fonts, view).unwrap()
}

#[test]
fn a_printed_line_ends_where_it_does_on_the_screen_or_earlier_where_it_is_wider_on_paper() {
    let lines = |paper: u16, text: &str| {
        let mut fonts = ScreenFonts::default();
        fonts.add(&made::of_the_workstation(made::pictures(1, 10, paper))).unwrap();
        let text: Vec<u16> = text.encode_utf16().collect();
        printing::printed(Letters::new(&fonts), &text, 50).iter().map(|line| String::from_utf16_lossy(line)).collect::<Vec<_>>()
    };
    let narrow = 200;
    assert_eq!(lines(narrow, "1234567"), ["12345", "67"]);
    assert_eq!(lines(narrow, "12345,67"), ["1234", "5,67"]);
    assert_eq!(lines(narrow, "ab cd efg"), ["ab cd ", "efg"]);
    // The space behind a word has to fit on paper.
    let wide = 340;
    assert_eq!(lines(wide, "ab cd efg"), ["ab ", "cd ", "efg"]);
}

/// How often bytes are in others.
fn count(all: &[u8], bytes: &[u8]) -> usize {
    all.windows(bytes.len()).filter(|part| *part == bytes).count()
}

#[test]
fn a_view_is_printed_on_upright_paper_when_it_is_narrow_enough_and_goes_on_a_new_page_with_its_names() {
    const ROTATE: [u8; 2] = [0xA0, 163];
    const SHOW: u8 = 0x80 | 22;
    let mut records = Records::read(&payments(Form::Words)).unwrap();
    let page = printed(&records, 0);
    assert_eq!(count(&page, &ROTATE), 0);
    records.views[0].columns[0].width = 400;
    assert_eq!(count(&printed(&records, 0), &ROTATE), 1);
    // 612 points high, 34 left free on both sides: 59 for the names, then
    // 21 for each record, and the last one's line.
    let one = records.views[0].rows[1];
    records.views[0].rows = vec![one; 25];
    let names = |master: &[u8]| count(master, &[b'N', b'a', b'm', b'e', SHOW]);
    assert_eq!(names(&printed(&records, 0)), 1);
    records.views[0].rows.push(one);
    assert_eq!(names(&printed(&records, 0)), 2);
}

#[test]
fn a_view_without_records_is_not_printed_and_one_without_fields_not_opened() {
    let mut records = Records::read(&payments(Form::Words)).unwrap();
    let fonts = ScreenFonts::default();
    records.views[0].rows.clear();
    assert!(!records.prints(0) && records.prints(1));
    assert_eq!(records.interpress(&fonts, 0), Err(DocumentError::NoSuchPage));
    records.fields.truncate(HIDDEN);
    assert_eq!(records.size(&fonts, 1), Err(DocumentError::NoFields));
}

#[test]
fn records_with_more_text_than_the_file_is_long_are_refused() {
    let form = Form::Words;
    let long = record(form, &"x".repeat(180), [0; 4], [0; 2], "");
    let mut records = block(form, RECORDS, &[vec![(FIELDS, fields(form))], vec![(0, vec![0]); 50], vec![(0, long)]].concat());
    // All of them are in the last one's place.
    for item in 1..51 {
        records.copy_within(5 + 3 * 51..5 + 3 * 52, 5 + 3 * item);
    }
    assert_eq!(Records::read(&file(&[block(form, TABLES, &[(OTHER, vec![0])]), records])), Err(DocumentError::TooLarge));
}
