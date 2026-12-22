//! Whose mailboxes are where: the mailbox in the Mail Service's store and
//! the user's mailboxes property, which names the Mail Services that hold
//! the mailboxes, primary first.  As SDS 14's `MailboxMgrImpl`: a mailbox
//! made here for a user of another Mail Service moves (`CreateMailbox`),
//! and the messages left in a mailbox whose user went elsewhere follow
//! (`DestroyMailbox`, `ValidateMailbox`, `ReapMailbox`).

use super::log::Mailbox;
use super::routing::{Destination, Recipient, Report};
use super::Store;
use crate::chs::{property, Database, Name};
use crate::xns::courier::{Malformed, Reader, Writer};

/// The contents type of the mail one Mail Service sends another about a
/// mailbox that moved (`SendMailboxUpdate`, `HandleUpdate`).
pub const MAILBOX_UPDATE: u32 = 3;
/// How many Mail Services a mailboxes property names at most.
const MAX_SERVERS: u16 = 5;

/// Why a mailbox could not be given or taken.
#[derive(Debug)]
pub enum Trouble {
    Clearinghouse(crate::chs::Error),
    Store(super::Error),
}

/// What becomes of the messages in a mailbox that is taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Left {
    /// They go to the user's mailbox on this Mail Service.
    Forwarded(Name),
    Lost,
}

fn words(w: &mut Writer) -> Vec<u16> {
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// The time now as the Clearinghouse writes it.
fn xerox_now() -> u32 {
    (crate::store::now_unix() + crate::xns::filing::tree::XEROX_EPOCH) as u32
}

/// MailboxesValue: when, and the mail services holding the mailboxes.
fn mailboxes_item(time: u32, servers: &[Name]) -> Vec<u16> {
    let mut w = Writer::default();
    w.long(time).word(servers.len() as u16);
    for s in servers {
        s.write(&mut w);
    }
    words(&mut w)
}

/// The Mail Services a MailboxesValue names, primary first.
pub fn read_servers(item: &[u16]) -> Vec<Name> {
    let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&bytes);
    let n = r.long().and_then(|_| r.word()).unwrap_or(0);
    (0..n.min(MAX_SERVERS)).map_while(|_| Name::read(&mut r).ok()).collect()
}

/// The Mail Services this Clearinghouse says hold a user's mailboxes;
/// none if it has no mailboxes property.
pub fn servers_of(db: &Database, user: &Name) -> Vec<Name> {
    db.retrieve_item(user, property::MAILBOXES).map(|(_, i)| read_servers(&i)).unwrap_or_default()
}

/// Whether two names are the same Mail Service, by an alias if need be.
pub fn same_server(db: &Database, a: &Name, b: &Name) -> bool {
    let [a, b] = [a, b].map(|n| db.complete(n));
    a.same(&b) || db.distinguished(&a).unwrap_or(a).same(&db.distinguished(&b).unwrap_or(b))
}

/// Record that a user's mailboxes are on `servers`, primary first
/// (`MSLookups.SetMailboxes`).
pub fn record(db: &Database, user: &Name, servers: &[Name]) -> Result<(), Trouble> {
    db.set_item(user, property::MAILBOXES, &mailboxes_item(xerox_now(), servers)).map(|_| ()).map_err(Trouble::Clearinghouse)
}

/// Give a registered user (by distinguished name) their mailbox on the
/// server `here`, and only there unless it is already their primary one.
/// A mailbox with no property takes mail
/// but no workstation finds it.
pub fn give(store: &Store, db: &Database, here: &Name, user: &Name) -> Result<(), Trouble> {
    let was = servers_of(db, user);
    store.add_mailbox(&user.to_string()).map_err(Trouble::Store)?;
    if was.first().is_some_and(|s| same_server(db, s, here)) {
        return Ok(());
    }
    record(db, user, std::slice::from_ref(here))?;
    moved(store, db, here, user, &was).map_err(Trouble::Store)
}

/// See to the mailboxes a user had on the Mail Services `was` and, by the
/// Clearinghouse, no longer has: the messages in one here follow the user,
/// and another Mail Service is told, so that it sends on what it has.
pub fn moved(store: &Store, db: &Database, here: &Name, user: &Name, was: &[Name]) -> super::Result<()> {
    let now = servers_of(db, user);
    for old in was.iter().filter(|o| !now.iter().any(|n| same_server(db, o, n))) {
        if same_server(db, old, here) {
            empty(store, here, user, &left(db, here, user))?;
        } else {
            tell(store, here, &db.complete(old), user)?;
        }
    }
    Ok(())
}

/// Tell another Mail Service that a user's mailbox moved.
pub fn tell(store: &Store, here: &Name, server: &Name, user: &Name) -> super::Result<()> {
    let mut w = Writer::default();
    w.word(0).long(xerox_now());
    user.write(&mut w);
    let m = store.create(&here.to_string(), MAILBOX_UPDATE, &[0, 0], &[(0, w.done())])?;
    let to = Recipient { name: server.clone(), id: 0, report: Report::Never };
    store.place(&m, &[Destination::Elsewhere { server: server.to_string(), to }])?;
    store.collect(m.id)
}

/// The user a Mail Service was told moved (`DescribeMSMessage`: 0, the
/// time of the change and the user's name).
pub fn read_update(content: &[u8]) -> Result<Option<Name>, Malformed> {
    let r = &mut Reader::new(content);
    if r.word()? != 0 {
        return Ok(None);
    }
    r.long()?;
    Name::read(r).map(Some)
}

/// What becomes of the messages in a user's mailbox here if it is taken
/// away: they follow the user when their primary mailbox is elsewhere.
pub fn left(db: &Database, here: &Name, user: &Name) -> Left {
    match servers_of(db, user).into_iter().next() {
        Some(s) if !same_server(db, &s, here) => Left::Forwarded(db.complete(&s)),
        Some(_) | None => Left::Lost,
    }
}

/// Take a user's mailbox on this server away.  A secondary mailbox
/// elsewhere becomes the primary one.
pub fn take(store: &Store, db: &Database, here: &Name, user: &Name) -> Result<Left, Trouble> {
    let left = left(db, here, user);
    let mut was = servers_of(db, user);
    let others: Vec<Name> = was.iter().filter(|s| !same_server(db, s, here)).cloned().collect();
    if others.len() == was.len() {
        was.push(here.clone());
    }
    keep(store, db, here, user, &was, &others)?;
    Ok(left)
}

/// Leave a user, whose mailboxes are on `was`, those on `keep`; with none
/// the mailboxes property goes.
pub fn keep(store: &Store, db: &Database, here: &Name, user: &Name, was: &[Name], keep: &[Name]) -> Result<(), Trouble> {
    if keep.is_empty() {
        // A mailbox may outlive its user's Clearinghouse entry.
        let _ = db.delete_property(user, property::MAILBOXES);
    } else {
        record(db, user, keep)?;
    }
    moved(store, db, here, user, was).map_err(Trouble::Store)
}

/// Remove a mailbox, its messages first sent on if they are to be
/// (`ReapMailbox`, `Remail`).
pub fn empty(store: &Store, here: &Name, user: &Name, left: &Left) -> super::Result<()> {
    let mailbox = user.to_string();
    if !store.has_mailbox(&mailbox) {
        return Ok(());
    }
    let change = match left {
        Left::Forwarded(_) => Mailbox::Remailed,
        Left::Lost => Mailbox::Destroyed,
    };
    store.log.write(|| change.line(&mailbox));
    if let Left::Forwarded(server) = left {
        // Its time runs from now, not from when it was posted: a message
        // that has been here a week is not given up when the other server
        // does not answer at once (SDS counts from the postmark).
        let now = crate::store::now_unix();
        let to = Recipient { name: user.clone(), id: 0, report: Report::NonDelivery };
        for d in store.deliveries(&mailbox)? {
            store.queue_to_forward(d.message.id, now, &server.to_string(), &to)?;
            store.log.write(|| crate::xns::mail::log::remailed(here, &d.message, user));
        }
    }
    store.delete_mailbox(&mailbox)?;
    store.log.write(|| Mailbox::Removed.line(&mailbox));
    Ok(())
}
