//! The Executive on forms: GlobalView's SE Executive (`xns::salient`)
//! runs the same commands as a terminal does, on a terminal that has
//! forms instead of lines (`Term::ask`).
//!
//! A command Xerox's servers have a form for gets that form whole
//! (`forms::of`): it runs when the form is started, and its questions are
//! answered from the form.  Any other command runs at once, and each
//! question it asks becomes the form's next item.  So every command works
//! here without being told of forms.
//!
//! Each Executive is a thread with a `Session`, which takes what the
//! workstation asks in turn: "are the commands' states changed?" is
//! answered when the command before it has ended.

mod about;
pub mod forms;
#[cfg(test)]
mod tests;

use super::term::{Answer, Question, Term};
use super::{always, cancelled, Access, Command, Logon, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::Server;
use crate::xns::idp::Addr;
use crate::xns::salient::{Ask, Caller, Connected, Filled, Item, Kind, Messages, Offer, Offered, Pane, Rc as Code, Told, Value};
use forms::Form;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

/// How long an Executive nobody uses stays open.
const IDLE: Duration = Duration::from_secs(30 * 60);
/// The most text in one message to the workstation.
const PIECE: usize = 1000;

/// One thing asked, and where its answer goes.
struct Job {
    ask: Ask,
    reply: Sender<Told>,
}

/// An open Executive, as calls reach it.
struct Open {
    host: [u8; 6],
    jobs: Sender<Job>,
    cancel: Arc<AtomicBool>,
}

/// The Executives open on forms, by handle.
#[derive(Default)]
pub struct Table {
    open: Mutex<HashMap<u32, Open>>,
    last: Mutex<u32>,
}

/// The server, as `xns::salient` calls it.
pub struct Executives(pub Weak<Server>);

/// The services an Executive can be opened for: those running.
fn offers(server: &Server) -> Vec<Service> {
    server.contexts()
}

impl crate::xns::salient::Executives for Executives {
    fn connect(&self, from: Addr, caller: Caller) -> Result<Connected, Code> {
        let server = self.0.upgrade().ok_or(Code::ServiceDown)?;
        server.remote_room().map_err(|_| Code::TooMany)?;
        let name = Name::parse(&server.name(), &Name::default());
        let services = offers(&server);
        let handle = {
            let mut last = server.salient.last.lock().unwrap_or_else(|p| p.into_inner());
            *last = last.wrapping_add(1);
            *last
        };
        let (jobs, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        server.salient.open.lock().unwrap_or_else(|p| p.into_inner()).insert(handle, Open { host: from.host, jobs, cancel: cancel.clone() });
        let line = Line { server: Arc::downgrade(&server), to: from, caller, handle };
        let list = services.clone();
        std::thread::Builder::new()
            .name("form executive".into())
            .spawn({
                let server = server.clone();
                move || {
                    serve(&server, line, &list, rx, cancel);
                    server.salient.open.lock().unwrap_or_else(|p| p.into_inner()).remove(&handle);
                }
            })
            .map_err(|_| Code::TooMany)?;
        Ok(Connected { handle, services: services.iter().map(|s| Offer { kind: s.name().into(), name: name.clone() }).collect(), server: name })
    }

    fn ask(&self, from: Addr, handle: u32, ask: Ask) -> Result<Receiver<Told>, Code> {
        let server = self.0.upgrade().ok_or(Code::ServiceDown)?;
        let open = server.salient.open.lock().unwrap_or_else(|p| p.into_inner());
        let e = open.get(&handle).filter(|e| e.host == from.host).ok_or(Code::NoExecutive)?;
        // The command under way sees this before the thread takes the job.
        if ask == Ask::Cancel {
            e.cancel.store(true, Ordering::Relaxed);
        }
        let (reply, told) = channel();
        e.jobs.send(Job { ask, reply }).map_err(|_| Code::TimedOut)?;
        Ok(told)
    }

    fn destroy(&self, from: Addr, handle: u32) -> Code {
        let Some(server) = self.0.upgrade() else { return Code::ServiceDown };
        let mut open = server.salient.open.lock().unwrap_or_else(|p| p.into_inner());
        if !open.get(&handle).is_some_and(|e| e.host == from.host) {
            return Code::NoExecutive;
        }
        // Its thread ends when it finds no more jobs can come.
        if let Some(e) = open.remove(&handle) {
            e.cancel.store(true, Ordering::Relaxed);
        }
        Code::Normal
    }
}

/// Where a command's messages go.
struct Line {
    server: Weak<Server>,
    to: Addr,
    caller: Caller,
    handle: u32,
}

impl Line {
    fn open(&self) -> Option<Messages> {
        if cfg!(test) {
            // No workstation is there to answer.
            return None;
        }
        let server = self.server.upgrade()?;
        match Messages::open(&server.client, self.to, self.caller, self.handle) {
            Ok(m) => m,
            Err(why) => {
                server.log_failure("Executive", &format!("Messages can't be shown at {}: {why}.", place(self.to)));
                None
            }
        }
    }
}

/// A workstation's address, as List Executives shows it.
fn place(a: Addr) -> String {
    format!("{} {}", super::format::number(u64::from(u32::from_be_bytes(a.net))), super::format::processor(a.host))
}

/// The messages' connection, open while a command runs.
enum Link {
    Closed,
    Open(Messages),
    /// It could not be opened, or was lost: the rest is dropped.
    Lost,
}

/// Where the answers to a command's questions come from.
enum Answers {
    /// The items filled in on its form, and the prompts answered so far.
    Form { form: Form, filled: Vec<Filled>, given: Vec<String> },
    /// Whoever sits at the form, one item at a time.
    Asked,
}

/// What the terminal and the thread that serves the workstation share.
struct Desk {
    jobs: Receiver<Job>,
    /// Asked while a question was open; taken after it.
    kept: RefCell<VecDeque<Job>>,
    /// Whoever waits for the form's next items.
    waiting: RefCell<Option<Sender<Told>>>,
    answers: RefCell<Answers>,
    /// The next item's number.
    next: Cell<u32>,
    line: Line,
    link: RefCell<Link>,
    pane: Cell<Pane>,
    /// Text not sent yet.
    text: RefCell<String>,
    cancel: Arc<AtomicBool>,
}

impl Desk {
    /// The next thing asked; None when the workstation is gone.
    fn job(&self) -> Option<Job> {
        if let Some(j) = self.kept.borrow_mut().pop_front() {
            return Some(j);
        }
        self.jobs.recv_timeout(IDLE).ok()
    }

    /// Answer whoever waits for the form.
    fn tell(&self, told: Told) {
        if let Some(w) = self.waiting.borrow_mut().take() {
            let _ = w.send(told);
        }
    }

    /// Send the text there is, in pieces that end with a line where they
    /// can.
    fn flush(&self) {
        let text = std::mem::take(&mut *self.text.borrow_mut());
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let mut n = rest.len().min(PIECE);
            while !rest.is_char_boundary(n) {
                n -= 1;
            }
            if n < rest.len() {
                n = rest[..n].rfind('\n').map_or(n, |i| i + 1);
            }
            self.send(&rest[..n], self.pane.get());
            rest = &rest[n..];
        }
    }

    fn send(&self, text: &str, pane: Pane) {
        let mut link = self.link.borrow_mut();
        if matches!(*link, Link::Closed) {
            *link = self.line.open().map_or(Link::Lost, Link::Open);
        }
        if let Link::Open(m) = &mut *link {
            if m.send(text, pane).is_err() {
                *link = Link::Lost;
            }
        }
    }

    /// The command has ended: what is left of its text goes.
    fn close(&self) {
        self.flush();
        if let Link::Open(m) = self.link.replace(Link::Closed) {
            m.close();
        }
    }

    /// Put a question on the form and wait for its answer.
    fn question(&self, kind: Kind, label: &str) -> io::Result<Value> {
        self.flush();
        let id = self.next.replace(self.next.get() + 1);
        let item = Item { id, label: label.into(), special: true, kind };
        self.tell(Told::Page { items: vec![item], all: false, confirm: String::new(), rc: Code::Normal });
        loop {
            let Some(job) = self.job() else { return Err(io::ErrorKind::UnexpectedEof.into()) };
            match job.ask {
                Ask::Special(f) if f.id == id => {
                    *self.waiting.borrow_mut() = Some(job.reply);
                    return Ok(f.value);
                }
                // An answer already taken stays as it was.
                Ask::Special(_) | Ask::Changed { .. } => {
                    let _ = job.reply.send(Told::Page { items: Vec::new(), all: false, confirm: String::new(), rc: Code::Normal });
                }
                Ask::Verify(_) => {
                    let _ = job.reply.send(Told::Done(Code::Normal));
                }
                _ => {
                    self.kept.borrow_mut().push_back(job);
                    return Err(cancelled());
                }
            }
        }
    }
}

/// A question's text as an item's label.
fn label(prompt: &str) -> &str {
    prompt.trim().trim_end_matches(':')
}

/// The terminal a command runs on.
struct FormTerm(Rc<Desk>);

impl FormTerm {
    fn asked(&self, q: Question) -> io::Result<Answer> {
        /// The way out of a list from which none can be chosen.
        const NONE: &str = "None";
        /// The way out of a list from which several can be.
        const NO_MORE: &str = "No more";
        let desk = &self.0;
        Ok(match q {
            Question::Text { prompt, hidden, default } => {
                let kind = Kind::Text { min: 0, max: 255, hidden, default: default.into(), hint: String::new() };
                match desk.question(kind, label(prompt))? {
                    Value::Text(t) => Answer::Text(t),
                    _ => return Err(cancelled()),
                }
            }
            Question::YesNo { question, default } => loop {
                if let Value::YesNo(Some(a)) = desk.question(Kind::YesNo { default }, label(question))? {
                    break Answer::YesNo(a);
                }
            },
            Question::One { title, items, default, none } => {
                let mut shown = items.to_vec();
                if none {
                    shown.push(NONE.into());
                }
                loop {
                    if let Value::Choice(Some(i)) = desk.question(Kind::Choice { items: shown.clone(), default }, label(title))? {
                        break Answer::One(Some(i).filter(|i| *i < items.len()));
                    }
                }
            }
            // One at a time: an item's answer is only sent on its own.
            Question::Many { title, items } => {
                let mut left: Vec<usize> = (0..items.len()).collect();
                let mut picked = Vec::new();
                while !left.is_empty() {
                    let mut shown: Vec<String> = left.iter().map(|i| items[*i].clone()).collect();
                    shown.push(if picked.is_empty() { NONE } else { NO_MORE }.into());
                    let title = if picked.is_empty() { label(title) } else { "And" };
                    match desk.question(Kind::Choice { items: shown, default: None }, title)? {
                        Value::Choice(Some(i)) if i < left.len() => picked.push(left.remove(i)),
                        Value::Choice(Some(_)) => break,
                        _ => {}
                    }
                }
                picked.sort_unstable();
                Answer::Many(picked)
            }
        })
    }
}

impl Term for FormTerm {
    fn put(&mut self, s: &str) -> io::Result<()> {
        if self.0.cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        self.0.text.borrow_mut().push_str(s);
        let ready = match self.0.pane.get() {
            Pane::Messages => s.ends_with('\n'),
            Pane::Text => self.0.text.borrow().len() >= PIECE,
        };
        if ready {
            self.0.flush();
        }
        Ok(())
    }

    /// Nothing is typed here: a command that reads keys can't be used.
    fn key(&mut self) -> io::Result<u8> {
        Err(cancelled())
    }

    fn page(&self) -> usize {
        0
    }

    fn ask(&mut self, q: Question) -> io::Result<Option<Answer>> {
        if self.0.cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        if let Answers::Form { form, filled, given } = &mut *self.0.answers.borrow_mut() {
            return form.answer(q, filled, given).map(Some).ok_or_else(cancelled);
        }
        self.asked(q).map(Some)
    }
}

/// The server's commands a form can't have: the window logs on and off,
/// closes and names the service by itself, and Test is typed at.
fn typed_only(words: &str) -> bool {
    matches!(words, "Logon" | "Logoff" | "Quit Connection" | "Reset Context" | "Test")
}

/// The first words of a service's buttons, in the order Xerox's servers
/// have them; other words come after these.
const GROUPS: [&str; 9] = ["Service", "Add", "Begin", "Change", "Delete", "End", "List", "Reset", "Show"];

/// The most commands the SE Executive's menus have room for under one
/// first word: it stops, and GlobalView with it, at more
/// (`UIFormImpl.AddPopupItem`).
#[cfg(test)]
const MENU: usize = 32;

/// A command as its button offers it.
struct Button {
    name: String,
    /// The Executive's command, or one for each kind of service or host,
    /// of which the form chooses ("List Services", with a Service Type).
    commands: Vec<&'static Command>,
}

impl Button {
    fn first(&self) -> &'static Command {
        self.commands[0]
    }

    /// The form Xerox's servers have for it.
    fn form(&self, s: &Session) -> Option<Form> {
        match self.commands.as_slice() {
            [one] => forms::of(s, one),
            kinds => Some(forms::of_kinds(s, kinds)),
        }
    }
}

/// An Executive's commands, the server's and the service's, in the order
/// they are given by number.  Enable and Disable are the server's first
/// two, which the SE Executive has a button for; the service's go by
/// their first word, as the SE Executive makes a button of each run of
/// commands that share one.
fn commands(s: &Session) -> (Vec<Button>, Vec<Button>) {
    let mut server: Vec<Button> = Vec::new();
    let mut service: Vec<Button> = Vec::new();
    for c in s.offered().into_iter().filter(|c| !typed_only(c.words)) {
        let list = if c.context.is_none() { &mut server } else { &mut service };
        let name = forms::kind(c).map_or_else(|| button(c), |k| k.together);
        match list.iter_mut().find(|b| b.name == name) {
            Some(b) => b.commands.push(c),
            None => list.push(Button { name, commands: vec![c] }),
        }
    }
    server.sort_by_key(|b| match b.name.as_str() {
        "Enable" => 0,
        "Disable" => 1,
        _ => 2,
    });
    service.sort_by_cached_key(|b| {
        let word = b.name.split(' ').next().unwrap_or("").to_string();
        (GROUPS.iter().position(|g| *g == word).unwrap_or(GROUPS.len()), word)
    });
    for b in &mut service {
        b.commands.sort_by_key(|c| c.words);
    }
    (server, service)
}

/// A command's name on its button: Xerox's, where Drongo has another.  The
/// first word is a group's, so one word alone is put under Service.
fn button(c: &Command) -> String {
    match forms::name(c) {
        Some(n) => n.into(),
        None if c.context.is_some() && !c.words.contains(' ') => format!("Service {}", c.words),
        None => c.words.into(),
    }
}

/// The commands' names and which can be given now.
fn state(s: &Session) -> Told {
    let offer = |v: Vec<Button>| v.into_iter().map(|b| Offered { now: s.can(b.first()), name: b.name }).collect();
    let (server, service) = commands(s);
    Told::Commands { server: offer(server), service: offer(service) }
}

/// The form on the workstation's screen, if its command waits for it.
struct Pending {
    commands: Vec<&'static Command>,
    form: Form,
}

/// Serve one Executive until its workstation is done with it.
fn serve(server: &Arc<Server>, line: Line, services: &[Service], jobs: Receiver<Job>, cancel: Arc<AtomicBool>) {
    let host = place(line.to);
    let desk = Rc::new(Desk {
        jobs,
        kept: RefCell::default(),
        waiting: RefCell::default(),
        answers: RefCell::new(Answers::Asked),
        next: Cell::new(0),
        line,
        link: RefCell::new(Link::Closed),
        pane: Cell::new(Pane::Messages),
        text: RefCell::default(),
        cancel,
    });
    let mut term = FormTerm(desk.clone());
    let mut s = Session::new(server.clone(), &mut term, host, true);
    let mut pending: Option<Pending> = None;
    while let Some(Job { ask, reply }) = desk.job() {
        s.info.touch();
        let told = match ask {
            Ask::Logon { user, password } => match server.logon(&user.to_string(), &password) {
                Ok(u) => {
                    s.info.set_user(Some(u.clone()), false);
                    server.log("Executive", &format!("{} logged on", u.name));
                    s.logon = Logon::On(u);
                    Told::Done(Code::Normal)
                }
                Err(_) => Told::Done(Code::BadCredentials),
            },
            Ask::Cancel => {
                desk.cancel.store(false, Ordering::Relaxed);
                pending = None;
                Told::Done(Code::Normal)
            }
            _ if s.logon == Logon::Off => Told::Done(Code::BadCredentials),
            Ask::Service(n) => match services.get(n).filter(|x| server.contexts().contains(x)) {
                Some(x) => {
                    s.context = Some(*x);
                    Told::Done(Code::Normal)
                }
                None => Told::Done(Code::ServiceDown),
            },
            Ask::Commands | Ask::Visibilities => state(&s),
            Ask::Execute { help, server: servers, command } => {
                pending = None;
                let (all, own) = commands(&s);
                match if servers { all } else { own }.into_iter().nth(command) {
                    None => Told::Done(Code::Unavailable),
                    Some(b) if help => {
                        desk.pane.set(Pane::Text);
                        let form = b.form(&s);
                        desk.text.borrow_mut().push_str(&forms::help(&b.name, b.first(), form.as_ref()));
                        desk.close();
                        Told::Done(Code::Normal)
                    }
                    Some(b) if !s.can(b.first()) => Told::Done(Code::Unavailable),
                    Some(b) => match b.form(&s) {
                        Some(mut form) => {
                            let items = form.open(&s);
                            let told = page(&form, items);
                            pending = Some(Pending { commands: b.commands, form });
                            told
                        }
                        None => {
                            *desk.waiting.borrow_mut() = Some(reply);
                            *desk.answers.borrow_mut() = Answers::Asked;
                            desk.next.set(0);
                            if run(&mut s, &desk, b.first(), None) == Ended::Gone {
                                break;
                            }
                            // The command has ended: nothing more to fill in.
                            desk.tell(Told::Done(Code::Normal));
                            continue;
                        }
                    },
                }
            }
            Ask::Special(f) => match &mut pending {
                Some(p) => {
                    let items = p.form.more(&s, vec![f]);
                    page(&p.form, items)
                }
                None => Told::Done(Code::Normal),
            },
            Ask::Changed { mut all, item } => match &mut pending {
                Some(p) => {
                    all.retain(|f| f.id != item.id);
                    all.push(item);
                    let items = p.form.more(&s, all);
                    page(&p.form, items)
                }
                None => Told::Done(Code::Normal),
            },
            Ask::Verify(all) => match pending.as_ref().and_then(|p| p.form.wrong(&s, &all)) {
                Some((item, why)) => Told::Wrong { item, why },
                None => Told::Done(Code::Normal),
            },
            Ask::Results(filled) => {
                let _ = reply.send(Told::Done(Code::Normal));
                let Some(Pending { commands, form }) = pending.take() else { continue };
                let Some(command) = commands.get(form.picked(&filled)).copied() else { continue };
                let default = s.chs_default.clone();
                if let Some(n) = form.within(&filled) {
                    s.chs_default = Some(n);
                }
                let after = form.next(&filled);
                *desk.answers.borrow_mut() = Answers::Form { form, filled, given: Vec::new() };
                let ended = run(&mut s, &desk, command, after);
                if command.words != "Change Default" {
                    s.chs_default = default;
                }
                if ended == Ended::Gone {
                    break;
                }
                continue;
            }
        };
        let _ = reply.send(told);
    }
    if let Some(u) = s.user() {
        server.log("Executive", &format!("{} logged off", u.name));
    }
}

fn page(form: &Form, items: Vec<Item>) -> Told {
    let all = form.whole();
    let confirm = if all { form.confirm } else { "" };
    Told::Page { items, all, confirm: confirm.into(), rc: if confirm.is_empty() { Code::Normal } else { Code::Confirm } }
}

/// How a command ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    Done,
    /// The workstation has gone, or the command ended the Executive.
    Gone,
}

/// Run a command, and the one its form has after it, with the messages'
/// line open.
fn run(s: &mut Session, desk: &Rc<Desk>, c: &'static Command, after: Option<&str>) -> Ended {
    let shows = c.words.starts_with("Show ") || c.words.starts_with("List ");
    desk.pane.set(if shows { Pane::Text } else { Pane::Messages });
    if shows {
        desk.text.borrow_mut().push_str(&format!("{}\n\n", button(c)));
    }
    let who = s.user().map_or("(not logged on)", |u| u.name.as_str()).to_string();
    let also = after.and_then(|w| s.offered().into_iter().find(|c| c.context == s.context && c.words == w));
    let mut ended = Ok(());
    for c in std::iter::once(c).chain(also) {
        s.server.traces.write(crate::trace::EXEC, &format!("{who}: {}", c.words));
        if let Answers::Form { given, .. } = &mut *desk.answers.borrow_mut() {
            given.clear();
        }
        ended = (c.run)(s);
        if ended.is_err() {
            break;
        }
    }
    desk.flush();
    desk.pane.set(Pane::Messages);
    let ended = match ended {
        Ok(()) => {
            // At a terminal the prompt says so.
            if c.words == "Enable" && matches!(s.logon, Logon::Enabled(_)) {
                desk.text.borrow_mut().push_str("Enable succeeded.\n");
            } else if shows {
                desk.text.borrow_mut().push_str("Done.\n");
            }
            Ended::Done
        }
        Err(Stop::Cancel) => {
            desk.text.borrow_mut().push_str("Command Cancelled\n");
            Ended::Done
        }
        Err(Stop::Hangup) => Ended::Gone,
    };
    desk.close();
    ended
}

/// Whether a command needs Enable or the service in another state.
fn needs(c: &Command) -> &'static str {
    match c.access {
        Access::Enabled => "You must select [Enable] before this command can be given.\n",
        _ if !std::ptr::fn_addr_eq(c.when, always as fn(&Session) -> bool) => "This command can be given only in some states of the service.\n",
        _ => "",
    }
}
