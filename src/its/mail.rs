//! ITS mail (ITS 10.0 `ITSRcvCmdsImpl`, `ITSSendCmdsImpl`,
//! `ITSParseImpl`): the user's mailbox on this server's Mail Service,
//! numbered for the session; what is marked for deletion goes at logoff.
//! ITS speaks the older mail format, so a message is read, and made, in
//! that form.

use super::edit::MAX_TEXT;
use super::files::text;
use super::tty::{Answer, Kind, Show};
use super::{x860, Its, Outcome, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::mail::heading::STANDARD_MESSAGE;
use crate::mail::old::{self, OldHeading};
use crate::mail::routing::{Recipient, Report};
use crate::mail::{Delivery, RECEIVED};
use crate::server::{Run, Server};
use crate::time::DateTime;
use crate::xns::filing::attributes::T_TEXT;
use crate::xns::mail::routing::{Mail as Posting, Router};
use crate::xns::mail::Invalid;
use std::time::{Duration, Instant};

/// The mail commands (open with a mailbox).
pub const COMMANDS: &[&str] = &["List Mailbox", "Display Message", "Delete Message", "Undelete Message", "Create Message", "Answer", "Forward"];

/// The body types ITS can show: an 860 document, none said, none there,
/// text, and a file of no type of its own.
const SHOWN: [u32; 5] = [super::files::T_860, 0, old::EMPTY_BODY, T_TEXT, 5];

/// How often the mailbox is looked at for new mail.
const POLL: Duration = Duration::from_secs(30);

/// The longest note the Mail Service takes, and the most a field of
/// names or the subject holds.
const MAX_NOTE: usize = 8000;
const MAX_TO: usize = 2500;
const MAX_FROM: usize = 500;
const MAX_SUBJECT: usize = 100;

/// A message as the session numbers it.
#[derive(Clone, Debug)]
pub struct Msg {
    /// Its index in the mailbox.
    pub index: u32,
    pub posted: i64,
    pub sender: String,
    /// None for one that is not a standard message.
    pub heading: Option<OldHeading>,
    /// The body's text, where a terminal can show it.
    pub content: Option<String>,
    /// What List Mailbox shows as its length: the bytes of its file, heading
    /// and all, and its note's again.
    pub size: usize,
    pub displayed: bool,
    /// Whether a logon has told its owner of it.
    known: bool,
    /// The mailbox's user status, of which that is a bit.
    status: u16,
    pub deleted: bool,
}

impl Msg {
    fn note(&self) -> &str {
        self.heading.as_ref().map_or("", |h| &h.note)
    }

    fn list(&self, of: fn(&OldHeading) -> &Vec<String>) -> &[String] {
        self.heading.as_ref().map_or(&[], |h| of(h))
    }

    /// Who it is from: those it says, or its sender.
    fn from(&self) -> Vec<String> {
        match self.list(|h| &h.from) {
            [] => vec![self.sender.clone()],
            f => f.to_vec(),
        }
    }

    fn has_body(&self) -> bool {
        self.heading.as_ref().is_none_or(|h| h.body_type != old::EMPTY_BODY)
    }
}

/// The session's view of the mailbox.
#[derive(Default)]
pub struct Mail {
    /// Whether the user has a mailbox here (the mail commands are open).
    pub open: bool,
    pub mailbox: String,
    pub msgs: Vec<Msg>,
    /// The number of the message last worked on (0: none yet).
    pub current: usize,
    looked: Option<Instant>,
}

impl Mail {
    pub fn marked(&self) -> usize {
        self.msgs.iter().filter(|m| m.deleted).count()
    }
}

fn read(server: &Server, d: &Delivery) -> Msg {
    let m = &d.message;
    let parts = (0..m.parts.len()).map(|n| server.mail.part(m, n).unwrap_or_default()).collect();
    let (size, heading, data) = if m.contents_type == STANDARD_MESSAGE || m.contents_type == crate::mail::heading::REPORT {
        let file = crate::xns::mail::old::content(&server.chs, m, parts).file;
        let (heading, data) = old::open(&file).unzip();
        let note = heading.as_ref().map_or(0, |h| h.note.len());
        (file.len() + note, heading, data)
    } else {
        (m.parts.iter().map(|p| p.1 as usize).sum(), None, None)
    };
    let heading = heading.map(|h| OldHeading { note: text(&bytes(&h.note)), ..h });
    let data = data.unwrap_or_default();
    let content = match &heading {
        Some(h) if h.body_type == super::files::T_860 => x860::to_text(&data),
        Some(h) if SHOWN.contains(&h.body_type) => Some(text(&data)),
        _ => None,
    };
    Msg { index: d.index, posted: m.posted, sender: m.originator.clone(), heading, content, size, displayed: d.user_status & RECEIVED != 0, known: d.known, status: d.user_status, deleted: false }
}

fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect()
}

/// At logon: find the mailbox and number its messages.
pub fn open(its: &mut Its) -> Outcome {
    let Some(who) = its.who.clone() else { return Ok(()) };
    its.mail = Mail::default();
    its.put("Checking your mailbox...")?;
    if its.server.state(Service::Mail) != Some(Run::Started) {
        return its.say("Could not find a mail service.  Try later.");
    }
    if !its.server.mail.has_mailbox(&who.user.name) {
        return its.say("Could not find your mailbox.");
    }
    its.mail = Mail { open: true, mailbox: who.user.name.clone(), looked: Some(Instant::now()), ..Mail::default() };
    look_for(its);
    if its.mail.msgs.is_empty() {
        return its.say("Your mailbox is empty.");
    }
    let Some(first) = its.mail.msgs.iter().position(|m| !m.known) else { return its.say("You have mail.") };
    its.say("You have new mail.")?;
    for n in first + 1..=its.mail.msgs.len() {
        its.mail.current = n;
        list(its, n)?;
        let m = &mut its.mail.msgs[n - 1];
        m.known = true;
        let _ = its.server.mail.set_status(&its.mail.mailbox, m.index, None, true);
    }
    Ok(())
}

/// Number what has come since; whether anything has.
fn look_for(its: &mut Its) -> bool {
    let last = its.mail.msgs.last().map_or(0, |m| m.index);
    let new: Vec<Msg> = its.server.mail.deliveries(&its.mail.mailbox).unwrap_or_default().iter().filter(|d| d.index > last).map(|d| read(&its.server, d)).collect();
    let any = !new.is_empty();
    its.mail.msgs.extend(new);
    any
}

/// Before a prompt: say so when mail has come.
pub fn look(its: &mut Its) -> Outcome {
    if !its.mail.open || its.mail.looked.is_some_and(|t| t.elapsed() < POLL) {
        return Ok(());
    }
    its.mail.looked = Some(Instant::now());
    if look_for(its) { its.say("You have new mail.") } else { Ok(()) }
}

/// At logoff: delete what was marked.  Whether it could be.
pub fn close(its: &mut Its) -> bool {
    let marked: Vec<u32> = its.mail.msgs.iter().filter(|m| m.deleted).map(|m| m.index).collect();
    if !marked.is_empty() && its.server.state(Service::Mail) != Some(Run::Started) {
        return false;
    }
    let done = marked.into_iter().all(|i| its.server.mail.delete(&its.mail.mailbox, i, i).is_ok());
    if done {
        its.mail = Mail::default();
    }
    done
}

pub fn command(its: &mut Its, c: &str) -> Outcome {
    if its.server.state(Service::Mail) != Some(Run::Started) {
        return Err(Stop::Failed("Mail Service unavailable.  Try later.".into()));
    }
    match c {
        "List Mailbox" => each(its, Offer::Nothing, false, list),
        "Display Message" => display_all(its),
        "Delete Message" => mark(its, true),
        "Undelete Message" => mark(its, false),
        "Create Message" => {
            let me = short(its, &me(its));
            compose(its, Draft { from: me.clone(), reply_to: me, ..Draft::default() }, Make::New)
        }
        "Answer" => {
            each(its, Offer::Current, false, answer)?;
            Ok(())
        }
        _ => forward(its),
    }
}

fn me(its: &Its) -> String {
    its.who.as_ref().map(|w| w.user.name.clone()).unwrap_or_default()
}

// --- Message numbers ---

/// One of a message set's items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Current,
    Next,
    All,
    Deleted,
    Undeleted,
    /// Undeleted ones not displayed yet, and displayed.
    New,
    Old,
    /// Undeleted ones a terminal can't show.
    Unshown,
    Range(usize, usize),
}

const WORDS: [(&str, Item); 8] = [
    ("current", Item::Current),
    ("next", Item::Next),
    ("all", Item::All),
    ("-", Item::Deleted),
    ("undeleted", Item::Undeleted),
    ("*", Item::New),
    ("old", Item::Old),
    ("x", Item::Unshown),
];

/// The most items a set has.
const MAX_ITEMS: usize = 20;

/// Read a message set: words, which may be shortened, numbers and ranges,
/// between commas.  What is wrong with it if it can't be.
pub fn parse_set(typed: &str) -> Result<Vec<Item>, Vec<String>> {
    let items: Vec<&str> = typed.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if items.is_empty() {
        return Err(vec![" - No message specified.".into()]);
    }
    if items.len() > MAX_ITEMS {
        return Err(vec![format!(" - Too many message sets, only {MAX_ITEMS} allowed.")]);
    }
    let mut out = Vec::new();
    let mut wrong = Vec::new();
    for item in items {
        let lower = item.to_ascii_lowercase();
        let number = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().unwrap_or(usize::MAX));
        match WORDS.iter().find(|w| w.0.starts_with(&lower)) {
            Some((_, i)) => out.push(*i),
            None => match (number(&lower), lower.split_once("to").and_then(|(a, b)| Some((number(a.trim())?, number(b.trim())?)))) {
                (Some(n), _) => out.push(Item::Range(n, n)),
                (_, Some((a, b))) => out.push(Item::Range(a, b)),
                _ => wrong.push(format!("{item} is an invalid message set.")),
            },
        }
    }
    if wrong.is_empty() {
        Ok(out)
    } else {
        wrong.push(" Type \"?\" for help.".into());
        Err(wrong)
    }
}

/// The messages an item but Current and Next names, in order; `deleted`
/// takes the deleted ones of a range, not the others.
pub fn named(item: Item, msgs: &[Msg], deleted: bool) -> Vec<usize> {
    let fits = |n: &usize| {
        let Some(m) = n.checked_sub(1).and_then(|n| msgs.get(n)) else { return false };
        match item {
            Item::Deleted => m.deleted,
            Item::Undeleted => !m.deleted,
            Item::New => !m.deleted && !m.displayed,
            Item::Old => !m.deleted && m.displayed,
            Item::Unshown => !m.deleted && m.content.is_none(),
            Item::Range(a, b) if a != b => m.deleted == deleted,
            _ => true,
        }
    };
    let last = msgs.len();
    match item {
        Item::Range(a, b) if a > b => (b.max(1)..=a.min(last)).rev().filter(fits).collect(),
        Item::Range(a, b) => (a.max(1)..=b.min(last)).filter(fits).collect(),
        _ => (1..=last).filter(fits).collect(),
    }
}

/// What `Message number(s): ` offers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Offer {
    Nothing,
    Current,
}

/// Ask for messages, and do `with` each.
fn each(its: &mut Its, offer: Offer, deleted: bool, mut with: impl FnMut(&mut Its, usize) -> Outcome) -> Outcome {
    if its.mail.msgs.is_empty() {
        return its.say("Your mailbox is empty.");
    }
    let mut typed = if offer == Offer::Current { its.mail.current.to_string() } else { String::new() };
    let items = loop {
        its.field("Message number(s): ", &mut typed, Kind::Line, Show::Offer, 340)?;
        if typed.ends_with('?') {
            typed.pop();
            its.fresh()?;
            set_help(its)?;
            continue;
        }
        match parse_set(&typed) {
            Ok(items) => break items,
            Err(wrong) => {
                for w in wrong {
                    if !w.starts_with(' ') {
                        its.fresh()?;
                    }
                    its.say(&w)?;
                }
            }
        }
    };
    its.fresh()?;
    for item in items {
        let out = |n: usize| Stop::Failed(format!("{n}: message out of range."));
        let all = match item {
            Item::Current | Item::Next => {
                let n = its.mail.current + usize::from(item == Item::Next);
                if n == 0 || n > its.mail.msgs.len() {
                    return Err(out(n));
                }
                its.mail.current = n;
                its.say(&format!("{n} is the {} message.", if item == Item::Next { "next" } else { "current" }))?;
                vec![n]
            }
            Item::Range(n, m) if n == m && (n == 0 || n > its.mail.msgs.len()) => return Err(out(n)),
            i => named(i, &its.mail.msgs, deleted),
        };
        for n in all {
            its.mail.current = n;
            with(its, n)?;
        }
    }
    Ok(())
}

fn set_help(its: &mut Its) -> Outcome {
    its.say("Your response can take on any of the following forms:")?;
    for (form, words) in [
        ("Current", "the current message (the message that you last dealt with)"),
        ("Next", "the message following the current message"),
        ("All", "all your messages (both deleted and undeleted, displayed and not displayed)"),
        ("-", "all your messages that are marked for deletion"),
        ("Undeleted", "all your undeleted messages"),
        ("*", "all your undeleted messages that have not been displayed"),
        ("Old", "all your undeleted messages that have been displayed"),
        ("X", "all your messages whose document field cannot be displayed at your terminal"),
        ("<number>", "a single message number"),
        ("<number>to<number>", "an inclusive range of message numbers, may be decreasing"),
        ("<item>,<item>", "where <item> is any of the above"),
    ] {
        its.put(&format!("{form:<20}"))?;
        its.set_margin(20);
        let r = its.say(words);
        its.set_margin(0);
        r?;
        its.fresh()?;
    }
    Ok(())
}

// --- Reading ---

/// A name without the domain and organization it shares with the user.
fn short(its: &Its, name: &str) -> String {
    let me = Name::parse(&me(its), &Name::default());
    let n = Name::parse(name, &Name::default());
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    match (same(&n.domain, &me.domain), same(&n.organization, &me.organization)) {
        (true, true) => n.object,
        (_, true) => format!("{}:{}", n.object, n.domain),
        _ => n.to_string(),
    }
}

fn shorts(its: &Its, names: &[String]) -> String {
    names.iter().map(|n| short(its, n)).collect::<Vec<_>>().join(", ")
}

/// ` 10:05 am`
fn clock(t: DateTime) -> String {
    let h = match t.hour % 12 {
        0 => 12,
        h => h,
    };
    format!(" {h}:{:02} {}", t.minute, if t.hour < 12 { "am" } else { "pm" })
}

/// `Monday, January 2, 1985 10:05 am `
pub fn long_date(unix: i64) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let t = crate::exec::format::local(unix);
    // January 1, 1970 was a Thursday.
    let day = t.unix_seconds().div_euclid(86_400) + 3;
    format!("{}, {} {}, {}{} ", DAYS[day.rem_euclid(7) as usize], MONTHS[t.month as usize - 1], t.day, t.year, clock(t))
}

/// The width of a name in List Mailbox.
const NAME: usize = 18;

/// A message's line in List Mailbox: its number, what it is, when it came,
/// who it is from (to, for one's own), its subject and length.
fn line(its: &Its, n: usize) -> String {
    let m = &its.mail.msgs[n - 1];
    let Some(h) = &m.heading else { return format!("{n:>3} (ITS cannot process the attributes of this message)") };
    let me = me(its);
    let from = m.from();
    let (label, names) = if from.iter().any(|f| f.eq_ignore_ascii_case(&me)) { ("To: ", h.to.clone()) } else { ("", from) };
    let mut who = format!("{label}{}", names.first().map(|n| short(its, n)).unwrap_or_default());
    if names.len() > 1 {
        who.push_str(",...");
    }
    let who: String = who.chars().take(NAME).collect();
    let t = crate::exec::format::local(m.posted);
    let day = if t.day < 10 { format!(" {}/ {}/{:02}", t.month, t.day, t.year.rem_euclid(100)) } else { format!(" {}/{}/{:02}", t.month, t.day, t.year.rem_euclid(100)) };
    let flag = |set: bool, c: char| if set { c } else { ' ' };
    let flags: String = [flag(!m.displayed, '*'), flag(m.deleted, '-'), flag(m.content.is_none(), 'X')].iter().collect();
    format!("{n:>3} {flags}{day:<9}{:<10}{who:<w$}{} ({})", format!("{} ", clock(t)), h.subject, m.size, w = NAME + 1)
}

fn list(its: &mut Its, n: usize) -> Outcome {
    its.fresh()?;
    let l = line(its, n);
    if its.profile.width > 59 || its.profile.width == 0 {
        its.set_margin(45);
    }
    let r = its.put(&l);
    its.set_margin(0);
    r?;
    its.fresh()
}

/// Display Message: CTRL-C stops one, and asks about those after it.
fn display_all(its: &mut Its) -> Outcome {
    let mut stopped = false;
    each(its, Offer::Nothing, false, |its, n| {
        if stopped {
            its.put("...")?;
            if !its.yes("  Continue to display next message? (Y/N): ")? {
                return Err(Stop::Cancel);
            }
        }
        stopped = match display(its, n) {
            Err(Stop::Cancel) => {
                its.fresh()?;
                true
            }
            r => {
                r?;
                false
            }
        };
        Ok(())
    })
}

/// A heading as it is shown, and as Forward puts it in.
fn heading_lines(its: &Its, m: &Msg) -> Vec<String> {
    let Some(h) = &m.heading else { return vec![format!("From: {}", short(its, &m.sender))] };
    let mut out = Vec::new();
    let mut put = |label: &str, value: String| {
        if !value.is_empty() {
            out.push(format!("{label}: {value}"));
        }
    };
    put("To", shorts(its, &h.to));
    put("Copies", shorts(its, &h.cc));
    match h.from.as_slice() {
        [] => put("From", short(its, &m.sender)),
        [one] if one.eq_ignore_ascii_case(&m.sender) => put("From", short(its, one)),
        from => {
            put("Sender", short(its, &m.sender));
            put("From", shorts(its, from));
        }
    }
    put("Subject", h.subject.clone());
    put("Answer to", shorts(its, &h.reply_to));
    put("In reply to", h.in_reply_to.clone());
    out
}

const UNSHOWN: &str = "The content portion of this message cannot be printed at your terminal.";

fn display(its: &mut Its, n: usize) -> Outcome {
    let m = its.mail.msgs[n - 1].clone();
    its.newline()?;
    its.say(&format!("Message {n}:"))?;
    its.say(&format!("Date: {}", long_date(m.posted)))?;
    for l in heading_lines(its, &m) {
        its.say(&l)?;
    }
    if !m.note().is_empty() {
        its.say("Note: ")?;
        its.say(m.note())?;
    }
    if m.has_body() {
        its.newline()?;
        its.say("Content:")?;
        its.say(m.content.as_deref().unwrap_or(UNSHOWN))?;
    }
    if !m.displayed {
        its.mail.msgs[n - 1].displayed = true;
        let _ = its.server.mail.set_status(&its.mail.mailbox, m.index, Some(m.status | RECEIVED), true);
    }
    Ok(())
}

/// Delete Message, or Undelete Message.
fn mark(its: &mut Its, delete: bool) -> Outcome {
    if its.mail.msgs.is_empty() {
        return its.say("Your mailbox is empty.");
    }
    let mut done: Vec<String> = Vec::new();
    let r = each(its, Offer::Current, !delete, |its, n| {
        let m = &mut its.mail.msgs[n - 1];
        if m.deleted == delete {
            return its.say(&format!("Message {n} was {} marked for deletion.", if delete { "already" } else { "not" }));
        }
        m.deleted = delete;
        done.push(n.to_string());
        Ok(())
    });
    match r {
        Err(Stop::Hangup) => return r,
        // What was marked before is still told.
        Err(Stop::Cancel) => its.say(" Cancelled.")?,
        // ITS goes on on the same line.
        Err(Stop::Failed(why)) => its.put(&format!("Failed: {why}"))?,
        Ok(()) => {}
    }
    let what = if delete { "marked for deletion" } else { "no longer marked for deletion" };
    match done.as_slice() {
        [] => its.say(if delete { "No messages were marked for deletion." } else { "No messages were undeleted." }),
        [one] => its.say(&format!("Message {one} {what}.")),
        all => its.say(&format!("{} messages {what}: {}", all.len(), all.join(", "))),
    }
}

// --- Making ---

/// A message being made, its names as they are typed.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub to: String,
    pub copies: String,
    pub from: String,
    pub reply_to: String,
    pub subject: String,
    pub in_reply_to: String,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Make {
    New,
    /// To and the subject are what the message answered gives.
    Answer,
    /// The subject is the message forwarded's.
    Forward,
}

/// Ask for what a message needs, then what to do with it.
fn compose(its: &mut Its, mut d: Draft, make: Make) -> Outcome {
    if make != Make::Answer {
        d.to = its.ask("To: ", "", MAX_TO)?;
    }
    its.field("Copies: ", &mut d.copies, Kind::Line, Show::Again, MAX_TO)?;
    its.fresh()?;
    if make == Make::New {
        d.subject = its.ask("Subject: ", "", MAX_SUBJECT)?;
    }
    let length = d.text.chars().count();
    if length >= MAX_TEXT {
        its.newline()?;
        its.say("You may not enter commentary text.  The amount of text being forwarded already meets the maximum length for a document in ITS.")?;
    } else {
        let mut typed = String::new();
        its.text(ESC_TEXT, &mut typed, MAX_TEXT - length)?;
        its.fresh()?;
        d.text.insert_str(0, &typed);
    }
    deliver(its, d)
}

const ESC_TEXT: &str = "Text (press ESC to terminate): ";

fn answer(its: &mut Its, n: usize) -> Outcome {
    list(its, n)?;
    let m = its.mail.msgs[n - 1].clone();
    let me = short(its, &me(its));
    let from = shorts(its, &m.from());
    let h = m.heading.clone().unwrap_or_default();
    let mut d = Draft { from: me.clone(), reply_to: me.clone(), in_reply_to: format!("{from}'s message of {}", long_date(m.posted)), ..Draft::default() };
    if h.reply_to.is_empty() {
        d.to = from;
        d.copies = [&h.to[..], &h.cc[..]].iter().map(|v| shorts(its, v)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    } else {
        d.to = shorts(its, &h.reply_to);
        d.copies = me;
    }
    d.subject = headed("Re: ", &h.subject);
    compose(its, d, Make::Answer)
}

/// A subject under `label`, once.
fn headed(label: &str, subject: &str) -> String {
    let there = subject.to_ascii_lowercase().contains(label.trim_end().to_ascii_lowercase().as_str());
    format!("{}{subject}", if there { "" } else { label }).chars().take(MAX_SUBJECT).collect()
}

fn forward(its: &mut Its) -> Outcome {
    if its.mail.msgs.is_empty() {
        return its.say("Your mailbox is empty.");
    }
    let me = short(its, &me(its));
    let mut d = Draft { from: me.clone(), reply_to: me, ..Draft::default() };
    let mut any = false;
    each(its, Offer::Current, false, |its, n| {
        list(its, n)?;
        let m = its.mail.msgs[n - 1].clone();
        if m.content.is_none() {
            return its.say("This message cannot be forwarded because of its content type.");
        }
        if !any {
            d.subject = headed("Forwarding: ", m.heading.as_ref().map_or("", |h| &h.subject));
        }
        any = true;
        d.text.push_str(&format!("\n\n------------------\nDate: {}\n{}", long_date(m.posted), heading_lines(its, &m).join("\n")));
        if !m.note().is_empty() {
            d.text.push_str(&format!("\nText: \n\n{}", m.note()));
        }
        if let Some(c) = m.content.as_ref().filter(|_| m.has_body()) {
            d.text.push_str(&format!("\nContent:\n\n\n{c}"));
        }
        if let Some((end, _)) = d.text.char_indices().nth(MAX_TEXT) {
            d.text.truncate(end);
        }
        Ok(())
    })?;
    if !any {
        return its.say("No messages to be forwarded.");
    }
    compose(its, d, Make::Forward)
}

/// The deliver menu: Display, Append, Edit, Help, or RETURN to deliver.
fn deliver(its: &mut Its, mut d: Draft) -> Outcome {
    loop {
        let (option, help) = match its.menu("(Display, Append, Edit, Help, or RETURN to Deliver): ", &["append", "Edit", "Display", "Help"], "Deliver") {
            Ok(a) => a,
            Err(Stop::Cancel) => {
                its.fresh()?;
                if its.answer("Cancel command without delivering message? (Y/N): ", false)? != Answer::No {
                    return Err(Stop::Cancel);
                }
                its.fresh()?;
                continue;
            }
            Err(e) => return Err(e),
        };
        // What is stopped on the way comes back here.
        let r = match (option, help) {
            ("", _) => its.newline().and_then(|()| its.say("For help with a specific option, type the option name followed by \"?\" and then RETURN.")),
            // Whoever stops the help drops the message.
            (o, true) => match option_help(its, o) {
                Err(Stop::Cancel) => return Err(Stop::Cancel),
                r => r,
            },
            ("Display", _) => show_draft(its, &d),
            ("append", _) => its.edit(ESC_TEXT, &mut d.text, true, MAX_TEXT),
            ("Edit", _) => edit(its, &mut d),
            ("Help", _) => ["Display", "append", "Edit", "Deliver"].into_iter().try_for_each(|o| option_help(its, o)),
            _ => match send(its, &d) {
                Ok(true) => return Ok(()),
                Ok(false) => Ok(()),
                Err(e) => Err(e),
            },
        };
        match r {
            Err(Stop::Cancel) => its.say(" Cancelled.")?,
            r => r?,
        }
    }
}

fn option_help(its: &mut Its, option: &str) -> Outcome {
    let lines: &[&str] = match option {
        "Display" => &["\"Display\" displays the message you typed for review."],
        "append" => &["\"Append\" allows you to add more text to the end of your message."],
        "Edit" => &[
            "\"Edit\" asks which field to change, and starts at the beginning of it. Press ESC when you are done.",
            "What you type is put in where you are. BACKSPACE erases the character before, CTRL-W the word before.",
            "CTRL-F moves forward: then a space, to the next space; a period, to the next end of a sentence; RETURN, to the next blank line; other text, to where that text is next.",
            "CTRL-R shows the text again.",
        ],
        "Help" => &["\"Help\" tells of each option. For help with a specific option, type the option name followed by \"?\" and then RETURN."],
        _ => &["Press RETURN to deliver your composed message."],
    };
    lines.iter().try_for_each(|l| its.say(l))
}

fn show_draft(its: &mut Its, d: &Draft) -> Outcome {
    its.fresh()?;
    for (label, value) in [("Subject", &d.subject), ("In reply to", &d.in_reply_to), ("To", &d.to), ("From", &d.from), ("Copies", &d.copies), ("Answer to", &d.reply_to)] {
        if !value.is_empty() {
            its.say(&format!("{label}: {value}"))?;
        }
    }
    if !d.text.is_empty() {
        its.say("Text: ")?;
        its.say(&d.text)?;
        its.newline()?;
    }
    its.fresh()
}

const FIELDS: [&str; 8] = ["All", "subject", "to", "from", "copies", "answer to", "text", "Help"];

fn edit(its: &mut Its, d: &mut Draft) -> Outcome {
    loop {
        let (field, help) = its.menu("Field (All, Subject, To, From, Copies, Answer to, Text, Help): ", &FIELDS, "Help")?;
        if field.is_empty() {
            continue;
        }
        if help || field == "Help" {
            option_help(its, "Edit")?;
            continue;
        }
        for f in FIELDS[1..7].iter().filter(|f| field == "All" || field == **f) {
            let (prompt, value, max) = match *f {
                "subject" => ("Subject (press ESC to terminate): ", &mut d.subject, MAX_SUBJECT),
                "to" => ("To (press ESC to terminate): ", &mut d.to, MAX_TO),
                "from" => ("From (press ESC to terminate): ", &mut d.from, MAX_FROM),
                "copies" => ("Copies (press ESC to terminate): ", &mut d.copies, MAX_TO),
                "answer to" => ("Answer To (press ESC to terminate): ", &mut d.reply_to, MAX_FROM),
                _ => (ESC_TEXT, &mut d.text, MAX_TEXT),
            };
            its.fresh()?;
            its.edit(prompt, value, false, max)?;
        }
        its.fresh()?;
        if !its.yes("Continue editing? (Y/N): ")? {
            return Ok(());
        }
    }
}

// --- Sending ---

/// The names of a list, each with the domain and organization it leaves
/// out; None to not send after all.
fn names(its: &mut Its, typed: &str) -> Result<Option<Vec<String>>, Stop> {
    let me = Name::parse(&me(its), &Name::default());
    let mut out: Vec<String> = Vec::new();
    for n in typed.split([',', '\n']).map(str::trim).filter(|s| !s.is_empty()) {
        if n.matches(':').count() > 2 {
            its.fresh()?;
            its.say(&format!("Too many separators in this name: {n}"))?;
            if !its.yes("OK to skip this name? (Y/N): ")? {
                return Ok(None);
            }
            continue;
        }
        out.push(Name::parse(n, &Name::new("", &me.domain, &me.organization)).to_string());
    }
    Ok(Some(out))
}

/// Send it, asked how: whether it went.
fn send(its: &mut Its, d: &Draft) -> Result<bool, Stop> {
    let mut ready = true;
    if d.subject.trim().is_empty() {
        its.say("No subject specified, cannot deliver.")?;
        ready = false;
    }
    if d.to.trim().is_empty() && d.copies.trim().is_empty() {
        its.say("No recipients specified, cannot deliver.")?;
        ready = false;
    }
    if !ready {
        its.say("Please edit or type Control-C to cancel.")?;
        return Ok(false);
    }
    let long = d.text.chars().count().saturating_sub(MAX_NOTE);
    if long > 0 {
        its.say(&format!("Message is {long} characters too long to send as a mail note."))?;
        its.say("You may send it as a Xerox 860 document, a Text document or edit it to make it shorter and send as a Mail Note.")?;
    }
    let sent = its.option("Send as (Xerox 860, Mail Note, Text): ", &["Mail Note", "Text", "Xerox 860"], "Mail Note").and_then(|how| {
        its.fresh()?;
        if how == "Mail Note" && long > 0 {
            return Ok(false);
        }
        post(its, d, how)
    });
    match sent {
        Err(Stop::Cancel) => {
            its.fresh()?;
            its.say("Delivery cancelled.")?;
            Ok(false)
        }
        r => r,
    }
}

const NOBODY: &str = "There are no recipients of this message. Not sent.";

fn post(its: &mut Its, d: &Draft, how: &str) -> Result<bool, Stop> {
    its.put("Parsing...")?;
    let mut lists = Vec::new();
    for typed in [&d.to, &d.copies, &d.from, &d.reply_to] {
        lists.push(names(its, typed)?.ok_or(Stop::Cancel)?);
    }
    let [to, cc, from, reply_to] = <[Vec<String>; 4]>::try_from(lists).unwrap_or_default();
    if to.is_empty() && cc.is_empty() {
        its.fresh()?;
        its.say(NOBODY)?;
        return Ok(false);
    }
    its.put("sending...")?;
    let me = me(its);
    let text = d.text.replace('\n', "\r");
    let (body_type, note, data) = match how {
        "Mail Note" => (old::EMPTY_BODY, text, Vec::new()),
        "Text" => (T_TEXT, String::new(), bytes(&text)),
        _ => (super::files::T_860, String::new(), x860::from_text(&d.text)),
    };
    let mut all: Vec<Recipient> = Vec::new();
    for n in to.iter().chain(&cc) {
        let name = Name::parse(n, &Name::default());
        if !all.iter().any(|r| r.name.same(&name)) {
            all.push(Recipient { name, id: all.len() as u16, report: Report::NonDelivery });
        }
    }
    let heading = OldHeading { from, to, cc, reply_to, subject: d.subject.clone(), in_reply_to: d.in_reply_to.clone(), note, body_size: data.len() as u32, body_type };
    let server = its.server.clone();
    let here = Name::parse(&server.name(), &Name::default());
    let poster = Name::parse(&me, &Name::default());
    let router = Router { store: &server.mail, db: &server.chs, here: &here, network: Some(&server.client) };
    let refused: Vec<(Invalid, &Recipient)> = all.iter().filter_map(|r| Some((router.refusal(&poster, r, true)?, r))).collect();
    if !refused.is_empty() {
        its.fresh()?;
        its.say("Invalid recipient(s) found.")?;
        for (words, of) in [
            ("Could not find mailboxes for these name(s): ", &[Invalid::NoSuchRecipient, Invalid::NoMailbox][..]),
            ("These name(s) could not be validated: ", &[Invalid::NoDLsAllowed, Invalid::ReportNotAllowed][..]),
            ("These name(s) are illegal: ", &[Invalid::IllegalName][..]),
        ] {
            let these: Vec<String> = refused.iter().filter(|(why, _)| of.contains(why)).map(|(_, r)| short(its, &r.name.to_string())).collect();
            if !these.is_empty() {
                its.say(&format!("{words}{}", these.join(", ")))?;
            }
        }
        if !its.yes("Deliver anyway? (Y/N): ")? {
            return Err(Stop::Cancel);
        }
        if refused.len() == all.len() {
            its.say(NOBODY)?;
            return Ok(false);
        }
        its.put("...retrying...sending...")?;
    }
    let bad: Vec<Name> = refused.iter().map(|(_, r)| r.name.clone()).collect();
    let to: Vec<Recipient> = all.iter().filter(|r| !bad.iter().any(|b| b.same(&r.name))).cloned().collect();
    let id = format!("{:016x}", u64::from_be_bytes(crate::prefix::secret::random().unwrap_or_default()));
    let room = || Stop::Failed("No room in Mail Service for your message.".into());
    let parts = old::to_new(&old::compose(&heading, data), &me, &id, "").map_err(|_| room())?;
    let parts: Vec<(u32, crate::mail::Body)> = parts.into_iter().map(|(k, b)| (k, b.into())).collect();
    let posting = Posting { originator: Some(&poster), return_to: Some(&poster), contents_type: STANDARD_MESSAGE, optional: &[0, 0], parts: &parts };
    router.post(posting, &to).map_err(|_| room())?;
    its.say("message sent.")?;
    Ok(true)
}

/// A message for tests and robustness cases.
#[cfg(test)]
pub fn msg(content: Option<&str>, displayed: bool, deleted: bool) -> Msg {
    Msg { index: 1, posted: 0, sender: String::new(), heading: Some(OldHeading::default()), content: content.map(str::to_string), size: 0, displayed, known: displayed, status: 0, deleted }
}
