//! ITS printing (ITS 10.0 `ITSPrintCmdsImpl`, `ITSPrintingImpl`):
//! Interpress masters and text from a File Service or from the terminal,
//! to any Print Service, with the options kept in the user's profile.

use super::files::{self, text, Taken, T_860, T_INTERPRESS, T_MEMORYWRITER};
use super::profile::{Profile, FONTS};
use super::{x860, Its, Outcome, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::print::pages::{typed_pages, Line, Typing};
use crate::print::spooler::{Document, Options, Submitted};
use crate::print::Paper;
use crate::server::Run;
use crate::xns::client::printing::{self, Failure};
use crate::xns::client::{clearinghouse, Error, Who};
use crate::xns::filing::attributes::T_TEXT;
use crate::xns::idp::Addr;
use std::time::Duration;

pub const COMMANDS: &[&str] = &["Set Printing Options", "Print File", "Print Local File", "Set Formatting Options"];

pub fn command(its: &mut Its, c: &str) -> Outcome {
    match c {
        "Set Printing Options" => printing_options(its),
        "Set Formatting Options" => formatting_options(its),
        "Print File" => print_file(its),
        _ => print_local(its),
    }
}

// --- Print Services ---

/// A Print Service found.
pub enum Printer {
    /// One of this server's.
    Here(String),
    There(Name, Addr),
}

/// What a printer can do.
struct Can {
    papers: Vec<Paper>,
    staple: bool,
    two_sided: bool,
}

const NOT_RESPONDING: &str = "Print service not responding.";
const NOT_PRINTING: &str = "The specified service is not a print service.";

/// ITS's message for a Printing or Courier error (the message is the
/// error's, counted from Printing's own numbers), and whether to try
/// again.
fn problem(f: &Failure) -> (&'static str, bool) {
    match f {
        Failure::Net(Error::Detached) => ("Local transmission hardware is inoperable", false),
        Failure::Net(Error::Busy) => ("The print service is to busy to recieve the document", false),
        Failure::Net(Error::Protocol(_)) => (NOT_PRINTING, false),
        Failure::Net(_) => (NOT_RESPONDING, false),
        Failure::Protocol => ("Protocol violation", false),
        Failure::Remote(n) => match n {
            0 => ("The print service is not responding, try again later.", true),
            1 => ("The print service is full, try again later", false),
            2 => ("Print call made with inconsistant arguments", false),
            3 => ("The document is to large to be processed by the printer", false),
            4 => ("The paper size specified is not available on the printer, please correct the paper size and try again", false),
            5 => ("The print service is unavailable", false),
            6 => ("The print service is busy, try later", true),
            7 => ("The print service cannot accomodate your request, try later", false),
            8 => ("The print service is in an inconsistant state, contact your system administrator", false),
            9 => ("The print service cannot accomodate an additional request. Try later", true),
            12 => ("Print service transfer error, contact your system administrator", false),
            _ => ("Print service error, contact your system administrator", false),
        },
    }
}

/// Find a Print Service by name, its missing domain and organization the
/// user's.
pub fn find(its: &Its, typed: &str) -> Result<Printer, &'static str> {
    let who = its.who.as_ref();
    let me = who.map(|w| Name::parse(&w.user.name, &Name::default())).unwrap_or_default();
    let name = Name::parse(typed.trim(), &Name::new("", &me.domain, &me.organization));
    let unknown = "The printer name specified could not be verified.";
    if name.object.is_empty() {
        return Err(unknown);
    }
    let spool = &its.server.spool;
    for n in [name.to_string(), typed.trim().to_string()] {
        if let Ok(Some(p)) = spool.printer(&n) {
            return Ok(Printer::Here(p.name));
        }
    }
    let who = who.and_then(|w| w.user.key.map(|key| Who { name: me, key }));
    let (found, at) = clearinghouse::locate(&its.server.client, &its.server.chs, &name, who.as_ref()).ok_or(unknown)?;
    Ok(Printer::There(found, at))
}

fn can(its: &Its, p: &Printer) -> Result<Can, &'static str> {
    match p {
        Printer::Here(name) => {
            if its.server.state(Service::Print) != Some(Run::Started) {
                return Err(problem(&Failure::Remote(5)).0);
            }
            let spool = &its.server.spool;
            let papers = spool.printer(name).ok().flatten().map(|p| [vec![p.settings.paper], p.settings.papers].concat()).unwrap_or_default();
            let (staple, two_sided) = spool.target(name).ok().flatten().map_or((false, true), |t| (t.staple, t.two_sided));
            Ok(Can { papers, staple, two_sided })
        }
        Printer::There(_, at) => {
            let p = printing::properties(&its.server.client, *at).map_err(|f| problem(&f).0)?;
            let papers = p.papers.iter().filter_map(|n| Paper::from_number(*n)).collect();
            Ok(Can { papers, staple: p.staple, two_sided: p.two_sided })
        }
    }
}

/// A paper as ITS names it.
fn paper_name(p: &Paper) -> &'static str {
    match p.name {
        "Letter" => "U.S. Letter",
        "Legal" => "U.S. Legal",
        n => n,
    }
}

// --- Options ---

fn printing_options(its: &mut Its) -> Outcome {
    let was = its.profile.clone();
    let r = ask_options(its);
    // What was answered before CTRL-C stands.
    its.changed |= its.profile != was;
    r
}

fn ask_options(its: &mut Its) -> Outcome {
    let (printer, can) = loop {
        let offered = its.profile.printer.clone().unwrap_or_default();
        let typed = its.ask("Printer Name: ", &offered, 500)?;
        let p = match find(its, &typed) {
            Ok(p) => p,
            Err(why) => {
                its.say(why)?;
                its.profile.printer = None;
                continue;
            }
        };
        match can(its, &p) {
            Ok(c) => break (p, c),
            Err(NOT_PRINTING) => {
                its.say(NOT_PRINTING)?;
                its.profile.printer = None;
            }
            Err(why) => return its.say(why),
        }
    };
    its.profile.printer = Some(match printer {
        Printer::Here(name) => name,
        Printer::There(name, _) => name.to_string(),
    });
    let banner = its.profile.banner.clone();
    its.profile.banner = its.ask("Message: ", &banner, 500)?;
    let offered = if its.profile.pages.is_some() { "Specified" } else { "All" };
    its.profile.pages = if its.option("Pages to be printed: (All, Specified): ", &["All", "Specified"], offered)? == "Specified" {
        let (first, last) = its.profile.pages.unwrap_or((1, LAST_PAGE as u16));
        let first = its.number("Starting at: ", Some(usize::from(first)), 1, 32767)?;
        let last = its.number(" Ending at: ", Some(usize::from(last)), 1, 32767)?;
        Some((first.max(1) as u16, last.max(first).max(1) as u16))
    } else {
        None
    };
    let copies = usize::from(its.profile.copies);
    its.profile.copies = its.number("Copies to be printed: ", Some(copies), 1, 32767)?.max(1) as u16;
    let papers: Vec<&Paper> = can.papers.iter().filter(|p| p.number().is_some()).collect();
    match papers.as_slice() {
        [] => {}
        [one] => {
            its.profile.paper = one.number();
            its.say(&format!("Paper size set to: {}", paper_name(one)))?;
        }
        many => {
            let names: Vec<&'static str> = many.iter().map(|p| paper_name(p)).collect();
            let chosen = its.option(&format!("Paper size ({}): ", names.join(", ")), &names, names[0])?;
            its.profile.paper = many.iter().find(|p| paper_name(p) == chosen).and_then(|p| p.number());
        }
    }
    its.profile.staple = can.staple && its.yes("Stapling (Y/N): ")?;
    its.profile.two_sided = can.two_sided && its.yes("Two Sided Copying (Y/N): ")?;
    Ok(())
}

fn formatting_options(its: &mut Its) -> Outcome {
    let was = its.profile.clone();
    let r = ask_formatting(its);
    its.changed |= its.profile != was;
    r
}

fn ask_formatting(its: &mut Its) -> Outcome {
    let offered = if its.profile.vertical { "Vertical" } else { "Horizontal" };
    its.profile.vertical = its.option("Paper Orientation (Vertical, Horizontal): ", &["Vertical", "Horizontal"], offered)? == "Vertical";
    let offered = match (its.profile.justify, its.profile.auto_return) {
        (true, _) => "Justify",
        (false, true) => "Auto Carriage Return",
        (false, false) => "None",
    };
    let line = its.option("Line Formatting (Justify, Auto Carriage Return, None): ", &["Justify", "Auto Carriage Return", "None"], offered)?;
    its.profile.justify = line == "Justify";
    its.profile.auto_return = line == "Auto Carriage Return";
    let names = ["Terminal15", "Elite12", "LetterGothic12", "Pica10", "BoldfacePS"];
    let offered = names[its.profile.font.min(names.len() - 1)];
    let font = its.option("Font (Terminal15, Elite12, LetterGothic12, Pica10, BoldfacePS): ", &names, offered)?;
    its.profile.font = FONTS.iter().position(|f| f.0 == font).unwrap_or(1);
    Ok(())
}

// --- Text laid out ---

/// How wide BoldfacePS's characters are, from the space on, in 720ths of
/// an inch.
const BOLDFACE: [u8; 95] = [
    36, 36, 48, 72, 60, 96, 84, 24, 36, 36, 60, 60, 36, 48, 36, 48, 60, 60, 60, 60, 60, 60, 60, 60, 60, 60, 36, 36, 60, 60, 60, 60, 96, 84, 72, 84, 84, 72, 72, 84, 84, 36, 60, 84,
    72, 96, 84, 84, 72, 84, 84, 60, 72, 84, 72, 96, 84, 84, 72, 36, 48, 36, 72, 60, 60, 60, 60, 60, 60, 60, 48, 60, 60, 36, 36, 60, 36, 96, 60, 60, 60, 60, 48, 48, 48, 60, 60, 84,
    60, 60, 60, 36, 36, 36, 0,
];

/// A font's fixed width (0 where each character has its own) and leading.
fn pitch(font: usize) -> (i32, i32) {
    match FONTS.get(font).map(|f| f.3) {
        Some(0) => (72, 135),
        Some(2) => (48, 90),
        Some(3) => (0, 120),
        _ => (60, 120),
    }
}

/// How text is typed on pages, as the formatting options say.
pub fn typing(p: &Profile) -> Typing {
    let paper = p.paper.and_then(Paper::from_number).unwrap_or(Paper::LETTER);
    let (short, long) = ((paper.width * 10.) as i32, (paper.height * 10.) as i32);
    let (width, height) = if p.vertical { (short, long) } else { (long, short) };
    let (_, name, points, _) = FONTS[p.font.min(FONTS.len() - 1)];
    Typing { family: name.rsplit(' ').next().unwrap_or(name), points: points as i32, leading: pitch(p.font).1, width, height, landscape: !p.vertical }
}

/// The last page that can be asked for.
const LAST_PAGE: usize = 32767;

/// Lay text out: lines broken between words at the page's width where the
/// options have it so (and then spread to it, to justify), else as they
/// come; a form feed begins a page.
pub fn lay_out(text: &str, p: &Profile) -> Vec<Vec<Line>> {
    let t = typing(p);
    let (fixed, _) = pitch(p.font);
    let width = |c: char| if fixed > 0 { fixed } else { i32::from(BOLDFACE.get(c as usize - 32).copied().unwrap_or(0)) };
    let most = t.line_width();
    let breaks = p.justify || p.auto_return;
    let mut pages: Vec<Vec<Line>> = vec![Vec::new()];
    let mut put = |line: Line, new_page: bool| {
        if pages.len() > LAST_PAGE {
            return;
        }
        if pages.last().is_some_and(|l| l.len() >= t.lines()) {
            pages.push(Vec::new());
        }
        if let Some(l) = pages.last_mut() {
            l.push(line);
        }
        if new_page {
            pages.push(Vec::new());
        }
    };
    let mut line: Vec<char> = Vec::new();
    for c in text.chars().flat_map(|c| std::iter::repeat_n(if c == '\t' { ' ' } else { c }, if c == '\t' { 7 } else { 1 })) {
        match c {
            '\n' | '\u{c}' => {
                put(vec![(0, line.drain(..).collect())], c == '\u{c}');
                continue;
            }
            ' '..='~' => line.push(c),
            _ => continue,
        }
        let wide: i32 = line.iter().map(|&c| width(c)).sum();
        if !breaks {
            // A line of 256 characters is all the converter holds.
            if line.len() == 256 {
                put(vec![(0, line.drain(..).collect())], false);
            }
        } else if wide > most {
            let space = line.iter().rposition(|c| *c == ' ').filter(|n| *n > 0);
            let rest = match space {
                Some(n) => line.split_off(n + 1),
                None => line.split_off(line.len() - 1),
            };
            while line.last() == Some(&' ') {
                line.pop();
            }
            let whole: String = line.drain(..).collect();
            put(if p.justify && space.is_some() { spread(&whole, most, &width) } else { vec![(0, whole)] }, false);
            line = rest;
        }
    }
    if !line.is_empty() {
        put(vec![(0, line.into_iter().collect())], false);
    }
    if pages.len() > 1 && pages.last().is_some_and(Vec::is_empty) {
        pages.pop();
    }
    pages.truncate(LAST_PAGE);
    pages
}

/// A line's words, the spaces between them widened until it is `most`
/// wide.
fn spread(line: &str, most: i32, width: &dyn Fn(char) -> i32) -> Line {
    let of = |s: &str| s.chars().map(width).sum::<i32>();
    let indent = line.len() - line.trim_start().len();
    let words: Vec<&str> = line[indent..].split_inclusive(' ').collect();
    let gaps = words.iter().filter(|w| w.trim_end().is_empty() || w.ends_with(' ')).count() as i32;
    let spare = (most - of(line)).max(0);
    let mut x = of(&line[..indent]);
    let mut out = Vec::new();
    for (n, w) in words.iter().enumerate() {
        let word = w.trim_end();
        if !word.is_empty() {
            out.push((x, word.to_string()));
        }
        x += of(w);
        if gaps > 0 && w.ends_with(' ') {
            x += spare / gaps + i32::from((n as i32) < spare % gaps);
        }
    }
    out
}

// --- Printing ---

fn is_interpress(data: &[u8]) -> bool {
    data.starts_with(b"Interpress/Xerox")
}

const NO_FORMAT: &str = "File is not in interpress format or cannot be converted to interpress format.";

fn print_file(its: &mut Its) -> Outcome {
    let typed = its.ask("From File: ", "", 500)?;
    let me = its.who.as_ref().map(|w| Name::parse(&w.user.name, &Name::default())).unwrap_or_default();
    let failed = |e: &str| Stop::Failed(e.to_string());
    let p = files::path(&typed, its.profile.directory.as_deref(), &me).map_err(failed)?;
    match files::fetch(its, &p).map_err(failed)? {
        Some((data, kind, name)) => print_data(its, data, kind, &name),
        None => its.say("Failed: Name given is not a file."),
    }
}

fn print_data(its: &mut Its, data: Vec<u8>, kind: u32, name: &str) -> Outcome {
    let words = match kind {
        T_INTERPRESS => None,
        T_TEXT => Some(text(&data)),
        T_860 => match x860::to_text(&data) {
            Some(t) => Some(t),
            None => return its.say(NO_FORMAT),
        },
        _ if is_interpress(&data) => None,
        // A Memorywriter's documents have codes of their own, which the
        // text between them is printed without.
        T_MEMORYWRITER => Some(memorywriter(&data)),
        _ => return its.say(NO_FORMAT),
    };
    let master = match words {
        None => {
            its.put("File is in interpress format sending to the printer...")?;
            data
        }
        Some(t) => {
            its.put("File is being converted to interpress format..")?;
            let master = typed_pages(&lay_out(&t, &its.profile), &typing(&its.profile));
            its.put("sending to printer..")?;
            master
        }
    };
    submit(its, master, name)
}

/// The text of a Memorywriter's document, its codes left out.
fn memorywriter(data: &[u8]) -> String {
    text(data).chars().filter(|c| matches!(c, ' '..='~' | '\n' | '\t' | '\u{c}')).collect()
}

/// How long to leave a busy printer before it is asked again, and how
/// often.
const RETRY: Duration = Duration::from_secs(15);
const RETRIES: usize = 20;

fn submit(its: &mut Its, master: Vec<u8>, name: &str) -> Outcome {
    let printer = match its.profile.printer.clone().map(|p| find(its, &p)) {
        Some(Ok(p)) => p,
        Some(Err(why)) => return trouble(its, why),
        None => return trouble(its, "The print service specified cannot be reached at this time"),
    };
    let sender = its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default();
    let p = &its.profile;
    let options = Options {
        pages: p.pages,
        message: p.banner.clone(),
        staple: p.staple,
        two_sided: Some(p.two_sided),
        paper: p.paper.and_then(Paper::from_number),
        created: Some(its.server.file_time()),
        ..Options::default()
    };
    let copies = u32::from(p.copies);
    for _ in 0..RETRIES {
        let sent = match &printer {
            Printer::Here(_) if its.server.state(Service::Print) != Some(Run::Started) => Err(Failure::Remote(5)),
            Printer::Here(p) => {
                match its.server.spool.submit_with(p, master.as_slice(), name, &sender, Some(copies), &options) {
                    Ok(Submitted::Queued(_)) => Ok(()),
                    Ok(Submitted::QueueFull) => Err(Failure::Remote(7)),
                    Err(_) => Err(Failure::Remote(8)),
                }
            }
            Printer::There(_, at) => {
                let d = Document {
                    id: 0,
                    printer: String::new(),
                    name: name.to_string(),
                    sender: sender.clone(),
                    submitted: 0,
                    status: crate::print::spooler::Status::Pending,
                    message: String::new(),
                    pages: 0,
                    copies: Some(copies),
                    finished: 0,
                    options: options.clone(),
                };
                printing::print(&its.server.client, *at, &mut master.clone().into(), &d).map(|_| ())
            }
        };
        let Err(why) = sent else { return its.say("sent.") };
        let (why, again) = problem(&why);
        if !again {
            return trouble(its, why);
        }
        its.newline()?;
        its.put(why)?;
        its.say("...retrying")?;
        // CTRL-C stops the wait.
        let until = std::time::Instant::now() + RETRY;
        while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
            if its.byte_within(left.min(Duration::from_secs(1)))? == Some(super::tty::CTRL_C) {
                return Err(Stop::Cancel);
            }
        }
    }
    Ok(())
}

fn trouble(its: &mut Its, why: &str) -> Outcome {
    its.newline()?;
    its.say(why)
}

fn print_local(its: &mut Its) -> Outcome {
    let kind = its.option("File Type (Interpress, Memorywriter, Text): ", &["Interpress", "Memorywriter", "Text"], "Interpress")?;
    let taken = files::receive(its, "Ready to transfer file, start sender.")?;
    files::wait_return(its)?;
    let mut data = match taken {
        Taken::Whole(d) => d,
        Taken::Part(_) => return Ok(()),
        Taken::TooLarge => return trouble(its, "File transfer aborted, Maximum file size has been reached."),
    };
    its.say("File transferred.")?;
    let kind = match kind {
        "Interpress" if is_interpress(&data) => T_INTERPRESS,
        "Interpress" => return its.say(NO_FORMAT),
        "Text" => T_TEXT,
        _ => T_MEMORYWRITER,
    };
    if kind != T_INTERPRESS {
        while data.last() == Some(&super::xmodem::SUB) {
            data.pop();
        }
    }
    print_data(its, data, kind, "Local File")
}
