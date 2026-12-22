//! The Mail Service's open sessions: posting, MailTransport retrieval and
//! Inbasket.  Each holds its operation (`policy`) until it ends, and ends
//! by itself once it has been idle its time (SDS 14's session timers).

use super::policy::Running;
use super::routing::Recipient;
use crate::chs::Name;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub struct Posting {
    pub to: Vec<Recipient>,
    pub contents_type: u32,
    /// The size BeginPost gave for the contents; None when it said it does
    /// not know.
    pub size: Option<u32>,
    /// The types of the body parts it said would come, in order.
    pub kinds: Vec<u32>,
    pub optional: Vec<u8>,
    pub parts: Vec<(u32, super::Body)>,
}

pub enum Session {
    Post(Posting),
    /// MailTransport retrieval: the mailbox, which it holds as an Inbasket
    /// session does, and the message being retrieved.
    Retrieve { mailbox: String, held: Option<u32>, step: Step },
    /// An Inbasket session: the mailbox, which it holds (InbasketInUse),
    /// and the messages deleted in it (Delete and ChangeBodyPartsStatus
    /// take effect at Logoff; a session that is dropped keeps none of them).
    Inbasket { mailbox: String, deleted: BTreeSet<u32> },
    /// An Inbasket session of version 1, which holds the mailbox too.
    OldInbasket { mailbox: String, seen: Seen },
}

/// The messages a version 1 Inbasket session sees, by position from 1: those
/// in the mailbox at Logon, then what each MailCheck finds (`MakeMap` and
/// `UpdateMap`).  One deleted keeps its position until the session ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen(Vec<Seat>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seat {
    index: u32,
    deleted: bool,
    /// The client was given less than the whole message.
    partial: bool,
}

/// The position InvalidIndex names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchPosition(pub u16);

impl Seen {
    /// Add the messages that came after the last one seen.
    pub fn update(&mut self, indices: impl IntoIterator<Item = u32>) {
        let last = self.0.last().map_or(0, |s| s.index);
        self.0.extend(indices.into_iter().filter(|&index| index > last).map(|index| Seat { index, deleted: false, partial: false }));
    }

    /// The last position.
    pub fn last(&self) -> u16 {
        u16::try_from(self.0.len()).unwrap_or(u16::MAX)
    }

    /// The messages of a range as (position, mailbox index), less those
    /// deleted (`OperateOnRange`): last 0 means the first alone, which must
    /// then not be deleted.
    pub fn range(&self, first: u16, last: u16) -> Result<Vec<(u16, u32)>, NoSuchPosition> {
        let alone = last == 0;
        let end = if alone { first } else { last };
        if first == 0 || first > self.last() {
            return Err(NoSuchPosition(first));
        }
        if end > self.last() {
            return Err(NoSuchPosition(end));
        }
        let there: Vec<(u16, u32)> = (1..).zip(&self.0).filter(|(p, s)| (first..=end).contains(p) && !s.deleted).map(|(p, s)| (p, s.index)).collect();
        if alone && there.is_empty() {
            return Err(NoSuchPosition(first));
        }
        Ok(there)
    }

    /// Every message left, as `range` gives them.
    pub fn all(&self) -> Vec<(u16, u32)> {
        self.range(1, self.last()).unwrap_or_default()
    }

    /// The client was given less of the message at `position` than there is
    /// (`OperateOnRange` keeps a bit for each).
    pub fn note_partial(&mut self, position: u16) {
        if let Some(s) = usize::from(position).checked_sub(1).and_then(|p| self.0.get_mut(p)) {
            s.partial = true;
        }
    }

    /// Whether the client was given less than the whole message.
    pub fn partial(&self, position: u16) -> bool {
        usize::from(position).checked_sub(1).and_then(|p| self.0.get(p)).is_some_and(|s| s.partial)
    }

    pub fn delete(&mut self, first: u16, last: u16) {
        for (p, s) in (1..).zip(&mut self.0) {
            s.deleted |= (first..=last.max(first)).contains(&p);
        }
    }
}

/// Where a MailTransport 4 retrieval is with its message: each must be
/// disposed of before the next (`MailTransportServerInternalImpl.IsLegal`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The next envelope may be asked for.
    Ready,
    /// The envelope was given: the content may be asked for once.
    Envelope,
    Content,
}

/// Seconds an Inbasket session may be idle, and what MailCheck tells an
/// older client (its continuance).
pub const INBASKET_IDLE: u16 = 300;

impl Session {
    fn kind(&self) -> &'static str {
        match self {
            Session::Post(_) => "Post",
            Session::Retrieve { .. } => "Retrieve",
            Session::Inbasket { .. } | Session::OldInbasket { .. } => "Inbasket",
        }
    }

    /// How long a session of this kind may be idle, and how many there may
    /// be (`MSPolicyImpl`'s inactivity and maxSessions defaults).
    fn limits(&self) -> (Duration, usize) {
        match self {
            Session::Post(_) => (Duration::from_secs(120), 100),
            Session::Retrieve { .. } => (Duration::from_secs(120), 6),
            Session::Inbasket { .. } | Session::OldInbasket { .. } => (Duration::from_secs(u64::from(INBASKET_IDLE)), 40),
        }
    }

    /// The mailbox it holds.
    fn holds(&self) -> Option<&str> {
        match self {
            Session::Post(_) => None,
            Session::Retrieve { mailbox, .. } | Session::Inbasket { mailbox, .. } | Session::OldInbasket { mailbox, .. } => Some(mailbox),
        }
    }
}

struct Open {
    session: Session,
    user: Name,
    since: i64,
    used: Instant,
    /// Calls inside the session now: it is not idle while there are any.
    calls: usize,
    running: Running,
}

/// A session that was ended, its operation still running until dropped.
pub struct Ended {
    pub session: Session,
    pub user: Name,
    _running: Running,
}

/// An open mailing session, as Show Activity lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    /// Which session it is: no two since the service started are the same.
    pub token: u32,
    pub kind: &'static str,
    pub user: Name,
    pub since: i64,
    pub last_action: i64,
}

#[derive(Default)]
struct Table {
    last: u32,
    open: BTreeMap<u32, Open>,
}

impl Table {
    fn drop_idle(&mut self) {
        self.open.retain(|_, o| o.calls > 0 || o.used.elapsed() < o.session.limits().0);
    }
}

#[derive(Default)]
pub struct Sessions(Mutex<Table>);

/// A call that outlasts its answer's making (bulk data still to come).
pub struct InCall {
    sessions: Arc<Sessions>,
    token: u32,
}

impl Drop for InCall {
    fn drop(&mut self) {
        if let Some(o) = self.sessions.table().open.get_mut(&self.token) {
            o.calls = o.calls.saturating_sub(1);
            o.used = Instant::now();
        }
    }
}

impl Sessions {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Open a session: its token, or None when there are as many of its
    /// kind as may be.
    pub fn open(&self, session: Session, user: Name, running: Running) -> Option<u32> {
        let mut t = self.table();
        t.drop_idle();
        if t.open.values().filter(|o| o.session.kind() == session.kind()).count() >= session.limits().1 {
            return None;
        }
        loop {
            t.last = t.last.wrapping_add(1).max(1);
            if !t.open.contains_key(&t.last) {
                break;
            }
        }
        let token = t.last;
        t.open.insert(token, Open { session, user, since: crate::store::now_unix(), used: Instant::now(), calls: 0, running });
        Some(token)
    }

    /// Use a session, which is then not idle.  `f` answers None for a
    /// session of another kind.
    pub fn with<T>(&self, token: u32, f: impl FnOnce(&mut Session) -> Option<T>) -> Option<T> {
        let mut t = self.table();
        t.drop_idle();
        let o = t.open.get_mut(&token)?;
        let r = f(&mut o.session)?;
        o.used = Instant::now();
        Some(r)
    }

    /// Keep a session from going idle until the answer is dropped.
    pub fn in_call(self: &Arc<Self>, token: u32) -> InCall {
        if let Some(o) = self.table().open.get_mut(&token) {
            o.calls += 1;
        }
        InCall { sessions: self.clone(), token }
    }

    /// End a session, if it is one `is` accepts.
    pub fn end(&self, token: u32, is: impl FnOnce(&Session) -> bool) -> Option<Ended> {
        let mut t = self.table();
        t.drop_idle();
        if !is(&t.open.get(&token)?.session) {
            return None;
        }
        let o = t.open.remove(&token)?;
        Some(Ended { session: o.session, user: o.user, _running: o.running })
    }

    /// Who holds a mailbox: SDS 14's Logons check the mailbox out, so that
    /// InbasketServerImpl raises InbasketInUse with its holder and
    /// MailTransportServerImpl deliverySlotInUse.
    pub fn holder(&self, mailbox: &str) -> Option<Name> {
        let mut t = self.table();
        t.drop_idle();
        t.open.values().find(|o| o.session.holds() == Some(mailbox)).map(|o| o.user.clone())
    }

    /// End the sessions that have been idle their time.
    pub fn drop_idle(&self) {
        self.table().drop_idle();
    }

    /// End every session.
    pub fn clear(&self) {
        self.table().open.clear();
    }

    pub fn active(&self) -> Vec<Active> {
        let mut t = self.table();
        t.drop_idle();
        t.open
            .iter()
            .map(|(&token, o)| Active { token, kind: o.session.kind(), user: o.user.clone(), since: o.since, last_action: crate::store::now_unix() - o.used.elapsed().as_secs() as i64 })
            .collect()
    }

    /// Make every session look unused for `by` longer.
    #[cfg(test)]
    pub fn age(&self, by: Duration) {
        for o in self.table().open.values_mut() {
            o.used = o.used.checked_sub(by).unwrap();
        }
    }
}
