use super::super::tests::made;
use super::*;

/// A sheet of these lines, ended as Xerox's software ends them.
fn sheet(lines: &[&str]) -> Sheet {
    let file: Vec<u8> = lines.iter().flat_map(|l| [l.as_bytes(), b"\xFF\0\r"].concat()).collect();
    Sheet::read(&file, Purpose::Window).unwrap()
}

fn cell(sheet: &Sheet, name: &str) -> String {
    let (name, _) = Name::read(name.as_bytes()).unwrap();
    let text = sheet.cells.get(&name).map(Cell::shown).unwrap_or_default();
    text.into_iter().map(|c| char::from(c as u8)).collect()
}

/// What a formula comes to, with 2, 3 and 7 in A1 to A3 and a word in A4.
fn comes_to(formula: &str) -> String {
    cell(&sheet(&[&format!(">B1:A:+{formula}"), ">A4:A:\"word", ">A3:A:#7", ">A2:A:#3", ">A1:A:#2"]), "B1")
}

#[test]
fn a_formula_is_worked_out_after_all_cells_are_there() {
    let sheet = sheet(&[">B1:A:+@SUM(A1...A3)", ">A3:A:#3", ">A2:A:+A1*2", ">A1:A:#1.5"]);
    assert_eq!(cell(&sheet, "B1"), "7.5");
}

#[test]
fn powers_go_before_products_and_products_before_sums() {
    assert_eq!(comes_to("2+3*2^3"), "26");
    assert_eq!(comes_to("(2+3)*2"), "10");
    assert_eq!(comes_to("-A1^2"), "4");
    assert_eq!(comes_to("7-2-1"), "4");
    assert_eq!(comes_to("1<2"), "TRUE");
    assert_eq!(comes_to("2 <> 2"), " FALSE");
}

#[test]
fn every_function_comes_to_what_it_says() {
    for (formula, value) in [
        ("@ABS(-3)", "3"),
        ("@INT(-2.7)", "-2"),
        ("@SQRT(9)", "3"),
        ("@LOG10(1000)", "3"),
        ("@LN(1)", "0"),
        ("@EXP(0)", "1"),
        ("@PI", "3.14159265359"),
        ("@COUNT(A1...A4)", "3"),
        ("@SUM(A1...A4,10)", "22"),
        ("@AVERAGE(A1...A3)", "4"),
        ("@MAX(A1...A3)", "7"),
        ("@MIN(A1...A3)", "2"),
        ("@CHOOSE(2,A1...A3)", "3"),
        ("@CHOOSE(9,A1...A3)", " NA"),
        ("@LOOKUP(5,A1...A3)", "0"),
        ("@LOOKUP(1,A1...A3)", " NA"),
        ("@NPV(1,A1...A2)", "1.75"),
        ("@IF(A1<A2,10,20)", "10"),
        ("@AND(A1<A2,@TRUE)", "TRUE"),
        ("@OR(A1>A2,@FALSE)", " FALSE"),
        ("@NOT(@FALSE)", "TRUE"),
        ("@ISNA(@NA)", "TRUE"),
        ("@ISERROR(1/0)", "TRUE"),
        ("@SIN(0)", "0"),
        ("@COS(0)", "1"),
        ("@TAN(0)", "0"),
        ("@ASIN(0)", "0"),
        ("@ACOS(0)", "1.5707963268"),
        ("@ATAN(0)", "0"),
        ("1/0", "ERROR"),
        ("@TRUE+1", "ERROR"),
        ("@NA+1", " NA"),
        ("@NA", "NA"),
    ] {
        assert_eq!(comes_to(formula), value, "{formula}");
    }
}

#[test]
fn a_formula_that_is_wrong_leaves_its_cell_empty() {
    for formula in ["2+", "@SUM(A1", "@NOSUCH(1)", "@ABS(1,2)", "ZZ1", "A1000"] {
        assert_eq!(comes_to(formula), "", "{formula}");
    }
}

#[test]
fn numbers_show_the_decimals_and_commas_asked_for() {
    let shown = |how: &str| cell(&sheet(&[&format!(">A1:A:{how}")]), "A1");
    assert_eq!(shown("#1234567.891"), "1234567.891");
    assert_eq!(shown("#0.05"), "5.E-2");
    assert_eq!(shown("/$O02#2.345"), "2.35");
    assert_eq!(shown("/$D02#2.349"), "2.34");
    assert_eq!(shown("/$U00#2.1"), "3");
    assert_eq!(shown("/$O02#5"), "5.00");
    assert_eq!(shown("/$O00#0.2"), "0");
    assert_eq!(shown("/$O00#-0.5"), "0");
    assert_eq!(shown("/F$/FT#1234567.5"), "1,234,567.50");
    assert_eq!(shown("/FT-1234"), "-1,234");
    // As Xerox's software has it.
    assert_eq!(shown("/FT-123"), "-,123");
    assert_eq!(shown("/F*#4"), "****");
    assert_eq!(shown("/AH$\\/AT each\\#4"), "$4 each");
}

#[test]
fn a_position_asked_for_goes_before_what_the_cell_holds() {
    // Of the quotes one is the file's and one the text's own, which isn't shown.
    let sheet = sheet(&[">D1:A:/VC\"b", ">C1:A:/VL#1", ">B1:A:#1", ">A1:A:\"\"\"a"]);
    let sides: Vec<_> = sheet.cells.values().map(|c| c.position).collect();
    assert_eq!(sides, [Position::Usual, Position::Usual, Position::Left, Position::Center]);
    assert_eq!(cell(&sheet, "A1"), "\"a");
}

#[test]
fn a_column_is_as_wide_as_its_file_says() {
    let sheet = sheet(&[">B1:/FW2968", ">A1:A:\"a"]);
    assert_eq!(sheet.columns()[..4], [0, 108, 192, 300]);
    assert_eq!(sheet.size().width, 30 + 5 * 108 + 84 + 1);
}

#[test]
fn a_file_that_holds_no_sheet_is_refused() {
    assert!(Sheet::read(b"plain words\r", Purpose::Window).is_err());
    assert!(Sheet::read(b"", Purpose::Window).is_ok());
}

/// The characters a sheet shows in A1, in a font 10 pixels wide.
fn shown_in_a1(line: &str) -> String {
    let mut fonts = crate::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    sheet(&[line]).text(&fonts).into_iter().map(|line| line.text).collect()
}

#[test]
fn a_number_wider_than_its_column_shows_as_two_arrows_and_a_text_as_its_first_words() {
    assert_eq!(shown_in_a1(">A1:A:#1234567890"), "1234567890");
    assert_eq!(shown_in_a1(">A1:A:#12345678901"), ">>");
    assert_eq!(shown_in_a1(">A1:A:\"one two three four"), "one two ");
    assert_eq!(shown_in_a1(">A1:A:\"unbrokenletters"), "unbrokenle");
}

#[test]
fn a_number_can_be_shown_as_so_many_stars() {
    assert_eq!(shown_in_a1(">A1:A:/F*#4"), "****");
    assert_eq!(shown_in_a1(">A1:A:/F*#-4"), "");
    assert_eq!(shown_in_a1(">A1:A:/F*#40"), "*********");
}

#[test]
fn a_space_may_stand_beyond_the_edge_and_hyphens_give_way_one_early() {
    assert_eq!(shown_in_a1(">A1:A:\"one23 five67"), "one23 ");
    assert_eq!(shown_in_a1(">A1:A:\"one two456 more"), "one two456 ");
    assert_eq!(shown_in_a1(">A1:A:\"----------------"), "---------");
}

/// A sheet's master, in a font 10 pixels wide.
fn printed(lines: &[&str]) -> Vec<u8> {
    let mut fonts = crate::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    let file: Vec<u8> = lines.iter().flat_map(|l| [l.as_bytes(), b"\r"].concat()).collect();
    Sheet::read(&file, Purpose::Paper).unwrap().interpress(&fonts)
}

/// How many times a master has these bytes.
fn count(master: &[u8], bytes: &[u8]) -> usize {
    master.windows(bytes.len()).filter(|w| *w == bytes).count()
}

#[test]
fn a_window_works_the_formulas_out_three_times_after_reading_and_paper_once() {
    assert_eq!(cell(&sheet(&[">A1:A:+A1+1"]), "A1"), "4");
    let file = b">A1:A:+A1+1\r";
    assert_eq!(cell(&Sheet::read(file, Purpose::Paper).unwrap(), "A1"), "2");
}

#[test]
fn a_hyphen_and_a_dollar_are_printed_as_the_characters_xerox_has_for_them() {
    let (master, plain) = (printed(&[">A1:A:\"a-$b"]), printed(&[">A1:A:\"ab"]));
    assert_eq!(count(&master, &[0xFF, 0x21, 0x3E]), 1);
    assert_eq!(count(&master, b"-"), count(&plain, b"-"));
    assert_eq!(count(&master, b"$"), 0);
}

#[test]
fn an_accent_is_a_string_of_its_own_unless_its_letter_has_it() {
    let mut fonts = crate::ScreenFonts::default();
    fonts.add(&made::system(10)).unwrap();
    let master = Sheet::read(b">A1:A:\"a\xC2)\r", Purpose::Paper).unwrap().interpress(&fonts);
    assert_eq!((count(&master, b"\xC2"), count(&master, b"\xC2)"), count(&master, b"a\xC2")), (1, 0, 0));
    let master = Sheet::read(b">A1:A:\"a\xC2e\r", Purpose::Paper).unwrap().interpress(&fonts);
    assert_eq!((count(&master, b"\xC2"), count(&master, b"\xFF\xF1\xB1")), (0, 1));
}

#[test]
fn what_is_in_use_goes_on_as_many_sheets_of_paper_as_it_needs() {
    let pages = |lines: &[&str]| count(&printed(lines), b"alpha");
    assert_eq!(pages(&[">C5:A:\"alpha"]), 1);
    let sides = printed(&[">A1:A:\"alpha", ">H46:A:\"omega"]);
    // Two sheets across and two down, though two of them hold only numbers.
    assert_eq!((count(&sides, b"alpha"), count(&sides, b"omega")), (1, 1));
    let begun = printed(&[">A1:A:\"alpha"]);
    let page = &begun[begun.windows(5).position(|w| w == b"alpha").unwrap() - 20..][..8];
    assert_eq!(count(&sides, page), 4);
}
