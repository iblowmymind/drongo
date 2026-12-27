//! The Interactive Terminal Service (ITS): mail, filing and printing for
//! a plain terminal, as ITS 10.0's own code has it (`ITServiceConfig`,
//! read in docs/audit/its.md).  A terminal reaches it by Telnet at the
//! service's addresses, or from a workstation through GAP (service 3).

pub mod edit;
pub mod files;
pub mod mail;
pub mod parse;
pub mod print;
pub mod profile;
pub mod tty;
pub mod x860;
pub mod xmodem;

use crate::chs::Name;
use crate::exec::term::Term;
use crate::prefix::{Db, Error, SETTINGS};
use crate::server::Server;
pub use profile::Profile;
use rusqlite::{params, OptionalExtension};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, Weak};

/// What a terminal that finds every session taken is told.
const FULL: &str = "Unable to connect you; user threshold reached.\n";

/// Why a command stopped early.
#[derive(Debug)]
pub enum Stop {
    /// CTRL-C, or an answer of no to "More text?": back to the prompt.
    Cancel,
    /// The command can't be done; ITS's message for why.
    Failed(String),
    /// The terminal went away, or Quit.
    Hangup,
}

impl From<io::Error> for Stop {
    fn from(_: io::Error) -> Stop {
        Stop::Hangup
    }
}

pub type Outcome = Result<(), Stop>;

/// The most sessions an ITS takes at once (the booklet: eight).
pub const MAX_SESSIONS: usize = 8;
/// The most file pages the users may have together, so 1250 each for
/// eight.
pub const ALL_PAGES: u32 = 10_000;

/// The most file pages each of `users` may have.
pub fn max_pages(users: usize) -> u32 {
    ALL_PAGES / users.clamp(1, MAX_SESSIONS) as u32
}

/// The most Executives that trace sessions at once.
const MAX_TRACERS: usize = 4;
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
    /// The Executives that turned tracing on, each with the lines waiting
    /// for it.
    tracers: Mutex<Vec<(usize, VecDeque<String>)>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS profiles (user TEXT PRIMARY KEY COLLATE NOCASE, profile TEXT NOT NULL);
";

impl Store {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), &format!("{SCHEMA}{SETTINGS}"))?, sessions: Mutex::default(), tracers: Mutex::default() })
    }

    pub fn profile(&self, user: &str) -> Option<Profile> {
        let t: Option<String> = self.db.lock().query_row("SELECT profile FROM profiles WHERE user = ?1", params![user], |r| r.get(0)).optional().ok().flatten();
        t.map(|t| Profile::parse(&t))
    }

    pub fn save_profile(&self, user: &str, p: &Profile) -> Result<(), Error> {
        self.db.lock().execute("INSERT OR REPLACE INTO profiles (user, profile) VALUES (?1, ?2)", params![user, p.text()])?;
        Ok(())
    }

    /// How many users may be on at once, and the file pages each has.
    pub fn resources(&self) -> (usize, u32) {
        let users = self.db.setting("users").and_then(|v| v.parse().ok()).unwrap_or(MAX_SESSIONS).clamp(1, MAX_SESSIONS);
        let pages = self.db.setting("pages").and_then(|v| v.parse().ok()).unwrap_or(200).min(max_pages(users));
        (users, pages)
    }

    pub fn set_resources(&self, users: usize, pages: u32) -> Result<(), Error> {
        self.db.set_setting("users", Some(&users.clamp(1, MAX_SESSIONS).to_string()))?;
        self.db.set_setting("pages", Some(&pages.min(max_pages(users)).to_string()))
    }

    /// The bytes a user may move in one file: the pages each user has, 512
    /// bytes a page; None where they have no limit (0).
    pub fn file_limit(&self) -> Option<usize> {
        match self.resources().1 {
            0 => None,
            n => Some(n as usize * 512),
        }
    }

    /// The name and description the ITS is registered by (Rename); None
    /// while it goes by the server's.
    pub fn name(&self) -> Option<(String, String)> {
        self.db.service_name()
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.db.set_service_name(name, description)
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

    /// A session's event, as Set Tracing shows it: when, the session's
    /// number, who is on it, and what happened.
    pub fn note(&self, n: usize, what: &str) {
        let user = self.slots().get(n).and_then(|s| s.as_ref()?.user.clone()).map(|u| format!("{u} ")).unwrap_or_default();
        let line = format!("ITS: {} Session {n} {user}{what}.", crate::exec::format::local_date(crate::store::now_unix()));
        for (_, q) in self.tracers().iter_mut() {
            if q.len() >= MAX_TRACE {
                q.pop_front();
            }
            q.push_back(line.clone());
        }
    }

    fn tracers(&self) -> std::sync::MutexGuard<'_, Vec<(usize, VecDeque<String>)>> {
        self.tracers.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Set Tracing on: `by` (an Executive's mark) sees the lines from now
    /// on; false when as many do as may.
    pub fn trace(&self, by: usize) -> bool {
        let mut v = self.tracers();
        if v.len() >= MAX_TRACERS {
            return false;
        }
        v.push((by, VecDeque::new()));
        true
    }

    /// Set Tracing off, or the Executive has gone.
    pub fn stop_tracing(&self, by: usize) {
        self.tracers().retain(|t| t.0 != by);
    }

    pub fn traces(&self, by: usize) -> bool {
        self.tracers().iter().any(|t| t.0 == by)
    }

    /// The trace lines waiting for the Executive `by`.
    pub fn take_trace(&self, by: usize) -> Vec<String> {
        self.tracers().iter_mut().filter(|t| t.0 == by).flat_map(|t| t.1.drain(..)).collect()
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
    /// Whether the profile has changed since the logon.
    pub changed: bool,
    pub mail: mail::Mail,
    /// What is written waits here until a line of it goes out.
    out: String,
    /// The characters on this line, the lines since the last key ("More
    /// text?"), and where the next lines start.
    col: usize,
    lines: usize,
    margin: usize,
    /// Long waits for a key in this command, and whether it is in the
    /// field editor, which is more patient.
    waits: usize,
    editing: bool,
    /// The session's number (0 to 7), as tracing names it.
    slot: Option<usize>,
    /// A CR was the last byte: a LF or NUL after it is part of it.
    after_cr: bool,
    /// Typed while something was written.
    ahead: VecDeque<u8>,
    /// Why the session was cut off, for the trace.
    cut: Option<&'static str>,
}

/// The commands, in the order ITS lists them (`ITSParsersImpl` entry 1's
/// messages).
const COMMANDS: &[&str] = &[
    "Help",
    "Logon",
    "Logoff",
    "Quit",
    "Set Height",
    "Set Width",
    "Set Padding",
    "Set Terminal",
    "Set Flow Control",
    "List Mailbox",
    "Display Message",
    "Delete Message",
    "Undelete Message",
    "Create Message",
    "Answer",
    "Forward",
    "Set Current Directory",
    "Create Directory",
    "Delete Directory",
    "Copy Directory",
    "Move Directory",
    "List Directory",
    "Create File",
    "Edit File",
    "Delete File",
    "Copy File",
    "Move File",
    "Display File",
    "Retrieve File",
    "List File Attributes",
    "Set XModem Options",
    "Store File",
    "Set Printing Options",
    "Print File",
    "Print Local File",
    "Set Formatting Options",
];

/// Those there are before a logon.
const BEFORE: &[&str] = &["Help", "Logon", "Quit", "Set Height", "Set Width", "Set Padding", "Set Terminal", "Set Flow Control"];

/// Line speeds, and the characters after which there is a pause at each
/// and how long it is, in twentieths of a second.
const SPEEDS: [(&str, (usize, usize)); 6] = [("300", (5, 4)), ("600", (4, 2)), ("1200", (4, 1)), ("2400", (12, 1)), ("4800", (24, 1)), ("9600", (48, 1))];

/// How a session ended.
enum End {
    /// Logoff: the terminal stays, for another.
    Logoff,
    Quit,
}

/// What answers at the service's addresses.  It doesn't keep the server.
struct Terminals(Weak<Server>);

impl crate::web::Answers for Terminals {
    fn talk(&self, conn: TcpStream, _: &AtomicBool) {
        let Some(server) = self.0.upgrade() else { return };
        if let Ok(mut term) = crate::exec::term::Telnet::new(conn) {
            run(server, &mut term);
        }
    }

    fn turn_away(&self, conn: TcpStream) {
        if let Ok(mut term) = crate::exec::term::Telnet::new(conn) {
            let _ = term.put(FULL);
        }
    }
}

/// What a terminal that calls one of the service's addresses reaches.
pub(crate) fn terminals(server: &Arc<Server>) -> Arc<dyn crate::web::Answers> {
    Arc::new(Terminals(Arc::downgrade(server)))
}

/// Serve a terminal: one session after another, until Quit or the
/// terminal goes.
pub fn run(server: Arc<Server>, term: &mut dyn Term) {
    let Some(n) = server.its.open_session() else {
        let _ = term.put(FULL);
        return;
    };
    let mut its = Its::on(server.clone(), term, Some(n));
    loop {
        server.its.note(n, "created");
        let r = its.session();
        let who = its.who.take();
        let left = |n| {
            if who.is_some() {
                server.its.note(n, "logged off");
            }
            server.its.note(n, "ended");
        };
        match r {
            Ok(End::Logoff) => {
                left(n);
                server.its.set_user(n, None);
            }
            Ok(End::Quit) => {
                left(n);
                break;
            }
            Err(_) => {
                // What was marked for deletion is not deleted.
                if let Some(cut) = its.cut {
                    server.its.note(n, cut);
                } else {
                    server.its.note(n, "- connection lost");
                    server.its.note(n, "unusual end");
                }
                if let Some(who) = who.filter(|_| its.changed) {
                    profile::keep(&server, &who.user, &its.profile);
                }
                break;
            }
        }
    }
    server.its.close_session(n);
}

impl<'a> Its<'a> {
    fn on(server: Arc<Server>, term: &'a mut dyn Term, slot: Option<usize>) -> Its<'a> {
        Its {
            server,
            term,
            who: None,
            profile: Profile::default(),
            changed: false,
            mail: mail::Mail::default(),
            out: String::new(),
            col: 0,
            lines: 0,
            margin: 0,
            waits: 0,
            editing: false,
            slot,
            after_cr: false,
            ahead: VecDeque::new(),
            cut: None,
        }
    }

    #[cfg(test)]
    pub fn new(server: Arc<Server>, term: &'a mut dyn Term) -> Its<'a> {
        Its::on(server, term, None)
    }

    fn session(&mut self) -> Result<End, Stop> {
        self.profile = Profile::default();
        self.changed = false;
        self.mail = mail::Mail::default();
        self.newline()?;
        self.say(&format!("Interactive Terminal Service {}", env!("CARGO_PKG_VERSION")))?;
        self.say("Type \"?\" and press RETURN to see the list of available commands.")?;
        loop {
            self.waits = 0;
            self.margin = 0;
            let r = self.fresh().and_then(|()| mail::look(self)).and_then(|()| self.command());
            // What is said of a command cancelled may be cancelled too.
            let said = match r {
                Ok(Some(end)) => return Ok(end),
                Ok(None) => Ok(()),
                Err(Stop::Cancel) => self.say(" Cancelled."),
                Err(Stop::Failed(why)) => self.say(&format!("Failed: {why}")),
                Err(Stop::Hangup) => return Err(Stop::Hangup),
            };
            if let Err(Stop::Hangup) = said {
                return Err(Stop::Hangup);
            }
        }
    }

    /// Read and run one command; how the session ends where it does.
    fn command(&mut self) -> Result<Option<End>, Stop> {
        let available = self.available();
        let c = self.option("> ", &available, "")?;
        match c {
            "Help" => self.help()?,
            "Logon" => self.logon()?,
            "Logoff" => return Ok(self.logoff()?.then_some(End::Logoff)),
            "Quit" => return Ok(self.logoff()?.then_some(End::Quit)),
            "Set Height" => {
                let n = self.number("Number of lines per page (2 - 200, 0 for infinity): ", Some(self.profile.height), 2, 200)?;
                self.changed |= std::mem::replace(&mut self.profile.height, n) != n;
            }
            "Set Width" => {
                let n = self.number("Number of characters per line (10 - 200, 0 for infinity): ", Some(self.profile.width), 10, 200)?;
                self.changed |= std::mem::replace(&mut self.profile.width, n) != n;
            }
            "Set Padding" => {
                let n = self.number("Number of padding characters (0 - 100): ", Some(self.profile.padding), 0, 100)?;
                self.changed |= std::mem::replace(&mut self.profile.padding, n) != n;
            }
            "Set Terminal" => self.set_terminal()?,
            "Set Flow Control" => self.set_flow_control()?,
            c if mail::COMMANDS.contains(&c) => mail::command(self, c)?,
            c if print::COMMANDS.contains(&c) => print::command(self, c)?,
            c => files::command(self, c)?,
        }
        Ok(None)
    }

    /// The commands open now: once logged on all but Logon, those for mail
    /// only with a mailbox.
    fn available(&self) -> Vec<&'static str> {
        COMMANDS
            .iter()
            .copied()
            .filter(|c| match self.who {
                None => BEFORE.contains(c),
                Some(_) => *c != "Logon" && (self.mail.open || !mail::COMMANDS.contains(c)),
            })
            .collect()
    }

    // --- Session commands ---

    fn logon(&mut self) -> Outcome {
        let name = self.ask("Your name please: ", "", 500)?;
        let password = self.ask_hidden("Your password: ")?;
        let typed = Name::parse(&self.server.qualify(&name), &Name::default());
        if name.is_empty() || self.server.chs.distinguished(&typed).is_none() {
            return self.say("Failed: Could not find your user name.");
        }
        let Ok(user) = self.server.logon(&name, &password) else { return self.say("Invalid name or password.") };
        if let Some(n) = self.slot {
            self.server.its.set_user(n, Some(&user.name));
            self.server.its.note(n, "logged on");
        }
        self.who = Some(Who { user: user.clone() });
        profile::load(self, &user)?;
        mail::open(self)
    }

    /// Logoff, or Quit: whether the session ends.
    fn logoff(&mut self) -> Result<bool, Stop> {
        let marked = self.mail.marked();
        if marked > 0 {
            self.say(&format!("{marked} message{} will be deleted permanently.", if marked == 1 { "" } else { "s" }))?;
            if !self.yes_or_help("Confirm end of session? (Y/N): ", "Type \"Y\" to end your session.  Type \"N\" to continue your session.")? {
                return Ok(false);
            }
        }
        // From here on the session ends, whatever is typed.
        let mut done = || -> Outcome {
            self.newline()?;
            // A second try follows a no.
            while !mail::close(self) {
                self.say("Cannot do deletions.")?;
                if self.yes("End your session anyway? (Y/N): ")? {
                    break;
                }
            }
            if let Some(who) = self.who.clone() {
                profile::store(self, &who.user)?;
            }
            self.say("Good-bye.")
        };
        match done() {
            Err(Stop::Hangup) => Err(Stop::Hangup),
            _ => Ok(true),
        }
    }

    /// Set Terminal: ASCII is the only type there is without a file that
    /// describes others.
    fn set_terminal(&mut self) -> Outcome {
        self.say("Available terminal types: ")?;
        self.say("           1  ASCII")?;
        self.number("Enter choice number: ", None, 1, 1)?;
        Ok(())
    }

    fn set_flow_control(&mut self) -> Outcome {
        if self.profile.flow {
            if self.yes("Off (Y/N): ")? {
                self.profile.flow = false;
                self.changed = true;
                return Ok(());
            }
        } else {
            if !self.yes("On (Y/N): ")? {
                return Ok(());
            }
            self.profile.flow = true;
            self.changed = true;
        }
        if !self.yes("Line delay needed? (Y/N): ")? {
            self.profile.delay = (6, 0);
            self.changed = true;
            return Ok(());
        }
        let was = self.profile.delay;
        let names: Vec<&'static str> = SPEEDS.iter().map(|s| s.0).collect();
        let offered = SPEEDS.iter().find(|s| s.1 == was).map_or("1200", |s| s.0);
        self.profile.delay = (6, 1);
        let speed = self.option("Line Speed (300, 600, 1200, 2400, 4800, 9600): ", &names, offered)?;
        self.profile.delay = SPEEDS.iter().find(|s| s.0 == speed).map_or(was, |s| s.1);
        self.changed |= self.profile.delay != was;
        Ok(())
    }

    fn help(&mut self) -> Outcome {
        loop {
            self.newline()?;
            self.say("Available help options are:")?;
            for (i, (title, _)) in HELP.iter().enumerate() {
                self.say(&format!("{:>4}  {title}", i + 1))?;
            }
            let n = self.number("Enter choice number (or enter 0 to exit): ", None, 1, HELP.len())?;
            let Some((_, words)) = n.checked_sub(1).and_then(|n| HELP.get(n)) else { return Ok(()) };
            self.newline()?;
            self.say(words)?;
        }
    }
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
