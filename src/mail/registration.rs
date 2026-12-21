//! Giving and taking mailboxes: the mailbox in the Mail Service's store
//! and the user's mailboxes property naming the server.  Both are needed.

use super::Store;
use crate::chs::{property, Database, Name};
use crate::xns::courier::Writer;

/// Why a mailbox could not be given or taken.
pub enum Trouble {
    Clearinghouse(crate::chs::Error),
    Store(super::Error),
}

/// MailboxesValue: when, and the mail services holding the mailbox.
fn mailboxes_item(server: &Name) -> Vec<u16> {
    let t = (crate::store::now_unix() + crate::xns::filing::tree::XEROX_EPOCH) as u32;
    let mut w = Writer::default();
    w.long(t).word(1);
    server.write(&mut w);
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// Give a registered user (by distinguished name) a mailbox on the server
/// `here`.  A mailbox with no property takes mail but no workstation finds
/// it.
pub fn give(store: &Store, db: &Database, here: &Name, user: &Name) -> Result<(), Trouble> {
    store.add_mailbox(&user.to_string()).map_err(Trouble::Store)?;
    db.set_item(user, property::MAILBOXES, &mailboxes_item(here)).map(|_| ()).map_err(Trouble::Clearinghouse)
}

/// Take a user's mailbox away as Delete Mailbox does: the property and the
/// mailbox with its messages.
pub fn take(store: &Store, db: &Database, user: &Name) -> Result<(), Trouble> {
    let _ = db.delete_property(user, property::MAILBOXES);
    store.delete_mailbox(&user.to_string()).map_err(Trouble::Store)
}
