//! The pages the Print Service makes itself, as Interpress masters: the
//! break page before a document, the error page after it, the test patterns
//! Print Test Pattern prints and the LIB file that images IMG files.  They
//! go through the same interpreter and 4045 as any master.

use super::interpress::op::*;
use super::interpress::writer::Master;
use super::interpress::{instructions::About, Answer, Asked, Class, Warning};
use super::settings::Detail;
use super::Paper;
use crate::xns::xchar;

/// Hundredths of an inch, in meters.
fn len(m: Master, hundredths: i32) -> Master {
    m.r(hundredths * 254, 1_000_000)
}

/// Text in Modern (or Classic), `points` high, at (`x`, `y`) hundredths
/// of an inch from the bottom left corner.
fn text(m: Master, face: &str, points: i32, x: i32, y: i32, s: &str) -> Master {
    let m = m.id("Xerox").id("XC1-1-1").id(face).n(3).op(MAKEVEC).op(FINDFONT);
    let m = m.r(points * 254, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = len(len(m, x), y).op(SETXY);
    m.string(s).op(SHOW)
}

/// A black rectangle: corner, width and height in hundredths of an inch.
fn rect(m: Master, x: i32, y: i32, w: i32, h: i32) -> Master {
    len(len(len(len(m, x), y), w), h).op(MASKRECTANGLE)
}

fn page(body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    pages([body])
}

fn pages(bodies: impl IntoIterator<Item = impl FnOnce(Master) -> Master>) -> Vec<u8> {
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    bodies.into_iter().fold(m, |m, body| body(m.op(LBRACE)).op(RBRACE)).op(END).0
}

/// A page laid out for Letter, made smaller or larger where `paper` is not
/// near it.
fn page_on(paper: Paper, body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    page(|m| body(fitted(m, paper)))
}

fn fitted(m: Master, paper: Paper) -> Master {
    let fit = (paper.width / 594.0).min(paper.height / 792.0);
    if (0.99..1.3).contains(&fit) { m } else { m.r((fit * 1000.0) as i32, 1000).op(SCALE).op(CONCATT) }
}

/// What the pages around a document tell of it.
#[derive(Clone, Debug)]
pub struct Sheet<'a> {
    pub document: &'a str,
    pub sender: &'a str,
    pub recipient: &'a str,
    /// What the sender said to go with it.
    pub message: &'a str,
    /// What the master says of itself.
    pub about: About,
    pub submitted: String,
    pub printed: String,
    pub printer: &'a str,
    pub copies: u32,
    /// Which of them a break page is before, from 1.
    pub copy: u32,
    /// Whether the error page is with the first copy only, while each has a
    /// break page.
    pub errors_apart: bool,
    /// The pages of a copy.
    pub pages: usize,
    pub warnings: &'a [Warning],
    /// How many more there were of each class.
    pub unreported: [usize; Class::ALL.len()],
    pub detail: Detail,
}

/// A line broken between words into lines of at most `width` characters; a
/// longer word is broken where it must be.
fn broken(line: &str, width: usize) -> Vec<String> {
    const SPACE: u16 = b' ' as u16;
    let codes: Vec<u16> = xchar::codes(line).collect();
    let mut rest = codes.as_slice();
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let space = if rest.len() > width { rest[..=width].iter().rposition(|&c| c == SPACE).filter(|&at| at > 0) } else { None };
        let (now, later) = match space {
            Some(at) => (&rest[..at], &rest[at + 1..]),
            None => rest.split_at(width.min(rest.len())),
        };
        lines.push(xchar::text(now.iter().copied()));
        rest = later;
    }
    lines
}

/// The characters of a break page's line that fit between its rules, and
/// the most lines the document's name or the message takes.
const BREAK_WIDTH: usize = 60;
const BREAK_LINES: usize = 4;

/// Drongo's own break page: whom a document is for and what it is called
/// (terse), and when, where and how much was printed (verbose), over the
/// sender's message.
pub fn break_page(s: &Sheet, paper: Paper) -> Vec<u8> {
    let short = |line: &str| -> Vec<String> { broken(line, BREAK_WIDTH).into_iter().take(BREAK_LINES).collect() };
    let mut lines = short(&format!("Document: {}", s.document));
    if s.detail == Detail::Verbose {
        if s.sender != s.recipient {
            lines.push(format!("Sender: {}", s.sender));
        }
        lines.extend([
            format!("Submitted: {}", s.submitted),
            format!("Printed: {}", s.printed),
            format!("Print Service: {}", s.printer),
            format!("Copies: {}", s.copies),
            format!("Pages per copy: {}", s.pages),
        ]);
        let about = [("Document name", &s.about.name), ("Document creator", &s.about.creator), ("Creation date", &s.about.created), ("Document comment", &s.about.comment)];
        lines.extend(about.into_iter().filter(|(_, v)| !v.is_empty()).map(|(label, v)| format!("{label}: {v}")));
    }
    page_on(paper, |m| {
        let m = rect(m, 75, 950, 700, 6);
        let mut m = text(m, "Modern", 36, 100, 850, if s.recipient.is_empty() { "Unknown sender" } else { s.recipient });
        let mut y = 760;
        for l in &lines {
            m = text(m, "Modern", 14, 100, y, l);
            y -= 40;
        }
        let m = rect(m, 75, y, 700, 6);
        (50..).step_by(25).zip(short(s.message)).fold(m, |m, (down, l)| text(m, "Modern", 14, 100, y - down, &l))
    })
}

/// The width of the break page's longest label in ems, about.
const LONGEST_LABEL: f64 = 10.5;

/// What a break page master of the Break Pages folder learns when it asks:
/// GVX's own (`BreakPage.interpress`) uses every one of these.
pub fn value(s: &Sheet, paper: Paper, asked: Asked, name: &str) -> Option<Answer> {
    let text = |t: &str| (!t.is_empty()).then(|| Answer::Text(t.to_string()));
    let label = |t: &str| Some(Answer::Text(format!("{t}:  ")));
    let meters = |points: f32| Some(Answer::Number(f64::from(points) / 72.0 * 0.0254));
    match (asked, name) {
        (Asked::Instruction, "breakpagetype") => Some(Answer::Identifier(s.detail.code())),
        (Asked::Instruction, "docname") if !s.about.name.is_empty() => text(&s.about.name),
        (Asked::Instruction, "jobname" | "docname") => text(s.document),
        (Asked::Instruction, "doccreator") => text(&s.about.creator),
        (Asked::Instruction, "doccreationdate") => text(&s.about.created),
        (Asked::Instruction, "doccomment") => text(&s.about.comment),
        (Asked::Instruction, "jobsender") => text(s.sender),
        (Asked::Instruction, "jobcomment") => text(s.message),
        (Asked::Instruction, _) => None,
        (Asked::Printer, "mediumxsize") => meters(paper.width),
        (Asked::Printer, "mediumysize") => meters(paper.height),
        (Asked::Printer, "longestbreakpagemessage") => Some(Answer::Number(LONGEST_LABEL)),
        (Asked::Printer, "jobrecipient") => Some(Answer::Text(s.recipient.to_string())),
        (Asked::Printer, "herald") => Some(Answer::Text(format!("Drongo Print Service on:  {}", s.printer))),
        (Asked::Printer, "printingdate") => Some(Answer::Text(s.printed.clone())),
        (Asked::Printer, "numberofcopies") => Some(Answer::Text(s.copies.to_string())),
        (Asked::Printer, "currentcopynumber") if s.copies > 1 => Some(Answer::Text(s.copy.to_string())),
        (Asked::Printer, "pagespercopy") => Some(Answer::Text(s.pages.to_string())),
        (Asked::Printer, "totalpagesprinted") => Some(Answer::Text((s.pages as u64 * u64::from(s.copies)).to_string())),
        (Asked::Printer, "errormessage") if s.errors_apart => Some(Answer::Text("The document has errors: see the error page with the first copy.".into())),
        (Asked::Printer, "stringjobname") => label("Job name"),
        (Asked::Printer, "stringjobsender") => label("Job sender"),
        (Asked::Printer, "stringjobcomment") => label("Job comment"),
        (Asked::Printer, "stringdocname") => label("Document name"),
        (Asked::Printer, "stringdoccreator") => label("Document creator"),
        (Asked::Printer, "stringdoccreationdate") => label("Creation date"),
        (Asked::Printer, "stringdoccomment") => label("Document comment"),
        (Asked::Printer, "stringprintingdate") => label("Printing date"),
        (Asked::Printer, "stringnumberofcopies") => label("Number of copies"),
        (Asked::Printer, "stringpagespercopy") => label("Pages per copy"),
        (Asked::Printer, "stringtotalpagesprinted") => label("Total pages printed"),
        (Asked::Printer, "stringmessage") => label("Message"),
        (Asked::Printer, _) => None,
    }
}

/// The lines an error page has room for, and the characters in one.
const ERROR_LINES: usize = 48;
const ERROR_WIDTH: usize = 95;

/// The error page: what went wrong in a document in the order of its
/// pages, on as many sheets as it takes.  Terse, troubles of one page that
/// have the same class and code are one line with the first of them
/// (SDS 14 `IPErrorPageImpl`).
pub fn error_page(s: &Sheet, detail: Detail, paper: Paper) -> Vec<u8> {
    let mut all: Vec<&Warning> = s.warnings.iter().collect();
    all.sort_by_key(|w| (w.page, w.class as usize));
    let entry = |same: &[&Warning]| {
        let w = same[0];
        let place = if w.page == 0 { "*/*".to_string() } else { format!("1/{}", w.page) };
        let text = if same.len() == 1 { w.text.clone() } else { format!("\"{}\" and {} more.", w.text, same.len() - 1) };
        format!("{place}  {}  {};  {text}", w.class.text(), w.code.text())
    };
    let entries: Vec<String> = match detail {
        Detail::Verbose => all.chunks(1).map(entry).collect(),
        Detail::Terse => all.chunk_by(|a, b| (a.page, a.class, a.code) == (b.page, b.class, b.code)).map(entry).collect(),
    };
    let unreported = Class::ALL.into_iter().zip(s.unreported).filter(|(_, n)| *n > 0);
    let unreported = unreported.map(|(c, n)| format!("{n} message(s) are unreported in Error-Class {}.", c.text()));
    let lines: Vec<String> = unreported.chain(entries).flat_map(|e| broken(&e, ERROR_WIDTH)).collect();
    pages(lines.chunks(ERROR_LINES).map(|lines| {
        move |m| {
            let m = text(fitted(m, paper), "Modern", 24, 100, 1000, "Error Sheet");
            let m = text(m, "Modern", 10, 100, 970, &format!("{}  ({})", s.document, s.printed));
            let m = text(m, "Modern", 8, 100, 945, "Error-Class: ME Master Error, MW Master Warning, AE Appearance Error, AW Appearance Warning, C Comment");
            let m = text(m, "Modern", 8, 100, 930, "Message format: Copy/Page  Error-Class  Error-Code;  Message");
            (0..).zip(lines).fold(m, |m, (n, l)| text(m, "Modern", 10, 100, 895 - 16 * n, l))
        }
    }))
}

/// `LIB>ILF`: images the picture an IMG file left on the stack.  Under its
/// signature, 4837, an IMG file leaves a compressed pixel vector, five
/// numbers a printer does without and the picture's pixels in x and in y,
/// over the transformation that places it; any other signature has the
/// vector's length under it.  With only the transformation there, the file
/// before was a form or a logo that imaged itself, and it is dropped.
pub fn image_utility() -> Vec<u8> {
    const SIGNATURE: i32 = 4837;
    // The frame's variables.
    const COUNTED: i32 = 0;
    const VECTOR: i32 = 1;
    const Y: i32 = 2;
    const X: i32 = 3;
    const PLACE: i32 = 4;
    let get = |m: Master, i: i32| m.n(i).op(FGET);
    let set = |m: Master, i: i32| m.n(i).op(FSET);
    let m = Master::new().op(BEGIN).op(COUNT).op(DOSAVESIMPLEBODY).op(LBRACE);
    let m = get(set(m, COUNTED), COUNTED).n(1).op(GT).op(IFELSE).op(LBRACE);
    let m = m.n(SIGNATURE).op(EQ).op(NOT).op(IF).op(LBRACE).op(POP).op(RBRACE);
    let m = (0..5).fold(set(m, VECTOR), |m, _| m.op(POP));
    let m = set(set(set(m, X), Y), PLACE);
    let m = get(get(m, Y), X).n(1).n(1).n(1);
    let m = get(m.n(1), Y).op(DIV).n(1);
    let m = get(get(m, X).op(DIV).op(SCALE2), PLACE).op(CONCAT);
    let m = get(m, VECTOR).op(MAKEPIXELARRAY).op(MASKPIXEL).op(RBRACE);
    let m = get(m.op(IF).op(LBRACE), COUNTED).op(IF).op(LBRACE).op(POP).op(RBRACE).op(RBRACE);
    m.op(RBRACE).op(END).0
}

/// A typed line: its runs, each from so far from the left margin.
pub type Line = Vec<(i32, String)>;

/// How typed pages look; lengths in 720ths of an inch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typing {
    pub family: &'static str,
    pub points: i32,
    /// From one line to the next.
    pub leading: i32,
    /// The page as it is read, turned a quarter on its paper for a
    /// horizontal one.
    pub width: i32,
    pub height: i32,
    pub landscape: bool,
}

impl Typing {
    /// An inch of margin on every side.
    pub const MARGIN: i32 = 720;

    /// How much of a page its margins leave.
    pub fn line_width(&self) -> i32 {
        (self.width - 2 * Self::MARGIN).max(1)
    }

    pub fn lines(&self) -> usize {
        ((self.height - 2 * Self::MARGIN) / self.leading.max(1)).max(1) as usize
    }
}

/// Pages of typed lines as an Interpress master (ITS 10.0
/// `ITSTextToIPressImpl`).
pub fn typed_pages(pages: &[Vec<Line>], t: &Typing) -> Vec<u8> {
    let at = |m: Master, v: i32| m.r(v * 254, 7_200_000);
    let mut m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    let blank = [Vec::new()];
    for page in if pages.is_empty() { &blank[..] } else { pages } {
        m = m.op(LBRACE);
        if t.landscape {
            // Rotate a quarter, then move the page's height across.
            m = at(m.n(90).op(ROTATE), t.height).n(0).op(TRANSLATE).op(CONCAT).op(CONCATT);
        }
        m = m.id("Xerox").id("XC1-1-1").id(t.family).n(3).op(MAKEVEC).op(FINDFONT);
        m = m.r(t.points * 254, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
        let mut y = t.height - Typing::MARGIN - t.leading;
        for line in page {
            for (x, run) in line {
                m = at(at(m, Typing::MARGIN + x), y).op(SETXY).string(run).op(SHOW);
            }
            y -= t.leading;
        }
        m = m.op(RBRACE);
    }
    m.op(END).0
}

/// The test patterns every Print Service has, by name.
pub const TEST_PATTERNS: [&str; 3] = ["Alignment Grid", "Font Sample", "Solid Areas"];

pub fn test_pattern(name: &str) -> Option<Vec<u8>> {
    match name {
        "Alignment Grid" => Some(page(|mut m| {
            // A line every half inch, heavier every inch, inside the margins.
            for i in 0..=15 {
                let w = if i % 2 == 0 { 3 } else { 1 };
                m = rect(m, 50 + i * 50, 50, w, 1000);
            }
            for j in 0..=20 {
                let w = if j % 2 == 0 { 3 } else { 1 };
                m = rect(m, 50, 50 + j * 50, 750, w);
            }
            text(m, "Modern", 10, 60, 1060, "Alignment Grid")
        })),
        "Font Sample" => Some(page(|mut m| {
            let mut y = 1000;
            for face in ["Modern", "Classic"] {
                for points in [8, 10, 12, 18, 24] {
                    m = text(m, face, points, 100, y, &format!("{face} {points}: ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"));
                    y -= points * 2 + 20;
                }
            }
            m
        })),
        "Solid Areas" => Some(page(|m| {
            let m = rect(m, 50, 50, 750, 300);
            let m = rect(m, 50, 400, 350, 300);
            let m = rect(m, 450, 750, 350, 300);
            text(m, "Modern", 10, 60, 1060, "Solid Areas")
        })),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::interpress::Code;
    use crate::print::interpress::{font::FontLibrary, raster::Colors, render, CanvasPixels, Medium};
    use crate::print::Page;

    /// How many pages a master makes, every one with ink on it.
    fn pages_with_ink(master: &[u8]) -> usize {
        let mut pages = Vec::new();
        render(master, &FontLibrary::default(), Medium::LETTER, Colors::Black, CanvasPixels::AsSent, &mut |r| pages.push(r.into_page(300.0))).unwrap();
        assert!(pages.iter().all(|p| matches!(p, Page::Raster { bits, .. } if bits.iter().any(|b| *b != 0))));
        pages.len()
    }

    fn sheet<'a>(message: &'a str, warnings: &'a [Warning], detail: Detail) -> Sheet<'a> {
        Sheet { document: "Memo", sender: "Tom Sawyer", recipient: "Becky Thatcher", message, about: About::default(), submitted: "today".into(), printed: "today".into(), printer: "Dover", copies: 2, copy: 1, errors_apart: false, pages: 3, warnings, unreported: [0; Class::ALL.len()], detail }
    }

    fn says(m: &[u8], what: &str) -> bool {
        m.windows(what.len()).any(|w| w == what.as_bytes())
    }

    #[test]
    fn the_break_page_says_more_when_verbose_and_carries_the_sender_s_message() {
        let page = |detail, message| break_page(&sheet(message, &[], detail), Paper::LETTER);
        let (terse, verbose) = (page(Detail::Terse, "Read this first"), page(Detail::Verbose, ""));
        assert!(says(&terse, "Read this first") && says(&terse, "Becky Thatcher") && !says(&terse, "Pages per copy"));
        assert!(says(&verbose, "Pages per copy: 3") && says(&verbose, "Copies: 2") && !says(&verbose, "Read this first"));
        assert_eq!((pages_with_ink(&terse), pages_with_ink(&verbose)), (1, 1));
    }

    #[test]
    fn a_break_page_s_design_is_told_its_copy_and_of_errors_that_are_with_another() {
        let ask = |s: &Sheet, name| value(s, Paper::LETTER, Asked::Printer, name);
        let two = Sheet { copy: 2, ..sheet("", &[], Detail::Verbose) };
        assert_eq!(ask(&two, "currentcopynumber"), Some(Answer::Text("2".into())));
        assert_eq!(ask(&Sheet { copies: 1, ..two.clone() }, "currentcopynumber"), None);
        assert!(ask(&two, "errormessage").is_none() && ask(&Sheet { errors_apart: true, ..two }, "errormessage").is_some());
    }

    #[test]
    fn a_long_name_goes_on_below_instead_of_past_the_break_page_s_rules() {
        let name = "Message #1 from {ksp:home:chaos}<view tester>mail>active.mail;1";
        let master = break_page(&Sheet { document: name, ..sheet("", &[], Detail::Terse) }, Paper::LETTER);
        assert!(says(&master, "Document: Message #1 from {ksp:home:chaos}<view") && says(&master, "tester>mail>active.mail;1") && !says(&master, name));
    }

    #[test]
    fn the_error_page_goes_through_the_document_and_takes_like_troubles_of_a_page_together_when_terse() {
        let trouble = |page, class, code, text: &str| Warning { page, class, code, text: text.into() };
        let all = [
            trouble(2, Class::AppearanceWarning, Code::Substitution, "font 1"),
            trouble(2, Class::AppearanceWarning, Code::Substitution, "font 2"),
            trouble(2, Class::AppearanceWarning, Code::Image, "paper"),
            trouble(2, Class::MasterError, Code::Parse, "stack underflow"),
            trouble(0, Class::Comment, Code::Said, "hello"),
        ];
        let page = |detail| error_page(&sheet("", &all, Detail::Verbose), detail, Paper::LETTER);
        let (verbose, terse) = (page(Detail::Verbose), page(Detail::Terse));
        let at = |m: &[u8], what: &str| m.windows(what.len()).position(|w| w == what.as_bytes());
        let places: Vec<Option<usize>> = ["*/*  C  ERROR;  hello", "1/2  ME  Parse Failure;  stack underflow", "1/2  AW  Font Substitution;  font 1", "1/2  AW  Font Substitution;  font 2", "1/2  AW  Image Problem;  paper"].iter().map(|l| at(&verbose, l)).collect();
        assert!(places.iter().all(Option::is_some) && places.is_sorted(), "{places:?}");
        assert!(says(&terse, "1/2  AW  Font Substitution;  \"font 1\" and 1 more.") && says(&terse, "1/2  AW  Image Problem;  paper") && !says(&terse, "font 2"));
        assert_eq!((pages_with_ink(&verbose), pages_with_ink(&terse)), (1, 1));
    }

    #[test]
    fn an_error_page_goes_on_over_as_many_sheets_as_it_takes() {
        let many: Vec<Warning> = (0..50).map(|n| Warning { page: 1, class: Class::MasterError, code: Code::Parse, text: format!("{n} {}", "long ".repeat(40)) }).collect();
        let page = error_page(&Sheet { unreported: [3, 0, 0, 0, 0], ..sheet("", &many, Detail::Verbose) }, Detail::Verbose, Paper::LETTER);
        assert!(says(&page, "3 message(s) are unreported in Error-Class ME.") && says(&page, ";  49 long"));
        assert_eq!(pages_with_ink(&page), 4);
    }

    #[test]
    fn a_long_line_is_broken_between_words() {
        assert_eq!(broken("a font that cannot be read", 15), ["a font that", "cannot be read"]);
        assert_eq!(broken("a font that", 11), ["a font that"], "it fits");
        assert_eq!(broken("CG-CSOmega-Bold-PS is it", 8), ["CG-CSOme", "ga-Bold-", "PS is it"], "a word longer than a line");
        assert!(broken("", 8).is_empty());
        let long = [Warning { page: 1, class: Class::MasterError, code: Code::Parse, text: format!("{}cannot be read", "x ".repeat(33)) }];
        assert!(says(&error_page(&sheet("", &long, Detail::Verbose), Detail::Verbose, Paper::LETTER), "cannot"));
    }

    #[test]
    fn a_name_in_other_letters_is_printed_in_them() {
        let page = |name| break_page(&Sheet { document: name, ..sheet("", &[], Detail::Terse) }, Paper::LETTER);
        let has = |m: &[u8], codes: &[u8]| m.windows(codes.len()).any(|w| w == codes);
        assert!(has(&page("Caf\u{C2}e"), &[0, b'f', 0xF1, 0xB1]), "an accented letter");
        let greek = "\u{FF}\u{26}".to_string() + &"a".repeat(BREAK_WIDTH);
        assert!(has(&page(&greek), &[0x26, b'a', 0x26, b'a']) && !says(&page(&greek), "aa"), "every line of it is Greek");
    }

    #[test]
    fn a_page_for_small_paper_is_made_to_fit_it() {
        let envelope = Paper::parse("Monarch").unwrap();
        let s = sheet("", &[], Detail::Verbose);
        assert_ne!(break_page(&s, envelope), break_page(&s, Paper::LETTER));
        assert_eq!(break_page(&s, Paper::A4), break_page(&s, Paper::LETTER));
    }

    #[test]
    fn typed_lines_are_imaged_upright_or_turned() {
        let page: Vec<Line> = (0..40).map(|i| vec![(0, format!("Line {i}")), (900, "again".into())]).collect();
        for landscape in [false, true] {
            let t = Typing { family: "Elite-Printwheel", points: 10, leading: 120, width: if landscape { 7920 } else { 6120 }, height: if landscape { 6120 } else { 7920 }, landscape };
            assert_eq!(pages_with_ink(&typed_pages(&[page.clone(), page.clone()], &t)), 2);
        }
    }

    #[test]
    fn the_break_page_and_every_test_pattern_image_as_one_page_with_ink_on_it() {
        let mut masters: Vec<Vec<u8>> = TEST_PATTERNS.iter().map(|n| test_pattern(n).unwrap()).collect();
        masters.push(break_page(&sheet("", &[], Detail::Verbose), Paper::LETTER));
        for m in masters {
            assert_eq!(pages_with_ink(&m), 1);
        }
    }
}
