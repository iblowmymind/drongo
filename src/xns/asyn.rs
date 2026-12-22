//! Asynchronous Messages (Courier program 34, versions 0 and 1), as
//! Services 11.2's `AsynMessagesImpl` exports it (entry 4: program 34,
//! versions [0, 1], dispatcher entry 3).  It carries one line of text,
//! with the name of the user it is for from version 1 on; a Server Monitor sends it to
//! a workstation for Immediate Notification (`ServerMonitorNotify`
//! entry 2), and a machine that serves it shows the text in its herald.
//!
//! Only procedure 0, Message, exists (the dispatcher takes any other as
//! NoSuchProcedure).  Its argument (`AsynMessagesImpl` entry 1):
//!
//! - version 0: [text: STRING];
//! - version 1: [text: STRING, hasUser: BOOLEAN, user: Name], the
//!   Name on the wire only when hasUser is TRUE.
//!
//! There are no results.  Drongo has no herald: it puts the text, and
//! the user it is for, in the server log (Show Server Log), through the server's
//! [`Events`](super::Events).

use super::client::{self, Endpoint};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;
use crate::chs::Name;

pub const PROGRAM: u32 = 34;
pub const VERSIONS: (u16, u16) = (0, 1);
/// The one procedure, Message.
pub const MESSAGE: u16 = 0;

/// A Message call's argument: the text, and the user it is for when the call names one.
pub fn read(version: u16, args: &[u8]) -> Result<(String, Option<Name>), Malformed> {
    let mut r = Reader::new(args);
    let text = r.string()?;
    let user = if version >= 1 && r.bool()? { Some(Name::read(&mut r)?) } else { None };
    Ok((text, user))
}

/// Send `text` for `user` to the workstation at `to`, once
/// (`AsynMessagesImpl` entry 9).
pub fn send(ep: &std::sync::Arc<Endpoint>, to: Addr, text: &str, user: &Name) -> Result<(), client::Error> {
    let mut args = Writer::default();
    args.string(text).bool(true);
    user.write(&mut args);
    let mut c = client::Courier::open(ep, to)?;
    let reply = c.call(PROGRAM, VERSIONS.1, MESSAGE, &args.done(), None);
    c.close();
    match reply? {
        client::Reply::Return { .. } => Ok(()),
        client::Reply::Abort { .. } | client::Reply::Reject { .. } => Err(client::Error::Protocol("the message was refused")),
    }
}

/// Answer a call from `from`: the text goes to `events`, when there are any.
pub fn call(events: Option<&dyn super::Events>, from: Option<Addr>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
    }
    if procedure != MESSAGE {
        return Outcome::Reject(Reject::NoSuchProcedure);
    }
    match read(version, args) {
        Ok((text, user)) => {
            if let Some(e) = events {
                e.message(from, &text, user.as_ref());
            }
            Outcome::Return(Vec::new())
        }
        Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
    }
}

/// The server log's line for a message: the text, after whom it is for and where it is from.
pub fn log_line(from: Option<Addr>, text: &str, user: Option<&Name>) -> String {
    let who = user.map_or_else(String::new, |n| format!(" for {n}"));
    let at = from.map_or_else(String::new, |a| format!(" from net {}, processor {}", u32::from_be_bytes(a.net), crate::exec::format::processor(a.host)));
    format!("Message{who}{at}: {text}")
}

#[cfg(test)]
mod tests;
