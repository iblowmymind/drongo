//! The Services Executive: the command interpreter a Xerox server offers
//! at its console and, remotely, to System Administrators.
//!
//! As the Server Operation and Maintenance booklet describes it, and as
//! the Services 11 Executive's command reader does it: commands are a verb
//! and an object ("List Services"), each word typed only as far as it is
//! unique; SPACE completes a word (or takes it as far as the words it
//! begins agree), ESC the whole command, RETURN runs it, and what can't be
//! taken flashes a `?` and stays on the line to be put right.  `?` lists
//! what can be typed eight spaces in (with nothing typed, the context's
//! verbs, a blank line, then the server's and the first words of the
//! other contexts; after a word or part of one, each verb's commands on a
//! line, "List Executives, Services, Volumes"), then puts the prompt and
//! the line back.  BACKSPACE (Ctrl-H) deletes a character, Ctrl-W a word,
//! Ctrl-X the line, and Ctrl-C cancels.  Output stops at each screenful
//! with "(More)" until a key.  Commands ask for what they need ("User
//! name:", "Enter choice number:").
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
pub mod cms;
pub mod ecs;
pub mod commands;
pub mod fs;
pub mod irs;
pub mod ms;
pub mod ps;
pub mod remote;
pub mod gws;
pub mod its;
pub mod librarian;
pub mod adobe;
pub mod rbs;
pub mod sds;
pub mod selfreg;
pub mod sms;
pub mod format;
pub mod term;
pub mod test;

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
    /// The simple key of the password logged on with: the credentials
    /// for another server's services (None for a management token).
    pub key: Option<u16>,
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
    /// Ctrl-C at "(More)" cancels the command; any other failure means
    /// the user has gone.
    fn from(e: io::Error) -> Stop {
        match e.get_ref().is_some_and(|x| x.is::<MoreCancelled>()) {
            true => Stop::Cancel,
            false => Stop::Hangup,
        }
    }
}

pub type Outcome = Result<(), Stop>;

/// One Executive command.
#[derive(Clone, Copy)]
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

/// Ask for a line on a terminal with no session (`Network number:  `),
/// with an answer already typed if `default` is given; Ctrl-C cancels.
/// "?" asks again, as a TextInput prompt with no help of its own does.
pub fn ask_on(term: &mut dyn Term, prompt: &str, echo: Echo, default: &str) -> Result<String, Stop> {
    ask_helped(term, prompt, echo, default, &mut |_| Ok(()))
}

/// Ask for a line after `text` exactly as given, with no colon added: a
/// prompt that is not TextInput's (the Greeter's "Please enter your
/// choice: ").  A "?" is taken as a line of its own.
pub fn ask_plain(term: &mut dyn Term, text: &str, echo: Echo) -> Result<String, Stop> {
    match prompt_once(term, text, echo, "")? {
        Typed::Line(l) => Ok(l.trim().to_string()),
        Typed::Help => Ok("?".into()),
    }
}

/// Ask for a line, calling `help` when "?" is typed and then asking
/// again (Services 11.2 TextInputImpl: the "?" is echoed, the line ends,
/// the caller's helpProc runs and the prompt is put again).  The prompt
/// is followed by a colon and two spaces, TextInput's "<1>:  ".
pub fn ask_helped(
    term: &mut dyn Term,
    prompt: &str,
    echo: Echo,
    default: &str,
    help: &mut dyn FnMut(&mut dyn Term) -> io::Result<()>,
) -> Result<String, Stop> {
    loop {
        match prompt_once(term, &format!("{prompt}:  "), echo, default)? {
            Typed::Line(l) => return Ok(l.trim().to_string()),
            Typed::Help => help(term)?,
        }
    }
}

/// Put `text` and edit one answer; a finished line ends with a newline.
fn prompt_once(term: &mut dyn Term, text: &str, echo: Echo, default: &str) -> Result<Typed, Stop> {
    term.put(text)?;
    let t = edit(term, echo, None, default)?;
    if matches!(t, Typed::Line(_)) {
        term.put("\n")?;
    }
    Ok(t)
}

/// How a prompt's line editor ended.
enum Typed {
    Line(String),
    /// "?" was typed at a question (not a password): show its help.
    Help,
}

/// TextInput's indent for numbered choices and their prompt (8 blanks).
const CHOICE_INDENT: &str = "        ";

/// A numbered list as TextInput's GetChoice puts it: the title and each
/// choice 8 blanks in, the choice number padded to five columns.
pub fn choice_list(title: &str, items: &[String]) -> String {
    let mut text = String::new();
    if !title.is_empty() {
        text.push_str(&format!("{CHOICE_INDENT}{title}\n"));
    }
    for (i, it) in items.iter().enumerate() {
        text.push_str(&format!("{CHOICE_INDENT}{:<5}{it}\n", i + 1));
    }
    text
}

/// What SPACE or ESC asks to complete.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Complete {
    Word,
    Command,
}

/// What the command line's keys work over: the prompt it is refilled
/// after, and what is listed, completed and taken.
struct CommandLine<'c> {
    prompt: &'c str,
    cmds: &'c [&'static Command],
    contexts: &'c [Service],
}

impl CommandLine<'_> {
    fn complete(&self, buf: &str, how: Complete) -> Option<String> {
        completion(self.cmds, self.contexts, buf, how)
    }

    /// Whether RETURN can take the line: nothing, a context, or one command.
    fn takes(&self, buf: &str) -> bool {
        let typed: Vec<&str> = buf.split_whitespace().collect();
        typed.is_empty() || self.contexts.iter().any(|s| matches_words(s.name(), &typed, true)) || resolve(self.cmds, &typed).is_some()
    }
}

/// A terminal that stops at each screenful with "(More)" until a key
/// (Ctrl-C there cancels the command), as the Services Executive does.
pub struct Pager<'a> {
    inner: &'a mut dyn Term,
    /// Lines written since the user last typed.
    lines: usize,
}

/// The error a Ctrl-C at "(More)" ends output with.
#[derive(Debug)]
struct MoreCancelled;

impl std::fmt::Display for MoreCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("cancelled at (More)")
    }
}

impl std::error::Error for MoreCancelled {}

impl<'a> Pager<'a> {
    pub fn new(inner: &'a mut dyn Term) -> Pager<'a> {
        Pager { inner, lines: 0 }
    }

    pub fn put(&mut self, s: &str) -> io::Result<()> {
        let page = self.inner.page();
        if page == 0 {
            return self.inner.put(s);
        }
        let mut rest = s;
        while let Some(i) = rest.find('\n') {
            self.inner.put(&rest[..=i])?;
            rest = &rest[i + 1..];
            self.lines += 1;
            if self.lines >= page {
                self.more()?;
            }
        }
        self.inner.put(rest)
    }

    pub fn key(&mut self) -> io::Result<u8> {
        self.lines = 0;
        self.inner.key()
    }

    pub fn echoes(&self) -> bool {
        self.inner.echoes()
    }

    /// Services 11.2 NSTTYBImpl entry 6: TextInput's message 19,
    /// "(More)", then a key, then a new line (entries 4 and 9: the line
    /// count starts again and "(More)" stays on the screen).
    fn more(&mut self) -> io::Result<()> {
        self.inner.put("(More)")?;
        let k = self.inner.key()?;
        self.inner.put("\n")?;
        self.lines = 0;
        if k == term::CTRL_C {
            return Err(io::Error::other(MoreCancelled));
        }
        Ok(())
    }
}

impl Term for Pager<'_> {
    fn put(&mut self, s: &str) -> io::Result<()> {
        Pager::put(self, s)
    }

    fn key(&mut self) -> io::Result<u8> {
        Pager::key(self)
    }

    fn echoes(&self) -> bool {
        Pager::echoes(self)
    }

    fn page(&self) -> usize {
        self.inner.page()
    }

    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        let k = self.inner.key_within(wait)?;
        if k.is_some() {
            self.lines = 0;
        }
        Ok(k)
    }
}

/// An Executive session on one terminal.
pub struct Session<'a> {
    pub server: Arc<Server>,
    pub term: Pager<'a>,
    pub logon: Logon,
    pub context: Option<Service>,
    /// This Executive as List Executives shows it.
    pub info: Arc<ExecInfo>,
    /// Whether the session is remote (Quit Connection ends it).
    pub remote: bool,
    /// The Clearinghouse context's default domain (Change Default).
    pub chs_default: Option<crate::chs::Name>,
    /// The diagnostics, once Test has made them available.
    pub diagnostics: Option<test::Diagnostics>,
    /// The remote directory Set Remote Directory named.
    pub remote_dir: Option<String>,
    /// Enable Manual Registration was given: the next Add or Change Print
    /// Service may run.
    pub manual_registration: bool,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.info.close();
    }
}

impl<'a> Session<'a> {
    pub fn new(server: Arc<Server>, term: &'a mut dyn Term, host: String, remote: bool) -> Session<'a> {
        let info = server.executive_opened(host);
        Session { server, term: Pager::new(term), logon: Logon::Off, context: None, info, remote, chs_default: None, diagnostics: None, remote_dir: None, manual_registration: false }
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
            .chain(ecs::hosts::COMMANDS.iter())
            .chain(irs::COMMANDS)
            .chain(sms::COMMANDS)
            .chain(sds::COMMANDS)
            .chain(its::COMMANDS)
            .chain(rbs::COMMANDS)
            .chain(gws::COMMANDS)
            .chain(cms::COMMANDS)
            .chain(librarian::COMMANDS)
            .chain(adobe::COMMANDS)
            .chain(fs::COMMANDS)
            .chain(fs::BACKUP_COMMANDS)
            .chain(ps::COMMANDS)
            .chain(ms::COMMANDS)
            .chain(ms::gateway::COMMANDS)
            .chain(remote::COMMANDS)
            .chain(test::COMMANDS)
            .filter(|c| (c.context.is_none() || c.context == self.context) && self.allowed(c.access) && (c.when)(self))
            .collect();
        v.sort_by_key(|c| c.context.is_none());
        v
    }

    /// The contexts that can be set: the services running, but not the
    /// one already set.
    fn contexts(&self) -> Vec<Service> {
        self.server.contexts().into_iter().filter(|s| Some(*s) != self.context).collect()
    }

    /// Run commands until the user goes.
    pub fn run(&mut self) {
        loop {
            // Set Tracing's lines since the last prompt.
            for line in self.server.its.take_trace(its::mark(self)) {
                if self.say(&line).is_err() {
                    return;
                }
            }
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
        let contexts = self.contexts();
        let prompt = self.prompt();
        let line = CommandLine { prompt: &prompt, cmds: &cmds, contexts: &contexts };
        // Only a question's editor ends with help; the command line lists.
        let typed_line = match edit(&mut self.term, Echo::Plain, Some(&line), "")? {
            Typed::Line(l) => l,
            Typed::Help => String::new(),
        };
        let typed: Vec<&str> = typed_line.split_whitespace().collect();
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
                let who = self.user().map_or("(not logged on)", |u| u.name.as_str()).to_string();
                self.server.traces.write(crate::trace::EXEC, &format!("{who}: {}", c.words));
                (c.run)(self)
            }
            // Only a terminal that shows what is typed itself gets here:
            // the line has gone, so the question mark ends it.
            None => self.term.put(" ?\n").map_err(Stop::from),
        }
    }

    /// Ask for a line (`User name: `); Ctrl-C cancels.
    pub fn ask(&mut self, prompt: &str) -> Result<String, Stop> {
        self.ask_with(prompt, Echo::Plain)
    }

    /// Ask, putting `help` (lines) when "?" is typed and asking again:
    /// a TextInput prompt with a helpProc of its own.
    pub fn ask_help(&mut self, prompt: &str, help: &str) -> Result<String, Stop> {
        ask_helped(&mut self.term, prompt, Echo::Plain, "", &mut |t| t.put(&format!("{help}\n")))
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
        ask_on(&mut self.term, prompt, echo, default)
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

    /// A yes-or-no question with an answer offered, typed in after the
    /// prompt (TextInputImpl entry 21: "Y" or "N" when its default is
    /// yes or no).
    pub fn confirm_default(&mut self, question: &str, yes: bool) -> Result<bool, Stop> {
        loop {
            let a = self.ask_default(&format!("{question} (Y/N)"), if yes { "Y" } else { "N" })?;
            match a.to_ascii_lowercase().as_str() {
                "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                _ => {}
            }
        }
    }

    /// Choose one of a numbered list; an empty answer chooses none.  A
    /// number out of range is answered " Enter a number between 1 and n"
    /// and asked again; "?" puts the list again (TextInputImpl GetChoice).
    pub fn choose(&mut self, title: &str, items: &[String]) -> Result<Option<usize>, Stop> {
        self.choose_from(title, items, None, true)
    }

    /// Choose one of a numbered list that must be chosen from, offering
    /// `default` (an index) typed in, as GetChoice's default does.
    pub fn choose_default(&mut self, title: &str, items: &[&str], default: Option<usize>) -> Result<usize, Stop> {
        let items: Vec<String> = items.iter().map(|i| (*i).to_string()).collect();
        loop {
            if let Some(i) = self.choose_from(title, &items, default, false)? {
                return Ok(i);
            }
        }
    }

    fn choose_from(&mut self, title: &str, items: &[String], default: Option<usize>, none_ok: bool) -> Result<Option<usize>, Stop> {
        let list = choice_list(title, items);
        let typed = default.filter(|d| *d < items.len()).map(|d| (d + 1).to_string()).unwrap_or_default();
        self.term.put(&list)?;
        loop {
            match prompt_once(&mut self.term, &format!("{CHOICE_INDENT}Enter choice number: "), Echo::Plain, &typed)? {
                Typed::Help => self.term.put(&list)?,
                Typed::Line(a) if a.trim().is_empty() && none_ok => return Ok(None),
                Typed::Line(a) if a.trim().is_empty() => {}
                Typed::Line(a) => match a.trim().parse::<usize>() {
                    Ok(n) if (1..=items.len()).contains(&n) => return Ok(Some(n - 1)),
                    _ => self.say(&format!(" Enter a number between 1 and {}", items.len()))?,
                },
            }
        }
    }

    /// Choose any of a numbered list (`1 3`, `1,3`, `1-3`).
    pub fn choose_many(&mut self, items: &[String]) -> Result<Vec<usize>, Stop> {
        self.choose_many_as("Select choices:", items)
    }

    /// Choose any of a numbered list under a title of its own
    /// ("Installation choices:"); a wrong answer is "Invalid Choices".
    pub fn choose_many_as(&mut self, title: &str, items: &[String]) -> Result<Vec<usize>, Stop> {
        let list = choice_list(title, items);
        self.term.put(&list)?;
        loop {
            match prompt_once(&mut self.term, &format!("{CHOICE_INDENT}Enter one or more choices: "), Echo::Plain, "")? {
                Typed::Help => self.term.put(&list)?,
                Typed::Line(a) => match parse_choices(&a, items.len()) {
                    Some(v) => return Ok(v),
                    None => self.say("Invalid Choices")?,
                },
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
/// to, or None (a flashing `?`) if what is typed names nothing or
/// several.  SPACE on a word several begin takes it as far as they agree.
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
    let mut done: Vec<&str> = typed[..i].to_vec();
    // Earlier words as their commands spell them.
    if let Some(n) = found.first() {
        done = n.split(' ').take(i).collect();
    }
    match words.as_slice() {
        [] => None,
        [w] => {
            done.push(w);
            Some(format!("{} ", done.join(" ")))
        }
        [first, rest @ ..] if how == Complete::Word => {
            let agree = rest.iter().fold(first.len(), |n, w| first.bytes().zip(w.bytes()).take(n).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count());
            (agree > typed[i].len()).then(|| {
                done.push(&first[..agree]);
                done.join(" ")
            })
        }
        _ => None,
    }
}

/// Help lines start this far in.
const INDENT: &str = "        ";
/// Help lines wrap before this column.
const WIDTH: usize = 80;

/// What `?` lists after `buf`, as the Services 11 Executive does: with
/// nothing typed, the verbs, the context's on a line of their own, a
/// blank line, then the server's and the first words of the contexts that
/// can be set; after a word or part of one, each verb's commands that
/// match on a line, the first in full and the rest by what follows the
/// verb ("List Executives, Services, Volumes").  Every line starts a new
/// one; empty when nothing matches.
fn help(cmds: &[&'static Command], contexts: &[Service], buf: &str) -> String {
    let typed: Vec<&str> = buf.split_whitespace().collect();
    let own: Vec<&'static str> = cmds.iter().filter(|c| c.context.is_some()).map(|c| c.words).collect();
    let server: Vec<&'static str> = cmds.iter().filter(|c| c.context.is_none()).map(|c| c.words).collect();
    let ctx: Vec<&'static str> = contexts.iter().map(|s| s.name()).collect();
    let sorted = |mut v: Vec<&'static str>| {
        v.sort_unstable_by_key(|w| w.to_ascii_lowercase());
        v.dedup();
        v
    };
    let first = |v: &[&'static str]| sorted(v.iter().filter_map(|n| n.split(' ').next()).collect());
    let mut out = String::new();
    if typed.is_empty() {
        let own = first(&own);
        let mut rest = first(&server);
        rest.extend(first(&ctx));
        if !own.is_empty() {
            out.push_str(&help_line(&own));
            if !rest.is_empty() {
                out.push('\n');
            }
        }
        if !rest.is_empty() {
            out.push_str(&help_line(&rest));
        }
        return out;
    }
    let matching = |v: &[&'static str]| -> Vec<&'static str> { sorted(v.iter().copied().filter(|n| matches_words(n, &typed, false)).collect()) };
    for (pass, group) in [matching(&own), matching(&server), matching(&ctx)].into_iter().enumerate() {
        if pass == 1 && !out.is_empty() && !group.is_empty() {
            out.push('\n');
        }
        let mut verbs: Vec<&str> = group.iter().filter_map(|n| n.split(' ').next()).collect();
        verbs.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        for verb in verbs {
            let mut items: Vec<String> = Vec::new();
            for n in group.iter().filter(|n| n.split(' ').next() == Some(verb)) {
                match items.is_empty() {
                    true => items.push((*n).to_string()),
                    false => items.push(n.split_once(' ').map_or(*n, |(_, r)| r).to_string()),
                }
            }
            let items: Vec<&str> = items.iter().map(String::as_str).collect();
            out.push_str(&help_line(&items));
        }
    }
    out
}

/// One help line: a new line, the indent, then the items joined by
/// commas, wrapped under the first.
fn help_line(items: &[&str]) -> String {
    let mut out = format!("\n{INDENT}");
    let mut col = INDENT.len();
    for (i, it) in items.iter().enumerate() {
        let last = i + 1 == items.len();
        let need = it.len() + usize::from(!last);
        if i > 0 {
            if col + 1 + need > WIDTH {
                out.push_str(&format!("\n{INDENT}"));
                col = INDENT.len();
            } else {
                out.push(' ');
                col += 1;
            }
        }
        out.push_str(it);
        col += it.len();
        if !last {
            out.push(',');
            col += 1;
        }
    }
    out
}

/// What `?` shows when nothing matches (Services 11.2 NSExecBImpl entry
/// 29: NSExecCommon message 59; SDS 14 says "No such command available").
const NO_COMMAND: &str = "No such command is available";

/// Flash a question mark, as the Executive does when it cannot take what
/// was typed: `?` shown and taken back four times; the line stays.
///
/// Unlike Services, a key typed while it flashes ends the flashing at
/// once (the `?` taken back) and is returned to be taken as typed, so
/// typing goes on without waiting for the flashes (a deliberate change:
/// docs/COVERAGE.md).
fn flash(term: &mut dyn Term) -> io::Result<Option<u8>> {
    use std::time::Duration;
    for _ in 0..4 {
        term.put("?")?;
        let k = term.key_within(Duration::from_millis(133))?;
        term.put("\x08 \x08")?;
        if k.is_some() {
            return Ok(k);
        }
        if let Some(k) = term.key_within(Duration::from_millis(67))? {
            return Ok(Some(k));
        }
    }
    Ok(None)
}

/// Edit a line: printable keys, BACKSPACE (Ctrl-H, DEL), Ctrl-W, Ctrl-X;
/// RETURN ends it and Ctrl-C cancels.  On the command line SPACE completes
/// a word, ESC the command, `?` lists what can be typed and puts the
/// prompt and the line back, and what can't be taken (RETURN on a line
/// that names no command) flashes a `?` and stays to be put right.  A
/// `default` is shown already typed; the first printable key replaces it.
fn edit(term: &mut dyn Term, echo: Echo, line: Option<&CommandLine>, default: &str) -> Result<Typed, Stop> {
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
    // A key typed while a `?` flashed, still to be taken.
    let mut typed: Option<u8> = None;
    loop {
        let k = match typed.take() {
            Some(k) => k,
            None => term.key()?,
        };
        let first = std::mem::replace(&mut fresh, false);
        match k {
            term::RETURN => match line {
                Some(l) if shows && !l.takes(&buf) => match l.complete(&buf, Complete::Command).filter(|new| l.takes(new)) {
                    Some(new) => {
                        let same = buf.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
                        rub(term, buf.len() - same)?;
                        show(term, &new[same..])?;
                        return Ok(Typed::Line(new));
                    }
                    None => typed = flash(term)?,
                },
                _ => return Ok(Typed::Line(buf)),
            },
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
            b'?' if line.is_some() => {
                let Some(l) = line else { continue };
                if shows {
                    term.put("?")?;
                }
                let text = help(l.cmds, l.contexts, &buf);
                match text.is_empty() {
                    true => term.put(&format!("\n{NO_COMMAND}"))?,
                    false => term.put(&text)?,
                }
                term.put("\n")?;
                term.put(l.prompt)?;
                if shows {
                    term.put(&buf)?;
                } else {
                    // A line-mode console can't keep the line: it starts again.
                    buf.clear();
                }
            }
            b'?' if line.is_none() && echo == Echo::Plain => {
                if shows {
                    term.put("?")?;
                } else {
                    // A line-mode console sends the rest of the line too.
                    while term.key()? != term::RETURN {}
                }
                term.put("\n")?;
                return Ok(Typed::Help);
            }
            // SPACE with no word begun does nothing.
            b' ' if line.is_some() && shows && (buf.is_empty() || buf.ends_with(' ')) => {}
            b' ' | term::ESCAPE if line.is_some() && !buf.trim().is_empty() && (k == term::ESCAPE || !buf.ends_with(' ')) => {
                let Some(l) = line else { continue };
                let how = if k == b' ' { Complete::Word } else { Complete::Command };
                match l.complete(&buf, how).filter(|new| *new != buf) {
                    Some(new) => {
                        let same = buf.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
                        rub(term, buf.len() - same)?;
                        show(term, &new[same..])?;
                        buf = new;
                    }
                    None if k == b' ' && !shows => buf.push(' '),
                    None => {
                        if shows {
                            typed = flash(term)?;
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
