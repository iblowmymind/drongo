//! ITS mail: the user's mailbox on this server's Mail Service, numbered
//! for the session; deletions happen at logoff (ITS User Guide 10.0,
//! chapters 3 and 4).

use super::{Its, Outcome, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::mail::format::{self, Heading};
use crate::mail::heading::*;
use crate::server::Run;

/// The mail commands (open with a mailbox).
pub const COMMANDS: &[&str] = &["list mailbox", "display message", "delete message", "undelete message", "create message", "answer", "forward"];

/// Only the first so many messages are reachable in a session.
pub const MAX_SESSION: usize = 200;

/// A message as the session numbers it.
#[derive(Clone, Debug)]
pub struct Msg {
    /// Its index in the mailbox.
    pub index: u32,
    pub posted: i64,
    pub heading: Heading,
    /// The note's text; None when it is no note (a document, a folder).
    pub text: Option<String>,
    /// Characters, as List Mailbox shows them.
    pub size: usize,
    pub displayed: bool,
    pub deleted: bool,
}

/// The session's view of the mailbox.
#[derive(Default)]
pub struct Mail {
    /// Whether the user has a mailbox here (the mail commands are open).
    pub open: bool,
    pub mailbox: String,
    pub msgs: Vec<Msg>,
    /// The message last worked on (an index into msgs).
    pub current: Option<usize>,
}

fn read(server: &crate::server::Server, d: &crate::mail::Delivery) -> Msg {
    let m = &d.message;
    let part = |n: usize| server.mail.part(m, n).unwrap_or_default();
    let mut heading = Heading::default();
    let mut text = None;
    if m.contents_type == STANDARD_MESSAGE {
        for (n, (kind, _)) in m.parts.iter().enumerate() {
            match *kind {
                HEADING_PART if n == 0 => heading = Heading::decode(&part(0)),
                MULTINATIONAL_NOTE | IA5_NOTE if text.is_none() => text = Some(format::note_text(&part(n)).replace('\r', "\n")),
                _ => {}
            }
        }
    }
    if heading.originator.is_none() {
        heading.originator = Some(m.originator.clone());
    }
    let size = text.as_ref().map_or_else(|| m.parts.iter().map(|p| p.1 as usize).sum(), String::len);
    Msg { index: d.index, posted: m.posted, heading, text, size, displayed: d.known, deleted: false }
}

/// At logon: find the mailbox and number its messages.
pub fn open(its: &mut Its) -> Outcome {
    let Some(who) = its.who.clone() else { return Ok(()) };
    its.mail = Mail::default();
    if its.server.state(Service::Mail) != Some(Run::Started) {
        return its.say("Failed: Could not find a mail service. Try later.");
    }
    if !its.server.mail.has_mailbox(&who.user.name) {
        return its.say("Failed: Could not find your mailbox.");
    }
    its.put("Checking your mail box.")?;
    let deliveries = its.server.mail.deliveries(&who.user.name).unwrap_or_default();
    let msgs: Vec<Msg> = deliveries.iter().take(MAX_SESSION).map(|d| read(&its.server, d)).collect();
    its.mail = Mail { open: true, mailbox: who.user.name.clone(), msgs, current: None };
    if its.mail.msgs.is_empty() {
        return its.say(" Your mail box is empty.");
    }
    let new: Vec<usize> = (0..its.mail.msgs.len()).filter(|&i| !its.mail.msgs[i].displayed).collect();
    if new.is_empty() {
        its.say("")?;
        return list(its, &(0..its.mail.msgs.len()).collect::<Vec<_>>());
    }
    its.say(" You have new mail.")?;
    list(its, &new)
}

/// At logoff: delete what was marked.
pub fn close(its: &mut Its) -> Outcome {
    if !its.mail.open {
        return Ok(());
    }
    let marked: Vec<u32> = its.mail.msgs.iter().filter(|m| m.deleted).map(|m| m.index).collect();
    for i in marked {
        let _ = its.server.mail.delete(&its.mail.mailbox, i, i);
    }
    its.mail = Mail::default();
    Ok(())
}

pub fn command(its: &mut Its, c: &str) -> Outcome {
    match c {
        "list mailbox" => {
            let v = numbers(its, "Enter message number(s):", "All", Pick::Any)?;
            list(its, &v)
        }
        "display message" => {
            let v = numbers(its, "Enter message number(s):", "Next", Pick::Undeleted)?;
            for i in v {
                display(its, i)?;
            }
            Ok(())
        }
        "delete message" => {
            let d = its.mail.current.map(|i| (i + 1).to_string()).unwrap_or_default();
            let v = numbers(its, "Enter message number(s):", &d, Pick::Undeleted)?;
            let newly: Vec<usize> = v.into_iter().filter(|&i| !its.mail.msgs[i].deleted).collect();
            for &i in &newly {
                its.mail.msgs[i].deleted = true;
                its.mail.current = Some(i);
            }
            match newly.len() {
                0 => Ok(()),
                1 => its.say(&format!("Message {} marked for deletion.", newly[0] + 1)),
                n => its.say(&format!("{n} messages marked for deletion: {}.", joined(&newly))),
            }
        }
        "undelete message" => {
            let v = numbers(its, "Enter message number(s):", "Deleted", Pick::Any)?;
            let back: Vec<usize> = v.into_iter().filter(|&i| its.mail.msgs[i].deleted).collect();
            for &i in &back {
                its.mail.msgs[i].deleted = false;
            }
            match back.len() {
                0 => Ok(()),
                1 => its.say(&format!("Message {} no longer marked for deletion.", back[0] + 1)),
                n => its.say(&format!("{n} messages no longer marked for deletion: {}.", joined(&back))),
            }
        }
        "create message" => create(its),
        "answer" => answer(its),
        _ => forward(its),
    }
}

fn joined(v: &[usize]) -> String {
    v.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(", ")
}

/// Which messages a range takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    /// Ranges skip deleted messages.
    Undeleted,
    Any,
}

/// A message number list (guide chapter 3): Current, Next, All, Deleted,
/// Undeleted, `*`, Old, `x`, n, `ntom`, joined by commas; words may be
/// shortened.  The messages, in the order named, or why not.
pub fn parse_numbers(list: &str, msgs: &[Msg], current: Option<usize>, pick: Pick) -> Result<Vec<usize>, String> {
    let mut out: Vec<usize> = Vec::new();
    let n = msgs.len();
    let take = |out: &mut Vec<usize>, i: usize| {
        if !out.contains(&i) {
            out.push(i);
        }
    };
    let skip = |i: usize| pick == Pick::Undeleted && msgs[i].deleted;
    for item in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let lower = item.to_ascii_lowercase();
        let word = |w: &str| w.starts_with(&lower);
        if lower.chars().all(|c| c.is_ascii_digit()) {
            let k: usize = lower.parse().map_err(|_| format!("Failed: {item}: message out of range."))?;
            if k == 0 || k > n {
                return Err(format!("Failed: {item}: message out of range."));
            }
            take(&mut out, k - 1);
        } else if let Some((a, b)) = lower.split_once("to").filter(|(a, b)| !a.is_empty() && !b.is_empty() && a.chars().chain(b.chars()).all(|c| c.is_ascii_digit())) {
            let (a, b): (usize, usize) = (a.parse().unwrap_or(0), b.parse().unwrap_or(0));
            if a == 0 || b == 0 || a > n || b > n {
                return Err(format!("Failed: {item}: message out of range."));
            }
            let range: Vec<usize> = if a <= b { (a - 1..b).collect() } else { (b - 1..a).rev().collect() };
            for i in range.into_iter().filter(|&i| !skip(i)) {
                take(&mut out, i);
            }
        } else if lower == "*" {
            (0..n).filter(|&i| !msgs[i].displayed && !skip(i)).for_each(|i| take(&mut out, i));
        } else if lower == "x" {
            (0..n).filter(|&i| msgs[i].text.is_none() && !skip(i)).for_each(|i| take(&mut out, i));
        } else if word("current") {
            take(&mut out, current.ok_or_else(|| format!("Failed: {item}: message number reference invalid."))?);
        } else if word("next") {
            let from = current.map_or(0, |c| c + 1);
            let i = (from..n).find(|&i| !msgs[i].deleted).ok_or_else(|| format!("Failed: {item}: message out of range."))?;
            take(&mut out, i);
        } else if word("all") {
            (0..n).filter(|&i| !skip(i)).for_each(|i| take(&mut out, i));
        } else if word("deleted") {
            (0..n).filter(|&i| msgs[i].deleted).for_each(|i| take(&mut out, i));
        } else if word("undeleted") {
            (0..n).filter(|&i| !msgs[i].deleted).for_each(|i| take(&mut out, i));
        } else if word("old") {
            (0..n).filter(|&i| msgs[i].displayed && !skip(i)).for_each(|i| take(&mut out, i));
        } else {
            return Err(format!("Failed: {item}: message number reference invalid."));
        }
    }
    Ok(out)
}

fn numbers(its: &mut Its, prompt: &str, default: &str, pick: Pick) -> Result<Vec<usize>, Stop> {
    if its.mail.msgs.is_empty() {
        its.say("Your mail box is empty.")?;
        return Err(Stop::Cancel);
    }
    let typed = its.ask(prompt, default)?;
    match parse_numbers(&typed, &its.mail.msgs, its.mail.current, pick) {
        Ok(v) => Ok(v),
        Err(why) => {
            its.say(&why)?;
            Err(Stop::Cancel)
        }
    }
}

fn short_name(n: &str) -> &str {
    n.split(':').next().unwrap_or(n)
}

fn date(unix: i64) -> String {
    crate::exec::format::local_date(unix)
}

/// The List Mailbox line: number (`-` when marked for deletion), `*` if
/// not yet displayed, date, sender (or `To:` for one's own), subject,
/// length.
fn line(its: &Its, i: usize) -> String {
    let m = &its.mail.msgs[i];
    let me = its.who.as_ref().map(|w| w.user.name.as_str()).unwrap_or("");
    let from = m.heading.originator.clone().unwrap_or_default();
    let who = if from.eq_ignore_ascii_case(me) { format!("To: {}", m.heading.to.first().map_or("", |t| short_name(t))) } else { short_name(&from).to_string() };
    let day = date(m.posted);
    let day = day.split(' ').next().unwrap_or("").to_string();
    format!("{:>3}{}{} {day} {who} {} ({})", i + 1, if m.deleted { "-" } else { " " }, if m.displayed { " " } else { "*" }, m.heading.subject, m.size)
}

fn list(its: &mut Its, v: &[usize]) -> Outcome {
    for &i in v {
        let l = line(its, i);
        its.say(&l)?;
    }
    Ok(())
}

fn names(v: &[String]) -> String {
    v.join(", ")
}

fn display(its: &mut Its, i: usize) -> Outcome {
    its.mail.current = Some(i);
    let m = its.mail.msgs[i].clone();
    its.say(&format!("Message {}:", i + 1))?;
    its.say(&format!("Date: {}", date(m.posted)))?;
    its.say(&format!("To: {}", names(&m.heading.to)))?;
    if !m.heading.copies.is_empty() {
        its.say(&format!("Copies: {}", names(&m.heading.copies)))?;
    }
    its.say(&format!("From: {}", m.heading.originator.clone().unwrap_or_default()))?;
    its.say(&format!("Subject: {}", m.heading.subject))?;
    if !m.heading.reply_to.is_empty() {
        its.say(&format!("Answer to: {}", names(&m.heading.reply_to)))?;
    }
    match &m.text {
        Some(t) => {
            its.say("Note:")?;
            for l in wrap(t, its.profile.number("width", 79)) {
                its.say(&l)?;
            }
        }
        None => its.say("This message cannot be displayed on a terminal.")?,
    }
    if !m.displayed {
        its.mail.msgs[i].displayed = true;
        let _ = its.server.mail.set_status(&its.mail.mailbox, m.index, None, true);
    }
    Ok(())
}

/// Break text at the terminal width (0: as it is).
pub fn wrap(t: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for line in t.split('\n') {
        if width == 0 || line.len() <= width {
            out.push(line.to_string());
            continue;
        }
        let mut cur = String::new();
        for word in line.split(' ') {
            if !cur.is_empty() && cur.len() + 1 + word.len() > width {
                out.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            let mut w = word;
            while w.len() > width {
                let (a, b) = w.split_at(w.char_indices().nth(width).map_or(w.len(), |(i, _)| i));
                out.push(a.to_string());
                w = b;
            }
            cur.push_str(w);
        }
        out.push(cur);
    }
    out
}

/// A message being made.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub to: Vec<String>,
    pub copies: Vec<String>,
    pub reply_to: Vec<String>,
    pub subject: String,
    pub text: String,
}

/// Names typed as a comma list, each in the user's domain unless it
/// says otherwise; each must be a mailbox's.  The names, and those not
/// found.
fn recipients(its: &Its, typed: &str) -> (Vec<String>, Vec<String>) {
    let (d, o) = its.server.domain();
    let mut good = Vec::new();
    let mut bad = Vec::new();
    for n in typed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let name = Name::parse(n, &Name::new("", &d, &o));
        match its.server.chs.distinguished(&name) {
            Some(full) if its.server.mail.has_mailbox(&full.to_string()) => good.push(full.to_string()),
            _ => bad.push(n.to_string()),
        }
    }
    (good, bad)
}

fn ask_names(its: &mut Its, prompt: &str, default: &str, required: bool) -> Result<Vec<String>, Stop> {
    loop {
        let typed = its.ask(prompt, default)?;
        let (good, bad) = recipients(its, &typed);
        if !bad.is_empty() {
            for b in &bad {
                its.say(&format!("{b} is not a valid recipient."))?;
            }
            if good.is_empty() || !its.yes("Send to the others anyway? (Y/N):")? {
                continue;
            }
        }
        if required && good.is_empty() {
            continue;
        }
        return Ok(good);
    }
}

fn create(its: &mut Its) -> Outcome {
    let to = ask_names(its, "To:", "", true)?;
    let copies = ask_names(its, "Copies:", "", false)?;
    let subject = loop {
        let s = its.ask("Subject:", "")?;
        if !s.trim().is_empty() {
            break s;
        }
    };
    let text = its.read_text("Text (press ESC to terminate):")?;
    deliver(its, Draft { to, copies, subject, text, ..Draft::default() }, "Cancel command without delivering message? (Y/N):")
}

fn answer(its: &mut Its) -> Outcome {
    let d = its.mail.current.map(|i| (i + 1).to_string()).unwrap_or_default();
    let v = numbers(its, "Enter message number(s):", &d, Pick::Undeleted)?;
    let Some(&i) = v.first() else { return Ok(()) };
    its.mail.current = Some(i);
    let l = line(its, i);
    its.say(&l)?;
    let m = its.mail.msgs[i].clone();
    let to: Vec<String> = if m.heading.reply_to.is_empty() { m.heading.originator.clone().into_iter().collect() } else { m.heading.reply_to.clone() };
    let me = its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default();
    let copies = ask_names(its, "Copies:", short_name(&me), false)?;
    let text = its.read_text("Enter message text (press ESC to terminate):")?;
    let subject = if m.heading.subject.to_ascii_lowercase().starts_with("re:") { m.heading.subject.clone() } else { format!("Re: {}", m.heading.subject) };
    deliver(its, Draft { to, copies, subject, text, ..Draft::default() }, "Cancel command without delivering message? (Y/N):")
}

fn forward(its: &mut Its) -> Outcome {
    let d = its.mail.current.map(|i| (i + 1).to_string()).unwrap_or_default();
    let v = numbers(its, "Message number(s):", &d, Pick::Undeleted)?;
    for &i in &v {
        let l = line(its, i);
        its.say(&l)?;
    }
    let to = ask_names(its, "To:", "", true)?;
    let copies = ask_names(its, "Copies:", "", false)?;
    let comment = its.read_text("Text (press ESC to terminate):")?;
    let mut text = comment;
    let mut subject = String::new();
    for &i in &v {
        let m = its.mail.msgs[i].clone();
        if subject.is_empty() {
            subject = m.heading.subject.clone();
        }
        text.push_str(&format!("\n\n----- Forwarded message -----\nDate: {}\nFrom: {}\nTo: {}\nSubject: {}\n\n{}", date(m.posted), m.heading.originator.clone().unwrap_or_default(), names(&m.heading.to), m.heading.subject, m.text.unwrap_or_default()));
    }
    deliver(its, Draft { to, copies, subject, text, ..Draft::default() }, "Cancel Forward command? (Y/N):")
}

const DELIVER: &[&str] = &["Display", "Append", "Edit", "Help", "Deliver"];
const FIELDS: &[&str] = &["All", "Subject", "To", "From", "Copies", "Answer to", "Text", "Help"];

/// The deliver menu: Display, Append, Edit, Help, or RETURN to deliver.
fn deliver(its: &mut Its, mut d: Draft, cancel: &str) -> Outcome {
    loop {
        let a = match its.choose_or_return("(Display, Append, Edit, Help, or RETURN to Deliver):", DELIVER) {
            Ok(a) => a,
            Err(Stop::Cancel) => {
                if its.yes(cancel)? {
                    return Ok(());
                }
                continue;
            }
            Err(e) => return Err(e),
        };
        match a {
            "Display" => show_draft(its, &d)?,
            "Append" => {
                let more = its.read_text("Text (press ESC to terminate):")?;
                if !d.text.is_empty() && !d.text.ends_with('\n') {
                    d.text.push('\n');
                }
                d.text.push_str(&more);
            }
            "Edit" => edit(its, &mut d)?,
            "Help" => its.say("Display shows the message; Append adds text; Edit changes a field; RETURN delivers it.")?,
            _ => return send(its, &d),
        }
    }
}

fn show_draft(its: &mut Its, d: &Draft) -> Outcome {
    let me = its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default();
    its.say(&format!("To: {}", names(&d.to)))?;
    if !d.copies.is_empty() {
        its.say(&format!("Copies: {}", names(&d.copies)))?;
    }
    its.say(&format!("From: {me}"))?;
    its.say(&format!("Subject: {}", d.subject))?;
    if !d.reply_to.is_empty() {
        its.say(&format!("Answer to: {}", names(&d.reply_to)))?;
    }
    its.say("Note:")?;
    for l in wrap(&d.text, its.profile.number("width", 79)) {
        its.say(&l)?;
    }
    Ok(())
}

fn edit(its: &mut Its, d: &mut Draft) -> Outcome {
    loop {
        let f = its.choose("Field", FIELDS, "All")?;
        match f {
            "Help" => {
                its.say("Choose the field to change; in it CTRL-F finds, CTRL-W deletes a word, CTRL-R redisplays, ESC ends.")?;
                continue;
            }
            "Subject" => d.subject = its.edit_text(&d.subject)?,
            "To" => d.to = ask_names(its, "To:", &d.to.join(", "), true)?,
            "Copies" => d.copies = ask_names(its, "Copies:", &d.copies.join(", "), false)?,
            "Answer to" => d.reply_to = ask_names(its, "Answer to:", &d.reply_to.join(", "), false)?,
            "From" => its.say("The sender is the user logged on.")?,
            "Text" => d.text = its.edit_text(&d.text)?,
            _ => {
                d.to = ask_names(its, "To:", &d.to.join(", "), true)?;
                d.copies = ask_names(its, "Copies:", &d.copies.join(", "), false)?;
                d.subject = its.edit_text(&d.subject)?;
                d.text = its.edit_text(&d.text)?;
            }
        }
        if !its.yes("Continue editing? (Y/N):")? {
            return Ok(());
        }
    }
}

const SEND_AS: &[&str] = &["Mail Note", "Text"];

fn send(its: &mut Its, d: &Draft) -> Outcome {
    let kind = its.choose("Send as", SEND_AS, "Text")?;
    let me = its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default();
    its.put("Parsing... sending...")?;
    let h = Heading { originator: Some(me.clone()), to: d.to.clone(), copies: d.copies.clone(), reply_to: d.reply_to.clone(), subject: d.subject.clone() };
    let mut all: Vec<String> = d.to.iter().chain(&d.copies).cloned().collect();
    all.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let body_kind = if kind == "Mail Note" { MULTINATIONAL_NOTE } else { IA5_NOTE };
    let text = d.text.replace('\n', "\r");
    let sender = Name::parse(&me, &Name::default());
    match crate::xns::mail::routing::send_note(&its.server, &h, Some(&sender), body_kind, &text, &all) {
        Ok(_) => its.say(" message sent."),
        Err(_) => its.say(" Failed: No room in Mail Service for your message."),
    }
}

/// A message for tests and robustness cases.
#[cfg(test)]
pub fn msg(text: Option<&str>, displayed: bool, deleted: bool) -> Msg {
    Msg { index: 1, posted: 0, heading: Heading::default(), text: text.map(str::to_string), size: 0, displayed, deleted }
}
