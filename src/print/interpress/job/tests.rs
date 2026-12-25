use super::super::writer::Master;
use super::super::{op::*, seq};
use super::*;

/// A page's dots, and how it was printed.
struct Sheet {
    dots: Raster,
    paper: &'static str,
    plex: Plex,
}

/// A printer with Letter, Legal and A4.
fn request() -> Request {
    Request { papers: vec![Paper::LETTER, Paper::LEGAL, Paper::A4], ..Request::plain(Paper::LETTER) }
}

fn print_with(m: Master, request: &Request, files: &[(&str, Vec<u8>)]) -> Result<(Vec<Vec<Sheet>>, Printed, usize)> {
    let fonts = FontLibrary::default();
    let find = |name: &str| files.iter().find(|(n, _)| *n == name).map(|(_, d)| d.clone());
    let env = Environment { fonts: &fonts, medium: Medium::LETTER, colors: Colors::Black, canvas: CanvasPixels::AsSent, files: &find, values: &|_, _| None };
    let mut images = Vec::new();
    let printed = print(&m.0, &env, request, &mut |p| images.push(p.raster))?;
    let sheet = |s: &Side| Sheet { dots: images[s.image].clone(), paper: s.paper.name, plex: s.plex };
    let copies = printed.copies.iter().map(|c| c.iter().map(sheet).collect()).collect();
    Ok((copies, printed, images.len()))
}

/// Printed as asked, without a complaint.
fn copies(m: Master, request: &Request) -> Vec<Vec<Sheet>> {
    let (copies, printed, _) = print_with(m, request, &[]).unwrap();
    assert_eq!(told(&printed), [""; 0]);
    copies
}

fn told(p: &Printed) -> Vec<String> {
    p.warnings.iter().map(Warning::to_string).collect()
}

/// A property vector of `items`, each its name and what makes its value.
type Item<'a> = (&'a str, &'a dyn Fn(Master) -> Master);

fn vector_of(m: Master, items: &[Item]) -> Master {
    items.iter().fold(m, |m, (name, value)| value(m.id(name))).n(items.len() as i32 * 2).op(MAKEVEC)
}

fn numbers(m: Master, n: &[i32]) -> Master {
    n.iter().fold(m, |m, &n| m.n(n)).n(n.len() as i32).op(MAKEVEC)
}

fn string(m: Master, s: &str) -> Master {
    m.string(s)
}

/// A master whose instructions body leaves `items`, up to its preamble.
fn asking(items: &[Item]) -> Master {
    vector_of(Master::new().op(LBRACE), items).op(RBRACE).op(BEGIN).op(LBRACE).op(RBRACE)
}

/// A page with a square of 100 dots `x` hundreds from the left.
fn at(m: Master, x: i32) -> Master {
    square(m.op(LBRACE), x).op(RBRACE)
}

fn square(m: Master, x: i32) -> Master {
    m.r(254 * x, 30_000).r(254, 30_000).r(254, 30_000).r(254, 30_000).op(MASKRECTANGLE)
}

/// How far from the left and the bottom the ink on a sheet begins, in dots.
fn ink(s: &Sheet) -> Option<(usize, usize)> {
    let d = &s.dots;
    let dots = || (0..d.height).flat_map(|y| (0..d.width).map(move |x| (x, y))).filter(|&(x, y)| d.get(x, y));
    Some((dots().map(|(x, _)| x).min()?, d.height - 1 - dots().map(|(_, y)| y).max()?))
}

fn squares(copy: &[Sheet]) -> Vec<usize> {
    copy.iter().map(|s| ink(s).map_or(0, |(x, _)| x.div_ceil(100))).collect()
}

#[test]
fn a_master_says_how_often_and_which_of_its_pages_print_and_the_request_comes_first() {
    let select = |m| numbers(m, &[1, 1, 1, 0, 1, 1]);
    let pages = |m: Master| {
        let m = numbers(m.n(1), &[2, 1, 1, 0]);
        numbers(m.n(9), &[1, 0, 1, 1, 1, 0]).n(4).op(MAKEVEC)
    };
    let master = || at(at(at(asking(&[("copySelect", &select), ("pageSelect", &pages)]), 1), 2), 3).op(END);
    let printed = |r| copies(master(), &r).iter().map(|c| squares(c)).collect::<Vec<_>>();
    // The second copy is not printed; the third is another selection.
    assert_eq!(printed(request()), [vec![1, 2], vec![2]]);
    assert_eq!(printed(Request { copies: Some(2), ..request() }), [vec![1, 2], vec![2]]);
    // The request's pages narrow the master's.
    assert_eq!(printed(Request { copies: Some(1), pages: Some((2, 3)), ..request() }), [vec![2]]);
}

#[test]
fn copies_alike_are_imaged_once_and_ifcopy_makes_them_differ() {
    let two = Request { copies: Some(2), ..request() };
    let (alike, _, images) = print_with(at(asking(&[]), 1).op(END), &two, &[]).unwrap();
    assert_eq!((alike.len(), images), (2, 1));
    // 2: square 5 is on the second copy only.
    let name = |m: Master| m.n(1).id("file").n(1).id("reader").n(4).op(MAKEVEC);
    let m = asking(&[("copyName", &name)]).op(LBRACE);
    let test = |m: Master| m.op(MAKESIMPLECO).op(LBRACE).id("reader").op(EQ).op(EXCH).op(POP).op(RBRACE);
    let m = square(test(m).op(IFCOPY).op(LBRACE), 5).op(RBRACE).op(RBRACE).op(END);
    let (differ, printed, images) = print_with(m, &two, &[]).unwrap();
    assert_eq!((told(&printed).as_slice(), images), (&[][..], 2));
    assert_eq!(differ.iter().map(|c| squares(c)).collect::<Vec<_>>(), [[0], [5]]);
}

#[test]
fn the_request_then_the_master_then_the_printer_says_on_how_many_sides() {
    let duplex = |m: Master| m.id("duplex");
    let sides = |m: Master, r: &Request| copies(at(m, 1).op(END), r)[0][0].plex;
    let own = Request { own_plex: Plex::TumbleDuplex, ..request() };
    assert_eq!(sides(asking(&[]), &own), Plex::TumbleDuplex);
    assert_eq!(sides(asking(&[("plex", &duplex)]), &own), Plex::Duplex);
    assert_eq!(sides(asking(&[("plex", &duplex)]), &Request { plex: Some(Plex::Simplex), ..own }), Plex::Simplex);
}

#[test]
fn a_shifted_image_moves_from_the_binding_on_both_sides_of_a_sheet() {
    let shift = |m: Master| m.r(254, 100_000);
    let of = |plex: &'static str| {
        let m = asking(&[("xImageShift", &shift), ("yImageShift", &shift), ("plex", &move |m: Master| m.id(plex))]);
        copies(at(at(m, 3), 3).op(END), &request())[0].iter().map(|s| ink(s).unwrap()).collect::<Vec<_>>()
    };
    let (x, y) = (300, 100);
    assert_eq!(of("duplex"), [(x + 30, y), (x - 30, y)]);
    assert_eq!(of("tumbleDuplex"), [(x, y - 30), (x, y + 30)]);
    assert_eq!(of("simplex"), [(x + 30, y - 30), (x + 30, y - 30)]);
}

#[test]
fn some_pages_print_only_two_sided() {
    let but_the_second = |m| numbers(m, &[1, 1, 1, 0, 9, 1]);
    let m = || at(at(at(asking(&[("onSimplex", &but_the_second)]), 1), 2), 3).op(END);
    assert_eq!(squares(&copies(m(), &request())[0]), [1, 3]);
    assert_eq!(squares(&copies(m(), &Request { plex: Some(Plex::Duplex), ..request() })[0]), [1, 2, 3]);
}

#[test]
fn each_page_is_printed_on_the_medium_it_selects_or_the_printers_own_with_a_warning() {
    let media = |m: Master| {
        let named = |m: Master, name: &'static str| vector_of(m, &[("mediumName", &move |m: Master| m.id("Xerox").id(name).n(2).op(MAKEVEC))]);
        named(named(named(m, "usLetter"), "a4"), "a3").n(3).op(MAKEVEC)
    };
    let select = |m: Master| numbers(m.n(1), &[1, 1, 1, 0, 1, 2, 1, 7]).n(2).op(MAKEVEC);
    let m = at(at(at(at(asking(&[("media", &media), ("mediaSelect", &select)]), 1), 2), 3), 4).op(END);
    let (copies, printed, _) = print_with(m.clone(), &request(), &[]).unwrap();
    assert_eq!(copies[0].iter().map(|s| s.paper).collect::<Vec<_>>(), ["A4", "Letter", "Letter", "Letter"]);
    assert_eq!(copies[0][0].dots.height, 3508);
    assert_eq!(told(&printed), ["the printer has no xerox/a3: printed on its own paper", "page 4: there is no medium 7: printed on the first"]);
    let legal = print_with(at(asking(&[("media", &media)]), 1).op(END), &Request { paper: Some(Paper::LEGAL), ..request() }, &[]).unwrap();
    assert_eq!(legal.0[0][0].paper, "Legal", "the request's comes first");
}

#[test]
fn a_contents_instructions_hold_for_it_and_what_is_in_it() {
    let of = |m: Master, items: &[Item]| vector_of(m.op(CONTENTINSTRUCTIONS).op(LBRACE), items).op(RBRACE);
    let second_copy = |m| numbers(m, &[1, 0, 9, 1]);
    let every_copy = |m| numbers(m, &[9, 1]);
    let duplex = |m: Master| m.id("duplex");
    let m = at(asking(&[]), 1);
    let m = of(m, &[("contentPageSelect", &second_copy), ("contentPlex", &duplex)]).op(BEGIN).op(LBRACE).op(RBRACE);
    let m = at(of(at(m, 2), &[("contentPageSelect", &every_copy)]), 3).op(END);
    let m = at(m, 4).op(END);
    let printed = copies(m.clone(), &Request { copies: Some(2), ..request() });
    assert_eq!(printed.iter().map(|c| squares(c)).collect::<Vec<_>>(), [vec![1, 3, 4], vec![1, 2, 3, 4]]);
    assert_eq!(printed[1].iter().map(|s| s.plex).collect::<Vec<_>>(), [Plex::Simplex, Plex::Duplex, Plex::Duplex, Plex::Simplex]);
    let asked = copies(m, &Request { copies: Some(2), plex: Some(Plex::Simplex), ..request() });
    assert!(asked[1].iter().all(|s| s.plex == Plex::Simplex), "the request's comes first");
}

#[test]
fn a_page_its_instructions_forget_is_not_printed_and_said_so() {
    let one = |m: Master| numbers(m.n(9), &[1, 1]).n(2).op(MAKEVEC);
    let (copies, printed, _) = print_with(at(at(asking(&[("pageSelect", &one)]), 1), 2).op(END), &request(), &[]).unwrap();
    assert_eq!(squares(&copies[0]), [1]);
    assert_eq!(told(&printed), ["page 2: the printing instruction pageSelect says nothing of copy 1, page 2"]);
}

#[test]
fn an_instruction_of_the_wrong_kind_is_left_out_and_an_unknown_one_passed_over() {
    let wrong = |m: Master| m.n(3);
    let (copies, printed, _) = print_with(at(asking(&[("copySelect", &wrong), ("ourOwn", &wrong)]), 1).op(END), &request(), &[]).unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!(told(&printed), ["before page 1: the printing instruction copySelect is not what it should be: a number"]);
}

#[test]
fn an_instructions_body_that_fails_leaves_the_requests_and_one_can_read_those() {
    let two = Request { copies: Some(2), ..request() };
    let fails = Master::new().op(LBRACE).op(ADD).op(RBRACE).op(BEGIN).op(LBRACE).op(RBRACE);
    let (copies, printed, _) = print_with(at(fails, 1).op(END), &two, &[]).unwrap();
    assert_eq!((copies.len(), told(&printed).len()), (2, 1), "{:?}", told(&printed));
    // docName is what the request's copySelect says: 2 copies, so "\u{2}\u{1}".
    let reads = Master::new().op(LBRACE).op(DUP).id("copySelect").op(GETP).op(EXCH).op(POP);
    let m = reads.id("docName").op(EXCH).n(2).op(MAKEVEC).op(RBRACE).op(BEGIN).op(LBRACE).op(RBRACE);
    let (_, printed, _) = print_with(at(m, 1).op(END), &two, &[]).unwrap();
    assert_eq!((told(&printed).as_slice(), printed.instructions.about.name.as_str()), (&[][..], "\u{2}\u{1}"));
}

#[test]
fn what_a_master_says_of_itself_is_kept_for_its_break_page() {
    let terse = |m: Master| m.id("terse");
    let staple = |m: Master| m.id("Xerox").id("cornerStaple").n(2).op(MAKEVEC);
    let m = asking(&[("docName", &|m| string(m, "Memo")), ("docCreator", &|m| string(m, "Ada")), ("docStartMessage", &|m| string(m, "Blue paper")), ("breakPageType", &terse), ("finishing", &staple)]);
    let (_, printed, _) = print_with(at(m, 1).op(END), &request(), &[]).unwrap();
    let i = &printed.instructions;
    assert_eq!((i.about.name.as_str(), i.about.creator.as_str(), i.about.start_message.as_str()), ("Memo", "Ada", "Blue paper"));
    assert_eq!(i.break_page, Some(BreakPage::Said(crate::print::settings::Detail::Terse)));
    assert_eq!(told(&printed), ["before page 1: the document asks to be stapled, which the printer does not do"]);
}

#[test]
fn files_are_inserted_by_the_names_the_instructions_give_them() {
    let one = |x| square(Master::new().op(BEGIN), x).op(END).0;
    let files = [("Real", one(2)), ("Other", one(4)), ("Mine", one(6))];
    let pair = |given: &'static str, actual: &'static str| move |m: Master| m.string(given).string(actual).n(2).op(MAKEVEC).n(1).op(MAKEVEC);
    let map = pair("Form", "Real");
    let inner = pair("Local", "Form");
    let insert = |m: Master, name: &str| m.op(LBRACE).insert(name).op(RBRACE);
    let m = insert(insert(asking(&[("insertFileMapping", &map)]), "Form"), "Other");
    let m = vector_of(m.op(CONTENTINSTRUCTIONS).op(LBRACE), &[("contentInsertFileMapping", &inner)]).op(RBRACE);
    let (copies, printed, _) = print_with(insert(m, "Local").op(END), &request(), &files).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![2, 4, 2], 0));
    // Interpress 2.1 lists the files it uses, a pair being two names.
    let uses = |m: Master| m.string("Other").string("Form").string("Mine").n(2).op(MAKEVEC).n(2).op(MAKEVEC);
    let (copies, printed, _) = print_with(insert(asking(&[("insertFileUses", &uses)]), "Form").op(END), &request(), &files).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![6], 0));
}

#[test]
fn a_master_error_goes_on_at_the_unmark0_that_answers_the_last_mark() {
    let failing = |m: Master| m.n(0).op(MARK).op(ADD).string("never seen").op(UNMARK0);
    let m = square(failing(asking(&[]).op(LBRACE)), 2).op(RBRACE).op(END);
    let (copies, printed, _) = print_with(m, &request(), &[]).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![2], 1), "{:?}", told(&printed));
    // Without one the page ends there, and the next is printed.
    let m = square(asking(&[]).op(LBRACE), 1).op(ADD);
    let m = at(square(m, 3).op(RBRACE), 4).op(END);
    let (copies, printed, _) = print_with(m, &request(), &[]).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![1, 4], 1));
    // A mark set outside a composed operator is not its own to answer.
    let body = |m: Master| m.n(0).op(MARK).op(MAKESIMPLECO).op(LBRACE).op(ADD).op(UNMARK0).op(RBRACE).op(DO).op(UNMARK0);
    let m = square(body(asking(&[]).op(LBRACE)), 5).op(RBRACE).op(END);
    let (copies, printed, _) = print_with(m, &request(), &[]).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![5], 1), "{:?}", told(&printed));
}

#[test]
fn a_font_of_interpress_2_1_is_operators_that_move_the_position_themselves() {
    // Character 65 is a square as wide as the font is high, and moves by 2.
    let glyph = |m: Master| m.op(MAKESIMPLECO).op(LBRACE).n(0).n(0).n(1).n(1).op(MASKRECTANGLE).n(2).n(0).op(SETXYREL).op(RBRACE);
    let m = asking(&[]).op(LBRACE);
    let m = glyph(m.id("operators")).n(65).n(65).op(MAKEVECLU).n(2).op(MAKEVEC).op(MAKEFONT);
    let m = m.r(254, 30_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = m.r(254, 30_000).r(254, 30_000).op(SETXY).string("AA").op(SHOW).op(RBRACE).op(END);
    let (copies, printed, _) = print_with(m, &request(), &[]).unwrap();
    assert_eq!(told(&printed), [""; 0]);
    let d = &copies[0][0].dots;
    let row: Vec<bool> = [150, 250, 350, 450].iter().map(|&x| d.get(x, d.height - 150)).collect();
    assert_eq!(row, [true, false, true, false]);
}

#[test]
fn what_cannot_be_imaged_as_said_is_told_by_its_class() {
    let class = |body: &dyn Fn(Master) -> Master| {
        let (_, printed, _) = print_with(body(asking(&[]).op(LBRACE)).op(RBRACE).op(END), &request(), &[]).unwrap();
        printed.warnings.iter().map(|w| w.class).collect::<Vec<_>>()
    };
    let point = |m: Master| m.n(0).n(0).op(MOVETO).n(0).op(LINETOX);
    assert_eq!(class(&|m| point(m).op(MASKSTROKE)), [Class::AppearanceError], "a square end without a direction");
    let dashed = |dashes: &'static [i32]| class(&move |m| numbers(m.n(0).n(0).op(MOVETO).n(1).op(LINETOX), dashes).n(0).n(1).op(MASKDASHEDSTROKE));
    assert_eq!([dashed(&[1, 1]), dashed(&[0, 0]), dashed(&[1, -1])], [vec![], vec![Class::MasterError], vec![Class::MasterError]]);
    assert_eq!(class(&|m| m.id("Xerox").id("adaptive").n(2).op(MAKEVEC).op(FINDDECOMPRESSOR)), [Class::MasterError]);
    assert_eq!(class(&|m| m.id("Xerox").id("no such").n(2).op(MAKEVEC).op(FINDCOLOR).op(POP)), [Class::MasterWarning, Class::AppearanceError], "not spelled as an identifier");
    assert_eq!(class(&|m| m.id("Xerox").id("nosuch").n(2).op(MAKEVEC).op(FINDCOLOR).op(POP)), [Class::AppearanceError]);
}

/// Both ways a master holds a CCITT-4 picture: a sequence of its own type,
/// and a vector given to the decompressor.
#[test]
fn a_ccitt_4_picture_is_imaged() {
    // Eight pixels, two black in their middle, then the same line again.
    let coded = [0, 8, 0, 1, 0b0011_0001, 0b1111_1000, 0b0000_0000, 0b1000_0000, 0b0000_1000, 0];
    let sequence = |m: Master| m.seq(seq::CCITT4_PIXEL_VECTOR, &coded);
    let applied = |m: Master| {
        let words = coded.chunks(2).map(|c| i32::from(c[0]) << 8 | i32::from(c[1])).collect::<Vec<_>>();
        numbers(m, &words).id("Xerox").id("ccitt-4").n(2).op(MAKEVEC).op(FINDDECOMPRESSOR).op(DO)
    };
    let pictures: [&dyn Fn(Master) -> Master; 2] = [&sequence, &applied];
    for picture in pictures {
        // Turned so its lines run along the page: 2 of 8 pixels, each 100 dots.
        let m = asking(&[]).op(LBRACE).r(254, 30_000).op(SCALE).op(CONCATT).n(2).n(8).n(1).n(1).n(1);
        let m = picture(m.n(90).op(ROTATE).n(8).n(0).op(TRANSLATE).op(CONCAT)).op(MAKEPIXELARRAY).op(MASKPIXEL);
        let (copies, printed, _) = print_with(m.op(RBRACE).op(END), &request(), &[]).unwrap();
        assert_eq!(told(&printed), [""; 0]);
        let d = &copies[0][0].dots;
        let black = (0..d.height).flat_map(|y| (0..d.width).map(move |x| (x, y))).filter(|&(x, y)| d.get(x, y)).count();
        assert_eq!((black, ink(&copies[0][0])), (4 * 100 * 100, Some((300, 0))));
    }
}

#[test]
fn a_shift_towards_the_binding_is_refused_with_a_warning() {
    let back = |m: Master| m.r(-254, 100_000);
    let (copies, printed, _) = print_with(at(asking(&[("xImageShift", &back)]), 3).op(END), &request(), &[]).unwrap();
    assert_eq!((squares(&copies[0]), told(&printed).len()), (vec![3], 1), "{:?}", told(&printed));
}

#[test]
fn an_outer_contents_medium_holds_over_an_inner_ones() {
    let of = |m: Master, items: &[Item]| vector_of(m.op(CONTENTINSTRUCTIONS).op(LBRACE), items).op(RBRACE);
    let media = |m: Master| {
        let named = |m: Master, name: &'static str| vector_of(m, &[("mediumName", &move |m: Master| m.id("Xerox").id(name).n(2).op(MAKEVEC))]);
        named(named(m, "usLetter"), "a4").n(2).op(MAKEVEC)
    };
    let first = |m: Master| m.n(0);
    let second = |m: Master| m.n(1);
    let m = of(asking(&[("media", &media)]), &[("pageMediaSelect", &second), ("pageOnSimplex", &second)]).op(BEGIN).op(LBRACE).op(RBRACE);
    let m = at(of(m, &[("pageMediaSelect", &first), ("pageOnSimplex", &first)]), 1).op(END);
    let m = at(of(m, &[("pageMediaSelect", &second)]), 2).op(END);
    assert_eq!(copies(m, &request())[0].iter().map(|s| s.paper).collect::<Vec<_>>(), ["A4", "A4"]);
}

#[test]
fn a_content_instruction_of_the_wrong_kind_is_its_default_not_the_outer_one() {
    let of = |m: Master, items: &[Item]| vector_of(m.op(CONTENTINSTRUCTIONS).op(LBRACE), items).op(RBRACE);
    let duplex = |m: Master| m.id("duplex");
    let wrong = |m: Master| m.n(3);
    let m = of(asking(&[]), &[("contentPlex", &duplex)]).op(BEGIN).op(LBRACE).op(RBRACE);
    let m = at(at(of(m, &[("contentPlex", &wrong)]), 1), 2).op(END).op(END);
    let (copies, printed, _) = print_with(m, &request(), &[]).unwrap();
    assert_eq!((copies[0].iter().map(|s| s.plex).collect::<Vec<_>>(), told(&printed).len()), (vec![Plex::Simplex, Plex::Duplex], 1));
}

#[test]
fn a_preamble_may_leave_a_frame_of_its_own_making() {
    // A page that images the square its frame says.
    let page = |m: Master| {
        let m = m.op(LBRACE).r(254, 30_000).n(0).op(FGET).op(MUL);
        m.r(254, 30_000).r(254, 30_000).r(254, 30_000).op(MASKRECTANGLE).op(RBRACE).op(END)
    };
    let preamble = |left: &dyn Fn(Master) -> Master| page(left(Master::new().op(BEGIN).op(LBRACE).n(2).n(0).op(FSET)).op(RBRACE));
    let environment = |m: Master| numbers(m, &[]);
    assert_eq!(squares(&copies(preamble(&environment), &request())[0]), [2], "an environment alone");
    assert_eq!(squares(&copies(preamble(&|m| numbers(environment(m), &[5])), &request())[0]), [5]);
    let (_, printed, _) = print_with(preamble(&|m| m.n(1).n(2).n(3)), &request(), &[]).unwrap();
    assert_eq!(told(&printed), ["before page 1: master error: values are left on the stack"]);
}
