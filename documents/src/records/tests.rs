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
    sorted_payments(form, true)
}

fn sorted_payments(form: Form, up: bool) -> Vec<u8> {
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
    let order = |count: u16, first: u16| {
        let mut words = numbers(form, &[22]);
        words.resize(22, 0);
        let (at, block) = match form {
            Form::Words => (8, 17),
            Form::Pairs => (10, 20),
        };
        words[at] = count;
        words[block] = first;
        words
    };
    let orders = {
        let mut words = vec![0; form.at(match form { Form::Words => 29, Form::Pairs => 27 })];
        words[0] = 0x2200;
        [words, numbers(form, &[3]), order(3, NONE), order(3, 3), order(0, NONE)].concat()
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
        block(form, RECORDS, &[(FIELDS, fields(form)), (0, records[0].clone()), (0, records[1].clone()), (0, records[2].clone())]),
        block(form, RECORDS, &[(OTHER, sorted)]),
    ];
    file(&blocks)
}

/// The texts of a view, row by row.
fn shown(records: &Records, view: usize) -> Vec<Vec<String>> {
    let string = |codes: &[u16]| codes.iter().map(|&code| char::from(code as u8)).collect::<String>();
    let view = &records.views[view];
    let names = view.columns.iter().map(|column| string(&records.fields[column.field].name)).collect();
    let rows = view.rows.iter().zip(1..).map(|(&record, number)| view.columns.iter().map(|column| string(&records.records[record][column.field].shown(number))).collect());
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
        let records = Records::read(&sorted_payments(form, false)).unwrap();
        let names: Vec<_> = shown(&records, 1).into_iter().map(|row| row[1].clone()).collect();
        assert_eq!(names, ["Name", "Smith", "Jones", "Baker"], "{form:?}");
    }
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
