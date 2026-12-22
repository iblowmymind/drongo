//! Mailboxes that move between Mail Services, as SDS 14's
//! `MailboxMgrImpl`: once a day (and when another Mail Service says that a
//! user's mailbox moved) the mailboxes here are checked against the
//! Clearinghouse, and the messages in one whose user is now served
//! elsewhere follow the user there; `crate::mail::registration` has the
//! parts that need no network.

use super::super::client::{Courier, Reply};
use super::super::courier::{Malformed, Reader, Writer};
use super::forward::{peer, Peer};
use super::interserver::{CREATED, PROGRAM};
use super::routing::{Look, Router};
use super::Service;
use crate::chs::Name;
use crate::mail::policy::Op;
use crate::mail::registration::{self, Left};
use crate::server::Server;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const REMOTE_CREATE_MAILBOX: u16 = 3;
const DAY: i64 = 24 * 3600;
/// The hour of the daily check (`AntiEntropyProcess`), local time.
const CHECK_HOUR: i64 = 23;

/// What a check did to a mailbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Stays,
    /// Its user is served by this Mail Service: the messages were sent on.
    Remailed(Name),
    /// Nobody's any more, and empty.
    Removed,
}

impl Router<'_> {
    /// Check one mailbox (`ValidateMailbox`).  One whose user the
    /// Clearinghouse gives no mailbox is kept while it holds messages;
    /// one that is open, or whose user can't be asked about now, waits
    /// for the next check.
    pub fn check_mailbox(&self, mailbox: &str) -> Result<Checked, crate::prefix::Error> {
        let name = Name::parse(mailbox, self.here);
        if self.store.sessions.holder(mailbox).is_some() {
            return Ok(Checked::Stays);
        }
        let servers = match self.look(&name) {
            Look::Found(e) => e.servers.unwrap_or_default(),
            Look::NoSuchName => Vec::new(),
            Look::Unknown => return Ok(Checked::Stays),
        };
        if servers.iter().any(|s| registration::same_server(self.db, s, self.here)) {
            return Ok(Checked::Stays);
        }
        if let Some(server) = servers.first() {
            let server = self.db.complete(server);
            registration::empty(self.store, self.here, &name, &Left::Forwarded(server.clone()))?;
            return Ok(Checked::Remailed(server));
        }
        if !self.store.deliveries(mailbox)?.is_empty() {
            return Ok(Checked::Stays);
        }
        registration::empty(self.store, self.here, &name, &Left::Lost)?;
        Ok(Checked::Removed)
    }
}

impl Service {
    /// Another Mail Service gave a user a mailbox that may have been here
    /// (`HandleUpdate`).  If this Clearinghouse does not know it yet, the
    /// daily check finds it.
    pub(super) fn mailbox_moved(&self, content: &[u8]) -> Result<(), Malformed> {
        let Some(user) = registration::read_update(content)? else { return Ok(()) };
        let mailbox = self.dir.db.complete(&user).to_string();
        if self.store.has_mailbox(&mailbox) {
            let _ = self.router().check_mailbox(&mailbox);
        }
        Ok(())
    }
}

/// When the check after one at `now` is due, `offset` being local time's
/// from UTC.
fn next_check(now: i64, offset: i64) -> i64 {
    let local = now + offset;
    let at = local - local.rem_euclid(DAY) + CHECK_HOUR * 3600;
    (if at <= local { at + DAY } else { at }) - offset
}

/// Check every mailbox if it is time to: soon after the server starts, and
/// then each day at 11 PM.
pub fn check_due(server: &Arc<Server>, now: i64) {
    if now < server.mail.check_due.load(Ordering::Acquire) {
        return;
    }
    let Ok(running) = server.mail.policy.begin(Op::AntiEntropy) else { return };
    server.mail.check_due.store(next_check(now, crate::time::host_utc_offset()), Ordering::Release);
    let s = server.clone();
    std::thread::spawn(move || {
        let _running = running;
        check_all(&s);
    });
}

fn check_all(server: &Server) {
    let here = Name::parse(&server.name(), &Name::default());
    // Other Mail Services send this one mail about mailboxes, which SDS's
    // look up as any other recipient's.
    if server.chs.lookup(&here).is_ok() && registration::servers_of(&server.chs, &here).is_empty() {
        let _ = registration::record(&server.chs, &here, std::slice::from_ref(&here));
    }
    let router = Router { store: &server.mail, db: &server.chs, here: &here, network: Some(&server.client) };
    for m in server.mail.mailboxes().unwrap_or_default() {
        match router.check_mailbox(&m) {
            Ok(Checked::Stays) => {}
            Ok(Checked::Remailed(to)) => server.log("Mail Service", &format!("Remailed mailbox {m} to {to}.")),
            Ok(Checked::Removed) => server.log("Mail Service", &format!("Removed mailbox {m}: it was empty and is not in the Clearinghouse.")),
            Err(e) => server.log_failure("Mail Service", &format!("Mailbox {m} could not be checked: {e}.")),
        }
    }
}

/// Why another Mail Service did not make a mailbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// It could not be reached; it makes the mailbox when it next checks.
    Unreachable,
    Refused,
}

/// Have another Mail Service make a mailbox the Clearinghouse says is
/// there (`MSInterserver.RemoteCreateMailbox`).
pub fn create_elsewhere(server: &Server, them: &Name, user: &Name) -> Result<(), NotMade> {
    let me = Name::parse(&server.name(), &Name::default());
    let Peer { name: _, at, credentials } = peer(server, &me, them).map_err(|_| NotMade::Unreachable)?;
    let mut w = Writer::default();
    user.write(&mut w);
    w.bytes(&server.courier_address().bytes()).bytes(&credentials);
    let mut line = Courier::open(&server.client, at).map_err(|_| NotMade::Unreachable)?;
    let reply = line.call(PROGRAM, 3, REMOTE_CREATE_MAILBOX, &w.done(), None);
    line.close();
    match reply {
        Ok(Reply::Return { results, .. }) => match Reader::new(&results).word() {
            Ok(CREATED) => Ok(()),
            Ok(_) | Err(_) => Err(NotMade::Refused),
        },
        Ok(Reply::Abort { .. } | Reply::Reject { .. }) => Err(NotMade::Refused),
        Err(_) => Err(NotMade::Unreachable),
    }
}

#[cfg(test)]
mod tests;
