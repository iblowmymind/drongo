//! What the File Service's activity commands show: the remote
//! connections open now (Show Activity) and the statistics since the last
//! reset or start (Show Statistics, Reset Statistics), cumulative for
//! every volume, as the File Service 10.0 booklet describes them.

use std::collections::BTreeMap;
use std::sync::Mutex;

/// The Filing procedures the statistics count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Open,
    Delete,
    Store,
    Retrieve,
    List,
}

impl Op {
    /// The Filing procedure a call number is, if the statistics count it.
    pub fn of(procedure: u16) -> Option<Op> {
        match procedure {
            2 => Some(Op::Open),
            5 => Some(Op::Delete),
            12 => Some(Op::Store),
            13 | 22 => Some(Op::Retrieve),
            18 => Some(Op::List),
            _ => None,
        }
    }
}

/// A remote connection: a Filing session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub user: String,
    pub volume: String,
    /// Unix seconds.
    pub start: i64,
    pub last: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// Unix seconds: the last reset, or the start.
    pub since: i64,
    pub connections: u64,
    /// Lengths of the connections that ended, in seconds.
    pub ended: u64,
    pub shortest: Option<i64>,
    pub longest: i64,
    pub total_length: i64,
    pub opens: u64,
    pub deletes: u64,
    pub stores: u64,
    pub retrieves: u64,
    pub lists: u64,
}

impl Statistics {
    pub fn average(&self) -> i64 {
        if self.ended == 0 { 0 } else { self.total_length / self.ended as i64 }
    }
}

#[derive(Debug)]
pub struct Activity {
    open: Mutex<BTreeMap<u32, Connection>>,
    stats: Mutex<Statistics>,
}

impl Default for Activity {
    fn default() -> Self {
        Activity { open: Mutex::new(BTreeMap::new()), stats: Mutex::new(Statistics { since: crate::store::now_unix(), ..Statistics::default() }) }
    }
}

impl Activity {
    pub fn opened(&self, session: u32, user: String, volume: String) {
        let now = crate::store::now_unix();
        self.open.lock().unwrap().insert(session, Connection { user, volume, start: now, last: now });
        self.stats.lock().unwrap().connections += 1;
    }

    pub fn closed(&self, session: u32) {
        let Some(c) = self.open.lock().unwrap().remove(&session) else { return };
        let len = (crate::store::now_unix() - c.start).max(0);
        let mut s = self.stats.lock().unwrap();
        s.ended += 1;
        s.total_length += len;
        s.longest = s.longest.max(len);
        s.shortest = Some(s.shortest.map_or(len, |x| x.min(len)));
    }

    /// A call on a session: its last action is now, and it is counted.
    pub fn called(&self, session: u32, procedure: u16) {
        if let Some(c) = self.open.lock().unwrap().get_mut(&session) {
            c.last = crate::store::now_unix();
        }
        let Some(op) = Op::of(procedure) else { return };
        let mut s = self.stats.lock().unwrap();
        match op {
            Op::Open => s.opens += 1,
            Op::Delete => s.deletes += 1,
            Op::Store => s.stores += 1,
            Op::Retrieve => s.retrieves += 1,
            Op::List => s.lists += 1,
        }
    }

    pub fn connections(&self) -> Vec<Connection> {
        self.open.lock().unwrap().values().cloned().collect()
    }

    pub fn statistics(&self) -> Statistics {
        self.stats.lock().unwrap().clone()
    }

    pub fn reset(&self) {
        *self.stats.lock().unwrap() = Statistics { since: crate::store::now_unix(), ..Statistics::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_shown_while_open_and_its_calls_and_length_are_counted() {
        let a = Activity::default();
        a.opened(7, "Jim:D:O".into(), "V:D:O".into());
        a.called(7, 2);
        a.called(7, 18);
        a.called(7, 18);
        a.called(7, 8);
        assert_eq!(a.connections().len(), 1);
        a.closed(7);
        a.closed(7);
        assert!(a.connections().is_empty());
        let s = a.statistics();
        assert_eq!((s.connections, s.ended, s.opens, s.lists, s.shortest), (1, 1, 1, 2, Some(0)));
        a.reset();
        assert_eq!(a.statistics().lists, 0);
    }
}
