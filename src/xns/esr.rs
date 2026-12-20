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
//!   well-known Courier socket, the findings' Q2).
//! - 1 Unregister [auth, entity, recipient] -> []: the caller must
//!   authenticate, and must either be at the recipient's network and host
//!   or pass the membership check (else error 3 [1]).
//! - 2 ListEntities [auth] -> [verifier, SEQUENCE OF CARDINAL].
//! - 3 ListEventTypes [auth, entity] -> [verifier, SEQUENCE OF [name:
//!   STRING, entity, code]]: Drongo reports no events yet, so an entity
//!   with a slot lists none.
//! - 4 ListRecipients [auth, entity] -> [verifier, SEQUENCE OF recipient].
//!
//! The lists take anyone, null credentials included (`ESRRegisterServer`
//! entry 4), and return an empty verifier for simple credentials.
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
use crate::esr::{Failed, Problem, Recipient, Store};

pub const REGISTRATION: u32 = 139;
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
    let Some(who) = agent.ok().and_then(|a| a.name) else { return Ok(access(Access::CredentialsInvalid)) };
    let Some(from) = from else { return Ok(error(ESR_ERROR, Problem::InvalidAddress as u16)) };
    let privileged = dir.db.administers(&who, &dir.server.organization, &dir.server.domain);
    let here = |a: &Addr| a.net == from.net && a.host == from.host;
    let done = if procedure == REGISTER {
        recipient.privileged = u16::from(privileged);
        recipient.address = Addr { socket: super::COURIER_SOCKET, ..from };
        store.register(entity, &recipient).map(|_| ())
    } else {
        match store.find(entity, &recipient.address) {
            Ok(stored) if here(&stored.address) || privileged => store.unregister(entity, &stored.address),
            Ok(_) => return Ok(access(Access::AccessRightsInsufficient)),
            Err(f) => Err(f),
        }
    };
    Ok(match done {
        Ok(()) => Outcome::Return(Vec::new()),
        Err(f) => failed(f),
    })
}

#[cfg(test)]
mod tests;
