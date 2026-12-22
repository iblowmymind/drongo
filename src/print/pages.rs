//! The pages the Print Service makes itself, as Interpress masters: the
//! break page before a document, the error page after it, the test patterns
//! Print Test Pattern prints and the LIB file that images IMG files.  They
//! go through the same interpreter and 4045 as any master.

use super::interpress::op::*;
use super::interpress::writer::Master;
use super::interpress::{instructions::About, Answer, Asked, Class, Warning};
use super::settings::Detail;
use super::Paper;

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
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    body(m).op(RBRACE).op(END).0
}

/// A page laid out for Letter, made smaller or larger where `paper` is not
/// near it.
fn page_on(paper: Paper, body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    let fit = (paper.width / 594.0).min(paper.height / 792.0);
    page(|m| body(if (0.99..1.3).contains(&fit) { m } else { m.r((fit * 1000.0) as i32, 1000).op(SCALE).op(CONCATT) }))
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
    /// The pages of a copy.
    pub pages: usize,
    pub warnings: &'a [Warning],
    pub detail: Detail,
}

/// A line broken after every `width` characters.
fn broken(line: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    chars.chunks(width).map(|c| c.iter().collect()).collect()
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
        (Asked::Printer, "pagespercopy") => Some(Answer::Text(s.pages.to_string())),
        (Asked::Printer, "totalpagesprinted") => Some(Answer::Text((s.pages as u64 * u64::from(s.copies)).to_string())),
        (Asked::Printer, "errormessage") if !s.warnings.is_empty() => Some(Answer::Text("The document has errors.".into())),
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

/// The most lines an error page has room for, and characters in one.
const ERROR_LINES: usize = 48;
const ERROR_WIDTH: usize = 95;

/// The error page: what went wrong in a document, each trouble with its
/// page and class (verbose), or the first of each class and how many more
/// there are (terse).
pub fn error_page(s: &Sheet, detail: Detail, paper: Paper) -> Vec<u8> {
    let of = |c: Class| s.warnings.iter().filter(move |w| w.class == c);
    let place = |w: &Warning| if w.page == 0 { "*/*".to_string() } else { format!("1/{}", w.page) };
    let classes = [Class::MasterError, Class::MasterWarning, Class::AppearanceError, Class::AppearanceWarning, Class::Comment];
    let entries: Vec<(Class, String)> = classes
        .into_iter()
        .flat_map(|c| -> Vec<(Class, String)> {
            match (detail, of(c).next()) {
                (_, None) => Vec::new(),
                (Detail::Verbose, _) => of(c).map(|w| (c, format!("{}  {};  {}", place(w), c.text(), w.text))).collect(),
                (Detail::Terse, Some(w)) => {
                    let more = of(c).count() - 1;
                    vec![(c, if more == 0 { format!("{}  {};  {}", place(w), c.text(), w.text) } else { format!("{}  {};  \"{}\" and {more} more.", place(w), c.text(), w.text) })]
                }
            }
        })
        .collect();
    let mut lines: Vec<String> = Vec::new();
    let mut unreported = [0usize; 5];
    for (c, e) in entries {
        let wrapped = broken(&e, ERROR_WIDTH);
        if lines.len() + wrapped.len() > ERROR_LINES {
            unreported[c as usize] += 1;
        } else {
            lines.extend(wrapped);
        }
    }
    for (c, n) in classes.into_iter().zip(unreported).filter(|(_, n)| *n > 0) {
        lines.push(format!("{n} message(s) are unreported in Error-Class {}.", c.text()));
    }
    page_on(paper, |m| {
        let m = text(m, "Modern", 24, 100, 1000, "Error Sheet");
        let m = text(m, "Modern", 10, 100, 970, &format!("{}  ({})", s.document, s.printed));
        let m = text(m, "Modern", 8, 100, 945, "Error-Class: ME Master Error, MW Master Warning, AE Appearance Error, AW Appearance Warning, C Comment");
        let mut m = text(m, "Modern", 8, 100, 930, "Message format: Copy/Page  Error-Class;  Message");
        let mut y = 895;
        for l in &lines {
            m = text(m, "Modern", 10, 100, y, l);
            y -= 16;
        }
        m
    })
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

/// A typewriter font of a terminal's text: its Xerox family and how
/// many characters an inch it sets (`points` = 120 / pitch, so a pitch
/// of 12 is 10 points).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFont {
    pub family: &'static str,
    pub points: i32,
}

/// Plain text as an Interpress master: one page per `lines_per_page`
/// lines, an inch margin at the top, three-quarters at the left; turned
/// a quarter for a horizontal (landscape) page.
pub fn text_pages(lines: &[String], font: TextFont, landscape: bool) -> Vec<u8> {
    let height = if landscape { 850 } else { 1100 };
    let leading = font.points * 100 / 72 * 6 / 5;
    let per_page = ((height - 175) / leading.max(1)).max(1) as usize;
    let pages: Vec<&[String]> = if lines.is_empty() { vec![&[][..]] } else { lines.chunks(per_page).collect() };
    let mut m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    for chunk in pages {
        m = m.op(LBRACE);
        if landscape {
            // Rotate a quarter, then move the page's width across.
            m = len(m.n(90).op(ROTATE), 850).n(0).op(TRANSLATE).op(CONCAT).op(CONCATT);
        }
        m = m.id("Xerox").id("XC1-1-1").id(font.family).n(3).op(MAKEVEC).op(FINDFONT);
        m = m.r(font.points * 254, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
        let mut y = height - 100 - leading;
        for l in chunk {
            m = len(len(m, 75), y).op(SETXY);
            let printable: String = l.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| (' '..='~').contains(c)).collect();
            m = m.string(&printable).op(SHOW);
            y -= leading;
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
        Sheet { document: "Memo", sender: "Tom Sawyer", recipient: "Becky Thatcher", message, about: About::default(), submitted: "today".into(), printed: "today".into(), printer: "Dover", copies: 2, pages: 3, warnings, detail }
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
    fn a_long_name_goes_on_below_instead_of_past_the_break_page_s_rules() {
        let name = "Message #1 from {ksp:home:chaos}<view tester>mail>active.mail;1";
        let master = break_page(&Sheet { document: name, ..sheet("", &[], Detail::Terse) }, Paper::LETTER);
        assert!(says(&master, "Document: Message #1 from {ksp:home:chaos}<view tester>mail>") && says(&master, "active.mail;1") && !says(&master, name));
    }

    #[test]
    fn the_error_page_lists_every_trouble_or_the_first_of_each_class() {
        let trouble = |page, class, text: String| Warning { page, class, text };
        let mut all: Vec<Warning> = (1..=3).map(|n| trouble(n, Class::AppearanceWarning, format!("font {n}"))).collect();
        all.push(trouble(0, Class::MasterError, "stack underflow".into()));
        let page = |detail| error_page(&sheet("", &all, Detail::Verbose), detail, Paper::LETTER);
        let (verbose, terse) = (page(Detail::Verbose), page(Detail::Terse));
        assert!(["*/*  ME;  stack underflow", "1/1  AW;  font 1", "1/3  AW;  font 3"].iter().all(|l| says(&verbose, l)));
        assert!(says(&terse, "1/1  AW;  \"font 1\" and 2 more.") && !says(&terse, "1/3"));
        assert_eq!((pages_with_ink(&verbose), pages_with_ink(&terse)), (1, 1));
        let many: Vec<Warning> = (0..50).map(|n| trouble(1, Class::MasterError, format!("{n} {}", "long ".repeat(40)))).collect();
        assert!(says(&error_page(&sheet("", &many, Detail::Verbose), Detail::Verbose, Paper::LETTER), "message(s) are unreported in Error-Class ME."));
    }

    #[test]
    fn a_page_for_small_paper_is_made_to_fit_it() {
        let envelope = Paper::parse("Monarch").unwrap();
        let s = sheet("", &[], Detail::Verbose);
        assert_ne!(break_page(&s, envelope), break_page(&s, Paper::LETTER));
        assert_eq!(break_page(&s, Paper::A4), break_page(&s, Paper::LETTER));
    }

    #[test]
    fn text_makes_a_page_per_page_of_lines_upright_or_turned() {
        let lines: Vec<String> = (0..100).map(|i| format!("Line {i}")).collect();
        let font = TextFont { family: "Elite", points: 10 };
        for landscape in [false, true] {
            assert!(pages_with_ink(&text_pages(&lines, font, landscape)) >= 2);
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
