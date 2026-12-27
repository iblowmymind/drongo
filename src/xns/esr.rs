//! Event Site Registration (Courier program 139, version 0), as Services
//! 11.2's `ESRRegisterServer` exports it (entry 11: program 139, versions
//! [0, 0], dispatcher entry 5).  A Server Monitor registers its server
//! here as an *event recipient* for a client entity, and this server's
//! event reports for that entity then go to it on program 140; see
//! docs/COVERAGE.md and the store, `crate::esr`.
//!
//! The procedures (dispatch table in `ESRRegisterServer`'s main body;
//! 5-9 and above are NoSuchProcedure):
//!
//! - 0 Register [auth, entity, recipient] -> []: the caller must
//!   authenticate.  The recipient's `privileged` word becomes 1 when the
//!   caller passes the membership check (Drongo: administers this
//!   server's domain), else 0, whatever the caller sent; its address
//!   becomes the caller's network and host, socket 5 (`ESRRegisterServer`
//!   overwrites it with the connection's address; Drongo takes the
//!   well-known Courier socket).
//! - 1 Unregister [auth, entity, recipient] -> []: a caller at the
//!   recipient's network and host needs no credentials (entry 7); any
//!   other must authenticate and pass the membership check (else error 3
//!   `[1]`), before anything is said of the recipient.
//! - 2 ListEntities `[auth]` -> [verifier, SEQUENCE OF CARDINAL].
//! - 3 ListEventTypes [auth, entity] -> [verifier, SEQUENCE OF [name:
//!   STRING, entity, code]]: Drongo reports no events yet, so an entity
//!   with a slot lists none.
//! - 4 ListRecipients [auth, entity] -> [verifier, SEQUENCE OF recipient].
//!
//! The lists take anyone, null credentials included (`ESRRegisterServer`
//! entry 4), and return an empty verifier for simple credentials.
//!
//! Event Site Notification (program 140, version 0; `ESRTransmitServer`
//! entry 8) is how event reports arrive: procedure 0, Notify [source:
//! Name, time: LONG CARDINAL, entity, code, data: SEQUENCE OF
//! UNSPECIFIED] -> [], the data being the event's own record serialized
//! with the description registered for (entity, code).  The one event a
//! Server Monitor takes is entity 2 code 101, "IRS Phoneline change"
//! (`ServerMonitorNotify` entry 10); Drongo turns it into the Server
//! Monitor's notice lines ([`IrsChange`]) and hands them to the server's
//! [`Events`](super::Events).  Anything else, or a report nobody here
//! takes, is error 0 with its [`NotifyProblem`], as is a record that does
//! not decode.
//!
//! Errors, each with one CARDINAL: 1 [ESR's problem, `crate::esr::Problem`],
//! 2 [an Authentication call problem; not raised here, as Drongo checks
//! credentials itself], 3 [0 credentialsInvalid, 1 accessRightsInsufficient,
//! 2 accessRightsIndeterminate].

use super::authentication::Credentials;
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;
use super::Directory;
use crate::chs::Name;
use crate::time::Shift;
use crate::esr::{Failed, Problem, Recipient, Store};

pub const REGISTRATION: u32 = 139;
pub const NOTIFICATION: u32 = 140;
/// Program 140's one procedure.
pub const NOTIFY: u16 = 0;
/// Program 140's error, with its problem.
pub const NOTIFY_ERROR: u16 = 0;

/// Program 140's problems (`ESRTransmitServer`'s table and entry 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyProblem {
    InvalidClientEntityId = 0,
    InvalidEventTypeId = 1,
    NoSuchEventType = 2,
    /// No program here takes that entity's events.
    NoSuchClientEntity = 3,
    /// The event's record does not decode.
    Unreadable = 4,
}

/// The IRS phone-line event's code (entity 2).
pub const IRS_PHONELINE_CHANGE: u16 = 101;
pub const VERSION: u16 = 0;

pub const REGISTER: u16 = 0;
pub const UNREGISTER: u16 = 1;
pub const ENTITIES: u16 = 2;
pub const EVENT_TYPES: u16 = 3;
pub const RECIPIENTS: u16 = 4;

/// The errors' numbers.
pub const ESR_ERROR: u16 = 1;
pub const AUTH_CALL_ERROR: u16 = 2;
pub const ACCESS_ERROR: u16 = 3;

/// Error 3's problems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    CredentialsInvalid = 0,
    AccessRightsInsufficient = 1,
    AccessRightsIndeterminate = 2,
}

/// The entity the Server Monitor registers for: the IRS phone-line events
/// (`ServerMonitorNotify` entry 10 and `ServerMonitorImpl` entry 32).
pub const SERVER_MONITOR_ENTITY: u16 = 2;

fn error(number: u16, problem: u16) -> Outcome {
    Outcome::Abort { error: number, args: Writer::default().word(problem).done() }
}

fn access(a: Access) -> Outcome {
    error(ACCESS_ERROR, a as u16)
}

fn failed(f: Failed) -> Outcome {
    match f {
        Failed::Problem(p) => error(ESR_ERROR, p as u16),
        // The store could not be read or written: nothing here says who
        // may do what, the nearest of ESR's answers.
        Failed::Store(_) => access(Access::AccessRightsIndeterminate),
    }
}

/// An NSAddress: network (2 words), host (3), socket.
pub fn read_address(r: &mut Reader) -> Result<Addr, Malformed> {
    let net = r.long()?.to_be_bytes();
    let mut host = [0u8; 6];
    for c in host.chunks_mut(2) {
        c.copy_from_slice(&r.word()?.to_be_bytes());
    }
    Ok(Addr { net, host, socket: r.word()? })
}

/// A recipient: [name, privileged, serverName, address].
pub fn read_recipient(r: &mut Reader) -> Result<Recipient, Malformed> {
    Ok(Recipient { name: Name::read(r)?, privileged: r.word()?, server_name: Name::read(r)?, address: read_address(r)? })
}

pub fn write_recipient(w: &mut Writer, r: &Recipient) {
    r.name.write(w);
    w.word(r.privileged);
    r.server_name.write(w);
    w.bytes(&r.address.bytes());
}

/// Answer a program 139 call from `from` (the caller's address; None when
/// it is not known, which Register and Unregister refuse as an invalid
/// address).
pub fn call(dir: &Directory, store: &Store, from: Option<Addr>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    if procedure > RECIPIENTS {
        return Outcome::Reject(Reject::NoSuchProcedure);
    }
    serve(dir, store, from, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

fn serve(dir: &Directory, store: &Store, from: Option<Addr>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    let credentials = Credentials::read(r)?;
    let agent = super::authentication::check(dir, &credentials);
    if procedure >= ENTITIES {
        let entity = if procedure == ENTITIES { None } else { Some(r.word()?) };
        let Ok(agent) = agent else { return Ok(access(Access::CredentialsInvalid)) };
        let verifier = agent.reply_verifier(dir).unwrap_or_default();
        let mut w = Writer::default();
        w.words(&verifier);
        match (procedure, entity) {
            (ENTITIES, _) => match store.entities() {
                Ok(e) => {
                    w.words(&e);
                }
                Err(f) => return Ok(failed(f)),
            },
            (EVENT_TYPES, Some(e)) => match store.recipients(e) {
                // Drongo reports no event types yet.
                Ok(_) => {
                    w.word(0);
                }
                Err(f) => return Ok(failed(f)),
            },
            (_, Some(e)) => match store.recipients(e) {
                Ok(all) => {
                    w.word(all.len() as u16);
                    for x in &all {
                        write_recipient(&mut w, x);
                    }
                }
                Err(f) => return Ok(failed(f)),
            },
            (_, None) => return Err(Malformed),
        }
        return Ok(Outcome::Return(w.done()));
    }
    let entity = r.word()?;
    let mut recipient = read_recipient(r)?;
    let own = from.is_some_and(|f| f.net == recipient.address.net && f.host == recipient.address.host);
    let done = if procedure == UNREGISTER && own {
        store.unregister(entity, &recipient.address)
    } else {
        let Some(who) = agent.ok().and_then(|a| a.name) else { return Ok(access(Access::CredentialsInvalid)) };
        let privileged = dir.db.administers(&who, &dir.server.organization, &dir.server.domain);
        if procedure == REGISTER {
            let Some(from) = from else { return Ok(error(ESR_ERROR, Problem::InvalidAddress as u16)) };
            recipient.privileged = u16::from(privileged);
            recipient.address = Addr { socket: super::COURIER_SOCKET, ..from };
            store.register(entity, &recipient).map(|_| ())
        } else if privileged {
            store.unregister(entity, &recipient.address)
        } else {
            return Ok(access(Access::AccessRightsInsufficient));
        }
    };
    Ok(match done {
        Ok(()) => Outcome::Return(Vec::new()),
        Err(f) => failed(f),
    })
}

/// An event report, as Notify carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The reporting server.
    pub source: Name,
    /// When it was sent, Xerox time.
    pub time: u32,
    pub entity: u16,
    pub code: u16,
    /// The event's own record.
    pub data: Vec<u16>,
}

impl Report {
    pub fn read(r: &mut Reader) -> Result<Report, Malformed> {
        Ok(Report { source: Name::read(r)?, time: r.long()?, entity: r.word()?, code: r.word()?, data: r.words()? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.source.write(w);
        w.long(self.time).word(self.entity).word(self.code).words(&self.data);
    }
}

/// An IRS phone-line change (entity 2, code 101), as `SMEventsIRSImpl`
/// entry 2 describes its 19 words.  The wire order is read; what each
/// field means is inferred from what the Server Monitor's handler
/// (`ServerMonitorNotify` entry 3) does with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IrsChange {
    /// Word 0: not read by the handler.
    pub first: u16,
    /// Words 1-2: a LONG CARDINAL the handler formats, taken as a time.
    pub time: u32,
    /// Word 3: the circuit's state, 0 up, 1 down, anything else undefined.
    pub state: u16,
    /// Words 4-5: a Name, taken as the server whose circuit it is.
    pub name: Name,
    /// Words 6-9: a STRING, taken as the circuit's name.
    pub circuit: String,
    /// Words 10-14 and the STRING at 15-18: not read by the handler.
    pub rest: [u16; 5],
    pub other: String,
}

impl IrsChange {
    pub fn read(data: &[u16]) -> Result<IrsChange, Malformed> {
        let bytes: Vec<u8> = data.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut r = Reader::new(&bytes);
        let first = r.word()?;
        let time = r.long()?;
        let state = r.word()?;
        let name = Name::read(&mut r)?;
        let circuit = r.string()?;
        let mut rest = [0u16; 5];
        for w in &mut rest {
            *w = r.word()?;
        }
        Ok(IrsChange { first, time, state, name, circuit, rest, other: r.string()? })
    }

    pub fn write(&self) -> Vec<u16> {
        let mut w = Writer::default();
        w.word(self.first).long(self.time).word(self.state);
        self.name.write(&mut w);
        w.string(&self.circuit);
        for x in self.rest {
            w.word(x);
        }
        w.string(&self.other);
        w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
    }

    /// The handler's two lines (`SMServiceConfig`'s texts): `<1> <2>: IRS
    /// circuit "<3>"--<4>.`, its state UP, DOWN or UNDEFINED, and
    /// `<1>: IRS circuit is UP.` or `... is DOWN.` (any state but 0).
    pub fn lines(&self) -> (String, String) {
        let state = match self.state {
            0 => "UP",
            1 => "DOWN",
            _ => "UNDEFINED",
        };
        let when = crate::exec::format::local_date(super::netmgt::unix_time(self.time));
        let long = format!("{} {when}: IRS circuit \"{}\"--{state}.", self.name, self.circuit);
        let short = format!("{}: IRS circuit is {}.", self.name, if self.state == 0 { "UP" } else { "DOWN" });
        (long, short)
    }
}

/// Answer a program 140 call from `from`, whose clock is `clock` from this
/// server's: an IRS change goes to `events`.
pub fn notify(events: Option<&dyn super::Events>, from: Option<Addr>, clock: Shift, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    if procedure != NOTIFY {
        return Outcome::Reject(Reject::NoSuchProcedure);
    }
    let Ok(report) = Report::read(&mut Reader::new(args)) else { return Outcome::Reject(Reject::InvalidArguments) };
    let refuse = |p: NotifyProblem| error(NOTIFY_ERROR, p as u16);
    match (report.entity, report.code) {
        (e, _) if !crate::esr::valid_entity(e) => return refuse(NotifyProblem::InvalidClientEntityId),
        (e, _) if e != SERVER_MONITOR_ENTITY => return refuse(NotifyProblem::NoSuchClientEntity),
        (_, 0) => return refuse(NotifyProblem::InvalidEventTypeId),
        (_, IRS_PHONELINE_CHANGE) => {}
        _ => return refuse(NotifyProblem::NoSuchEventType),
    }
    let Ok(mut change) = IrsChange::read(&report.data) else { return refuse(NotifyProblem::Unreadable) };
    change.time = clock.back(change.time);
    let (long, short) = change.lines();
    match events {
        Some(e) if e.event_notice(from, &long, &short) => Outcome::Return(Vec::new()),
        _ => refuse(NotifyProblem::NoSuchClientEntity),
    }
}

/// Why a call to another server's Event Site Registration failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It has no Event Site Registration (the call was rejected
    /// NoSuchProgram).
    NoProgram,
    /// Another reject, by its reason.
    Rejected(u16),
    /// A remote error: its number and problem.
    Error { error: u16, problem: u16 },
    /// The call itself failed.
    Call(super::client::Error),
    /// The answer did not read as the procedure's results.
    Garbled,
}

/// Call program 139 at `to` (its Courier socket): the results.
fn call_remote(ep: &std::sync::Arc<super::client::Endpoint>, to: Addr, procedure: u16, args: &[u8]) -> Result<Vec<u8>, Failure> {
    let mut c = super::client::Courier::open(ep, to).map_err(Failure::Call)?;
    let reply = c.call(REGISTRATION, VERSION, procedure, args, None);
    c.close();
    match reply.map_err(Failure::Call)? {
        super::client::Reply::Return { results, .. } => Ok(results),
        super::client::Reply::Reject { reason: 0, .. } => Err(Failure::NoProgram),
        super::client::Reply::Reject { reason, .. } => Err(Failure::Rejected(reason)),
        super::client::Reply::Abort { error, args } => Err(Failure::Error { error, problem: Reader::new(&args).word().unwrap_or(0) }),
    }
}

fn recipient_args(auth: &[u8], entity: u16, r: &Recipient) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(auth).word(entity);
    write_recipient(&mut w, r);
    w.done()
}

/// Register `r` as an event recipient of `entity` with the server at
/// `to`, as a Server Monitor does (`ESRRegisterClient` entry 6); `auth`
/// is the credentials and verifier as the call carries them.
pub fn register(ep: &std::sync::Arc<super::client::Endpoint>, to: Addr, auth: &[u8], entity: u16, r: &Recipient) -> Result<(), Failure> {
    call_remote(ep, to, REGISTER, &recipient_args(auth, entity, r)).map(|_| ())
}

/// Unregister `r` (known there by its network and host).
pub fn unregister(ep: &std::sync::Arc<super::client::Endpoint>, to: Addr, auth: &[u8], entity: u16, r: &Recipient) -> Result<(), Failure> {
    call_remote(ep, to, UNREGISTER, &recipient_args(auth, entity, r)).map(|_| ())
}

/// The event recipients of `entity` at the server at `to`.
pub fn recipients(ep: &std::sync::Arc<super::client::Endpoint>, to: Addr, auth: &[u8], entity: u16) -> Result<Vec<Recipient>, Failure> {
    let results = call_remote(ep, to, RECIPIENTS, &Writer::default().bytes(auth).word(entity).done())?;
    let mut r = Reader::new(&results);
    let read = |r: &mut Reader| -> Result<Vec<Recipient>, Malformed> {
        r.words()?;
        let n = r.word()?;
        (0..n).map(|_| read_recipient(r)).collect()
    };
    read(&mut r).map_err(|_| Failure::Garbled)
}

#[cfg(test)]
mod tests;
