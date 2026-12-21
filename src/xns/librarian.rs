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
//! | 3 | Unlock (check in) | session, libject | verifier |
//! | 4 | Lock (check out) | session, libject | verifier |
//! | 5 | Write | session, libject, properties | verifier |
//! | 6 | ReadAndLock | session, libject, atoms | properties, locked, verifier |
//! | 7 | WriteAndUnlock | session, libject, properties | verifier |
//! | 8 | Logon | database, credentials, verifier | session |
//! | 9 | Logoff | session | — |
//! | 10 | Atom | session, STRING | CARDINAL, verifier |
//! | 11 | AtomName | session, CARDINAL | STRING, verifier |
//! | 12 | Next | session, after, pattern, condition, user | libject, verifier |
//!
//! The names are Drongo's (the code has no symbols); what each does is
//! what its LibServImpl worker does.  Errors are one Courier error each,
//! numbered as LibPropList's ERROR codes, with no arguments.

use super::authentication::{self, Agent, Credentials};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::Directory;
use crate::chs::{property, Name};
use crate::librarian::{Store, CHANGE_TIME, CHECK_OUT_USER};
use std::sync::{Arc, Mutex};

pub use crate::librarian::{PROGRAM, VERSIONS};

/// LibCourierServImpl's session table: 40 entries.
pub const MAX_SESSIONS: usize = 40;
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
    /// The session table or the libject table is full ("Out of virtual
    /// memory").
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
    /// A property list or value too big.
    pub const TOO_BIG: u16 = 18;
    pub const BAD_PROPERTY: u16 = 19;
    /// Anything else ("Unknown librarian error.").
    pub const INTERNAL: u16 = 21;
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
/// end (LibServImpl's merge, 0x1355).
fn merge(list: &mut Vec<Property>, new: Property) -> Result<(), u16> {
    match list.iter().position(|p| p.atom == new.atom) {
        Some(i) => list[i] = new,
        None if list.len() >= MAX_PROPERTIES => return Err(error::TOO_BIG),
        None => list.push(new),
    }
    Ok(())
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

/// An open session.
struct Open {
    stamp: u16,
    database: String,
    user: String,
    agent: Agent,
    /// In the writers group (else only a reader).
    writer: bool,
}

pub struct Service {
    store: Arc<Store>,
    dir: Arc<Directory>,
    sessions: Mutex<Vec<Option<Open>>>,
    /// This run of the server: a session from an earlier run is refused.
    instance: u16,
    next_stamp: Mutex<u16>,
}

fn abort(code: u16) -> Outcome {
    Outcome::Abort { error: code, args: Vec::new() }
}

/// The XNS time now (seconds since 1901), for ChangeTime.
fn xns_now(dir: &Directory) -> u32 {
    (crate::store::now_unix() + dir.clock_offset + super::filing::tree::XEROX_EPOCH) as u32
}

impl Service {
    pub fn new(store: Arc<Store>, dir: Arc<Directory>) -> Service {
        let t = crate::store::now_unix() as u16;
        Service { store, dir, sessions: Mutex::new((0..MAX_SESSIONS).map(|_| None).collect()), instance: t | 1, next_stamp: Mutex::new(t.rotate_left(7) | 1) }
    }

    pub fn call(&self, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if !VERSIONS.contains(&version) {
            return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS[0], high: VERSIONS[1] });
        }
        let mut r = Reader::new(args);
        match self.dispatch(procedure, &mut r) {
            Ok(o) => o,
            Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
        }
    }

    fn dispatch(&self, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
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
                Ok(_) => {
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
                match self.store.atom(name.trim()) {
                    Ok(Some(a)) if !name.trim().is_empty() => {
                        w.word(a);
                        Ok(())
                    }
                    Ok(_) => Err(error::NO_SPACE),
                    Err(_) => Err(error::INTERNAL),
                }
            }
            11 => {
                let atom = r.word()?;
                let name = self.store.atom_name(atom).ok().flatten().unwrap_or_default();
                w.string(&name);
                Ok(())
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
                if libject.is_empty() || libject.len() > 200 {
                    return Ok(abort(error::NO_SUCH_LIBJECT));
                }
                let changes = matches!(procedure, 0 | 1 | 3 | 4 | 5 | 7);
                if changes && !writer {
                    return Ok(abort(error::ACCESS_DENIED));
                }
                match procedure {
                    0 => self.create(&database, &libject),
                    1 => self.destroy(&database, &libject),
                    2 | 6 => {
                        let n = usize::from(r.word()?);
                        if n > MAX_PROPERTIES {
                            return Err(Malformed);
                        }
                        let atoms = (0..n).map(|_| r.word()).collect::<Result<Vec<_>, _>>()?;
                        if procedure == 6 && !writer {
                            return Ok(abort(error::ACCESS_DENIED));
                        }
                        self.read(&database, &libject, &atoms, (procedure == 6).then_some(user.as_str())).map(|(ps, locked)| {
                            write_list(&mut w, &ps);
                            w.bool(locked);
                        })
                    }
                    3 => self.unlock(&database, &libject, &user),
                    4 => self.lock(&database, &libject, &user),
                    _ => {
                        let ps = read_list(r)?;
                        self.write(&database, &libject, ps).and_then(|()| if procedure == 7 { self.unlock(&database, &libject, &user) } else { Ok(()) })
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

    /// Logon: open `database` for the caller (LibCourierServImpl entry 17
    /// and LibServImpl 37/39).  The database is named alone or as a
    /// three-part name.
    fn logon(&self, database: &str, c: &Credentials) -> Outcome {
        let object = database.split(':').next().unwrap_or("").trim();
        let Some(db) = self.store.database(object) else { return abort(error::NO_SUCH_DATABASE) };
        let agent = match authentication::check(&self.dir, c) {
            Ok(a) => a,
            Err(_) => return abort(error::AUTHENTICATION),
        };
        if db.strong && agent.conversation.is_none() {
            return abort(error::STRONG_REQUIRED);
        }
        let who = agent.name.clone().unwrap_or_default();
        let member = |group: &str| {
            let g = group.trim();
            g == "*" || (!who.object.is_empty() && self.dir.db.is_member(&Name::parse(g, &self.dir.server), property::MEMBERS, property::MEMBERS, &who).is_ok_and(|(m, _)| m))
        };
        let writer = member(&db.writers);
        if !writer && !member(&db.readers) {
            return abort(error::ACCESS_DENIED);
        }
        let mut sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        let Some(slot) = sessions.iter().position(Option::is_none) else { return abort(error::NO_SPACE) };
        let stamp = {
            let mut s = self.next_stamp.lock().unwrap_or_else(|p| p.into_inner());
            *s = s.wrapping_add(1).max(1);
            *s
        };
        let reply = agent.reply_verifier(&self.dir).unwrap_or_default();
        let user = if who.object.is_empty() { String::new() } else { who.to_string() };
        sessions[slot] = Some(Open { stamp, database: db.name, user, agent, writer });
        Outcome::Return(Writer::default().word(slot as u16).word(stamp).word(self.instance).words(&reply).done())
    }

    /// The session a handle names: its database, user, whether a writer,
    /// and the agent that opened it.
    fn session(&self, h: [u16; 3]) -> Result<(String, String, bool, Agent), u16> {
        let sessions = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        match sessions.get(usize::from(h[0])) {
            Some(Some(o)) if o.stamp == h[1] && self.instance == h[2] => Ok((o.database.clone(), o.user.clone(), o.writer, o.agent.clone())),
            _ => Err(error::BAD_SESSION),
        }
    }

    fn create(&self, database: &str, libject: &str) -> Result<(), u16> {
        let ps = [Property::long(CHANGE_TIME, xns_now(&self.dir)), Property::string(CHECK_OUT_USER, 6, "")];
        match self.store.create_libject(database, libject, &encode(&ps)) {
            Ok(true) => Ok(()),
            Ok(false) => Err(error::EXISTS),
            Err(_) => Err(error::INTERNAL),
        }
    }

    fn destroy(&self, database: &str, libject: &str) -> Result<(), u16> {
        match self.store.destroy_libject(database, libject) {
            Ok(true) => Ok(()),
            Ok(false) => Err(error::NO_SUCH_LIBJECT),
            Err(_) => Err(error::INTERNAL),
        }
    }

    fn get(&self, database: &str, libject: &str) -> Result<(Vec<Property>, Option<String>), u16> {
        match self.store.properties(database, libject) {
            Ok(Some((b, by))) => Ok((decode(&b), by)),
            Ok(None) => Err(error::NO_SUCH_LIBJECT),
            Err(_) => Err(error::INTERNAL),
        }
    }

    fn put(&self, database: &str, libject: &str, ps: &[Property], by: Option<&str>) -> Result<(), u16> {
        self.store.set_properties(database, libject, &encode(ps), by).map_err(|_| error::INTERNAL)
    }

    /// Read (and, for ReadAndLock, check out as `lock_for`): the
    /// properties asked for (all of them for none) and whether the
    /// libject is checked out.
    fn read(&self, database: &str, libject: &str, atoms: &[u16], lock_for: Option<&str>) -> Result<(Vec<Property>, bool), u16> {
        if let Some(user) = lock_for {
            self.lock(database, libject, user)?;
        }
        let (ps, by) = self.get(database, libject)?;
        let ps = if atoms.is_empty() { ps } else { ps.into_iter().filter(|p| atoms.contains(&p.atom)).collect() };
        Ok((ps, by.is_some()))
    }

    /// Check out: refused if already out; CheckOutUser becomes the
    /// session's user (LibServImpl 0x467).
    fn lock(&self, database: &str, libject: &str, user: &str) -> Result<(), u16> {
        let (mut ps, by) = self.get(database, libject)?;
        if by.is_some() {
            return Err(error::LOCKED);
        }
        merge(&mut ps, Property::string(CHECK_OUT_USER, 6, user))?;
        self.put(database, libject, &ps, Some(user))
    }

    /// Check in: only who checked it out may (LibServImpl 0x4dd and
    /// 0x147e); CheckOutUser stays, naming who had it last, and
    /// ChangeTime becomes now.
    fn unlock(&self, database: &str, libject: &str, user: &str) -> Result<(), u16> {
        let (mut ps, by) = self.get(database, libject)?;
        let Some(by) = by else { return Err(error::NOT_LOCKED) };
        if !by.eq_ignore_ascii_case(user) {
            return Err(error::NOT_YOURS);
        }
        merge(&mut ps, Property::long(CHANGE_TIME, xns_now(&self.dir)))?;
        self.put(database, libject, &ps, None)
    }

    /// Write: merge properties into a checked-out libject (LibServImpl
    /// 0x11ba).
    fn write(&self, database: &str, libject: &str, new: Vec<Property>) -> Result<(), u16> {
        let (mut ps, by) = self.get(database, libject)?;
        let Some(by) = by else { return Err(error::NOT_LOCKED) };
        for p in new {
            merge(&mut ps, p)?;
        }
        if encode(&ps).len() > 64 * 1024 {
            return Err(error::TOO_BIG);
        }
        self.put(database, libject, &ps, Some(&by))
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
            Err(_) => Err(error::INTERNAL),
        }
    }
}

#[cfg(test)]
mod tests;
