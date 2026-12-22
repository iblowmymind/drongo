//! ITS printing (guide chapter 6): Interpress masters and text files
//! from a File Service or from the terminal, to a Print Service of this
//! server's, with the options kept in the user profile.

use super::files::{self, T_INTERPRESS};
use super::{Its, Outcome, Stop};
use crate::catalog::Service;
use crate::exec::remote::resolve_for;
use crate::print::pages::{self, TextFont};
use crate::print::Paper;
use crate::server::Run;
use crate::xns::filing::attributes::{T_TEXT, T_UNSPECIFIED};

/// The fonts Set Formatting Options offers, as the guide lists them.
pub const FONTS: &[&str] = &["Terminal15", "Elite12", "LetterGothic12", "Pica10", "BoldfacePS"];

pub fn font(name: &str) -> TextFont {
    match name {
        "Terminal15" => TextFont { family: "Terminal", points: 8 },
        "LetterGothic12" => TextFont { family: "LetterGothic", points: 10 },
        "Pica10" => TextFont { family: "Pica", points: 12 },
        "BoldfacePS" => TextFont { family: "Boldface", points: 10 },
        _ => TextFont { family: "Elite", points: 10 },
    }
}

pub fn command(its: &mut Its, c: &str) -> Outcome {
    match c {
        "set printing options" => printing_options(its),
        "set formatting options" => formatting_options(its),
        "print file" => print_file(its),
        _ => print_local(its),
    }
}

fn printing_options(its: &mut Its) -> Outcome {
    let cur = its.profile.get_or("printer", "").to_string();
    let typed = its.ask("Printer Name:", &cur)?;
    let typed = typed.trim();
    let found = its.server.spool.printer(typed).ok().flatten().or_else(|| {
        let (d, o) = its.server.domain();
        let full = crate::chs::Name::parse(typed, &crate::chs::Name::new("", &d, &o)).to_string();
        its.server.spool.printer(&full).ok().flatten()
    });
    match found {
        Some(p) => its.profile.set("printer", &p.name),
        _ => {
            its.say("Print Service unavailable or unknown.")?;
            return Err(Stop::Cancel);
        }
    }
    let msg = its.profile.get_or("banner", "").to_string();
    let m = its.ask("Message:", &msg)?;
    its.profile.set("banner", m.trim());
    let pages = its.choose_as("Pages to be Printed: (Specified, All):", &["Specified", "All"], if its.profile.get("pages").is_some() { "Specified" } else { "All" })?;
    if pages == "Specified" {
        let cur = its.profile.get_or("pages", "1").to_string();
        let r = its.ask("Page numbers:", &cur)?;
        its.profile.set("pages", r.trim());
    } else {
        its.profile.0.remove("pages");
    }
    loop {
        let cur = its.profile.get_or("copies", "1").to_string();
        let c = its.ask("Copies to be printed:", &cur)?;
        match c.trim().parse::<u32>() {
            Ok(n) if (1..=999).contains(&n) => {
                its.profile.set("copies", &n.to_string());
                break;
            }
            _ => its.say("Type a number from 1 to 999.")?,
        }
    }
    let paper = its.server.spool.printer(its.profile.get_or("printer", "")).ok().flatten().map_or(Paper::LETTER, |p| p.settings.paper);
    its.say(&format!("Paper Size set to: {}", paper_name(paper)))
}

fn paper_name(p: Paper) -> String {
    match p {
        Paper::LETTER => "US Letter".into(),
        Paper::LEGAL => "US Legal".into(),
        other => other.text(),
    }
}

fn formatting_options(its: &mut Its) -> Outcome {
    let o = its.choose("Paper Orientation", &["Vertical", "Horizontal"], if its.profile.get("orientation") == Some("horizontal") { "Horizontal" } else { "Vertical" })?;
    its.profile.set("orientation", &o.to_ascii_lowercase());
    let cur = match its.profile.get("line formatting") {
        Some("justify") => "Justify",
        Some("auto") => "Auto Carriage Return",
        _ => "None",
    };
    let l = its.choose("Line Formatting", &["Justify", "Auto Carriage Return", "None"], cur)?;
    its.profile.set("line formatting", match l {
        "Justify" => "justify",
        "Auto Carriage Return" => "auto",
        _ => "none",
    });
    let cur = FONTS.iter().copied().find(|f| Some(*f) == its.profile.get("font")).unwrap_or("Elite12");
    let f = its.choose("Font", FONTS, cur)?;
    its.profile.set("font", f);
    Ok(())
}

/// The pages a profile names ("1,3,5to7"); empty for all.
pub fn page_list(s: &str) -> Vec<usize> {
    let mut v = Vec::new();
    for item in s.split(',').map(str::trim) {
        let lower = item.to_ascii_lowercase();
        match lower.split_once("to") {
            Some((a, b)) => {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                    v.extend(a.min(b)..=a.max(b).min(a.min(b) + 9999));
                }
            }
            None => v.extend(lower.parse::<usize>().ok()),
        }
    }
    v
}

/// Lay text out as the formatting options say: lines broken at the
/// width a page holds (Auto Carriage Return and Justify break; None
/// leaves long lines to run off), then only the pages chosen.
pub fn layout(text: &str, its: &Its) -> Vec<String> {
    let f = font(its.profile.get_or("font", "Elite12"));
    let landscape = its.profile.get("orientation") == Some("horizontal");
    let inches = if landscape { 9.5 } else { 7.0 };
    let width = (inches * 120.0 / f.points as f64) as usize;
    let mut lines: Vec<String> = match its.profile.get("line formatting") {
        Some("justify") | Some("auto") => super::mail::wrap(text, width),
        _ => text.split('\n').map(str::to_string).collect(),
    };
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

fn submit(its: &mut Its, master: &[u8], name: &str) -> Outcome {
    let Some(printer) = its.profile.get("printer").map(str::to_string) else {
        return its.say("Failed: Printer not set.");
    };
    if its.server.state(Service::Print) != Some(Run::Started) {
        return its.say("Print Service unavailable or unknown.");
    }
    let who = its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default();
    let copies = its.profile.number("copies", 1) as u32;
    let banner = its.profile.get_or("banner", "").to_string();
    let doc = if banner.is_empty() { name.to_string() } else { format!("{name} {banner}") };
    match its.server.spool.submit(&printer, master, &doc, &who, copies) {
        Ok(_) => its.say(" sent."),
        Err(_) => its.say(" Failed: the printer's queue is full."),
    }
}

fn text_master(its: &Its, data: &[u8]) -> Vec<u8> {
    let text: String = data.iter().map(|&b| b as char).collect();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines = layout(&text, its);
    let landscape = its.profile.get("orientation") == Some("horizontal");
    let f = font(its.profile.get_or("font", "Elite12"));
    let chosen = page_list(its.profile.get_or("pages", ""));
    if chosen.is_empty() {
        return pages::text_pages(&lines, f, landscape);
    }
    let per = pages_per(f, landscape);
    let keep: Vec<String> = lines.chunks(per).enumerate().filter(|(i, _)| chosen.contains(&(i + 1))).flat_map(|(_, c)| c.to_vec()).collect();
    pages::text_pages(&keep, f, landscape)
}

fn pages_per(f: TextFont, landscape: bool) -> usize {
    let height = if landscape { 850 } else { 1100 };
    let leading = f.points * 100 / 72 * 6 / 5;
    ((height - 175) / leading.max(1)).max(1) as usize
}

fn is_interpress(data: &[u8]) -> bool {
    data.starts_with(b"Interpress/Xerox/")
}

fn print_file(its: &mut Its) -> Outcome {
    let typed = its.ask("From File:", "")?;
    let user = its.who.as_ref().map(|w| w.user.clone());
    let p = match files::full(&typed, its.profile.get("directory")).and_then(|f| files::split(&f)) {
        Ok(p) => p,
        Err(why) => return its.say(why),
    };
    let mut place = match resolve_for(&its.server, user.as_ref(), &p.dir) {
        Ok(pl) => pl,
        Err(_) => return its.say("Cannot establish connection to file service."),
    };
    let entry = place.entries().map(|v| v.into_iter().filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(&p.name) && p.version.is_none_or(|n| e.version == n)).max_by_key(|e| e.version));
    let e = match entry {
        Ok(Some(e)) => e,
        Ok(None) => {
            place.finish();
            return its.say("File not found.");
        }
        Err(why) => {
            place.finish();
            return its.say(&why);
        }
    };
    let data = place.read(&e);
    place.finish();
    let data = match data {
        Ok(d) => d,
        Err(why) => return its.say(&why),
    };
    print_data(its, &data, e.file_type, &e.name)
}

fn print_data(its: &mut Its, data: &[u8], kind: u32, name: &str) -> Outcome {
    if kind == T_INTERPRESS || is_interpress(data) {
        its.put("File is in interpress format...sending to the printer...")?;
        return submit(its, data, name);
    }
    if kind != T_TEXT && kind != T_UNSPECIFIED {
        return its.say("This file cannot be printed.");
    }
    its.put("File is being converted to Interpress format... sending to printer...")?;
    let master = text_master(its, data);
    submit(its, &master, name)
}

fn print_local(its: &mut Its) -> Outcome {
    let kind = its.choose("File Type", &["Interpress", "Text"], "Text")?;
    let Some(mut data) = files::receive(its, "Ready to store file. Start sender.")? else { return Ok(()) };
    if kind == "Text" {
        while data.last() == Some(&0x1a) {
            data.pop();
        }
    }
    let t = if kind == "Interpress" { T_INTERPRESS } else { T_TEXT };
    print_data(its, &data, t, "Local File")
}
