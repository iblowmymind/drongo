//! The File Service as it runs: its sessions with their open files, the
//! volumes and drawers it serves, and what the activity commands show.
//! The server keeps it, so putting the services back on the network ends
//! no session, and a drawer added or changed is served at once.
//!
//! The connections open now (Show Activity) and the statistics since the
//! last reset or start (Show Statistics, Reset Statistics) are cumulative
//! for every volume, as the File Service 10.0 booklet describes them.

use super::tree::{Meta, Node, Tree};
use super::State;
use crate::volumes::Volumes;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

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

/// The server's volumes, and the tree of them last made.
struct Following {
    volumes: Arc<Volumes>,
    /// The volumes' change count the tree was made at.
    tree: Mutex<Option<(u64, Arc<Tree>)>>,
}

pub struct Activity {
    pub(super) state: Mutex<State>,
    following: Option<Following>,
    open: Mutex<BTreeMap<u32, Connection>>,
    stats: Mutex<Statistics>,
    /// What is logged of refused calls.
    pub refused: super::refused::Refused,
}

impl Default for Activity {
    fn default() -> Self {
        Activity {
            state: Mutex::default(),
            following: None,
            open: Mutex::new(BTreeMap::new()),
            stats: Mutex::new(Statistics { since: crate::store::now_unix(), ..Statistics::default() }),
            refused: super::refused::Refused::default(),
        }
    }
}

impl Activity {
    /// The activity of a service that serves `volumes` as they change.
    pub fn following(volumes: Arc<Volumes>) -> Activity {
        Activity { following: Some(Following { volumes, tree: Mutex::new(None) }), ..Activity::default() }
    }

    pub(super) fn volumes(&self) -> Option<&Volumes> {
        self.following.as_ref().map(|f| &*f.volumes)
    }

    /// The server's drawers as they are now, if it follows them.
    pub(super) fn drawers(&self) -> Option<Arc<Tree>> {
        let f = self.following.as_ref()?;
        let mut last = f.tree.lock().unwrap_or_else(PoisonError::into_inner);
        let changes = f.volumes.changes();
        if let Some((at, tree)) = &*last {
            if *at == changes {
                return Some(tree.clone());
            }
        }
        let before = last.as_ref().map(|(_, t)| t.clone());
        let tree = match f.volumes.served() {
            Ok(served) => Arc::new(before.unwrap_or_else(|| Arc::new(Tree::new(Vec::new()))).following(served, &f.volumes.online())),
            // The database cannot be read: what was served still is.
            Err(_) => before?,
        };
        *last = Some((changes, tree.clone()));
        Some(tree)
    }

    /// Whether a session has a file open in a drawer of a volume, at or
    /// under `path` (a host path; empty for any).
    pub fn in_use(&self, volume: &str, drawer: &str, path: &Path) -> bool {
        let Some(tree) = self.drawers() else { return false };
        let st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        st.handles.values().any(|h| match &h.node {
            Node::In { share, rel } => {
                rel.starts_with(path) && tree.shares.get(*share).is_some_and(|s| s.server.eq_ignore_ascii_case(volume) && s.volume.eq_ignore_ascii_case(drawer))
            }
            Node::Root(_) => false,
        })
    }

    /// End the sessions on a volume (Offline Volume's "Disconnect active
    /// users?"), or every session (the File Service stops).
    pub fn disconnect(&self, volume: Option<&str>) {
        let ended: Vec<u32> = self.open.lock().unwrap().iter().filter(|(_, c)| volume.is_none_or(|v| c.volume.eq_ignore_ascii_case(v))).map(|(k, _)| *k).collect();
        let tree = self.drawers();
        self.end(&ended, tree.as_deref());
    }

    /// End sessions: their handles go, and with them the temporary files
    /// they made that no other session has open (Services 11.2 releases a
    /// session's handles as it ends, and a temporary file goes with its
    /// last; SDS leaves the file there).
    pub(super) fn end(&self, ended: &[u32], tree: Option<&Tree>) {
        let mut st = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut temporary = Vec::new();
        st.sessions.retain(|k, _| !ended.contains(k));
        st.handles.retain(|_, h| {
            let gone = ended.contains(&h.session);
            if gone && h.temporary {
                temporary.push(h.node.clone());
            }
            !gone
        });
        temporary.retain(|n| !st.handles.values().any(|h| h.node.is_in(n)));
        drop(st);
        for k in ended {
            self.closed(*k);
        }
        let Some(tree) = tree else { return };
        for n in &temporary {
            let Some(path) = tree.path(n) else { continue };
            let _held = tree.hold_meta(n);
            // One that cannot be removed stays, as any file would.
            let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            if gone.is_ok() {
                let _ = tree.set_meta(n, Meta::default());
            }
        }
    }

    /// The connections to a volume.
    pub fn on_volume(&self, volume: &str) -> Vec<Connection> {
        self.connections().into_iter().filter(|c| c.volume.eq_ignore_ascii_case(volume)).collect()
    }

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
