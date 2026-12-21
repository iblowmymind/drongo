//! Which mailbox, server or list each recipient's mail goes to, and what
//! the sender hears about those it can't reach.  As SDS 14's
//! `MSSiteCacheImpl` (a name's kind from its Clearinghouse properties),
//! `MailTransportServerImpl.ValidateRecipients` (what a post refuses) and
//! `MSQueueReaderImpl` (`Deliver`, `DeliverToDL`, `ProcessModerateDL`,
//! `ExpandWildcards`, `MakeBad`, `MakeGood`).

use super::report::{self, Delivered, NonDelivered, Reason};
use super::{write_rname, Invalid, Service};
use crate::chs::{self, property, Database, Name};
use crate::mail::routing::{items, optional_item, Destination, Recipient, Report};
use crate::mail::{heading, Store};
use crate::prefix::Error;
use crate::server::Server;
use crate::xns::client::clearinghouse::{find_clearinghouses, Answer, Remote};
use crate::xns::client::Endpoint;
use crate::xns::courier::{Reader, Writer};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Envelope items: returnToName, which only Mail Services see, and a
/// recipient list.
pub(super) const RETURN_TO: u32 = 7;
const RECIPIENTS: u32 = 13;
/// The most places one message goes.
const MAX_EXPANSION: usize = 5000;
/// The most lists one message is expanded through.
const MAX_LISTS: usize = 500;
/// How many of a user's mail servers are looked at.
const MAX_SERVERS: u16 = 10;

/// What delivering a message takes: the Mail Service's store, the
/// Clearinghouse, and the server's name.
pub struct Router<'a> {
    pub store: &'a Store,
    pub db: &'a Database,
    pub here: &'a Name,
    /// For names only another Clearinghouse knows; without it they are
    /// left pending.
    pub network: Option<&'a Arc<Endpoint>>,
}

/// A message to route: what `Store::post` takes, and who hears what became
/// of it.
#[derive(Clone, Copy)]
pub struct Mail<'a> {
    pub originator: Option<&'a Name>,
    /// Envelope item 7, returnToName: its poster, or a report's dead letter
    /// box.  Without one nobody is told, and it is no moderator's.
    pub return_to: Option<&'a Name>,
    pub contents_type: u32,
    pub optional: &'a [u8],
    pub parts: &'a [(u32, Vec<u8>)],
}

/// What a name's properties say about its mail.
struct Entry {
    name: Name,
    /// The Mail Services the mailboxes property names, best first.
    servers: Option<Vec<Name>>,
    members: Option<Vec<Name>>,
    moderators: Option<Vec<Name>>,
}

enum Look {
    Found(Entry),
    NoSuchName,
    /// No Clearinghouse that would know could be asked.
    Unknown,
}

/// A list some of whose members can't be given the message.
#[derive(Debug, PartialEq, Eq)]
pub struct BadList {
    pub name: Name,
    pub members: Vec<NonDelivered>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Routes {
    pub to: Vec<Destination>,
    pub good: Vec<Delivered>,
    pub bad: Vec<NonDelivered>,
    pub lists: Vec<BadList>,
    /// The lists expanded so far: each once.
    expanded: Vec<Name>,
}

impl Routes {
    fn add(&mut self, d: Destination) {
        if !self.to.contains(&d) {
            self.to.push(d);
        }
    }
}

/// Where a bad recipient is noted: the message's own list, for a sender
/// who wants to hear, or that of the group it is a member of, always.
enum Bad<'a> {
    Own,
    Member(&'a mut Vec<NonDelivered>),
}

impl Bad<'_> {
    fn note(&mut self, routes: &mut Routes, recipient: Recipient, reason: Reason) {
        match self {
            Bad::Own if recipient.report == Report::Never => {}
            Bad::Own => routes.bad.push(NonDelivered { recipient, reason }),
            Bad::Member(v) => v.push(NonDelivered { recipient, reason }),
        }
    }
}

fn wild(s: &str) -> bool {
    s.contains('*')
}

/// The servers a MailboxesValue names (a time and the servers).
fn read_servers(item: &[u16]) -> Vec<Name> {
    let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&bytes);
    let n = r.long().and_then(|_| r.word()).unwrap_or(0);
    (0..n.min(MAX_SERVERS)).map_while(|_| Name::read(&mut r).ok()).collect()
}

/// What another Clearinghouse says of a name.
fn ask(c: &mut Remote, name: &Name) -> Result<Look, crate::xns::client::Error> {
    let has = match c.known(name)? {
        Answer::Known(properties) => properties,
        Answer::NoSuchName => return Ok(Look::NoSuchName),
        Answer::Other => return Ok(Look::Unknown),
    };
    let servers = if has.contains(&property::MAILBOXES) { c.item(name, property::MAILBOXES)?.map(|i| read_servers(&i)) } else { None };
    let mut group = |p: u32| if has.contains(&p) { c.members(name, p) } else { Ok(None) };
    Ok(Look::Found(Entry { name: name.clone(), servers, members: group(property::MEMBERS)?, moderators: group(property::MODERATORS)? }))
}

impl Router<'_> {
    fn is_here(&self, n: &Name) -> bool {
        let full = self.db.complete(n);
        full.same(self.here) || self.db.distinguished(&full).is_some_and(|d| d.same(self.here))
    }

    /// The dead letter box: who reports are from, "Postmaster of" the
    /// server in at most 40 characters (`MSLookupsImpl.SetDeadLetterBox`).
    pub fn postmaster(&self) -> Name {
        Name { object: format!("Postmaster of {}", self.here.object).chars().take(40).collect(), ..self.here.clone() }
    }

    /// The Mail Service a user's mailboxes property names first.
    pub(super) fn first_server(&self, user: &Name) -> Option<Name> {
        let (_, item) = self.db.retrieve_item(user, property::MAILBOXES).ok()?;
        read_servers(&item).into_iter().next()
    }

    fn look(&self, full: &Name) -> Look {
        use chs::ArgumentProblem::{NoSuchDomain, NoSuchObject, NoSuchOrganization};
        match self.db.lookup(full) {
            Ok(name) => Look::Found(Entry {
                servers: self.db.retrieve_item(&name, property::MAILBOXES).ok().map(|(_, i)| read_servers(&i)),
                members: self.db.retrieve_members(&name, property::MEMBERS).ok().map(|(_, m)| m),
                moderators: self.db.retrieve_members(&name, property::MODERATORS).ok().map(|(_, m)| m),
                name,
            }),
            Err(chs::Error::Argument(NoSuchObject, _)) => Look::NoSuchName,
            Err(chs::Error::Argument(NoSuchDomain | NoSuchOrganization, _)) => self.look_elsewhere(|c| ask(c, full)),
            Err(_) => Look::Unknown,
        }
    }

    /// Ask the other Clearinghouses on the network.  Without any, this
    /// server's is the only one, and what it does not know is not there.
    fn look_elsewhere(&self, mut ask: impl FnMut(&mut Remote) -> Result<Look, crate::xns::client::Error>) -> Look {
        let Some(network) = self.network else { return Look::Unknown };
        let mut answer = Look::NoSuchName;
        for at in find_clearinghouses(network) {
            let said = Remote::open(network, at, None).and_then(|mut c| {
                let said = ask(&mut c);
                c.close();
                said
            });
            match said {
                Ok(Look::Found(e)) => return Look::Found(e),
                Ok(Look::NoSuchName) => {}
                Ok(Look::Unknown) | Err(_) => answer = Look::Unknown,
            }
        }
        answer
    }

    /// Why a post refuses a recipient (`ValidateRecipients`); one that
    /// can't be checked now is taken.
    pub(super) fn refusal(&self, r: &Recipient, lists: bool) -> Option<Invalid> {
        let full = self.db.complete(&r.name);
        if [&full.object, &full.domain, &full.organization].iter().any(|p| wild(p)) {
            return Some(Invalid::IllegalName);
        }
        if self.store.foreign_domain(&format!("{}:{}", full.domain, full.organization)).is_some() {
            return None;
        }
        let e = match self.look(&full) {
            Look::Found(e) => e,
            Look::NoSuchName => return Some(Invalid::NoSuchRecipient),
            Look::Unknown => return None,
        };
        let mailbox = e.servers.is_some() || self.store.has_mailbox(&e.name.to_string());
        let list = e.members.is_some() && (!mailbox || e.moderators.is_some());
        match (list, mailbox) {
            (true, _) if !lists => Some(Invalid::NoDLsAllowed),
            (true, _) if r.report == Report::All => Some(Invalid::ReportNotAllowed),
            (false, false) => Some(Invalid::NoMailbox),
            (true, _) | (false, true) => None,
        }
    }

    /// The other Mail Service to send a user's mail to: the first the
    /// mailboxes property names that is not known to be down
    /// (`MSSiteCacheImpl.GetMBXs`), else the first.
    fn server_for(&self, servers: &[Name]) -> Option<String> {
        let mut others = servers.iter().filter(|s| !self.is_here(s)).map(|s| self.db.complete(s).to_string()).peekable();
        let first = others.peek().cloned();
        others.find(|s| !self.store.is_down(s)).or(first)
    }

    /// Whether the sender is in the closure of a group's moderators; None
    /// if that can't be told now.
    fn moderates(&self, group: &Entry, sender: Option<&Name>) -> Option<bool> {
        let Some(sender) = sender else { return Some(false) };
        if let Ok((is, _)) = self.db.is_member(&group.name, property::MODERATORS, property::MEMBERS, sender) {
            return Some(is);
        }
        let mut queue = group.moderators.clone().unwrap_or_default();
        let mut seen = 0;
        let mut unknown = false;
        while let Some(m) = queue.pop() {
            if chs::covers(&m, sender) {
                return Some(true);
            }
            seen += 1;
            if seen > MAX_LISTS || [&m.object, &m.domain, &m.organization].iter().any(|p| wild(p)) {
                continue;
            }
            match self.look(&m) {
                Look::Found(e) => queue.extend(e.members.unwrap_or_default()),
                Look::NoSuchName => {}
                Look::Unknown => unknown = true,
            }
        }
        (!unknown).then_some(false)
    }

    /// The names a pattern's object matches that have mailboxes
    /// (`ExpandWildcards`).
    fn matching(&self, pattern: &Name) -> Option<Vec<Name>> {
        let objects = match self.db.list_objects(pattern, property::MAILBOXES) {
            Ok(v) => v,
            Err(chs::Error::Argument(..)) => {
                let mut found = Vec::new();
                let unknown = self.look_elsewhere(|c| {
                    found.extend(c.matching(pattern, property::MAILBOXES)?);
                    Ok(Look::NoSuchName)
                });
                if found.is_empty() && matches!(unknown, Look::Unknown) {
                    return None;
                }
                found
            }
            Err(_) => return None,
        };
        Some(objects.into_iter().map(|object| Name { object, ..pattern.clone() }).collect())
    }

    /// Work out where a message from `sender` goes for `to`.
    pub fn routes(&self, sender: Option<&Name>, to: &[Recipient]) -> Routes {
        let mut routes = Routes::default();
        for r in to {
            self.route(sender, r, &mut routes, &mut Bad::Own);
        }
        routes
    }

    fn route(&self, sender: Option<&Name>, r: &Recipient, routes: &mut Routes, bad: &mut Bad) {
        let full = self.db.complete(&r.name);
        let r = Recipient { name: full.clone(), ..r.clone() };
        if routes.to.len() >= MAX_EXPANSION {
            return bad.note(routes, r, Reason::TooManyRecipients);
        }
        if wild(&full.domain) || wild(&full.organization) {
            return bad.note(routes, r, Reason::IllegalName);
        }
        // A recipient in a foreign domain waits on the gateway queue.
        if self.store.foreign_domain(&format!("{}:{}", full.domain, full.organization)).is_some() {
            return routes.add(Destination::Gateway(full.to_string()));
        }
        if wild(&full.object) {
            match self.matching(&full) {
                None => routes.add(Destination::Pending(r)),
                Some(names) if names.is_empty() => bad.note(routes, r, Reason::NoSuchRecipient),
                Some(names) => {
                    for name in names {
                        self.route(sender, &Recipient { name, ..r.clone() }, routes, bad);
                    }
                }
            }
            return;
        }
        let e = match self.look(&full) {
            Look::Found(e) => e,
            Look::NoSuchName => return bad.note(routes, r, Reason::NoSuchRecipient),
            Look::Unknown => return routes.add(Destination::Pending(r)),
        };
        let mailbox = e.name.to_string();
        let here = self.store.has_mailbox(&mailbox);
        // A moderated group's mail from anyone else goes to its own
        // mailbox, or without one to the moderators.
        if let (Some(members), Some(moderators)) = (&e.members, &e.moderators) {
            match self.moderates(&e, sender) {
                None => return routes.add(Destination::Pending(r)),
                Some(true) => return self.expand(sender, &e.name, members, &r, routes),
                Some(false) if !here && e.servers.is_none() => return self.expand(sender, &e.name, moderators, &r, routes),
                Some(false) => {}
            }
        }
        if here {
            let to = Destination::Mailbox(mailbox);
            if r.report == Report::All && matches!(bad, Bad::Own) && !routes.to.contains(&to) {
                routes.good.push(Delivered { recipient: r, at: crate::store::now_unix() });
            }
            return routes.add(to);
        }
        if let Some(server) = e.servers.as_deref().and_then(|s| self.server_for(s)) {
            return routes.add(Destination::Elsewhere { server, to: Recipient { name: e.name, ..r } });
        }
        match &e.members {
            Some(members) => self.expand(sender, &e.name, members, &r, routes),
            None => bad.note(routes, r, Reason::NoMailbox),
        }
    }

    /// Give a list's members the message, noting apart those that can't
    /// have it (`DeliverToDL`).
    fn expand(&self, sender: Option<&Name>, list: &Name, members: &[Name], r: &Recipient, routes: &mut Routes) {
        if routes.expanded.len() >= MAX_LISTS || routes.expanded.iter().any(|n| n.same(list)) {
            return;
        }
        routes.expanded.push(list.clone());
        let mut bad = Vec::new();
        for m in members {
            self.route(sender, &Recipient { name: m.clone(), ..r.clone() }, routes, &mut Bad::Member(&mut bad));
        }
        if !bad.is_empty() {
            routes.lists.push(BadList { name: list.clone(), members: bad });
        }
    }

    /// Post a message to its recipients, and send the reports that calls
    /// for: its ID.
    pub fn send(&self, mail: Mail, to: &[Recipient]) -> Result<i64, Error> {
        self.send_routed(mail, &self.routes(mail.return_to, to))
    }

    pub fn send_routed(&self, mail: Mail, routes: &Routes) -> Result<i64, Error> {
        let originator = mail.originator.map(Name::to_string).unwrap_or_default();
        let optional = with_return_to(mail.optional, mail.return_to);
        let m = self.store.create(&originator, mail.contents_type, &optional, mail.parts)?;
        self.store.place(&m, &routes.to)?;
        self.report(&m, routes)?;
        self.store.collect(m.id)?;
        Ok(m.id)
    }

    /// Send the reports a message's routes call for: to the sender of
    /// its own recipients (`GenerateReport`), and of each list's bad
    /// members to the list's owners, or to the sender when they are
    /// not the owners' to mend (`BadGroup`).
    pub fn report(&self, m: &crate::mail::Message, routes: &Routes) -> Result<(), Error> {
        let sender = return_to(m);
        let part = |n: usize| self.store.part(m, n);
        for list in &routes.lists {
            let owners_can_mend = list.members.iter().all(|b| matches!(b.reason, Reason::NoSuchRecipient | Reason::NoMailbox | Reason::IllegalName));
            let to = if owners_can_mend { self.owners(&list.name) } else { sender.iter().cloned().collect() };
            if !to.is_empty() {
                self.send_report(&to, report::of_list(self.here, m, list, !owners_can_mend, part)?)?;
            }
        }
        if routes.bad.is_empty() && routes.good.is_empty() {
            return Ok(());
        }
        let Some(sender) = sender else { return Ok(()) };
        if optional_item(&m.optional, report::ITEM).is_some() {
            // A report that can't be delivered comes back to the dead
            // letter box, and ends there.
            if let Some(bad) = routes.bad.first() {
                self.send_report(std::slice::from_ref(&sender), report::returned(self.here, m, bad.reason, part)?)?;
            }
            return Ok(());
        }
        for (good, bad) in report::halves(m, &routes.good, &routes.bad) {
            self.send_report(std::slice::from_ref(&sender), report::of_message(self.here, m, good, bad, part)?)?;
        }
        Ok(())
    }

    /// A report's originator is the Mail Service, and it returns to the dead
    /// letter box, unless the message said no other recipient may have it
    /// and its contents don't come back.
    fn send_report(&self, to: &[Name], r: report::Written) -> Result<(), Error> {
        let postmaster = self.postmaster();
        let return_to = r.returns_to_postmaster.then_some(&postmaster);
        // A dead letter box that can't be reached is where it ends.
        let report = if r.answerable && !to.iter().any(|n| n.same(&postmaster)) { Report::NonDelivery } else { Report::Never };
        let to: Vec<Recipient> = (0..).zip(to).map(|(id, name)| Recipient { name: name.clone(), id, report }).collect();
        self.send(Mail { originator: Some(self.here), return_to, contents_type: heading::REPORT, optional: &r.optional, parts: &r.parts }, &to).map(|_| ())
    }

    /// The owners of a list: the administrators of its members property,
    /// nine at most (`EachOwner`).
    fn owners(&self, list: &Name) -> Vec<Name> {
        let mut v = self.db.acl(&chs::Scope::Property(list.clone(), property::MEMBERS), chs::AccessList::Administrators).unwrap_or_default();
        v.truncate(9);
        v
    }
}

/// A message's optional items with the name it returns to as given.
fn with_return_to(optional: &[u8], name: Option<&Name>) -> Vec<u8> {
    let mut items = items(optional);
    items.retain(|(kind, _)| *kind != RETURN_TO);
    if let Some(name) = name {
        let mut w = Writer::default();
        write_rname(&mut w, name);
        items.push((RETURN_TO, w.done()));
    }
    super::sequence(&items)
}

/// Who hears what became of a message.
fn return_to(m: &crate::mail::Message) -> Option<Name> {
    let value = optional_item(&m.optional, RETURN_TO)?;
    super::read_rname(&mut Reader::new(&value)).ok().flatten()
}

/// Whether a poster may give these optional items (`ValidateOptions`): none
/// that the Mail Service gives (0-5 and returnToName), none of type 13, and
/// no report of a report.
pub(super) fn options_allowed(optional: &[u8]) -> bool {
    items(optional).iter().all(|(kind, value)| match *kind {
        0..=5 | RETURN_TO | RECIPIENTS => false,
        report::ITEM => optional_item(value, report::ITEM).is_none(),
        _ => true,
    })
}

impl Service {
    pub(super) fn router(&self) -> Router<'_> {
        Router { store: &self.store, db: &self.dir.db, here: &self.dir.server, network: None }
    }
}

/// Try the pending recipients whose time has come, one run at a time.
pub fn retry_pending(server: &Arc<Server>, now: i64) {
    let due = server.mail.due_pending(now).unwrap_or_default();
    if due.is_empty() || server.mail.retrying.swap(true, Ordering::AcqRel) {
        return;
    }
    let s = server.clone();
    std::thread::spawn(move || {
        let here = Name::parse(&s.name(), &Name::default());
        let router = Router { store: &s.mail, db: &s.chs, here: &here, network: Some(&s.client) };
        for p in due {
            if let Err(e) = router.retry(&p.message, &p.recipients, now) {
                s.log("Mail Service", &format!("Mail from {} could not be tried again: {e}.", p.message.originator));
            }
        }
        s.mail.retrying.store(false, Ordering::Release);
    });
}

impl Router<'_> {
    pub fn retry(&self, m: &crate::mail::Message, recipients: &[Recipient], now: i64) -> Result<(), Error> {
        if self.store.timed_out(m, now) {
            self.give_up(m, recipients)?;
            for r in recipients {
                self.store.off_pending_queue(m.id, r)?;
            }
            return self.store.collect(m.id);
        }
        let sender = return_to(m);
        for r in recipients {
            let mut routes = self.routes(sender.as_ref(), std::slice::from_ref(r));
            if routes.to.contains(&Destination::Pending(r.clone())) {
                self.store.pend_longer(m.id, r, now)?;
                routes.to.retain(|d| *d != Destination::Pending(r.clone()));
            } else {
                self.store.off_pending_queue(m.id, r)?;
            }
            self.store.place(m, &routes.to)?;
            self.report(m, &routes)?;
        }
        self.store.collect(m.id)
    }

    /// Tell the sender a message's time ran out for these recipients.
    pub fn give_up(&self, m: &crate::mail::Message, recipients: &[Recipient]) -> Result<(), Error> {
        let bad = recipients.iter().filter(|r| r.report != Report::Never).map(|r| NonDelivered { recipient: r.clone(), reason: Reason::Timeout }).collect();
        self.report(m, &Routes { bad, ..Routes::default() })
    }
}

#[cfg(test)]
mod tests;
