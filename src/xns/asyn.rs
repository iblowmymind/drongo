//! Asynchronous Messages (Courier program 34, versions 0 and 1), as
//! Services 11.2's `AsynMessagesImpl` exports it (entry 4: program 34,
//! versions [0, 1], dispatcher entry 3).  It carries one line of text,
//! with the sender's name from version 1 on; a Server Monitor sends it to
//! a workstation for Immediate Notification (`ServerMonitorNotify`
//! entry 2), and a machine that serves it shows the text in its herald.
//!
//! Only procedure 0, Message, exists (the dispatcher takes any other as
//! NoSuchProcedure).  Its argument (`AsynMessagesImpl` entry 1):
//!
//! - version 0: [text: STRING];
//! - version 1: [text: STRING, hasSender: BOOLEAN, sender: Name], the
//!   Name on the wire only when hasSender is TRUE.
//!
//! There are no results.  Drongo has no herald: it puts the text, and who
//! sent it, in the server log (Show Server Log), through the server's
//! [`Events`](super::Events).

use super::courier::{Malformed, Outcome, Reader, Reject};
use super::idp::Addr;
use crate::chs::Name;

pub const PROGRAM: u32 = 34;
pub const VERSIONS: (u16, u16) = (0, 1);
/// The one procedure, Message.
pub const MESSAGE: u16 = 0;

/// A Message call's argument: the text, and the sender when the call names one.
pub fn read(version: u16, args: &[u8]) -> Result<(String, Option<Name>), Malformed> {
    let mut r = Reader::new(args);
    let text = r.string()?;
    let sender = if version >= 1 && r.bool()? { Some(Name::read(&mut r)?) } else { None };
    Ok((text, sender))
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
        Ok((text, sender)) => {
            if let Some(e) = events {
                e.message(from, &text, sender.as_ref());
            }
            Outcome::Return(Vec::new())
        }
        Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
    }
}

/// The server log's line for a message: the text, then who sent it and from where.
pub fn log_line(from: Option<Addr>, text: &str, sender: Option<&Name>) -> String {
    let who = sender.map_or_else(String::new, |n| format!(" from {n}"));
    let at = from.map_or_else(String::new, |a| format!(" (net {}, processor {})", u32::from_be_bytes(a.net), crate::exec::format::processor(a.host)));
    format!("Message{who}{at}: {text}")
}

#[cfg(test)]
mod tests;
