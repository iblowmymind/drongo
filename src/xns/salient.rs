//! Services Environment Executives (Courier program 1420, versions 1 and 2): the
//! Executive GlobalView's SE Executive shows as forms, with a button for
//! each command and a window for its messages.  SDS 14's SE Core serves
//! it for Clearinghouse, Mail and Print Services ("Salient" servers);
//! the layouts are its `NSDeviceCourier` descriptions, and the values and
//! the order of calls were watched between the two on a network
//! (docs/COVERAGE.md, "Services Environment Executives").
//!
//! - 0 Connect [caller: LONG (`Caller`; not in version 1), workstation:
//!   address] → [handle: LONG,
//!   service types: SEQUENCE OF STRING, their names: SEQUENCE OF Name,
//!   server: Name, outcome]
//! - 1 Create [handle, user: Name, password: SEQUENCE OF UNSPECIFIED,
//!   server: Name, server description: STRING] → [outcome, STRING]
//! - 2 RegisterService [handle, service: LONG (from 1), name: Name,
//!   description: STRING] → [outcome, STRING]
//! - 3 GetCommands [handle] → [server commands: SEQUENCE OF STRING, which
//!   can be given now: SEQUENCE OF BOOLEAN, the service's the same way,
//!   outcome]
//! - 4 Destroy [handle] → [outcome]
//! - 5 ExecuteCommand [handle, help: BOOLEAN, server's: BOOLEAN, command:
//!   LONG] → [items, all: BOOLEAN, confirm: STRING, how many items are to
//!   be expected: LONG, outcome]
//! - 6 ReturnSpecialResult [handle, result] → [items, all, confirm,
//!   outcome]: what a special item was answered, which decides the items
//!   that follow
//! - 7 SpecialItemChanged [handle, results, result] → as 6
//! - 8 ReturnResults [handle, results, apply: BOOLEAN] → [outcome]
//! - 9 GetVisibilities [handle, LONG] → [server commands' and service
//!   commands' BOOLEANs, outcome], once the command given has ended
//! - 10 Verify [handle, results] → [item: LONG, STRING, LONG, outcome]
//! - 12 CancelCommand [handle] → [outcome]
//!
//! What a command says goes the other way, as calls to the workstation's
//! program for it (`Caller::program`): 1 SendMessage [handle, text: STRING, where: LONG] →
//! [outcome].  The workstation finds the window by the handle Connect
//! gave it and the address the call comes from.

use super::client;
use super::courier::{Later, Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;
use crate::chs::crypto::{cbcc_decrypt, Block};
use crate::chs::Name;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

pub const PROGRAM: u32 = 1420;
/// SDS 12 has the first only; SDS 14 both.
pub const VERSIONS: (u16, u16) = (1, 2);
/// The version of the program that takes messages, either one.
const CLIENT_VERSION: u16 = 1;
const SEND_MESSAGE: u16 = 1;
/// SendMessage's outcome when the window has no room for a message, and
/// how often and how soon it is tried again.
const FULL: u32 = 27;
const FULL_TRIES: u32 = 25;
const FULL_WAIT: Duration = Duration::from_millis(200);

/// The most items' results taken in one call.
const MAX_RESULTS: usize = 200;

/// How a call ended: the SE Executive shows its message 62 and on for
/// these numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Rc {
    Normal = 0,
    ServiceDown = 2,
    TimedOut = 4,
    BadInput = 5,
    TooMany = 6,
    BadCredentials = 8,
    NoExecutive = 9,
    Unavailable = 12,
    /// The confirm text is a question the command is to be started with.
    Confirm = 25,
}

/// A service an Executive can be opened for: its type and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: String,
    pub name: Name,
}

/// Who shows an Executive, which says where its messages go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// GlobalView's SE Executive.
    GlobalView,
    /// `setty`, SDS's own at a UNIX terminal, with `p2552.v1`.
    Setty,
    /// Someone who gets no messages.
    Other,
}

impl Caller {
    fn from_long(n: u32) -> Caller {
        match n {
            0 => Caller::GlobalView,
            1 => Caller::Setty,
            _ => Caller::Other,
        }
    }

    /// The Courier program that takes messages.
    fn program(self) -> Option<u32> {
        match self {
            Caller::GlobalView => Some(1421),
            Caller::Setty => Some(2552),
            Caller::Other => None,
        }
    }
}

/// A new Executive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub handle: u32,
    pub services: Vec<Offer>,
    pub server: Name,
}

/// What an item on a form is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Integer { min: u32, max: u32, default: u32 },
    Text { min: u32, max: u32, hidden: bool, default: String, hint: String },
    /// One of a few.
    Choice { items: Vec<String>, default: Option<usize> },
    /// Any of a few.
    Choices { items: Vec<String>, on: Vec<bool> },
    YesNo { default: Option<bool> },
    /// A name; one typed short is completed as `context` is.
    Name { default: Name, context: Name, may_be_empty: bool },
    Network { default: u32 },
    Host { default: Option<[u8; 6]> },
    /// Text to read.
    Label,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u32,
    pub label: String,
    /// What follows depends on it: its result is sent as soon as it is
    /// given.
    pub special: bool,
    pub kind: Kind,
}

/// An item as it was filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Integer(u32),
    Text(String),
    Choice(Option<usize>),
    Choices(Vec<bool>),
    YesNo(Option<bool>),
    Name(Name),
    Network(u32),
    Host([u8; 6]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub id: u32,
    pub value: Value,
}

/// A command's name, and whether it can be given now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub name: String,
    pub now: bool,
}

/// What a workstation asks of its Executive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Logon { user: Name, password: String },
    /// Take up the service at this place in the list (from 0).
    Service(usize),
    Commands,
    Execute { help: bool, server: bool, command: usize },
    /// A special item was filled in.
    Special(Filled),
    /// A special item filled in before is changed.
    Changed { all: Vec<Filled>, item: Filled },
    Verify(Vec<Filled>),
    /// Do it.
    Results(Vec<Filled>),
    /// The commands' state, once the command given has ended.
    Visibilities,
    Cancel,
}

/// What the Executive answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Done(Rc),
    Commands { server: Vec<Offered>, service: Vec<Offered> },
    /// More of a command's form.
    Page { items: Vec<Item>, all: bool, confirm: String, rc: Rc },
    /// An item that can't be so, and why.
    Wrong { item: u32, why: String },
}

/// Where a message goes in the SE Executive's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Pane {
    Messages = 3,
    /// A text window of its own.
    Text = 7,
}

/// The server's Executives, as this protocol reaches them.
pub trait Executives: Send + Sync {
    /// Open one for the workstation at `from`.
    fn connect(&self, from: Addr, caller: Caller) -> Result<Connected, Rc>;
    /// Ask Executive `handle` something; the answer comes when it is ready.
    fn ask(&self, from: Addr, handle: u32, ask: Ask) -> Result<Receiver<Told>, Rc>;
    fn destroy(&self, from: Addr, handle: u32) -> Rc;
}

/// The key SE Core and the SE Executive both have for passwords.
const PASSWORD_KEY: Block = [0x2f, 0xb0, 0x4c, 0x79, 0x1c, 0x20, 0x83, 0x80];

/// The password in Create's words: a STRING encrypted as credentials are.
pub fn password(words: &[u16]) -> Result<String, Malformed> {
    let sealed: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    Reader::new(&cbcc_decrypt(&PASSWORD_KEY, &sealed).ok_or(Malformed)?).string()
}

fn read_filled(r: &mut Reader) -> Result<Filled, Malformed> {
    let id = r.long()?;
    let value = match r.word()? {
        0 => Value::Integer(r.long()?),
        1 | 2 | 12 => Value::Text(r.string()?),
        // 512 is no choice.
        3 => Value::Choice(Some(r.long()? as usize).filter(|n| *n < 512)),
        4 => {
            let n = usize::from(r.word()?);
            Value::Choices((0..n).map(|_| r.bool()).collect::<Result<_, _>>()?)
        }
        5 => Value::YesNo(match r.word()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }),
        6..=8 => Value::Integer(r.long()?),
        9 => Value::Name(Name::read(r)?),
        10 => Value::Network(r.long()?),
        11 => {
            // Eight bytes, of which the last two are whatever was there.
            let w = [r.word()?.to_be_bytes(), r.word()?.to_be_bytes(), r.word()?.to_be_bytes()];
            r.word()?;
            Value::Host([w[0][0], w[0][1], w[1][0], w[1][1], w[2][0], w[2][1]])
        }
        _ => return Err(Malformed),
    };
    Ok(Filled { id, value })
}

fn read_all(r: &mut Reader) -> Result<Vec<Filled>, Malformed> {
    let n = usize::from(r.word()?);
    if n > MAX_RESULTS {
        return Err(Malformed);
    }
    (0..n).map(|_| read_filled(r)).collect()
}

fn strings<'s>(w: &mut Writer, v: impl ExactSizeIterator<Item = &'s str>) {
    w.word(v.len() as u16);
    for s in v {
        w.string(s);
    }
}

fn bools(w: &mut Writer, v: impl ExactSizeIterator<Item = bool>) {
    w.word(v.len() as u16);
    for b in v {
        w.bool(b);
    }
}

/// Buttons side by side, or a menu when they would be too many.
fn layout(items: &[String]) -> u32 {
    if items.len() > 5 { 2 } else { 1 }
}

fn write_item(w: &mut Writer, it: &Item) {
    let typed = matches!(it.kind, Kind::Text { .. } | Kind::Name { .. });
    w.string(&it.label).bool(typed).bool(it.special).long(it.id);
    match &it.kind {
        Kind::Integer { min, max, default } => {
            w.word(0).long(*min).long(*max).bool(false).long(*default);
        }
        Kind::Text { min, max, hidden, default, hint } => {
            w.word(2).long(*min).long(*max).bool(*hidden).string(default).string(hint);
        }
        Kind::Choice { items, default } => {
            w.word(3);
            strings(w, items.iter().map(String::as_str));
            w.long(layout(items)).bool(false).long(default.map_or(512, |d| d as u32));
        }
        Kind::Choices { items, on } => {
            w.word(4);
            strings(w, items.iter().map(String::as_str));
            w.long(layout(items)).bool(true);
            bools(w, on.iter().copied());
        }
        Kind::YesNo { default } => {
            w.word(5).long(default.map_or(2, u32::from));
        }
        Kind::Name { default, context, may_be_empty } => {
            w.word(10);
            default.write(w);
            context.write(w);
            w.bool(*may_be_empty);
        }
        Kind::Network { default } => {
            w.word(11).long(*default);
        }
        Kind::Host { default } => {
            w.word(12).bytes(&default.unwrap_or_default()).word(0);
        }
        Kind::Label => {
            w.word(14);
        }
    }
}

/// The call an answer is for, which says how it is laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// [outcome, STRING].
    Logon,
    Commands,
    Execute,
    Special,
    Outcome,
    Visibilities,
    Verify,
}

/// `told` as `call`'s results.
fn results(call: For, told: Told) -> Vec<u8> {
    let mut w = Writer::default();
    let rc = match &told {
        Told::Done(rc) | Told::Page { rc, .. } => *rc,
        Told::Commands { .. } => Rc::Normal,
        Told::Wrong { .. } => Rc::BadInput,
    };
    match (call, told) {
        (For::Logon, _) => {
            w.long(rc as u32).string("");
            return w.done();
        }
        (For::Outcome, _) => {}
        (For::Commands, Told::Commands { server, service }) => {
            for v in [server, service] {
                strings(&mut w, v.iter().map(|c| c.name.as_str()));
                bools(&mut w, v.iter().map(|c| c.now));
            }
        }
        (For::Commands, _) => {
            w.word(0).word(0).word(0).word(0);
        }
        (For::Visibilities, Told::Commands { server, service }) => {
            for v in [server, service] {
                bools(&mut w, v.iter().map(|c| c.now));
            }
        }
        (For::Visibilities, _) => {
            w.word(0).word(0);
        }
        (For::Verify, Told::Wrong { item, why }) => {
            w.long(item).string(&why).long(3);
        }
        (For::Verify, _) => {
            w.long(u32::MAX).string("").long(3);
        }
        (For::Execute | For::Special, told) => {
            let (items, all, confirm) = match told {
                Told::Page { items, all, confirm, .. } => (items, all, confirm),
                _ => (Vec::new(), true, String::new()),
            };
            w.word(items.len() as u16);
            for it in &items {
                write_item(&mut w, it);
            }
            w.bool(all).string(&confirm);
            if call == For::Execute {
                w.long(if items.is_empty() { u32::MAX } else { items.len() as u32 });
            }
        }
    }
    w.long(rc as u32).done()
}

/// Wait for an Executive's answer and send it as `call`'s results; an
/// Executive that has gone timed out.
fn when_told(call: For, asked: Result<Receiver<Told>, Rc>) -> Outcome {
    match asked {
        Err(rc) => Outcome::Return(results(call, Told::Done(rc))),
        Ok(rx) => Outcome::Later(Later(Box::new(move || match rx.try_recv() {
            Ok(told) => Some(Outcome::Return(results(call, told))),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Outcome::Return(results(call, Told::Done(Rc::TimedOut)))),
        }))),
    }
}

/// Answer a call from `from`.
pub fn call(execs: &dyn Executives, from: Addr, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    let (low, high) = VERSIONS;
    if !(low..=high).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low, high });
    }
    let mut r = Reader::new(args);
    if procedure == 0 {
        // The address in the arguments is not used: messages go to the
        // machine that calls, and to no other.
        let caller = if version == 1 { Ok(0) } else { r.long() };
        return caller.map_or(Outcome::Reject(Reject::InvalidArguments), |n| Outcome::Return(connected(execs.connect(from, Caller::from_long(n)))));
    }
    serve(execs, from, procedure, &mut r).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

/// Connect's results.
fn connected(c: Result<Connected, Rc>) -> Vec<u8> {
    let mut w = Writer::default();
    match c {
        Ok(c) => {
            w.long(c.handle);
            strings(&mut w, c.services.iter().map(|s| s.kind.as_str()));
            w.word(c.services.len() as u16);
            for s in &c.services {
                s.name.write(&mut w);
            }
            c.server.write(&mut w);
            w.long(Rc::Normal as u32);
        }
        Err(rc) => {
            w.long(0).word(0).word(0);
            Name::default().write(&mut w);
            w.long(rc as u32);
        }
    }
    w.done()
}

fn serve(execs: &dyn Executives, from: Addr, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    let handle = r.long()?;
    let ask = |a: Ask| execs.ask(from, handle, a);
    Ok(match procedure {
        1 => {
            let user = Name::read(r)?;
            // A password that can't be read is a wrong one.
            let password = password(&r.words()?).unwrap_or_default();
            when_told(For::Logon, ask(Ask::Logon { user, password }))
        }
        2 => match (r.long()? as usize).checked_sub(1) {
            Some(n) => when_told(For::Logon, ask(Ask::Service(n))),
            None => Outcome::Return(results(For::Logon, Told::Done(Rc::ServiceDown))),
        },
        3 => when_told(For::Commands, ask(Ask::Commands)),
        4 => Outcome::Return(results(For::Outcome, Told::Done(execs.destroy(from, handle)))),
        5 => when_told(For::Execute, ask(Ask::Execute { help: r.bool()?, server: r.bool()?, command: r.long()? as usize })),
        6 => when_told(For::Special, ask(Ask::Special(read_filled(r)?))),
        7 => when_told(For::Special, ask(Ask::Changed { all: read_all(r)?, item: read_filled(r)? })),
        8 => when_told(For::Outcome, ask(Ask::Results(read_all(r)?))),
        9 => when_told(For::Visibilities, ask(Ask::Visibilities)),
        10 => when_told(For::Verify, ask(Ask::Verify(read_all(r)?))),
        12 => when_told(For::Outcome, ask(Ask::Cancel)),
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    })
}

/// A line to the workstation, for one command's messages.
pub struct Messages {
    line: client::Courier,
    program: u32,
    handle: u32,
}

impl Messages {
    /// Call `caller` at `to` with the messages of `handle`; None if it
    /// takes none.
    pub fn open(ep: &Arc<client::Endpoint>, to: Addr, caller: Caller, handle: u32) -> client::Result<Option<Messages>> {
        let Some(program) = caller.program() else { return Ok(None) };
        let line = client::Courier::open(ep, Addr { socket: super::COURIER_SOCKET, ..to })?;
        Ok(Some(Messages { line, program, handle }))
    }

    pub fn send(&mut self, text: &str, pane: Pane) -> client::Result<()> {
        let args = message(self.handle, text, pane);
        for _ in 0..FULL_TRIES {
            match self.line.call(self.program, CLIENT_VERSION, SEND_MESSAGE, &args, None)? {
                client::Reply::Return { results, .. } => match Reader::new(&results).long() {
                    Ok(0) => return Ok(()),
                    Ok(FULL) => std::thread::sleep(FULL_WAIT),
                    _ => return Err(client::Error::Protocol("the Executive's window is not open")),
                },
                _ => return Err(client::Error::Protocol("the message was refused")),
            }
        }
        Err(client::Error::Protocol("the workstation takes no more messages"))
    }

    pub fn close(self) {
        self.line.close();
    }
}

/// SendMessage's arguments; a line ends with CR.
fn message(handle: u32, text: &str, pane: Pane) -> Vec<u8> {
    Writer::default().long(handle).string(&text.replace('\n', "\r")).long(pane as u32).done()
}

#[cfg(test)]
pub(crate) mod tests;
