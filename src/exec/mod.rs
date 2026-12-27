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

pub mod addresses;
pub mod bs;
pub mod chs;
pub mod cms;
pub mod ecs;
pub mod commands;
pub mod fs;
mod input;
pub mod irs;
pub mod ms;
pub mod ps;
pub mod remote;
pub mod salient;
pub mod gws;
pub mod pcfs;
pub mod its;
pub mod librarian;
pub mod databases;
pub mod adobe;
pub mod rbs;
pub mod sds;
pub mod selfreg;
pub mod sms;
pub mod format;
pub mod term;
pub mod test;

pub use input::{ask_helped, ask_on, ask_plain, choice_list, choose_on, parse_choices, Echo, Naming};
use input::{Keys, Typed};

use crate::catalog::Service;
use crate::server::Refused;
use crate::server::{ExecInfo, Server};
use std::io;
use std::sync::Arc;
use term::{Answer, Question, Term};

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
    /// for another server's services (None through the management API).
    pub key: Option<u16>,
}

impl Command {
    /// The service it is for; None for the server's and Test's.
    pub fn service(&self) -> Option<Service> {
        match self.context? {
            Context::Service(s) => Some(s),
            Context::Test => None,
        }
    }
}

/// What a session's commands beside the server's are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Service(Service),
    /// The on-line diagnostics.  Services runs them as a service; here
    /// they are always there.
    Test,
}

impl Context {
    pub const fn name(self) -> &'static str {
        match self {
            Context::Service(s) => s.name(),
            Context::Test => "Test",
        }
    }

    /// What the prompt shows.
    const fn acronym(self) -> &'static str {
        match self {
            Context::Service(s) => s.acronym(),
            Context::Test => "Test",
        }
    }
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
    /// The context it belongs to; None for server commands,
    /// which every context has.
    pub context: Option<Context>,
    pub access: Access,
    /// Whether the command exists in the server's present state.
    pub when: fn(&Session) -> bool,
    pub run: fn(&mut Session) -> Outcome,
}

pub fn always(_: &Session) -> bool {
    true
}

/// What the command line's keys work over: the prompt it is refilled
/// after, and what is listed, completed and taken.
struct CommandLine<'c> {
    prompt: &'c str,
    cmds: &'c [&'static Command],
    contexts: &'c [Context],
}

impl CommandLine<'_> {
    /// The line SPACE makes of `buf`; None if it can't go on.
    fn word(&self, buf: &str) -> Option<String> {
        completion(self.cmds, self.contexts, buf).filter(|new| new != buf)
    }

    /// The line ESC and RETURN make of `buf` (entry 18): each word in turn,
    /// up to one that ends a command or that several go on from.
    fn furthest(&self, buf: &str) -> Option<String> {
        let mut line = self.word(buf)?;
        while line.ends_with(' ') {
            if names(self.cmds, self.contexts).any(|n| n.eq_ignore_ascii_case(line.trim_end())) {
                line.pop();
                break;
            }
            match self.word(&line) {
                Some(more) => line = more,
                None => break,
            }
        }
        Some(line)
    }

    /// Whether RETURN can take the line: nothing, a context, or one command.
    fn takes(&self, buf: &str) -> bool {
        let typed: Vec<&str> = buf.split_whitespace().collect();
        typed.is_empty() || resolve(self.cmds, self.contexts, &typed).is_some()
    }
}

/// A terminal that stops at each screenful with "(More)" until a key
/// (Ctrl-C there cancels the command), as the Services Executive does.
pub struct Pager<'a> {
    inner: &'a mut dyn Term,
    /// Lines written since the user last typed.
    lines: usize,
    /// Characters on the present line.
    column: usize,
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

/// The error with which a terminal cancels the command that uses it.
pub(crate) fn cancelled() -> io::Error {
    io::Error::other(MoreCancelled)
}

impl<'a> Pager<'a> {
    pub fn new(inner: &'a mut dyn Term) -> Pager<'a> {
        Pager { inner, lines: 0, column: 0 }
    }

    /// A line longer than the terminal is wide takes several of the page
    /// (Services 11.2 NSTTYBImpl entry 1).
    pub fn put(&mut self, s: &str) -> io::Result<()> {
        let page = self.inner.page();
        if page == 0 {
            self.column = match s.rsplit_once('\n') {
                Some((_, last)) => last.chars().count(),
                None => self.column + s.chars().count(),
            };
            return self.inner.put(s);
        }
        let mut from = 0;
        for (i, c) in s.char_indices() {
            let end = match c {
                '\n' => i + 1,
                _ if self.column == WIDTH => i,
                '\x08' => {
                    self.column = self.column.saturating_sub(1);
                    continue;
                }
                _ => {
                    self.column += 1;
                    continue;
                }
            };
            self.inner.put(&s[from..end])?;
            from = end;
            self.column = usize::from(c != '\n');
            self.lines += 1;
            if self.lines >= page {
                self.more()?;
            }
        }
        self.inner.put(&s[from..])
    }

    /// A new line unless the cursor is at the start of one.
    pub fn fresh_line(&mut self) -> io::Result<()> {
        if self.column == 0 {
            return Ok(());
        }
        self.put("\n")
    }

    pub fn key(&mut self) -> io::Result<u8> {
        self.lines = 0;
        let k = self.inner.key()?;
        // A terminal that echoes has gone to a new line by itself.
        if k == b'\r' && self.inner.echoes() {
            self.column = 0;
        }
        Ok(k)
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
            return Err(cancelled());
        }
        Ok(())
    }
}

impl Term for Pager<'_> {
    fn put(&mut self, s: &str) -> io::Result<()> {
        Pager::put(self, s)
    }

    fn ask(&mut self, question: Question) -> io::Result<Option<Answer>> {
        self.inner.ask(question)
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
    pub context: Option<Context>,
    /// This Executive as List Executives shows it.
    pub info: Arc<ExecInfo>,
    /// Whether the session is remote (Quit Connection ends it).
    pub remote: bool,
    /// The Clearinghouse context's default domain (Change Default).
    pub chs_default: Option<crate::chs::Name>,
    /// The Ethernet's counters at the last Reset statistics counters, and
    /// when that was.
    pub statistics_reset: Option<(crate::net::EtherCount, i64)>,
    /// The remote directory Set Remote Directory named.
    pub remote_dir: Option<String>,
    /// Enable Manual Registration was given: the next Add or Change Print
    /// Service may run.
    pub manual_registration: bool,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.server.its.stop_tracing(its::mark(self));
        self.info.close();
    }
}

impl<'a> Session<'a> {
    pub fn new(server: Arc<Server>, term: &'a mut dyn Term, host: String, remote: bool) -> Session<'a> {
        let info = server.executive_opened(host);
        Session { server, term: Pager::new(term), logon: Logon::Off, context: None, info, remote, chs_default: None, statistics_reset: None, remote_dir: None, manual_registration: false }
    }

    pub fn say(&mut self, s: &str) -> io::Result<()> {
        self.term.put(s)?;
        self.term.put("\n")
    }

    /// A line eight blanks in, a new one when the cursor is within a line
    /// (Services 11.2 NSExecZImpl entry 8, SCSCommonImpl entries 3 and 4).
    pub fn indented(&mut self, s: &str) -> io::Result<()> {
        self.term.fresh_line()?;
        self.say(&format!("{INDENT}{s}"))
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

    /// Log what the user did, in the past tense: "Tom Sawyer:Hill:Xerox
    /// stopped Mail Service."
    pub fn did(&self, what: &str) {
        if let Some(u) = self.user() {
            self.server.log("Executive", &format!("{} {what}.", u.name));
        }
    }

    /// Start a run service for the user.
    fn start_service(&self, svc: Service) -> Result<(), Refused> {
        self.server.start_service(svc)?;
        self.did(&format!("started {}", svc.name()));
        Ok(())
    }

    /// Stop a run service for the user.
    fn stop_service(&self, svc: Service) -> Result<(), Refused> {
        self.server.stop_service(svc)?;
        self.did(&format!("stopped {}", svc.name()));
        Ok(())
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

    /// Whether a command can be given now.
    fn can(&self, c: &Command) -> bool {
        self.allowed(c.access) && (c.when)(self)
    }

    /// The commands available now, the context's first.
    fn available(&self) -> Vec<&'static Command> {
        let mut v = self.offered();
        v.retain(|c| self.can(c));
        v.sort_by_key(|c| c.context.is_none());
        v
    }

    /// The commands of this context and the server's, available now or not.
    fn offered(&self) -> Vec<&'static Command> {
        commands::ALL
            .iter()
            .chain(bs::COMMANDS)
            .chain(chs::COMMANDS)
            .chain(ecs::COMMANDS)
            .chain(ecs::hosts::COMMANDS.iter())
            .chain(ecs::tcp::COMMANDS)
            .chain(irs::COMMANDS)
            .chain(sms::COMMANDS)
            .chain(sds::COMMANDS)
            .chain(its::COMMANDS)
            .chain(addresses::COMMANDS)
            .chain(rbs::COMMANDS)
            .chain(gws::COMMANDS)
            .chain(pcfs::COMMANDS)
            .chain(cms::COMMANDS)
            .chain(librarian::COMMANDS)
            .chain(adobe::COMMANDS)
            .chain(fs::COMMANDS)
            .chain(fs::BACKUP_COMMANDS)
            .chain(ps::COMMANDS)
            .chain(ms::COMMANDS)
            .chain(ms::gateway::COMMANDS)
            .chain(ms::x400::COMMANDS)
            .chain(ms::internet::COMMANDS)
            .chain(remote::COMMANDS)
            .chain(test::COMMANDS)
            .filter(|c| c.context.is_none() || c.context == self.context)
            .chain(self.shared())
            .collect()
    }

    /// The commands a context has of another's: the PC File Service backs
    /// up the same volumes as the File Service (Services 11.0
    /// `PCFileTTYExecAImpl` entry 34).
    fn shared(&self) -> &'static [Command] {
        match self.context {
            Some(Context::Service(Service::PcFile)) => fs::BACKUP_COMMANDS,
            _ => &[],
        }
    }

    /// The contexts that can be set: the services running and Test, but not
    /// the one already set.
    fn contexts(&self) -> Vec<Context> {
        self.server.contexts().into_iter().map(Context::Service).chain([Context::Test]).filter(|c| Some(*c) != self.context).collect()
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
        self.did("logged off");
    }

    /// Read and run one command line.
    fn command(&mut self) -> Outcome {
        let cmds = self.available();
        let contexts = self.contexts();
        let prompt = self.prompt();
        let line = CommandLine { prompt: &prompt, cmds: &cmds, contexts: &contexts };
        // Only a question's editor ends with help; the command line lists.
        let typed_line = match edit(&mut self.term, Echo::Plain, Keys::Any, Some(&line), "")? {
            Typed::Line(l) => l,
            Typed::Help => String::new(),
        };
        let typed: Vec<&str> = typed_line.split_whitespace().collect();
        if typed.is_empty() {
            self.term.put("\n")?;
            return Ok(());
        }
        match resolve(&cmds, &contexts, &typed) {
            Some(Line::Context(s)) => {
                self.term.put("\n")?;
                self.context = Some(s);
                match s {
                    Context::Service(_) => Ok(()),
                    Context::Test => self.say(test::AVAILABLE).map_err(Stop::from),
                }
            }
            Some(Line::Command(c)) => {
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
}

/// Whether the words typed begin `name`: each a prefix of its word (any
/// case).
fn matches_words(name: &str, typed: &[&str]) -> bool {
    let words: Vec<&str> = name.split(' ').collect();
    typed.len() <= words.len() && typed.iter().zip(&words).all(|(t, w)| w.len() >= t.len() && w[..t.len()].eq_ignore_ascii_case(t))
}

/// What a line names.
#[derive(Clone, Copy)]
enum Line {
    Command(&'static Command),
    Context(Context),
}

impl Line {
    fn name(self) -> &'static str {
        match self {
            Line::Command(c) => c.words,
            Line::Context(s) => s.name(),
        }
    }
}

/// The one command or context the words typed name, if they name exactly
/// one: one they spell out wins over longer ones they begin.
fn resolve(cmds: &[&'static Command], contexts: &[Context], typed: &[&str]) -> Option<Line> {
    let all = cmds.iter().map(|c| Line::Command(c)).chain(contexts.iter().map(|s| Line::Context(*s)));
    let found: Vec<Line> = all.filter(|l| matches_words(l.name(), typed)).collect();
    if let [one] = found.as_slice() {
        return Some(*one);
    }
    let line = typed.join(" ");
    let mut exact = found.into_iter().filter(|l| l.name().eq_ignore_ascii_case(&line));
    exact.next().filter(|_| exact.next().is_none())
}

/// Every name SPACE, ESC and `?` work over: commands and context names.
fn names<'c>(cmds: &'c [&'static Command], contexts: &'c [Context]) -> impl Iterator<Item = &'static str> + 'c {
    cmds.iter().map(|c| c.words).chain(contexts.iter().map(|s| s.name()))
}

/// The line with its last word completed, or None if what is typed names
/// nothing.  A word several begin goes as far as they agree; after a blank
/// the next word is begun.
fn completion(cmds: &[&'static Command], contexts: &[Context], buf: &str) -> Option<String> {
    let mut typed: Vec<&str> = buf.split_whitespace().collect();
    if buf.is_empty() || buf.ends_with(' ') {
        typed.push("");
    }
    let found: Vec<&str> = names(cmds, contexts).filter(|n| matches_words(n, &typed)).collect();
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
        [first, rest @ ..] => {
            let agree = rest.iter().fold(first.len(), |n, w| first.bytes().zip(w.bytes()).take(n).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count());
            (agree > typed[i].len()).then(|| {
                done.push(&first[..agree]);
                done.join(" ")
            })
        }
    }
}

/// Help lines start this far in.
const INDENT: &str = "        ";
/// Help lines stay short of this column: a terminal wraps a full line
/// itself, and the line end after it then leaves a blank one.
const WIDTH: usize = 80;

/// What `?` lists after `buf`, as the Services 11 Executive does: with
/// nothing typed, the verbs, the context's on a line of their own, a
/// blank line, then the server's and the first words of the contexts that
/// can be set; after a word or part of one, each verb's commands that
/// match on a line, the first in full and the rest by what follows the
/// verb ("List Executives, Services, Volumes").  Every line starts a new
/// one; empty when nothing matches.
fn help(cmds: &[&'static Command], contexts: &[Context], buf: &str) -> String {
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
    let matching = |v: &[&'static str]| -> Vec<&'static str> { sorted(v.iter().copied().filter(|n| matches_words(n, &typed)).collect()) };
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
            if col + 1 + need >= WIDTH {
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
/// A question's key that `keys` doesn't take flashes a `?` too.
fn edit(term: &mut dyn Term, echo: Echo, keys: Keys, line: Option<&CommandLine>, default: &str) -> Result<Typed, Stop> {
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
    // Put `new` in place of `old`: what they share stays.
    let retype = |term: &mut dyn Term, old: &str, new: &str| -> io::Result<()> {
        let same = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        rub(term, old.len() - same)?;
        show(term, &new[same..])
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
            term::RETURN => {
                let Some(l) = line.filter(|_| shows && !buf.trim().is_empty()) else { return Ok(Typed::Line(buf)) };
                let more = if buf.ends_with(' ') { None } else { l.furthest(&buf) };
                match more {
                    Some(new) => {
                        retype(term, &buf, &new)?;
                        buf = new;
                    }
                    None if !buf.ends_with(' ') && !l.takes(&buf) => typed = flash(term)?,
                    None => {}
                }
                if l.takes(&buf) {
                    return Ok(Typed::Line(buf));
                }
            }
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
                // A question's answer goes back to what is not a letter or a
                // digit (NSTTYBImpl entry 25): Ann:Sales:Xerox to Ann:Sales:
                let keep = match line {
                    Some(_) => buf.trim_end().rfind(' ').map_or(0, |i| i + 1),
                    None => {
                        let mut kept = buf.clone();
                        kept.pop();
                        kept.trim_end_matches(|c: char| c.is_ascii_alphanumeric()).len()
                    }
                };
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
            // SPACE and ESC with no word begun do nothing.
            b' ' | term::ESCAPE if line.is_some() && shows && (buf.is_empty() || buf.ends_with(' ')) => {}
            b' ' | term::ESCAPE if line.is_some() && !buf.trim().is_empty() && !buf.ends_with(' ') => {
                let Some(l) = line else { continue };
                let more = if k == b' ' { l.word(&buf) } else { l.furthest(&buf) };
                match more {
                    Some(new) => {
                        retype(term, &buf, &new)?;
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
            // (A line-mode console shows its line itself: the answer is
            // judged whole.)
            0x20..=0x7e if shows && !keys.takes(k) => {
                fresh = first;
                typed = flash(term)?;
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
pub(crate) mod tests;
