//! A File Service of this server's as the server's own programs reach it
//! (Services 11.2 NSFileDistImpl: a session of the user's here is one like
//! any other): the files directly, under the rules Filing's calls follow.

use super::attributes::Attribute;
use super::tree::{Node, Tree};
use super::{serial, AccessProblem, Fail, Result, Service, Session, User};
use crate::volumes::rights;
use std::sync::Arc;

/// Who works on the files.
pub enum As {
    User(User),
    /// The server itself, on its own jobs: no access list is looked at.
    Server,
}

/// A session of one of the server's programs, ended when dropped.
pub struct Local {
    filing: Service,
    /// None: the server's own work.
    session: Option<u32>,
}

impl Local {
    pub fn new(filing: Service, by: As, volume: u16) -> Local {
        let session = match by {
            As::Server => None,
            As::User(user) => {
                let shown = format!("{}:{}:{}", user[2], user[1], user[0]);
                let named = filing.tree().volumes.get(usize::from(volume)).cloned().unwrap_or_default();
                let mut st = filing.activity.state.lock().unwrap();
                let token = st.fresh();
                st.sessions.insert(token, Session { user, volume, settled: true, last: std::time::Instant::now() });
                drop(st);
                filing.activity.opened(token, shown, named);
                Some(token)
            }
        };
        Local { filing, session }
    }

    pub fn tree(&self) -> Arc<Tree> {
        self.filing.tree()
    }

    fn require(&self, n: &Node, need: u8) -> Result<()> {
        self.session.map_or(Ok(()), |s| self.filing.require(n, s, need))
    }

    /// Whether the files of `dir` may be listed.
    pub fn may_list(&self, dir: &Node) -> Result<()> {
        self.require(dir, rights::READ)
    }

    /// Whether `n` may be retrieved.
    pub fn may_read(&self, n: &Node) -> Result<()> {
        self.require(n, rights::READ)?;
        self.filing.implicit(&[Some(n)], self.session.unwrap_or(0), false)
    }

    /// The time its files are dated by now.
    pub fn now(&self) -> u32 {
        self.filing.now()
    }

    /// Whether a file of `bytes` may be made in `dir`.
    pub fn may_add(&self, dir: &Node, bytes: u64) -> Result<()> {
        self.require(dir, rights::ADD)?;
        self.filing.room(dir, bytes, None)
    }

    /// Put `data` in place of the content of `n`, as Filing's Replace does.
    pub fn replace(&self, n: &Node, data: &[u8]) -> Result<()> {
        self.require(n, rights::WRITE)?;
        let tree = self.tree();
        let s = self.session.unwrap_or(0);
        self.filing.implicit(&[Some(n), tree.parent(n).as_ref()], s, true)?;
        let path = tree.data_path(n).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let growth = (data.len() as u64).saturating_sub(path.metadata().map_or(0, |m| m.len()));
        self.filing.room(n, growth, None)?;
        let mut meta = tree.meta(n);
        self.filing.touch_content(&mut meta, s);
        crate::fs::write_atomic(&path, data)?;
        tree.set_meta(n, meta)?;
        Ok(())
    }

    /// Delete `n` and everything in it, as Filing's Delete does.
    pub fn delete(&self, n: &Node) -> Result<()> {
        self.require(n, rights::WRITE)?;
        if let Some(p) = self.tree().parent(n) {
            self.require(&p, rights::REMOVE)?;
        }
        if self.filing.in_use(n, self.session.unwrap_or(0)) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        let tree = self.tree();
        match self.session {
            Some(s) => self.filing.delete(n, s),
            // The server's own jobs work on what is in the drawers.
            None if matches!(tree.parent(n), Some(Node::Root(_)) | None) => Err(Fail::Access(AccessProblem::AccessRightsInsufficient)),
            None => {
                let path = tree.path(n).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
                if path.is_dir() { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
                tree.set_meta(n, super::tree::Meta::default())?;
                self.filing.moved(n, None);
                Ok(())
            }
        }
    }

    pub fn serialize(&self, n: &Node) -> Result<Vec<u8>> {
        if let Some(s) = self.session {
            self.filing.require_subtree(n, s, rights::READ)?;
        }
        serial::serialize(&self.filing, n, self.session)
    }

    pub fn deserialize(&self, dir: &Node, over: &[Attribute], data: &[u8]) -> Result<Node> {
        self.require(dir, rights::ADD)?;
        serial::deserialize(&self.filing, dir, over, data, self.session.unwrap_or(0))
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        if let Some(s) = self.session {
            self.filing.activity.end(&[s], None);
        }
    }
}
