//! The Services Executive: the command interpreter a Xerox server offers
//! at its console and, remotely, to System Administrators.
//!
//! As the Server Operation and Maintenance booklet describes it: commands
//! are a verb and an object ("List Services"), each word typed only as far
//! as it is unique; SPACE completes a word and ESC the whole command,
//! RETURN runs it, and input the Executive can't take is answered with a
//! question mark.  `?` lists the verbs available (the context's, a blank
//! line, then the server's and the context names), and after a verb, its
//! objects.  BACKSPACE (Ctrl-H) deletes a character, Ctrl-W a word,
//! Ctrl-X the line, and Ctrl-C cancels.  Commands ask for what they need
//! ("User name:", "Enter choice number:").
//!
//! The prompt is `>`, or `!` once a System Administrator has enabled;
//! in a service's context the service's acronym comes first (`CHS>`).
//! Typing a service's name sets its context, and Reset Context returns to
//! the server's.  Which commands exist depends on the context, on who is
//! logged on and enabled, and on the state of the server and services.
//! A server whose Clearinghouse knows no administrator yet is in Genesis:
//! every command is available, so the first one can be made.
//!
//! The words, prompts and messages are those of Services 10 and 11 (the
//! manuals and the messages in the Services 11.2 software).

pub mod bs;
pub mod chs;
pub mod ecs;
pub mod commands;
pub mod fs;
pub mod irs;
pub mod ms;
pub mod ps;
pub mod format;
pub mod term;

use crate::catalog::Service;
use crate::server::{ExecInfo, Server};
use std::io;
use std::sync::Arc;
use term::Term;

/// Who is at the Executive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logon {
    Off,
    On(User),
    Enabled(User),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    /// The fully qualified name, `object:domain:organization`.
    pub name: String,
    /// Whether the user is a domain administrator for the server's domain.
    pub admin: bool,
}

/// Who may use a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Anyone,
    /// Only while no one is logged on (Logon).
    LoggedOff,
    LoggedOn,
    Enabled,
}

/// Why a command ended early.
#[derive(Debug)]
pub enum Stop {
    /// Ctrl-C.
    Cancel,
    /// The user went away, or asked to (Quit Connection).
    Hangup,
}

impl From<io::Error> for Stop {
    fn from(_: io::Error) -> Stop {
        Stop::Hangup
    }
}

pub type Outcome = Result<(), Stop>;

/// One Executive command.
pub struct Command {
    pub words: &'static str,
    /// The service whose context it belongs to; None for server commands,
    /// which every context has.
    pub context: Option<Service>,
    pub access: Access,
    /// Whether the command exists in the server's present state.
    pub when: fn(&Session) -> bool,
    pub run: fn(&mut Session) -> Outcome,
}

pub fn always(_: &Session) -> bool {
    true
}

/// How text typed at a prompt is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Plain,
    /// Passwords: a star for each character.
    Hidden,
}

/// Ask for a line on a terminal with no session (`Network number: `),
/// with an answer already typed if `default` is given; Ctrl-C cancels.
pub fn ask_on(term: &mut dyn Term, prompt: &str, echo: Echo, default: &str) -> Result<String, Stop> {
    term.put(&format!("{prompt}: "))?;
    let r = edit(term, echo, None, default)?;
    term.put("\n")?;
    match r {
        Edited::Line(l) | Edited::Help(l) => Ok(l.trim().to_string()),
    }
}

/// What the line editor ended with.
enum Edited {
    Line(String),
    Help(String),
}

/// What SPACE or ESC asks to complete.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Complete {
    Word,
    Command,
}

/// An Executive session on one terminal.
pub struct Session<'a> {
    pub server: Arc<Server>,
    pub term: &'a mut dyn Term,
    pub logon: Logon,
    pub context: Option<Service>,
    /// This Executive as List Executives shows it.
    pub info: Arc<ExecInfo>,
    /// Whether the session is remote (Quit Connection ends it).
    pub remote: bool,
    /// The Clearinghouse context's default domain (Change Default).
    pub chs_default: Option<crate::chs::Name>,
}

impl<'a> Session<'a> {
    pub fn new(server: Arc<Server>, term: &'a mut dyn Term, host: String, remote: bool) -> Session<'a> {
        let info = server.executive_opened(host);
        Session { server, term, logon: Logon::Off, context: None, info, remote, chs_default: None }
    }

    pub fn say(&mut self, s: &str) -> io::Result<()> {
        self.term.put(s)?;
        self.term.put("\n")
    }

    pub fn prompt(&self) -> String {
        let mark = if matches!(self.logon, Logon::Enabled(_)) { '!' } else { '>' };
        match self.context {
            Some(s) => format!("{}{mark}", s.acronym()),
            None => mark.to_string(),
        }
    }

    pub fn genesis(&self) -> bool {
        self.server.genesis()
    }

    pub fn user(&self) -> Option<&User> {
        match &self.logon {
            Logon::Off => None,
            Logon::On(u) | Logon::Enabled(u) => Some(u),
        }
    }

    fn allowed(&self, a: Access) -> bool {
        match a {
            Access::Anyone => true,
            Access::LoggedOff => self.logon == Logon::Off,
            Access::LoggedOn => self.logon != Logon::Off || self.genesis(),
            Access::Enabled => matches!(self.logon, Logon::Enabled(_)) || self.genesis(),
        }
    }

    /// The commands available now, the context's first.
    fn available(&self) -> Vec<&'static Command> {
        let mut v: Vec<&'static Command> = commands::ALL
            .iter()
            .chain(bs::COMMANDS)
            .chain(chs::COMMANDS)
            .chain(ecs::COMMANDS)
            .chain(irs::COMMANDS)
            .chain(fs::COMMANDS)
            .chain(ps::COMMANDS)
            .chain(ms::COMMANDS)
            .filter(|c| (c.context.is_none() || c.context == self.context) && self.allowed(c.access) && (c.when)(self))
            .collect();
        v.sort_by_key(|c| c.context.is_none());
        v
    }

    /// Run commands until the user goes.
    pub fn run(&mut self) {
        loop {
            let p = self.prompt();
            if self.term.put(&p).is_err() {
                break;
            }
            match self.command() {
                Ok(()) => {}
                Err(Stop::Cancel) => {
                    if self.say("Command Cancelled").is_err() {
                        break;
                    }
                }
                Err(Stop::Hangup) => break,
            }
            self.info.touch();
        }
        if let Some(u) = self.user() {
            let line = format!("{} logged off", u.name);
            self.server.log("Executive", &line);
        }
    }

    /// Read and run one command line.
    fn command(&mut self) -> Outcome {
        let cmds = self.available();
        let contexts = self.server.contexts();
        let complete = |buf: &str, how: Complete| completion(&cmds, &contexts, buf, how);
        let line = match edit(self.term, Echo::Plain, Some(&complete), "")? {
            Edited::Help(buf) => {
                self.term.put("?\n")?;
                let text = help(&cmds, &contexts, &buf);
                self.term.put(&text)?;
                return Ok(());
            }
            Edited::Line(l) => l,
        };
        let typed: Vec<&str> = line.split_whitespace().collect();
        if typed.is_empty() {
            self.term.put("\n")?;
            return Ok(());
        }
        if let Some(s) = contexts.iter().find(|s| matches_words(s.name(), &typed, true)) {
            self.term.put("\n")?;
            self.context = Some(*s);
            return Ok(());
        }
        match resolve(&cmds, &typed) {
            Some(c) => {
                self.term.put("\n")?;
                (c.run)(self)
            }
            None => self.term.put(" ?\n").map_err(Stop::from),
        }
    }

    /// Ask for a line (`User name: `); Ctrl-C cancels.
    pub fn ask(&mut self, prompt: &str) -> Result<String, Stop> {
        self.ask_with(prompt, Echo::Plain)
    }

    pub fn ask_with(&mut self, prompt: &str, echo: Echo) -> Result<String, Stop> {
        self.ask_full(prompt, echo, "")
    }

    /// Ask with an answer already typed (`File List: *`): RETURN takes
    /// it, and typing replaces it.
    pub fn ask_default(&mut self, prompt: &str, default: &str) -> Result<String, Stop> {
        self.ask_full(prompt, Echo::Plain, default)
    }

    fn ask_full(&mut self, prompt: &str, echo: Echo, default: &str) -> Result<String, Stop> {
        ask_on(self.term, prompt, echo, default)
    }

    /// A yes-or-no question: `Confirm? (Y/N): `.
    pub fn confirm(&mut self, question: &str) -> Result<bool, Stop> {
        loop {
            let a = self.ask(&format!("{question} (Y/N)"))?;
            match a.to_ascii_lowercase().as_str() {
                "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                _ => {}
            }
        }
    }

    /// Choose one of a numbered list; an empty answer chooses none.
    pub fn choose(&mut self, title: &str, items: &[String]) -> Result<Option<usize>, Stop> {
        loop {
            let mut text = format!("{title}\n");
            for (i, it) in items.iter().enumerate() {
                text.push_str(&format!("{} {it}\n", i + 1));
            }
            self.term.put(&text)?;
            let a = self.ask("Enter choice number")?;
            if a.is_empty() {
                return Ok(None);
            }
            match a.parse::<usize>() {
                Ok(n) if (1..=items.len()).contains(&n) => return Ok(Some(n - 1)),
                _ => self.say("Please try again.")?,
            }
        }
    }

    /// Choose any of a numbered list (`1 3`, `1,3`, `1-3`).
    pub fn choose_many(&mut self, items: &[String]) -> Result<Vec<usize>, Stop> {
        loop {
            let mut text = "Select choices:\n".to_string();
            for (i, it) in items.iter().enumerate() {
                text.push_str(&format!("{} {it}\n", i + 1));
            }
            self.term.put(&text)?;
            let a = self.ask("Enter one or more choices")?;
            match parse_choices(&a, items.len()) {
                Some(v) => return Ok(v),
                None => self.say("Please try again.")?,
            }
        }
    }
}

/// Choice numbers as typed, each once, in order; None if any is wrong.
pub fn parse_choices(s: &str, n: usize) -> Option<Vec<usize>> {
    let mut v = Vec::new();
    for part in s.split([' ', ',']).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.parse::<usize>().ok()?, b.parse::<usize>().ok()?),
            None => {
                let a = part.parse::<usize>().ok()?;
                (a, a)
            }
        };
        if a == 0 || b > n || a > b {
            return None;
        }
        for i in a..=b {
            if !v.contains(&(i - 1)) {
                v.push(i - 1);
            }
        }
    }
    Some(v)
}

/// Whether the words typed name `name`: each a prefix of its word (any
/// case), and, when `whole`, as many as it has.
fn matches_words(name: &str, typed: &[&str], whole: bool) -> bool {
    let words: Vec<&str> = name.split(' ').collect();
    typed.len() <= words.len()
        && (!whole || typed.len() == words.len() || typed.len() < words.len())
        && typed.iter().zip(&words).all(|(t, w)| w.len() >= t.len() && w[..t.len()].eq_ignore_ascii_case(t))
}

/// The one command the words typed name, if they name exactly one: a
/// command they spell out wins over longer ones they begin.
fn resolve(cmds: &[&'static Command], typed: &[&str]) -> Option<&'static Command> {
    let found: Vec<&'static Command> = cmds.iter().copied().filter(|c| matches_words(c.words, typed, false)).collect();
    if found.len() == 1 {
        return Some(found[0]);
    }
    let exact: Vec<&'static Command> = found
        .iter()
        .copied()
        .filter(|c| c.words.split(' ').count() == typed.len() && c.words.split(' ').zip(typed).all(|(w, t)| w.eq_ignore_ascii_case(t)))
        .collect();
    (exact.len() == 1).then(|| exact[0])
}

/// Every name SPACE, ESC and `?` work over: commands and context names.
fn names<'c>(cmds: &'c [&'static Command], contexts: &'c [Service]) -> impl Iterator<Item = &'static str> + 'c {
    cmds.iter().map(|c| c.words).chain(contexts.iter().map(|s| s.name()))
}

/// The line SPACE (one word) or ESC (the whole command) completes `buf`
/// to, or None (the bell) if what is typed is not unique.
fn completion(cmds: &[&'static Command], contexts: &[Service], buf: &str, how: Complete) -> Option<String> {
    let typed: Vec<&str> = buf.split_whitespace().collect();
    if typed.is_empty() {
        return None;
    }
    let found: Vec<&str> = names(cmds, contexts).filter(|n| matches_words(n, &typed, false)).collect();
    if how == Complete::Command && found.len() == 1 {
        return Some(found[0].to_string());
    }
    let i = typed.len() - 1;
    let mut words: Vec<&str> = found.iter().filter_map(|n| n.split(' ').nth(i)).collect();
    words.sort_unstable_by_key(|w| w.to_ascii_lowercase());
    words.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    // A word typed in full is taken even when a longer one begins with
    // it (File, not Files).
    if let Some(w) = words.iter().find(|w| w.eq_ignore_ascii_case(typed[i])) {
        words = vec![w];
    }
    if words.len() != 1 {
        return None;
    }
    let mut done: Vec<&str> = typed[..i].to_vec();
    // Earlier words as their commands spell them.
    if let Some(n) = found.first() {
        done = n.split(' ').take(i).collect();
    }
    done.push(words[0]);
    Some(format!("{} ", done.join(" ")))
}

/// What `?` shows after `buf`: with nothing typed, the context's verbs, a
/// blank line, then the server's verbs and the context names; after a
/// verb, the words that can follow it.
fn help(cmds: &[&'static Command], contexts: &[Service], buf: &str) -> String {
    let typed: Vec<&str> = buf.split_whitespace().collect();
    // A word typed in full (followed by a space) asks for what follows it.
    let complete_words = if buf.ends_with(' ') { typed.len() } else { typed.len().saturating_sub(1) };
    let pos = complete_words;
    let next = |group: &mut dyn Iterator<Item = &'static str>| -> Vec<&'static str> {
        let mut v: Vec<&'static str> = group.filter(|n| matches_words(n, &typed, false)).filter_map(|n| n.split(' ').nth(pos)).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let own = next(&mut cmds.iter().filter(|c| c.context.is_some()).map(|c| c.words));
    let server = next(&mut cmds.iter().filter(|c| c.context.is_none()).map(|c| c.words).chain(if pos == 0 { contexts.iter().map(|s| s.name()).collect::<Vec<_>>() } else { Vec::new() }));
    let mut out = String::new();
    if !own.is_empty() {
        out.push_str(&columns(&own));
        out.push('\n');
    }
    out.push_str(&columns(&server));
    out
}

fn columns(words: &[&str]) -> String {
    let mut out = String::new();
    let mut col = 0;
    for w in words {
        if col > 0 && col + w.len() + 2 > 72 {
            out.push('\n');
            col = 0;
        }
        if col > 0 {
            out.push_str("  ");
            col += 2;
        }
        out.push_str(w);
        col += w.len();
    }
    if col > 0 {
        out.push('\n');
    }
    out
}

/// Edit a line: printable keys, BACKSPACE, Ctrl-W, Ctrl-X; RETURN ends
/// it, Ctrl-C cancels, and with a completer SPACE, ESC and `?` work too.
/// A `default` is shown already typed; the first printable key replaces it.
fn edit(term: &mut dyn Term, echo: Echo, complete: Option<&dyn Fn(&str, Complete) -> Option<String>>, default: &str) -> Result<Edited, Stop> {
    let mut buf = default.to_string();
    let mut fresh = !default.is_empty();
    let shows = !term.echoes();
    let rub = |term: &mut dyn Term, n: usize| -> io::Result<()> {
        if shows && n > 0 {
            term.put(&"\x08 \x08".repeat(n))?;
        }
        Ok(())
    };
    let show = |term: &mut dyn Term, s: &str| -> io::Result<()> {
        if shows {
            match echo {
                Echo::Plain => term.put(s)?,
                Echo::Hidden => term.put(&"*".repeat(s.chars().count()))?,
            }
        }
        Ok(())
    };
    if shows {
        term.put(default)?;
    }
    loop {
        let k = term.key()?;
        let first = std::mem::replace(&mut fresh, false);
        match k {
            term::RETURN => return Ok(Edited::Line(buf)),
            term::CTRL_C => {
                if shows {
                    term.put("\n")?;
                }
                return Err(Stop::Cancel);
            }
            term::BACKSPACE | term::DELETE => {
                if buf.pop().is_some() {
                    rub(term, 1)?;
                }
            }
            term::CTRL_W => {
                let keep = buf.trim_end().rfind(' ').map_or(0, |i| i + 1);
                let n = buf.len() - keep;
                buf.truncate(keep);
                rub(term, n)?;
            }
            term::CTRL_X => {
                let n = buf.chars().count();
                buf.clear();
                rub(term, n)?;
            }
            b'?' if complete.is_some() => return Ok(Edited::Help(buf)),
            b' ' | term::ESCAPE if complete.is_some() && !buf.trim().is_empty() && (k == term::ESCAPE || !buf.ends_with(' ')) => {
                let how = if k == b' ' { Complete::Word } else { Complete::Command };
                match complete.and_then(|f| f(&buf, how)).filter(|new| *new != buf) {
                    Some(new) => {
                        let same = buf.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
                        rub(term, buf.len() - same)?;
                        show(term, &new[same..])?;
                        buf = new;
                    }
                    None if k == b' ' && term.echoes() => buf.push(' '),
                    None => {
                        if shows {
                            term.put("\x07")?;
                        }
                    }
                }
            }
            0x20..=0x7e => {
                if first {
                    rub(term, buf.chars().count())?;
                    buf.clear();
                }
                buf.push(k as char);
                show(term, &(k as char).to_string())?;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
