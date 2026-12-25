//! A File Service of this server's as the server's own programs reach it
//! (Services 11.2 NSFileDistImpl: a session of the user's here is one like
//! any other): the files directly, under the rules Filing's calls follow.

use super::attributes::Attribute;
use super::tree::{Child, Node, Tree};
use super::{forbidden, serial, AccessProblem, Fail, FileSource, HandleProblem, Relocation, Result, Service, Session, Spool, User};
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

    /// The rights (`volumes::rights` bits) there are to `n`.
    pub fn rights(&self, n: &Node) -> u8 {
        self.session.map_or(rights::ALL, |s| self.filing.rights(n, &self.filing.who(s)).rights)
    }

    /// An attribute of `n`, which is `child` of its directory if that is known.
    pub fn attribute(&self, n: &Node, kind: u32, child: Option<&Child>) -> Option<Vec<u16>> {
        self.filing.attribute(n, kind, child)
    }

    /// Whether the attributes of `n` may be seen: read on it or on its
    /// directory, as Filing's GetAttributes has it.
    pub fn may_see(&self, n: &Node) -> Result<()> {
        let above = || self.tree().parent(n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| self.require(&p, rights::READ));
        self.require(n, rights::READ).or_else(|_| above())
    }

    /// The content of `n` as it is on the disk, as Filing's Retrieve gives
    /// it; a directory with none has an empty one.  Rule: this does not
    /// mark the file read, `mark_read` does.
    pub fn content(&self, n: &Node) -> Result<FileSource> {
        self.may_read(n)?;
        let path = self.filing.content_path(n)?;
        if self.tree().is_dir(n) && !path.exists() {
            return Ok(FileSource::chain(Vec::new())?);
        }
        Ok(FileSource::open(&path, false)?)
    }

    /// The user read `n` now.
    pub fn mark_read(&self, n: &Node) {
        if let Some(s) = self.session {
            self.filing.mark_read(n, s);
        }
    }

    /// Where the content of a new file for `dir` is written as it comes.
    pub fn receive(&self, dir: &Node) -> Result<Spool> {
        self.may_add_to(dir)?;
        Ok(Spool::create(&self.tree().path(dir).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?)?)
    }

    fn may_add_to(&self, dir: &Node) -> Result<()> {
        self.require(dir, rights::ADD)?;
        if !self.tree().is_dir(dir) {
            return Err(Fail::Handle(HandleProblem::DirectoryRequired));
        }
        self.filing.implicit(&[Some(dir)], self.session.unwrap_or(0), true)
    }

    /// Make a file or directory in `dir`, as Filing's Store and Create do.
    pub fn store(&self, dir: &Node, attrs: &[Attribute], content: Option<Spool>) -> Result<Node> {
        forbidden::check(forbidden::CREATE, attrs)?;
        self.may_add_to(dir)?;
        self.filing.room(dir, content.as_ref().map_or(0, Spool::len), None)?;
        self.filing.create(dir, attrs, self.session.unwrap_or(0), content)
    }

    /// Change attributes of `n`, as Filing's ChangeAttributes does.
    pub fn change(&self, n: &Node, attrs: Vec<Attribute>) -> Result<()> {
        forbidden::check(forbidden::CHANGE, &attrs)?;
        let s = self.session.unwrap_or(0);
        self.filing.implicit(&[Some(n), self.tree().parent(n).as_ref()], s, true)?;
        self.filing.change_attributes(n, 0, attrs, s)
    }

    /// Copy `n` into `dir`, as Filing's Copy does; the copy.
    pub fn copy(&self, n: &Node, dir: &Node) -> Result<Node> {
        let s = self.session.unwrap_or(0);
        self.may_add_to(dir)?;
        if self.session.is_some() {
            self.filing.require_subtree(n, s, rights::READ)?;
        }
        self.filing.implicit(&[Some(n)], s, false)?;
        self.filing.relocate(n, dir, &[], Relocation::Copy, s)
    }

    /// Move `n` into `dir`, as Filing's Move does; where it is then.
    pub fn relocate(&self, n: &Node, dir: &Node) -> Result<Node> {
        let s = self.session.unwrap_or(0);
        let parent = self.tree().parent(n);
        if self.filing.in_use(n, s) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        self.may_add_to(dir)?;
        self.require(n, rights::READ | rights::WRITE)?;
        if let Some(p) = &parent {
            self.require(p, rights::REMOVE)?;
        }
        self.filing.implicit(&[Some(n), parent.as_ref()], s, true)?;
        self.filing.relocate(n, dir, &[], Relocation::Move, s)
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
        let _held = tree.hold_meta(n);
        let path = self.filing.content_path(n)?;
        let growth = (data.len() as u64).saturating_sub(path.metadata().map_or(0, |m| m.len()));
        self.filing.room(n, growth, None)?;
        crate::fs::write_atomic(&path, data)?;
        tree.change_meta(n, |meta| self.filing.touch_content(meta, s))?;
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
            None => self.filing.take_away(n),
        }
    }

    pub fn serialize(&self, n: &Node) -> Result<Vec<u8>> {
        if let Some(s) = self.session {
            self.filing.require_subtree(n, s, rights::READ)?;
        }
        serial::serialize(&self.filing, n, self.session)
    }

    /// Make a serialized file's tree in `dir`, as Filing's Deserialize does.
    pub fn deserialize(&self, dir: &Node, over: &[Attribute], data: &[u8]) -> Result<Node> {
        forbidden::check(forbidden::DESERIALIZE, over)?;
        self.may_add_to(dir)?;
        self.filing.room(dir, data.len() as u64, None)?;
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
