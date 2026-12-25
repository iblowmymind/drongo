//! Reading a mailbox at an internet mail provider with IMAP (RFC 3501).
//!
//! The rule of this file: nothing at the provider is ever lost through
//! Drongo.  `Command` is everything that can be said to the server, and the
//! only one that changes anything there is `Mark`, which adds one of two
//! flags to one message.  There is no command that deletes, moves or adds
//! mail, takes a flag off, or changes a label, and none takes text to put
//! into the command line.  A mailbox is left by logging out, never by CLOSE,
//! which would remove what another program had marked deleted.

use std::io::{self, Read, Write};

/// The longest line of an answer, without the strings sent by length.
const MAX_LINE: usize = 1 << 20;
/// The largest string sent by length: a message, which `MAX_FETCH` bounds.
const MAX_LITERAL: usize = super::MAX_FETCH as usize + (1 << 20);
/// The most lines before the answer to a command.
const MAX_LINES: usize = 200_000;
/// How deep lists in an answer nest.
const MAX_DEPTH: usize = 20;

/// The fields that tell one message from another.
const TELLING: &str = "BODY.PEEK[HEADER.FIELDS (MESSAGE-ID DATE FROM SUBJECT)]";

/// What a message can be marked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Seen,
    Answered,
}

/// How the Inbox is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// The server itself lets nothing be changed.
    ReadOnly,
    /// To mark a message.
    ToMark,
}

/// Everything that can be said to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// The name and password follow when the server asks for them.
    LogOn,
    Inbox(Open),
    /// The messages numbered from this one on.
    SearchFrom(u32),
    /// The messages that came on or after a day.
    SearchSince(Day),
    /// What tells a message from others, its size and when it came.
    Look(u32),
    /// The whole message, which leaves it unread.
    Fetch(u32),
    Mark(u32, Flag),
    LogOut,
}

/// A day of the calendar, as IMAP writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl Day {
    pub fn of(unix: i64) -> Day {
        let t = crate::time::DateTime::from_unix(unix);
        Day { year: t.year, month: t.month, day: t.day }
    }
}

impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Command::LogOn => f.write_str("AUTHENTICATE PLAIN"),
            Command::Inbox(Open::ReadOnly) => f.write_str("EXAMINE INBOX"),
            Command::Inbox(Open::ToMark) => f.write_str("SELECT INBOX"),
            Command::SearchFrom(uid) => write!(f, "UID SEARCH UID {uid}:*"),
            Command::SearchSince(d) => {
                let month = MONTHS.get(d.month as usize - 1).copied().unwrap_or("Jan");
                write!(f, "UID SEARCH SINCE {}-{month}-{:04}", d.day, d.year)
            }
            Command::Look(uid) => write!(f, "UID FETCH {uid} (UID INTERNALDATE RFC822.SIZE {TELLING})"),
            Command::Fetch(uid) => write!(f, "UID FETCH {uid} (UID BODY.PEEK[])"),
            Command::Mark(uid, Flag::Seen) => write!(f, "UID STORE {uid} +FLAGS.SILENT (\\Seen)"),
            Command::Mark(uid, Flag::Answered) => write!(f, "UID STORE {uid} +FLAGS.SILENT (\\Answered)"),
            Command::LogOut => f.write_str("LOGOUT"),
        }
    }
}

/// Why something could not be had from a mail server.
#[derive(Debug)]
pub enum Failure {
    /// The connection failed or broke.
    Line(io::Error),
    /// The server's own words.
    Refused(String),
    /// The name or password is wrong, in the server's words.
    LogOn(String),
    /// It said something that makes no sense.
    Confused,
    /// Drongo itself could not keep or read something.
    Here(String),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Failure {
        Failure::Line(e)
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Failure::Line(e) => write!(f, "The connection to the mail server failed: {e}."),
            Failure::Refused(why) => write!(f, "The mail server refused: {why}"),
            Failure::LogOn(why) => write!(f, "The mail server did not take the name or password: {why}"),
            Failure::Here(why) => write!(f, "Drongo could not go on: {why}."),
            Failure::Confused => f.write_str("The mail server's answer makes no sense."),
        }
    }
}

pub type Result<T> = std::result::Result<T, Failure>;

/// A value in an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Atom(String),
    Text(Vec<u8>),
    List(Vec<Value>),
}

impl Value {
    fn number(&self) -> Option<u32> {
        match self {
            Value::Atom(a) => a.parse().ok(),
            Value::Text(_) | Value::List(_) => None,
        }
    }

    fn is(&self, word: &str) -> bool {
        matches!(self, Value::Atom(a) if a.eq_ignore_ascii_case(word))
    }
}

/// A line of an answer, with the strings sent by length in their places.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Line {
    /// The text; a literal is the byte 0 in it, which no line may hold.
    text: Vec<u8>,
    literals: Vec<Vec<u8>>,
}

/// The values of a line.
fn values(line: &Line) -> Option<Vec<Value>> {
    let mut p = Parser { b: &line.text, at: 0, literals: line.literals.iter() };
    let v = p.list(0)?;
    (p.at == p.b.len()).then_some(v)
}

struct Parser<'a> {
    b: &'a [u8],
    at: usize,
    literals: std::slice::Iter<'a, Vec<u8>>,
}

impl Parser<'_> {
    /// The values up to the end of the line or of the list.
    fn list(&mut self, depth: usize) -> Option<Vec<Value>> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut out = Vec::new();
        while let Some(&c) = self.b.get(self.at) {
            match c {
                b' ' => self.at += 1,
                b')' if depth > 0 => return Some(out),
                b'(' => {
                    self.at += 1;
                    out.push(Value::List(self.list(depth + 1)?));
                    if self.b.get(self.at) != Some(&b')') {
                        return None;
                    }
                    self.at += 1;
                }
                b'"' => out.push(Value::Text(self.quoted()?)),
                0 => {
                    self.at += 1;
                    out.push(Value::Text(self.literals.next()?.clone()));
                }
                _ => out.push(self.atom()),
            }
        }
        Some(out)
    }

    fn quoted(&mut self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        loop {
            self.at += 1;
            match *self.b.get(self.at)? {
                b'"' => {
                    self.at += 1;
                    return Some(out);
                }
                b'\\' => {
                    self.at += 1;
                    out.push(*self.b.get(self.at)?);
                }
                c => out.push(c),
            }
        }
    }

    /// An atom; what is between its brackets belongs to it, as in
    /// `BODY[HEADER.FIELDS (DATE)]`.
    fn atom(&mut self) -> Value {
        let start = self.at;
        let mut inside = false;
        while let Some(&c) = self.b.get(self.at) {
            match c {
                b'[' => inside = true,
                b']' => inside = false,
                0 => break,
                b' ' | b'(' | b')' | b'"' if !inside => break,
                _ => {}
            }
            self.at += 1;
        }
        // One that can't begin an atom is one by itself.
        if self.at == start {
            self.at += 1;
        }
        Value::Atom(String::from_utf8_lossy(&self.b[start..self.at]).into_owned())
    }
}

/// The Inbox as it was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inbox {
    /// While this number stays, a message keeps its own.
    pub validity: u32,
    /// The number the next message to come gets.
    pub next: u32,
}

/// What tells a message from others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looks {
    /// The header fields that tell it, as they are.
    pub telling: Vec<u8>,
    pub size: u64,
    /// When it came, in seconds since 1970.
    pub came: i64,
}

/// A connection to an IMAP server.
pub struct Client<S: Read + Write> {
    line: io::BufReader<S>,
    count: u32,
}

impl<S: Read + Write> Client<S> {
    /// Take the server's greeting.
    pub fn greet(line: S) -> Result<Client<S>> {
        let mut c = Client { line: io::BufReader::new(line), count: 0 };
        let hello = c.read()?;
        match hello.text.get(..4).map(<[u8]>::to_ascii_uppercase).as_deref() {
            Some(b"* OK") => Ok(c),
            _ => Err(Failure::Refused(words(&hello.text))),
        }
    }

    fn read(&mut self) -> Result<Line> {
        use std::io::BufRead;
        let mut line = Line::default();
        let mut held = 0;
        loop {
            let start = line.text.len();
            let room = MAX_LINE.saturating_sub(start) as u64;
            (&mut self.line).take(room).read_until(b'\n', &mut line.text)?;
            if line.text.last() != Some(&b'\n') {
                return Err(if line.text.len() >= MAX_LINE { Failure::Confused } else { io::Error::from(io::ErrorKind::UnexpectedEof).into() });
            }
            line.text.pop();
            if line.text.last() == Some(&b'\r') {
                line.text.pop();
            }
            if line.text[start.min(line.text.len())..].contains(&0) {
                return Err(Failure::Confused);
            }
            let Some((at, n)) = literal(&line.text[start.min(line.text.len())..]) else { return Ok(line) };
            held += n;
            if held > MAX_LITERAL {
                return Err(Failure::Confused);
            }
            line.text.truncate(start + at);
            line.text.push(0);
            let mut s = Vec::new();
            if (&mut self.line).take(n as u64).read_to_end(&mut s)? != n {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            line.literals.push(s);
        }
    }

    /// The only place anything is written, but for the answer to the
    /// server's question in `log_on`.
    fn say(&mut self, c: Command) -> Result<String> {
        self.count += 1;
        let tag = format!("D{}", self.count);
        let s = self.line.get_mut();
        s.write_all(format!("{tag} {c}\r\n").as_bytes())?;
        s.flush()?;
        Ok(tag)
    }

    /// The lines before the server's answer to the command `tag`.
    fn answer(&mut self, tag: &str) -> Result<Vec<Line>> {
        let mut lines = Vec::new();
        let mut held = 0;
        loop {
            let line = self.read()?;
            if let Some(end) = line.text.strip_prefix(tag.as_bytes()).and_then(|r| r.strip_prefix(b" ")) {
                let word = end.split(|b| *b == b' ').next().unwrap_or_default().to_ascii_uppercase();
                return match word.as_slice() {
                    b"OK" => Ok(lines),
                    b"NO" | b"BAD" => Err(Failure::Refused(words(end))),
                    _ => Err(Failure::Confused),
                };
            }
            if !line.text.starts_with(b"* ") {
                return Err(Failure::Confused);
            }
            held += line.text.len() + line.literals.iter().map(Vec::len).sum::<usize>();
            if lines.len() >= MAX_LINES || held > MAX_LITERAL + MAX_LINE {
                return Err(Failure::Confused);
            }
            lines.push(line);
        }
    }

    fn run(&mut self, c: Command) -> Result<Vec<Line>> {
        let tag = self.say(c)?;
        self.answer(&tag)
    }

    pub fn log_on(&mut self, name: &str, password: &str) -> Result<()> {
        let tag = self.say(Command::LogOn)?;
        loop {
            let line = self.read()?;
            if line.text.starts_with(b"+") {
                break;
            }
            // Capabilities may come first; an answer now is a refusal.
            if !line.text.starts_with(b"* ") {
                return Err(Failure::LogOn(words(line.text.strip_prefix(tag.as_bytes()).unwrap_or(&line.text))));
            }
        }
        let s = self.line.get_mut();
        s.write_all(format!("{}\r\n", super::plain(name, password)).as_bytes())?;
        s.flush()?;
        match self.answer(&tag) {
            Err(Failure::Refused(why)) => Err(Failure::LogOn(why)),
            r => r.map(|_| ()),
        }
    }

    pub fn open(&mut self, how: Open) -> Result<Inbox> {
        let lines = self.run(Command::Inbox(how))?;
        let said = |what: &str| {
            lines.iter().find_map(|l| {
                let text = String::from_utf8_lossy(&l.text).to_ascii_uppercase();
                let rest = text.strip_prefix("* OK [")?.strip_prefix(what)?.strip_prefix(' ')?;
                rest.split(']').next()?.trim().parse::<u32>().ok()
            })
        };
        Ok(Inbox { validity: said("UIDVALIDITY").ok_or(Failure::Confused)?, next: said("UIDNEXT").ok_or(Failure::Confused)? })
    }

    fn search(&mut self, c: Command) -> Result<Vec<u32>> {
        let mut found: Vec<u32> = Vec::new();
        for line in self.run(c)?.iter().filter(|l| says(l, 1, b"SEARCH")) {
            found.extend(values(line).ok_or(Failure::Confused)?.iter().skip(2).filter_map(Value::number));
        }
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }

    /// The numbers of the messages from `uid` on.
    pub fn from(&mut self, uid: u32) -> Result<Vec<u32>> {
        // `n:*` always has the last message, whatever its number.
        Ok(self.search(Command::SearchFrom(uid))?.into_iter().filter(|u| *u >= uid).collect())
    }

    pub fn since(&mut self, day: Day) -> Result<Vec<u32>> {
        self.search(Command::SearchSince(day))
    }

    /// What the server says of message `uid`; None if it is not there.
    fn fetched(&mut self, uid: u32, c: Command) -> Result<Option<Vec<Value>>> {
        for line in self.run(c)?.iter().filter(|l| says(l, 2, b"FETCH")) {
            // `* n FETCH (...)`, which may also tell of new flags, of this
            // message or another.
            let Some(Value::List(items)) = values(line).ok_or(Failure::Confused)?.pop() else { return Err(Failure::Confused) };
            if item(&items, "UID").and_then(Value::number) == Some(uid) && body(&items).is_some() {
                return Ok(Some(items));
            }
        }
        Ok(None)
    }

    pub fn look(&mut self, uid: u32) -> Result<Option<Looks>> {
        let Some(items) = self.fetched(uid, Command::Look(uid))? else { return Ok(None) };
        let size = item(&items, "RFC822.SIZE").and_then(Value::number).ok_or(Failure::Confused)?;
        let came = match item(&items, "INTERNALDATE") {
            Some(Value::Text(t)) => internal_date(&String::from_utf8_lossy(t)),
            _ => None,
        };
        Ok(Some(Looks { telling: body(&items).ok_or(Failure::Confused)?, size: size.into(), came: came.ok_or(Failure::Confused)? }))
    }

    pub fn fetch(&mut self, uid: u32) -> Result<Option<Vec<u8>>> {
        let Some(items) = self.fetched(uid, Command::Fetch(uid))? else { return Ok(None) };
        body(&items).map(Some).ok_or(Failure::Confused)
    }

    pub fn mark(&mut self, uid: u32, flag: Flag) -> Result<()> {
        self.run(Command::Mark(uid, flag)).map(|_| ())
    }

    /// Leave; the server ends the connection.
    pub fn log_out(&mut self) {
        let _ = self.run(Command::LogOut);
    }

    #[cfg(test)]
    pub fn into_inner(self) -> S {
        self.line.into_inner()
    }
}

/// Whether word `n` of an answer, the star being 0, is this one.
fn says(line: &Line, n: usize, word: &[u8]) -> bool {
    line.text.split(|b| *b == b' ').nth(n).is_some_and(|w| w.eq_ignore_ascii_case(word))
}

/// The length a line ends with if a string sent by length follows, and
/// where that begins.
fn literal(line: &[u8]) -> Option<(usize, usize)> {
    let inner = line.strip_suffix(b"}")?;
    let at = inner.iter().rposition(|b| *b == b'{')?;
    let n = std::str::from_utf8(&inner[at + 1..]).ok()?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.parse().ok()).flatten().map(|n| (at, n))
}

/// The value after `name` in a list of names and values.
fn item<'a>(items: &'a [Value], name: &str) -> Option<&'a Value> {
    items.as_chunks().0.iter().find_map(|[n, v]| n.is(name).then_some(v))
}

fn body(items: &[Value]) -> Option<Vec<u8>> {
    items.as_chunks().0.iter().find_map(|[n, v]| match (n, v) {
        (Value::Atom(a), Value::Text(t)) if a.to_ascii_uppercase().starts_with("BODY[") => Some(t.clone()),
        _ => None,
    })
}

/// A server's words, short enough for a log.
pub fn words(line: &[u8]) -> String {
    let s: String = String::from_utf8_lossy(line).chars().filter(|c| !c.is_control()).take(300).collect();
    s.trim().to_string()
}

/// `17-Jul-1996 02:44:25 -0700`, the day after a blank if it has one digit.
fn internal_date(s: &str) -> Option<i64> {
    let mut p = s.split_whitespace();
    let (date, clock, zone) = (p.next()?, p.next()?, p.next()?);
    let mut d = date.split('-');
    let (day, month, year) = (d.next()?.parse().ok()?, d.next()?, d.next()?.parse().ok()?);
    let month = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(month))? as u32 + 1;
    let mut c = clock.split(':').map(|n| n.parse::<u32>().ok());
    let (hour, minute, second) = (c.next()??, c.next()??, c.next()??);
    let zone: i64 = zone.parse().ok()?;
    let t = crate::time::DateTime { year, month, day, hour, minute, second };
    t.valid().then(|| t.unix_seconds() - (zone / 100 * 3600 + zone % 100 * 60))
}

#[cfg(test)]
pub mod tests;
