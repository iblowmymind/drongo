//! The Interactive Terminal Service (ITS): mail, filing and printing for
//! a plain terminal, as the ITS User Guide 10.0 describes it (no ITS code
//! survives on the Services floppies; the notes are in
//! docs/audit/its.md).  A terminal reaches it through the ITS address (a
//! Telnet port), or from a workstation through GAP (service 3).
//!
//! Lines are edited teletypewriter style: BACKSPACE shows `\` and the
//! character taken back, CTRL-W the word taken back in parentheses.

pub mod files;
pub mod mail;
pub mod profile;
pub mod print;
pub mod xmodem;

use crate::exec::term::Term;
use crate::prefix::{Db, Error};
use crate::server::Server;
use rusqlite::{params, OptionalExtension};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const BS: u8 = 8;
pub const DEL: u8 = 127;
pub const CTRL_C: u8 = 3;
pub const CTRL_F: u8 = 6;
pub const CTRL_R: u8 = 18;
pub const CTRL_W: u8 = 23;
pub const ESC: u8 = 27;

/// The longest line or text ITS takes, in characters (a mail note's
/// limit).
pub const MAX_TEXT: usize = 8000;

/// Why a command stopped early.
#[derive(Debug)]
pub enum Stop {
    /// CTRL-C: back to the prompt.
    Cancel,
    /// The terminal went away, or Quit.
    Hangup,
}

impl From<io::Error> for Stop {
    fn from(_: io::Error) -> Stop {
        Stop::Hangup
    }
}

pub type Outcome = Result<(), Stop>;

/// What a user keeps between sessions (the user profile): display
/// settings, the printer and its options, the current directory, the
/// XModem options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile(pub BTreeMap<String, String>);

impl Profile {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }

    pub fn get_or<'a>(&'a self, k: &str, d: &'a str) -> &'a str {
        self.get(k).unwrap_or(d)
    }

    pub fn number(&self, k: &str, d: usize) -> usize {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
    }

    pub fn set(&mut self, k: &str, v: &str) {
        self.0.insert(k.to_string(), v.to_string());
    }

    fn text(&self) -> String {
        self.0.iter().map(|(k, v)| format!("{k}={}\n", v.replace('\n', " "))).collect()
    }

    fn parse(t: &str) -> Profile {
        Profile(t.lines().take(100).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }
}

/// The most sessions an ITS takes at once (the booklet: eight).
pub const MAX_SESSIONS: usize = 8;
/// The most file pages per user the booklet allows.
pub const MAX_PAGES: u32 = 1250;
/// The trace lines kept for an Executive to show.
const MAX_TRACE: usize = 200;

/// A session in progress, as List Users shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub user: Option<String>,
    /// Unix seconds.
    pub since: i64,
    /// Set by Stop Service: the session is to end.
    pub ending: bool,
}

/// The ITS's own store (`its/config.db`): each user's profile (where
/// the user has no "ITS User Profiles" drawer), its resources and name;
/// and its sessions and tracing while the server runs.
pub struct Store {
    db: Db,
    sessions: Mutex<[Option<Slot>; MAX_SESSIONS]>,
    /// The Executive that turned tracing on, and the lines waiting for it.
    tracer: Mutex<Option<usize>>,
    trace: Mutex<VecDeque<String>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS profiles (user TEXT PRIMARY KEY COLLATE NOCASE, profile TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), SCHEMA)?, sessions: Mutex::default(), tracer: Mutex::default(), trace: Mutex::default() })
    }

    pub fn profile(&self, user: &str) -> Profile {
        let t: Option<String> = self.db.lock().query_row("SELECT profile FROM profiles WHERE user = ?1", params![user], |r| r.get(0)).optional().ok().flatten();
        t.map(|t| Profile::parse(&t)).unwrap_or_default()
    }

    pub fn save_profile(&self, user: &str, p: &Profile) -> Result<(), Error> {
        self.db.lock().execute("INSERT OR REPLACE INTO profiles (user, profile) VALUES (?1, ?2)", params![user, p.text()])?;
        Ok(())
    }

    fn setting(&self, k: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM settings WHERE key = ?1", params![k], |r| r.get(0)).optional().ok().flatten()
    }

    fn set_setting(&self, k: &str, v: &str) -> Result<(), Error> {
        self.db.lock().execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![k, v])?;
        Ok(())
    }

    /// How many users may be on at once, and the file pages each has.
    pub fn resources(&self) -> (usize, u32) {
        let users = self.setting("users").and_then(|v| v.parse().ok()).unwrap_or(MAX_SESSIONS).clamp(1, MAX_SESSIONS);
        let pages = self.setting("pages").and_then(|v| v.parse().ok()).unwrap_or(200).min(MAX_PAGES);
        (users, pages)
    }

    pub fn set_resources(&self, users: usize, pages: u32) -> Result<(), Error> {
        self.set_setting("users", &users.clamp(1, MAX_SESSIONS).to_string())?;
        self.set_setting("pages", &pages.min(MAX_PAGES).to_string())
    }

    /// The bytes a user may move in one file: the pages each user has
    /// (0: the booklet's 10,000 page ceiling), 512 bytes a page.
    pub fn file_limit(&self) -> usize {
        let pages = match self.resources().1 {
            0 => 10_000,
            n => n as usize,
        };
        pages * 512
    }

    /// The name and description the ITS is registered by (Rename); None
    /// while it goes by the server's.
    pub fn name(&self) -> Option<(String, String)> {
        Some((self.setting("name")?, self.setting("description").unwrap_or_default()))
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.set_setting("name", name)?;
        self.set_setting("description", description)
    }

    fn slots(&self) -> std::sync::MutexGuard<'_, [Option<Slot>; MAX_SESSIONS]> {
        self.sessions.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Take a session number, if there is room.
    pub fn open_session(&self) -> Option<usize> {
        let (users, _) = self.resources();
        let mut v = self.slots();
        if v.iter().filter(|s| s.is_some()).count() >= users {
            return None;
        }
        let n = v.iter().position(Option::is_none)?;
        v[n] = Some(Slot { user: None, since: crate::store::now_unix(), ending: false });
        drop(v);
        self.note(n, "created.");
        Some(n)
    }

    pub fn set_user(&self, n: usize, user: Option<&str>) {
        if let Some(Some(s)) = self.slots().get_mut(n) {
            s.user = user.map(str::to_string);
            s.since = crate::store::now_unix();
        }
    }

    pub fn close_session(&self, n: usize) {
        if let Some(s) = self.slots().get_mut(n) {
            *s = None;
        }
    }

    pub fn sessions(&self) -> Vec<(usize, Slot)> {
        self.slots().iter().enumerate().filter_map(|(n, s)| s.clone().map(|s| (n, s))).collect()
    }

    /// Stop Service: every session is to end.
    pub fn end_all(&self) {
        for s in self.slots().iter_mut().flatten() {
            s.ending = true;
        }
    }

    pub fn ending(&self, n: usize) -> bool {
        self.slots().get(n).and_then(|s| s.as_ref()).is_some_and(|s| s.ending)
    }

    /// A session's event, as Set Tracing shows it: "ITS: <timestamp>:
    /// session <n> <what>".
    pub fn note(&self, n: usize, what: &str) {
        let line = format!("ITS: {}: session {n} {what}", crate::exec::format::local_date(crate::store::now_unix()));
        if self.tracer.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
            let mut q = self.trace.lock().unwrap_or_else(|p| p.into_inner());
            if q.len() >= MAX_TRACE {
                q.pop_front();
            }
            q.push_back(line);
        }
    }

    /// Set Tracing: `by` (an Executive's mark) sees the lines, or none.
    pub fn set_tracing(&self, by: Option<usize>) {
        *self.tracer.lock().unwrap_or_else(|p| p.into_inner()) = by;
        if by.is_none() {
            self.trace.lock().unwrap_or_else(|p| p.into_inner()).clear();
        }
    }

    pub fn tracing(&self) -> Option<usize> {
        *self.tracer.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The trace lines waiting for the Executive `by`.
    pub fn take_trace(&self, by: usize) -> Vec<String> {
        if self.tracing() != Some(by) {
            return Vec::new();
        }
        self.trace.lock().unwrap_or_else(|p| p.into_inner()).drain(..).collect()
    }
}

/// Who is logged on.
#[derive(Clone, Debug)]
pub struct Who {
    pub user: crate::exec::User,
}

/// An ITS session on one terminal.
pub struct Its<'a> {
    pub server: Arc<Server>,
    term: &'a mut dyn Term,
    pub who: Option<Who>,
    pub profile: Profile,
    pub mail: mail::Mail,
    /// Lines written since the last question, for "More text?".
    lines: usize,
    /// The session's number (0 to 7), as tracing names it.
    slot: Option<usize>,
    /// A CR was the last byte: a LF or NUL after it is part of it.
    after_cr: bool,
    /// Why the session was cut off, for the trace.
    cut: Option<&'static str>,
}

/// After so long without a key the user is warned, and after the
/// booklet's ten minutes, disconnected.
const IDLE_WARNING: std::time::Duration = std::time::Duration::from_secs(9 * 60);
const IDLE_LIMIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// How often a wait for a key looks whether the service is stopping.
const SLICE: std::time::Duration = std::time::Duration::from_secs(1);

/// The commands, in the order Help lists them; each a lower-case
/// phrase.  Those after "quit" are for a logged-on user.
const COMMANDS: &[&str] = &[
    "help",
    "logon",
    "logoff",
    "quit",
    "set height",
    "set width",
    "set padding",
    "set terminal",
    "set flow control",
    "list mailbox",
    "display message",
    "delete message",
    "undelete message",
    "create message",
    "answer",
    "forward",
    "set current directory",
    "create directory",
    "delete directory",
    "copy directory",
    "move directory",
    "list directory",
    "create file",
    "edit file",
    "delete file",
    "copy file",
    "move file",
    "display file",
    "retrieve file",
    "list file attributes",
    "set xmodem options",
    "store file",
    "set printing options",
    "print file",
    "print local file",
    "set formatting options",
];

/// What a typed command names: the command, or the candidates.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    One(&'static str),
    Ambiguous(Vec<&'static str>),
    None,
}

/// Each typed word starts the command's word in its place.
pub fn parse_command(typed: &str, among: &[&'static str]) -> Parsed {
    let words: Vec<String> = typed.split_whitespace().map(str::to_ascii_lowercase).collect();
    if words.is_empty() {
        return Parsed::None;
    }
    let fits: Vec<&'static str> = among
        .iter()
        .copied()
        .filter(|c| {
            let cw: Vec<&str> = c.split(' ').collect();
            words.len() <= cw.len() && words.iter().zip(&cw).all(|(w, c)| c.starts_with(w.as_str())) && (words.len() == cw.len() || cw.len() > 1)
        })
        .collect();
    match fits.as_slice() {
        [] => Parsed::None,
        [one] => Parsed::One(one),
        _ => match fits.iter().find(|c| c.split(' ').count() == words.len() && c.split(' ').zip(&words).all(|(c, w)| c == w)) {
            Some(exact) => Parsed::One(exact),
            None => Parsed::Ambiguous(fits),
        },
    }
}

/// Start an ITS session on a terminal; it ends at Quit or when the
/// terminal goes.
pub fn run(server: Arc<Server>, term: &mut dyn Term) {
    let Some(n) = server.its.open_session() else {
        let _ = term.put("Interactive Terminal Service too busy. Try again later.\n");
        return;
    };
    let mut its = Its { server: server.clone(), term, who: None, profile: Profile::default(), mail: mail::Mail::default(), lines: 0, slot: Some(n), after_cr: false, cut: None };
    let r = its.session();
    let user = its.who.as_ref().map(|w| w.user.clone());
    let who = user.as_ref().map(|u| format!("{} ", u.name)).unwrap_or_default();
    match (r, its.cut) {
        (Ok(()), _) => server.its.note(n, &format!("{who}ended.")),
        (Err(_), Some(why)) => {
            server.its.note(n, &format!("{who}{why}"));
            server.its.note(n, &format!("{who}unusual end."));
        }
        (Err(_), None) => {
            server.its.note(n, &format!("{who}- connection lost."));
            server.its.note(n, &format!("{who}unusual end."));
        }
    }
    if let Some(user) = user {
        // Cut off while logged on: the profile is kept; what was marked
        // for deletion is not deleted.
        let profile = its.profile.clone();
        profile::store(&server, &user, &profile);
    }
    server.its.close_session(n);
}

impl<'a> Its<'a> {
    #[cfg(test)]
    pub fn new(server: Arc<Server>, term: &'a mut dyn Term) -> Its<'a> {
        Its { server, term, who: None, profile: Profile::default(), mail: mail::Mail::default(), lines: 0, slot: None, after_cr: false, cut: None }
    }

    /// The next key: CR LF and CR NUL are one RETURN.  Ends the session
    /// when the service stops or the user is idle too long, warning a
    /// minute before.
    fn next_key(&mut self) -> Result<u8, Stop> {
        let mut idle = std::time::Duration::ZERO;
        let mut warned = false;
        loop {
            if let Some(n) = self.slot {
                if self.server.its.ending(n) {
                    let _ = self.put("\nConnection terminated by operator.\n");
                    self.cut = Some("- connection terminated by Operator.");
                    return Err(Stop::Hangup);
                }
            }
            match self.term.byte_within(SLICE)? {
                Some(b) => {
                    let was_cr = std::mem::replace(&mut self.after_cr, b == b'\r');
                    match b {
                        b'\n' | 0 if was_cr => continue,
                        b'\n' => return Ok(b'\r'),
                        _ => return Ok(b),
                    }
                }
                None => {
                    idle += SLICE;
                    if idle >= IDLE_LIMIT {
                        self.cut = Some("inactive too long; issuing disconnect.");
                        return Err(Stop::Hangup);
                    }
                    if idle >= IDLE_WARNING && !warned {
                        warned = true;
                        self.put("\nCommand timed out. Type any character to maintain connection.\n")?;
                    }
                }
            }
        }
    }

    fn session(&mut self) -> Outcome {
        self.say(&format!("Interactive Terminal Service {}.", env!("CARGO_PKG_VERSION")))?;
        loop {
            match self.command() {
                Ok(true) => return Ok(()),
                Ok(false) | Err(Stop::Cancel) => {}
                Err(Stop::Hangup) => {
                    // A dropped line: what was marked for deletion stays.
                    return Err(Stop::Hangup);
                }
            }
        }
    }

    /// Read and run one command; true at Quit.
    fn command(&mut self) -> Result<bool, Stop> {
        let line = self.read_command()?;
        let available = self.available();
        let cmd = match parse_command(&line, &available) {
            Parsed::One(c) => c,
            Parsed::None if line.trim().is_empty() => return Ok(false),
            Parsed::None => {
                self.possible(&available)?;
                return Ok(false);
            }
            Parsed::Ambiguous(v) => {
                self.say("Ambiguous.")?;
                self.say(&format!("Possible commands or options are: {}.", v.join(", ")))?;
                return Ok(false);
            }
        };
        self.lines = 0;
        match cmd {
            "help" => self.help()?,
            "logon" => self.logon()?,
            "logoff" => self.logoff()?,
            "quit" => {
                self.logoff()?;
                self.say("Good-bye.")?;
                return Ok(true);
            }
            "set height" => self.set_number("Lines per page (2 to 200, or 0)", "height", 24, 2, 200)?,
            "set width" => self.set_number("Characters per line (10 to 200, or 0)", "width", 79, 10, 200)?,
            "set padding" => self.set_number("Padding (1 to 100)", "padding", 0, 1, 100)?,
            "set terminal" => self.set_terminal()?,
            "set flow control" => self.set_flow_control()?,
            c if c.contains("message") || c == "list mailbox" || c == "answer" || c == "forward" => mail::command(self, c)?,
            c if c.contains("directory") || c.contains("file") && !c.contains("print") || c == "set xmodem options" => files::command(self, c)?,
            c => print::command(self, c)?,
        }
        Ok(false)
    }

    /// The commands open now: everything once logged on (mail only with
    /// a mailbox), else the session commands.
    fn available(&self) -> Vec<&'static str> {
        let Some(_) = &self.who else { return COMMANDS.iter().copied().filter(|c| matches!(*c, "help" | "logon" | "quit" | "set height" | "set width" | "set padding" | "set terminal" | "set flow control")).collect() };
        COMMANDS.iter().copied().filter(|c| *c != "logon").filter(|c| self.mail.open || !mail::COMMANDS.contains(c)).collect()
    }

    // --- Terminal ---

    pub fn put(&mut self, s: &str) -> io::Result<()> {
        self.term.put(s)
    }

    /// Write a line; after a page of them (Set Height), ask "More text?".
    pub fn say(&mut self, s: &str) -> Result<(), Stop> {
        for line in s.split('\n') {
            let height = self.profile.number("height", 24);
            if height > 0 && self.lines + 1 >= height {
                self.lines = 0;
                if !self.yes("More text? (Y/N):")? {
                    return Err(Stop::Cancel);
                }
            }
            let padding = self.profile.number("padding", 0);
            self.term.put(line)?;
            self.term.put("\n")?;
            if padding > 0 {
                self.term.put(&"\0".repeat(padding.min(100)))?;
            }
            self.lines += 1;
        }
        Ok(())
    }

    /// The commands open now, broken between words at the terminal width.
    fn possible(&mut self, available: &[&str]) -> Result<(), Stop> {
        let list = mail::wrap(&format!("Possible commands are: {}.", available.join(", ")), self.profile.number("width", 79));
        self.say(&list.join("\n"))
    }

    /// The command line: `?` lists the commands open now.
    fn read_command(&mut self) -> Result<String, Stop> {
        loop {
            self.put(">")?;
            let (line, ended) = self.edit_line("", Echo::Plain, true)?;
            if ended == Ended::Question {
                let available = self.available();
                self.possible(&available)?;
                continue;
            }
            return Ok(line);
        }
    }

    /// Ask with a prompt ("To:"), the answer offered being `default`.
    pub fn ask(&mut self, prompt: &str, default: &str) -> Result<String, Stop> {
        self.lines = 0;
        self.put(&format!("{prompt} "))?;
        Ok(self.edit_line(default, Echo::Plain, false)?.0)
    }

    pub fn ask_hidden(&mut self, prompt: &str) -> Result<String, Stop> {
        self.lines = 0;
        self.put(&format!("{prompt} "))?;
        Ok(self.edit_line("", Echo::Hidden, false)?.0)
    }

    /// A question answered Y or N (RETURN alone asks again).
    pub fn yes(&mut self, question: &str) -> Result<bool, Stop> {
        loop {
            let a = self.ask(question, "")?;
            match a.trim().chars().next().map(|c| c.to_ascii_uppercase()) {
                Some('Y') => return Ok(true),
                Some('N') => return Ok(false),
                _ => {}
            }
        }
    }

    /// A choice among `options` (any unique start of one); RETURN takes
    /// `default`.
    pub fn choose(&mut self, prompt: &str, options: &[&'static str], default: &'static str) -> Result<&'static str, Stop> {
        let full = if prompt.is_empty() { format!("({}):", options.join(", ")) } else { format!("{prompt} ({}):", options.join(", ")) };
        self.choose_as(&full, options, default)
    }

    /// A choice asked with the whole prompt as given.
    pub fn choose_as(&mut self, prompt: &str, options: &[&'static str], default: &'static str) -> Result<&'static str, Stop> {
        let lower: Vec<String> = options.iter().map(|o| o.to_ascii_lowercase()).collect();
        loop {
            let a = self.ask(prompt, default)?;
            let a = a.trim().to_ascii_lowercase();
            let fits: Vec<usize> = (0..options.len()).filter(|&i| lower[i].starts_with(&a) && !a.is_empty()).collect();
            match fits.as_slice() {
                [i] => return Ok(options[*i]),
                _ if a.is_empty() => return Ok(default),
                [] => self.say(&format!("Possible commands or options are: {}.", options.join(", ")))?,
                _ => {
                    self.say("Ambiguous.")?;
                    let v: Vec<&str> = fits.iter().map(|&i| options[i]).collect();
                    self.say(&format!("Possible commands or options are: {}.", v.join(", ")))?;
                }
            }
        }
    }

    /// A menu answered by a word or RETURN alone, which takes the last
    /// option ("or RETURN to Deliver").
    pub fn choose_or_return(&mut self, prompt: &str, options: &[&'static str]) -> Result<&'static str, Stop> {
        let last = options.last().copied().unwrap_or("");
        loop {
            let a = self.ask(prompt, "")?;
            let a = a.trim().to_ascii_lowercase();
            if a.is_empty() {
                return Ok(last);
            }
            let fits: Vec<&'static str> = options.iter().copied().filter(|o| o.to_ascii_lowercase().starts_with(&a)).collect();
            match fits.as_slice() {
                [one] => return Ok(one),
                [] => self.say(&format!("Possible commands or options are: {}.", options.join(", ")))?,
                _ => {
                    self.say("Ambiguous.")?;
                    self.say(&format!("Possible commands or options are: {}.", fits.join(", ")))?;
                }
            }
        }
    }

    /// The field editor (guide chapter 4): the cursor starts at the
    /// beginning; typing inserts there; CTRL-F then a space, a character
    /// or RETURN moves past the next word, that character or the end of
    /// the line, showing what it passes (CTRL-F twice asks for a
    /// pattern); BACKSPACE and CTRL-W take back a character or a word
    /// before the cursor; CTRL-R shows the text up to the cursor again;
    /// ESC shows the rest and ends.
    pub fn edit_text(&mut self, text: &str) -> Result<String, Stop> {
        let mut t: Vec<char> = text.chars().collect();
        let mut at = 0usize;
        self.lines = 0;
        loop {
            let k = self.next_key()?;
            match k {
                ESC => {
                    let rest: String = t[at..].iter().collect();
                    self.put(&rest)?;
                    self.put("\n")?;
                    return Ok(t.into_iter().collect());
                }
                CTRL_C => {
                    self.put("^C\n")?;
                    return Err(Stop::Cancel);
                }
                CTRL_R => {
                    let shown: String = t[..at].iter().collect();
                    self.put("\n")?;
                    self.put(&shown)?;
                }
                CTRL_F => {
                    let to = match self.next_key()? {
                        b' ' => {
                            let after_word = t[at..].iter().position(|c| *c == ' ').map(|p| at + p);
                            after_word.and_then(|p| t[p..].iter().position(|c| *c != ' ').map(|q| p + q)).unwrap_or(t.len())
                        }
                        b'\r' | b'\n' => t[at..].iter().position(|c| *c == '\n').map_or(t.len(), |p| at + p),
                        CTRL_F => {
                            self.put("\n")?;
                            let p = self.read_text("Pattern (press ESC to terminate):")?;
                            let p: Vec<char> = p.chars().collect();
                            (at..t.len()).find(|&i| !p.is_empty() && t[i..].starts_with(&p)).map_or(t.len(), |i| i + p.len())
                        }
                        c => {
                            let c = c as char;
                            t[at..].iter().position(|x| *x == c).map_or(t.len(), |p| at + p + 1)
                        }
                    };
                    let passed: String = t[at..to].iter().collect();
                    self.put(&passed)?;
                    at = to;
                }
                BS | DEL => {
                    if at > 0 {
                        at -= 1;
                        let c = t.remove(at);
                        self.put(&format!("\\{c}"))?;
                    }
                }
                CTRL_W => {
                    let mut from = at;
                    while from > 0 && t[from - 1] == ' ' {
                        from -= 1;
                    }
                    while from > 0 && t[from - 1] != ' ' && t[from - 1] != '\n' {
                        from -= 1;
                    }
                    let gone: String = t.drain(from..at).collect();
                    at = from;
                    if !gone.is_empty() {
                        self.put(&format!("({gone})"))?;
                    }
                }
                b'\r' | b'\n' if t.len() < MAX_TEXT => {
                    t.insert(at, '\n');
                    at += 1;
                    self.put("\n")?;
                }
                c if (32..127).contains(&c) && t.len() < MAX_TEXT => {
                    t.insert(at, c as char);
                    at += 1;
                    self.put(&(c as char).to_string())?;
                }
                _ => {}
            }
        }
    }

    /// One line, teletypewriter style; `default` is offered and the first
    /// key typed replaces it (shown as `default _ typed`).
    fn edit_line(&mut self, default: &str, echo: Echo, command: bool) -> Result<(String, Ended), Stop> {
        let mut buf = String::new();
        let mut offered = !default.is_empty();
        if offered {
            self.put(default)?;
        }
        loop {
            let k = self.next_key()?;
            match k {
                b'\r' | b'\n' => {
                    self.put("\n")?;
                    let line = if offered { default.to_string() } else { buf };
                    return Ok((line, Ended::Return));
                }
                ESC => {
                    self.put("\n")?;
                    let line = if offered { default.to_string() } else { buf };
                    return Ok((line, Ended::Escape));
                }
                CTRL_C => {
                    self.put("^C\n")?;
                    return Err(Stop::Cancel);
                }
                b'?' if command && buf.is_empty() => {
                    self.put("?\n")?;
                    return Ok((String::new(), Ended::Question));
                }
                BS | DEL => {
                    if offered {
                        offered = false;
                        self.put(" _ ")?;
                    } else if let Some(c) = buf.pop() {
                        self.put(&format!("\\{}", if echo == Echo::Hidden { '*' } else { c }))?;
                    }
                }
                CTRL_W => {
                    if offered {
                        offered = false;
                        self.put(" _ ")?;
                        continue;
                    }
                    let keep = buf.trim_end().rfind(' ').map_or(0, |i| i + 1);
                    let gone: String = buf.split_off(keep);
                    if !gone.is_empty() {
                        let shown = if echo == Echo::Hidden { "*".repeat(gone.len()) } else { gone };
                        self.put(&format!("({shown})"))?;
                    }
                }
                c if (32..127).contains(&c) => {
                    if offered {
                        offered = false;
                        self.put(" _ ")?;
                    }
                    if buf.len() < MAX_TEXT {
                        buf.push(c as char);
                        self.put(&if echo == Echo::Hidden { "*".to_string() } else { (c as char).to_string() })?;
                    }
                }
                _ => {}
            }
        }
    }

    /// Text up to ESC, lines ended by RETURN ("Text (press ESC to
    /// terminate):"): the lines, edited as lines are.
    pub fn read_text(&mut self, prompt: &str) -> Result<String, Stop> {
        self.lines = 0;
        self.say(prompt)?;
        let mut text = String::new();
        loop {
            let (line, ended) = self.edit_line("", Echo::Plain, false)?;
            if text.len() + line.len() < MAX_TEXT {
                text.push_str(&line);
            }
            match ended {
                Ended::Escape => return Ok(text),
                _ => text.push('\n'),
            }
        }
    }

    pub fn key(&mut self) -> Result<u8, Stop> {
        self.next_key()
    }

    /// The raw byte stream under the terminal, for XModem.
    pub fn byte_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        self.term.byte_within(wait)
    }

    pub fn put_raw(&mut self, b: &[u8]) -> io::Result<()> {
        self.term.put_bytes(b)
    }

    // --- Session commands ---

    fn logon(&mut self) -> Outcome {
        let name = self.ask("Your name please:", "")?;
        let password = self.ask_hidden("Your password:")?;
        let user = match self.server.logon(&name, &password) {
            Ok(u) => u,
            Err(_) => return self.say("Failed: Could not find your user name."),
        };
        self.put(&format!("Retrieving user information for {}...", user.name))?;
        self.profile = profile::load(&self.server, &user);
        if let Some(n) = self.slot {
            self.server.its.set_user(n, Some(&user.name));
            self.server.its.note(n, &format!("{} logged on.", user.name));
        }
        self.say(" done")?;
        self.who = Some(Who { user });
        if let Some(d) = self.profile.get("directory").map(str::to_string) {
            self.say(&format!("Current filing directory set to: {d}"))?;
        }
        if let Some(p) = self.profile.get("printer").map(str::to_string) {
            self.say(&format!("Current printer set to:{p}"))?;
        }
        mail::open(self)
    }

    fn logoff(&mut self) -> Outcome {
        let Some(who) = self.who.clone() else { return Ok(()) };
        mail::close(self)?;
        self.say("Storing user information")?;
        profile::store(&self.server, &who.user, &self.profile);
        if let Some(n) = self.slot {
            self.server.its.note(n, &format!("{} logged off.", who.user.name));
            self.server.its.set_user(n, None);
        }
        self.who = None;
        self.profile = Profile::default();
        Ok(())
    }

    fn set_number(&mut self, prompt: &str, key: &str, default: usize, low: usize, high: usize) -> Outcome {
        let current = self.profile.number(key, default).to_string();
        loop {
            let a = self.ask(&format!("{prompt}:"), &current)?;
            match a.trim().parse::<usize>() {
                Ok(n) if n == 0 || (low..=high).contains(&n) => {
                    self.profile.set(key, &n.to_string());
                    return Ok(());
                }
                _ => self.say(&format!("Type a number from {low} to {high}{}.", if key == "padding" { "" } else { ", or 0" }))?,
            }
        }
    }

    /// Set Terminal: the guide names it with the display format commands
    /// but shows no prompts; it sets height and width together.
    fn set_terminal(&mut self) -> Outcome {
        self.set_number("Lines per page (2 to 200, or 0)", "height", 24, 2, 200)?;
        self.set_number("Characters per line (10 to 200, or 0)", "width", 79, 10, 200)
    }

    fn set_flow_control(&mut self) -> Outcome {
        let on = self.yes("On (Y/N):")?;
        self.profile.set("flow", if on { "on" } else { "off" });
        if !on {
            return Ok(());
        }
        let delay = self.yes("Line delay needed (Y/N):")?;
        self.profile.set("line delay", if delay { "yes" } else { "no" });
        if delay {
            let speeds = ["300", "600", "1200", "2400", "4800", "9600"];
            loop {
                let a = self.ask("Line Speed (300, 600, 1200, 2400, 4800, 9600):", self.profile.get_or("line speed", "1200").to_string().as_str())?;
                if speeds.contains(&a.trim()) {
                    self.profile.set("line speed", a.trim());
                    break;
                }
            }
        }
        Ok(())
    }

    fn help(&mut self) -> Outcome {
        loop {
            self.say("Available help options are:")?;
            for (i, (title, _)) in HELP.iter().enumerate() {
                self.say(&format!("{:>2} {title}", i + 1))?;
            }
            let a = self.ask("Enter choice number (or enter 0 to exit):", "")?;
            match a.trim().parse::<usize>() {
                Ok(0) => return Ok(()),
                Ok(n) if n <= HELP.len() => {
                    self.lines = 0;
                    match self.say(HELP[n - 1].1) {
                        Ok(()) | Err(Stop::Cancel) => {}
                        Err(e) => return Err(e),
                    }
                }
                _ => {}
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Echo {
    Plain,
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ended {
    Return,
    Escape,
    Question,
}

/// The help topics (the guide's chapter 7 list) and Drongo's text for
/// each, drawn from the guide's chapters.
const HELP: &[(&str, &str)] = &[
    ("General information on dealing with ITS", "ITS lets you send and read mail, file and print from a terminal.\nType a command at the > prompt; type ? to see the commands you can use.\nYou need only type enough of each word to tell the command apart.\nBACKSPACE takes back a character, CTRL-W a word, CTRL-C a command."),
    ("How messages are organized", "Your messages are numbered when you log on; the numbers stay the same\nuntil you log off. Where ITS asks for message numbers, type Current, Next,\nAll, Deleted, Undeleted, * (not yet displayed), Old (displayed), a number,\na range such as 2to5, or several of these separated by commas."),
    ("Logon, Logoff, and Quit commands", "Logon asks for your name and password, then checks your mailbox.\nLogoff ends your session and deletes the messages you marked; Quit\nlogs off and disconnects."),
    ("Set Height, Set Width, Set Padding, and Set Terminal commands", "Set Height sets the lines on a page (0: no end), Set Width the characters\non a line (0: no limit), Set Padding the characters sent after each line\nfor hardcopy terminals. ITS keeps them in your user profile."),
    ("Check your mail: List Mailbox and Display Message commands", "List Mailbox lists messages: number, * if not yet displayed, - if marked\nfor deletion, date, sender, subject and length. Display Message shows them."),
    ("Deleting and undeleting messages", "Delete Message marks messages for deletion; they go when you log off.\nUndelete Message takes the mark away."),
    ("Creating messages to send: Create Message, Answer, and Forward commands", "Create Message asks for the recipients, copies, subject and text; end the\ntext with ESC. Answer replies to a message; Forward sends messages on\nwith your comment."),
    ("Editing, displaying, or appending to a message before delivery", "Before delivery: Display shows the message, Append adds text, Edit\nchanges a field (CTRL-F finds, CTRL-W deletes a word, CTRL-R redisplays,\nESC ends), RETURN delivers it."),
    ("Basics about files and directories", "A pathname is (File Service:Domain:Organization)directory/directory/file.\nOnce Set Current Directory has set a directory, names are taken in it.\nA file's versions are name!1, name!2 and so on."),
    ("Creating, editing, displaying, and copying files", "Create File asks for a name, a note and the content. Edit File, Display\nFile, Copy File, Move File and Delete File work on the highest version\n(Delete on the lowest) unless you name one."),
    ("Creating, copying, and listing directories", "Create Directory, Copy Directory, Move Directory, Delete Directory and\nList Directory work on directories; List Directory starts with the\ncurrent one."),
    ("Transfer file from terminal", "Store File and Retrieve File move files between your computer and a File\nService with XModem. Set XModem Options chooses CRC or checksum."),
    ("Basics about printing", "Set Printing Options names the Print Service and sets the banner message,\npages, copies and paper. Set Formatting Options sets how text is laid out."),
    ("Printing files", "Print File prints an Interpress or text file from a File Service."),
    ("Printing files from your personal computer", "Print Local File takes a file from your computer by XModem and prints it."),
];

#[cfg(test)]
mod tests;
