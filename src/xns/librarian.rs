//! The Librarian Service's Courier program (20, versions 1 and 2), read
//! from Services 11.2 LibrarianService: LibCourierServImpl's dispatcher
//! (entry 15) and handlers, LibCourierSvcImpl's descriptions of the
//! arguments and results, and LibServImpl's operations and errors.
//!
//! Every call but Logon carries a session (three words the server made,
//! then a verifier) and every result but Logoff's ends with a verifier:
//! empty for simple credentials, the caller's ticks plus one sealed with
//! the conversation key for strong ones.  The procedures:
//!
//! | # | Drongo's name | arguments | results |
//! |---|---|---|---|
//! | 0 | Create | session, libject | verifier |
//! | 1 | Destroy | session, libject | verifier |
//! | 2 | Read | session, libject, atoms | properties, locked, verifier |
//! | 3 | Lock (check out) | session, libject | verifier |
//! | 4 | Unlock (check in) | session, libject | verifier |
//! | 5 | Write | session, libject, properties | verifier |
//! | 6 | ReadAndLock | session, libject, atoms | properties, locked, verifier |
//! | 7 | WriteAndUnlock | session, libject, properties | verifier |
//! | 8 | Logon | database, credentials, verifier | session |
//! | 9 | Logoff | session | nothing |
//! | 10 | Atom | session, STRING | CARDINAL, verifier |
//! | 11 | AtomName | session, CARDINAL | STRING, verifier |
//! | 12 | Next | session, after, pattern, condition, user | libject, verifier |
//!
//! The names are Drongo's (the code has no symbols); what each does is
//! what its LibServImpl worker does.  Errors are one Courier error each,
//! numbered as LibPropList's ERROR codes, with no arguments.  Version 1
//! (LibBCImpl) has the same procedures, but numbers its errors otherwise,
//! has no XString properties, and gives CheckOutUser as a STRING.

use super::authentication::{self, Agent, Credentials};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::Directory;
use crate::chs::{property, Name};
use crate::time::Shift;
use crate::librarian::{Store, CHANGE_TIME, CHECK_OUT_USER};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use crate::librarian::{PROGRAM, VERSIONS};

/// LibCourierServImpl's session table: 40 entries, any of which may be
/// taken over once it has been idle for `IDLE` when all are in use.
pub const MAX_SESSIONS: usize = 40;
pub const IDLE: Duration = Duration::from_secs(300);
/// LibCourierSvcImpl's bounds: properties in a list, atoms asked for,
/// words in a SEQUENCE value, strings in a SEQUENCE OF STRING value.
pub const MAX_PROPERTIES: usize = 160;
pub const MAX_WORDS: usize = 1500;
pub const MAX_STRINGS: usize = 250;

/// The errors (LibPropList's ERROR codes, raised as Courier errors by
/// LibCourierServImpl's catch phrase).  The meanings are read from
/// where LibServImpl raises them and from LibServControl's messages.
pub mod error {
    /// Not in the database's readers or writers group (LibServImpl 57).
    pub const ACCESS_DENIED: u16 = 0;
    /// The database wants strong credentials and got simple ones.
    pub const STRONG_REQUIRED: u16 = 2;
    /// The credentials or verifier did not check (an Auth error).
    pub const AUTHENTICATION: u16 = 3;
    /// No database of that name ("No such database.").
    pub const NO_SUCH_DATABASE: u16 = 4;
    /// The database can't be used now ("Database is unavailable."), or
    /// every session is in use.
    pub const UNAVAILABLE: u16 = 5;
    /// The libject or atom table is full ("Out of virtual memory").
    pub const NO_SPACE: u16 = 6;
    /// No libject of that name ("Not found.").
    pub const NO_SUCH_LIBJECT: u16 = 11;
    /// The libject is checked out already.
    pub const LOCKED: u16 = 12;
    /// A libject of that name exists.
    pub const EXISTS: u16 = 13;
    /// The libject is not checked out ("Not checked out.").
    pub const NOT_LOCKED: u16 = 14;
    /// The libject is checked out by someone else.
    pub const NOT_YOURS: u16 = 15;
    /// The session is not one this server made, or is closed.
    pub const BAD_SESSION: u16 = 16;
    /// A property's name is too long.
    pub const LONG_NAME: u16 = 17;
    /// The property is the Librarian's own: ChangeTime or CheckOutUser.
    pub const READ_ONLY: u16 = 18;
    /// The property's value is of a kind the Librarian doesn't keep.
    pub const BAD_PROPERTY: u16 = 19;
    /// No property has that atom.
    pub const NO_SUCH_ATOM: u16 = 20;
    /// Anything else ("Unknown librarian error.").
    pub const INTERNAL: u16 = 21;

    /// An error's number in version 1 (LibBCImpl entry 1).
    pub fn in_version_1(e: u16) -> u16 {
        match e {
            0 => 7,
            1 | 3 => 6,
            2 => 8,
            4 | 8 => 5,
            5 => 10,
            7 | 9 => 20,
            11 => 13,
            12 => 11,
            13 => 14,
            14 => 12,
            15 => 19,
            16 => 9,
            17 => 15,
            18 => 17,
            19 => 18,
            20 => 1,
            21 => 0,
            _ => 21,
        }
    }
}

/// The longest property name (LibServUtils entry 14 refuses 250).
const MAX_PROPERTY_NAME: usize = 249;

/// The program's version, as the caller has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    One,
    Two,
}

/// A property value's CHOICE tag and the words in it (LibCourierSvcImpl
/// entry 4: variant sizes 1,3,4,3,4,3,3,4,1,1 words with the tag).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    /// Tags 0, 8 and 9: the tag alone.
    Empty,
    /// Tag 1 LONG CARDINAL, tag 5 LONG INTEGER.
    Long,
    /// Tag 2: SEQUENCE 1500 OF UNSPECIFIED.
    Words,
    /// Tag 3 STRING, tag 6 XString (a STRING on the wire).
    String,
    /// Tag 4 SEQUENCE 250 OF STRING, tag 7 SEQUENCE 250 OF XString.
    Strings,
}

fn value(tag: u16) -> Option<Value> {
    match tag {
        0 | 8 | 9 => Some(Value::Empty),
        1 | 5 => Some(Value::Long),
        2 => Some(Value::Words),
        3 | 6 => Some(Value::String),
        4 | 7 => Some(Value::Strings),
        _ => None,
    }
}

/// One property: its atom and its CHOICE's bytes (tag first).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Property {
    atom: u16,
    choice: Vec<u8>,
}

impl Property {
    fn tag(&self) -> u16 {
        Reader::new(&self.choice).word().unwrap_or_default()
    }

    /// As a caller whose clock is `clock` from the server's is told it:
    /// ChangeTime is the one time the Librarian knows for one.
    fn for_clock(self, clock: Shift) -> Property {
        let mut r = Reader::new(&self.choice);
        match (self.atom, r.word(), r.long()) {
            (CHANGE_TIME, Ok(1), Ok(t)) => Property::long(CHANGE_TIME, clock.out(t)),
            _ => self,
        }
    }

    /// As version 1 has it (LibBCImpl entry 26): CheckOutUser a STRING,
    /// and no other XString.
    fn in_version_1(self) -> Result<Property, u16> {
        match self.tag() {
            0..=5 => Ok(self),
            6 if self.atom == CHECK_OUT_USER => Ok(Property::string(self.atom, 3, &self.text().unwrap_or_default())),
            _ => Err(error::BAD_PROPERTY),
        }
    }

    fn read(r: &mut Reader) -> Result<Property, Malformed> {
        let atom = r.word()?;
        let start = r.rest();
        let tag = r.word()?;
        match value(tag).ok_or(Malformed)? {
            Value::Empty => {}
            Value::Long => {
                r.long()?;
            }
            Value::Words => {
                let n = usize::from(r.word()?);
                if n > MAX_WORDS {
                    return Err(Malformed);
                }
                for _ in 0..n {
                    r.word()?;
                }
            }
            Value::String => {
                r.string()?;
            }
            Value::Strings => {
                let n = usize::from(r.word()?);
                if n > MAX_STRINGS {
                    return Err(Malformed);
                }
                for _ in 0..n {
                    r.string()?;
                }
            }
        }
        let used = start.len() - r.rest().len();
        Ok(Property { atom, choice: start[..used].to_vec() })
    }

    fn string(atom: u16, tag: u16, s: &str) -> Property {
        Property { atom, choice: Writer::default().word(tag).string(s).done() }
    }

    fn long(atom: u16, v: u32) -> Property {
        Property { atom, choice: Writer::default().word(1).long(v).done() }
    }

    /// The text of a STRING or XString value.
    fn text(&self) -> Option<String> {
        let mut r = Reader::new(&self.choice);
        match r.word().ok().and_then(value) {
            Some(Value::String) => r.string().ok(),
            _ => None,
        }
    }
}

/// A property list as it is kept: the properties one after another.
fn decode(b: &[u8]) -> Vec<Property> {
    let mut r = Reader::new(b);
    let mut out = Vec::new();
    while !r.rest().is_empty() && out.len() < MAX_PROPERTIES {
        match Property::read(&mut r) {
            Ok(p) => out.push(p),
            Err(Malformed) => break,
        }
    }
    out
}

/// When a libject last changed (Unix time), as its stored properties say.
pub fn changed(properties: &[u8]) -> Option<i64> {
    let p = decode(properties).into_iter().find(|p| p.atom == CHANGE_TIME)?;
    let mut r = Reader::new(&p.choice);
    let tag = r.word().ok()?;
    let time = matches!(value(tag), Some(Value::Long)).then(|| r.long().ok()).flatten()?;
    Some(super::netmgt::unix_time(time))
}

fn encode(ps: &[Property]) -> Vec<u8> {
    let mut w = Writer::default();
    for p in ps {
        w.word(p.atom).bytes(&p.choice);
    }
    w.done()
}

/// Put `new` in a list in place of the property with its atom, or at the
/// end.
fn set(list: &mut Vec<Property>, new: Property) {
    match list.iter_mut().find(|p| p.atom == new.atom) {
        Some(p) => *p = new,
        None => list.push(new),
    }
}

/// Merge a caller's property into a libject's (LibServImpl entry 21): an
/// empty value takes the property away.  ChangeTime and CheckOutUser are
/// the Librarian's own.
fn merge(list: &mut Vec<Property>, new: Property) -> Result<(), u16> {
    if new.atom == CHANGE_TIME || new.atom == CHECK_OUT_USER {
        return Err(error::READ_ONLY);
    }
    match new.tag() {
        0 => list.retain(|p| p.atom != new.atom),
        1..=7 => set(list, new),
        _ => return Err(error::BAD_PROPERTY),
    }
    Ok(())
}

/// The libject's new properties once it is let go of at `time`:
/// CheckOutUser stays, naming who had it last.
fn let_go(list: &mut Vec<Property>, time: u32) {
    set(list, Property::long(CHANGE_TIME, time));
}

/// Checkin Libject: let go of a libject whoever has it checked out, at
/// `time` (since 1901).
pub fn release(store: &Store, database: &str, libject: &str, time: u32) -> Result<(), u16> {
    let _one = store.change();
    let (b, by) = store.properties(database, libject).map_err(|_| error::UNAVAILABLE)?.ok_or(error::NO_SUCH_LIBJECT)?;
    if by.is_none() {
        return Err(error::NOT_LOCKED);
    }
    let mut ps = decode(&b);
    let_go(&mut ps, time);
    store.set_properties(database, libject, &encode(&ps), None).map_err(|_| error::UNAVAILABLE)
}

/// A property list on the wire (LibCourierSvcImpl entry 2): a word (the
/// count of properties, as Drongo writes it; the code does not say),
/// then a SEQUENCE 160 OF Property.
fn read_list(r: &mut Reader) -> Result<Vec<Property>, Malformed> {
    let _ = r.word()?;
    let n = usize::from(r.word()?);
    if n > MAX_PROPERTIES {
        return Err(Malformed);
    }
    (0..n).map(|_| Property::read(r)).collect()
}

fn write_list(w: &mut Writer, ps: &[Property]) {
    w.word(ps.len() as u16).word(ps.len() as u16);
    for p in ps {
        w.word(p.atom).bytes(&p.choice);
    }
}

/// Told what the Librarian's log says while tracing is on.
pub type Trace = Arc<dyn Fn(&str) + Send + Sync>;

/// An open session.
struct Open {
    stamp: u16,
    used: Instant,
    database: String,
    user: String,
    agent: Agent,
    /// In the writers group (else only a reader).
    writer: bool,
}

/// What becomes of the checkout after a Write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Keep,
    LetGo,
}

#[derive(Clone)]
pub struct Service {
    store: Arc<Store>,
    dir: Arc<Directory>,
    trace: Trace,
    sessions: Arc<Mutex<Vec<Option<Open>>>>,
    /// This run of the server: a session from an earlier run is refused.
    instance: u16,
    next_stamp: Arc<Mutex<u16>>,
}

fn abort(code: u16) -> Outcome {
    Outcome::Abort { error: code, args: Vec::new() }
}

/// The XNS time now (seconds since 1901) by the server's clock, for the
/// ChangeTime it keeps.
fn xns_now(dir: &Directory) -> u32 {
    (dir.server_now() + super::filing::tree::XEROX_EPOCH) as u32
}

impl Service {
    pub fn new(store: Arc<Store>, dir: Arc<Directory>, trace: Trace) -> Service {
        let t = crate::store::now_unix() as u16;
        Service { store, dir, trace, sessions: Arc::new(Mutex::new((0..MAX_SESSIONS).map(|_| None).collect())), instance: t | 1, next_stamp: Arc::new(Mutex::new(t.rotate_left(7) | 1)) }
    }

    /// This, for the caller `dir` is for.
    pub fn for_caller(&self, dir: &Arc<Directory>) -> Service {
        Service { dir: dir.clone(), ..self.clone() }
    }

    pub fn call(&self, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        let v = match version {
            1 => Version::One,
            2 => Version::Two,
            _ => return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS[0], high: VERSIONS[1] }),
        };
        let mut r = Reader::new(args);
        match self.dispatch(v, procedure, &mut r) {
            Ok(Outcome::Abort { error, args }) if v == Version::One => Outcome::Abort { error: error::in_version_1(error), args },
            Ok(o) => o,
            Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
        }
    }

    fn dispatch(&self, version: Version, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        if procedure == 8 {
            let database = r.string()?;
            let c = Credentials::read(r)?;
            return Ok(self.logon(&database, &c));
        }
        if procedure > 12 {
            return Ok(Outcome::Reject(Reject::NoSuchProcedure));
        }
        let handle = [r.word()?, r.word()?, r.word()?];
        let verifier = r.words()?;
        if procedure == 9 {
            return Ok(match self.session(handle) {
                Ok((database, user, ..)) => {
                    self.traced(&format!("{database}: closed by {user}"));
                    self.sessions.lock().unwrap_or_else(|p| p.into_inner())[usize::from(handle[0])] = None;
                    Outcome::Return(Vec::new())
                }
                Err(e) => abort(e),
            });
        }
        let (database, user, writer, reply) = match self.session(handle) {
            Ok((d, u, w, agent)) => (d, u, w, authentication::reply_to(&self.dir, &agent, &verifier)),
            Err(e) => return Ok(abort(e)),
        };
        let mut w = Writer::default();
        let done = match procedure {
            10 => {
                let name = r.string()?;
                self.atom(&name).map(|a| {
                    w.word(a);
                })
            }
            11 => {
                let atom = r.word()?;
                self.atom_name(atom).map(|name| {
                    w.string(&name);
                })
            }
            12 => {
                let after = r.string()?;
                let pattern = r.string()?;
                let condition = r.word()?;
                let who = r.string()?;
                self.next(&database, &after, &pattern, condition, &who).map(|n| {
                    w.string(&n);
                })
            }
            _ => {
                let libject = r.string()?;
                if libject.is_empty() {
                    return Ok(abort(error::NO_SUCH_LIBJECT));
                }
                let changes = matches!(procedure, 0 | 1 | 3 | 4 | 5 | 6 | 7);
                if changes && !writer {
                    return Ok(abort(error::ACCESS_DENIED));
                }
                let _one = changes.then(|| self.store.change());
                match procedure {
                    0 => self.create(&database, &libject, &user),
                    1 => self.destroy(&database, &libject),
                    2 | 6 => {
                        let n = usize::from(r.word()?);
                        if n > MAX_PROPERTIES {
                            return Err(Malformed);
                        }
                        let atoms = (0..n).map(|_| r.word()).collect::<Result<Vec<_>, _>>()?;
                        self.read(&database, &libject, &atoms, (procedure == 6).then_some(user.as_str())).and_then(|(ps, locked)| {
                            let ps = match version {
                                Version::One => ps.into_iter().map(Property::in_version_1).collect::<Result<Vec<_>, _>>()?,
                                Version::Two => ps,
                            };
                            let ps: Vec<Property> = ps.into_iter().map(|p| p.for_clock(self.dir.shift)).collect();
                            write_list(&mut w, &ps);
                            w.bool(locked);
                            Ok(())
                        })
                    }
                    3 => self.lock(&database, &libject, &user),
                    4 => self.unlock(&database, &libject, &user),
                    _ => {
                        let ps = read_list(r)?;
                        if version == Version::One && ps.iter().any(|p| p.tag() > 5) {
                            return Err(Malformed);
                        }
                        self.write(&database, &libject, ps, &user, if procedure == 7 { After::LetGo } else { After::Keep })
                    }
                }
            }
        };
        Ok(match done {
            Ok(()) => {
                w.words(&reply);
                Outcome::Return(w.done())
            }
            Err(e) => abort(e),
        })
    }

    fn traced(&self, what: &str) {
        if self.store.tracing() {
            (self.trace)(what);
        }
    }

    /// Atom (LibServUtils entry 14): no name has atom 0.
    fn atom(&self, name: &str) -> Result<u16, u16> {
        match name.len() {
            0 => Ok(0),
            1..=MAX_PROPERTY_NAME => self.store.atom(name).map_err(|_| error::INTERNAL)?.ok_or(error::NO_SPACE),
            _ => Err(error::LONG_NAME),
        }
    }

    fn atom_name(&self, atom: u16) -> Result<String, u16> {
        match atom {
            0 => Ok(String::new()),
            a => self.store.atom_name(a).map_err(|_| error::INTERNAL)?.ok_or(error::NO_SUCH_ATOM),
        }
    }

    /// Logon: open `database` for the caller (LibCourierServImpl entry 17
    /// and LibServImpl 37, 39 and 57), checked in this order: the
    /// credentials, the database, a session to have, strong credentials
    /// where they are needed, and the groups.  The database is named alone
    /// or as a three-part name.
    fn logon(&self, database: &str, c: &Credentials) -> Outcome {
        match self.open(database, c) {
            Ok(mut w) => Outcome::Return(w.done()),
            Err(e) => abort(e),
        }
    }

    fn open(&self, database: &str, c: &Credentials) -> Result<Writer, u16> {
        let agent = authentication::check(&self.dir, c).map_err(|_| error::AUTHENTICATION)?;
        let object = database.split(':').next().unwrap_or("").trim();
        let db = self.store.database(object).ok_or(error::NO_SUCH_DATABASE)?;
        let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        let slot = sessions
            .iter()
            .position(Option::is_none)
            .or_else(|| sessions.iter().position(|o| o.as_ref().is_some_and(|o| o.used.elapsed() > IDLE)))
            .ok_or(error::UNAVAILABLE)?;
        let who = agent.name.clone().unwrap_or_default();
        let user = if who.object.is_empty() { String::new() } else { who.to_string() };
        self.traced(&format!("{}: opening for {user}", db.name));
        if db.strong && agent.conversation.is_none() {
            return Err(error::STRONG_REQUIRED);
        }
        // Anyone, the user named, or a member of the group named.
        let member = |group: &str| {
            let g = group.trim();
            let n = Name::parse(g, &self.dir.server);
            g == "*" || (!who.object.is_empty() && (n.same(&who) || self.dir.db.is_member(&n, property::MEMBERS, property::MEMBERS, &who).is_ok_and(|(m, _)| m)))
        };
        let writer = member(&db.writers);
        if !writer && !member(&db.readers) {
            return Err(error::ACCESS_DENIED);
        }
        let stamp = {
            let mut s = self.next_stamp.lock().unwrap_or_else(|p| p.into_inner());
            *s = s.wrapping_add(1).max(1);
            *s
        };
        let reply = agent.reply_verifier(&self.dir).unwrap_or_default();
        sessions[slot] = Some(Open { stamp, used: Instant::now(), database: db.name, user, agent, writer });
        let mut w = Writer::default();
        w.word(slot as u16).word(stamp).word(self.instance).words(&reply);
        Ok(w)
    }

    /// The session a handle names: its database, user, whether a writer,
    /// and the agent that opened it.
    fn session(&self, h: [u16; 3]) -> Result<(String, String, bool, Agent), u16> {
        let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        match sessions.get_mut(usize::from(h[0])) {
            Some(Some(o)) if o.stamp == h[1] && self.instance == h[2] => {
                o.used = Instant::now();
                Ok((o.database.clone(), o.user.clone(), o.writer, o.agent.clone()))
            }
            _ => Err(error::BAD_SESSION),
        }
    }

    /// Create (LibServImpl 0x376): whoever makes a libject has it checked
    /// out, to give it its properties.
    fn create(&self, database: &str, libject: &str, user: &str) -> Result<(), u16> {
        let ps = [Property::long(CHANGE_TIME, xns_now(&self.dir)), Property::string(CHECK_OUT_USER, 6, user)];
        match self.store.create_libject(database, libject, &encode(&ps), user) {
            Ok(true) => Ok(()),
            Ok(false) => Err(error::EXISTS),
            Err(_) => Err(error::UNAVAILABLE),
        }
    }

    /// Destroy (LibServImpl 0x42c): checked out or not.
    fn destroy(&self, database: &str, libject: &str) -> Result<(), u16> {
        match self.store.destroy_libject(database, libject) {
            Ok(true) => Ok(()),
            Ok(false) => Err(error::NO_SUCH_LIBJECT),
            Err(_) => Err(error::UNAVAILABLE),
        }
    }

    fn get(&self, database: &str, libject: &str) -> Result<(Vec<Property>, Option<String>), u16> {
        match self.store.properties(database, libject) {
            Ok(Some((b, by))) => Ok((decode(&b), by)),
            Ok(None) => Err(error::NO_SUCH_LIBJECT),
            Err(_) => Err(error::UNAVAILABLE),
        }
    }

    fn put(&self, database: &str, libject: &str, ps: &[Property], by: Option<&str>) -> Result<(), u16> {
        self.store.set_properties(database, libject, &encode(ps), by).map_err(|_| error::UNAVAILABLE)
    }

    /// A libject its caller has checked out (LibServImpl entry 20).
    fn own(&self, database: &str, libject: &str, user: &str) -> Result<Vec<Property>, u16> {
        match self.get(database, libject)? {
            (_, None) => Err(error::NOT_LOCKED),
            (_, Some(by)) if !by.eq_ignore_ascii_case(user) => Err(error::NOT_YOURS),
            (ps, Some(_)) => Ok(ps),
        }
    }

    /// Read (LibServImpl entry 18): the properties asked for, in that
    /// order and empty where the libject has none, or all of them if none
    /// is asked for; and whether it is checked out.  ReadAndLock then
    /// checks it out as `lock_for`, so CheckOutUser is who had it last.
    fn read(&self, database: &str, libject: &str, atoms: &[u16], lock_for: Option<&str>) -> Result<(Vec<Property>, bool), u16> {
        let (ps, by) = self.get(database, libject)?;
        let asked = if atoms.is_empty() { ps } else { atoms.iter().map(|a| ps.iter().find(|p| p.atom == *a).cloned().unwrap_or(Property { atom: *a, choice: Writer::default().word(0).done() })).collect() };
        if let Some(user) = lock_for {
            self.lock(database, libject, user)?;
        }
        Ok((asked, by.is_some() || lock_for.is_some()))
    }

    /// Check out: refused if already out; CheckOutUser becomes the
    /// session's user (LibServImpl 0x467).
    fn lock(&self, database: &str, libject: &str, user: &str) -> Result<(), u16> {
        let (mut ps, by) = self.get(database, libject)?;
        if by.is_some() {
            return Err(error::LOCKED);
        }
        set(&mut ps, Property::string(CHECK_OUT_USER, 6, user));
        self.put(database, libject, &ps, Some(user))
    }

    /// Check in: only who checked it out may (LibServImpl 0x4dd and
    /// 0x147e).
    fn unlock(&self, database: &str, libject: &str, user: &str) -> Result<(), u16> {
        let mut ps = self.own(database, libject, user)?;
        let_go(&mut ps, xns_now(&self.dir));
        self.put(database, libject, &ps, None)
    }

    /// Write: merge properties into a libject the caller has checked out
    /// (LibServImpl 0x11ba), all of them or none.
    fn write(&self, database: &str, libject: &str, new: Vec<Property>, user: &str, after: After) -> Result<(), u16> {
        let mut ps = self.own(database, libject, user)?;
        for p in new {
            merge(&mut ps, p)?;
        }
        if ps.len() > MAX_PROPERTIES {
            return Err(error::INTERNAL);
        }
        set(&mut ps, Property::long(CHANGE_TIME, xns_now(&self.dir)));
        self.put(database, libject, &ps, match after {
            After::Keep => Some(user),
            After::LetGo => None,
        })
    }

    /// The next libject after `after` matching `pattern` (`*` and `#`;
    /// empty for any); with a condition, only one checked out, and by
    /// `who` if named (LibServImpl 0x568).  Empty when there are no more.
    fn next(&self, database: &str, after: &str, pattern: &str, condition: u16, who: &str) -> Result<String, u16> {
        let pattern = if pattern.is_empty() { "*" } else { pattern };
        let who = who.trim();
        let mut keep = |name: &str, by: Option<&str>, props: &[u8]| {
            if !super::filing::attributes::matches(pattern.as_bytes(), name.as_bytes()) {
                return false;
            }
            if condition == 0 {
                return true;
            }
            if by.is_none() {
                return false;
            }
            who.is_empty() || decode(props).iter().find(|p| p.atom == CHECK_OUT_USER).and_then(Property::text).is_some_and(|u| u.eq_ignore_ascii_case(who) || u.split(':').next().is_some_and(|o| o.eq_ignore_ascii_case(who)))
        };
        match self.store.next_libject(database, after, &mut keep) {
            Ok(n) => Ok(n.unwrap_or_default()),
            Err(_) => Err(error::UNAVAILABLE),
        }
    }
}

#[cfg(test)]
mod tests;
