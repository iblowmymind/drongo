//! A File Service of this server's as the server's own programs reach it
//! (Services 11.2 NSFileDistImpl: a session of the user's here is one like
//! any other): the files directly, under the rules Filing's calls follow.

use super::attributes::{bool_value, string_value, Attribute};
use super::tree::{Child, Node, Tree};
use super::{forbidden, serial, AccessProblem, Controls, Fail, FileSource, Handle, HandleProblem, Relocation, Result, Service, Session, Spool, User, IS_DIRECTORY, NAME};
use crate::volumes::rights;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::Arc;

/// Who works on the files.
pub enum As {
    User(User),
    /// One of the server's services, which decides itself what its clients
    /// may do: no access list is looked at, and what it makes is this
    /// user's.
    Service(User),
    /// The server itself, on its own jobs: no access list is looked at.
    Server,
}

/// Whose work a session is.
#[derive(Clone, Copy)]
enum Worker {
    User(u32),
    Service(u32),
    Server,
}

/// A session of one of the server's programs, ended when dropped.
pub struct Local {
    filing: Service,
    worker: Worker,
}

impl Local {
    pub fn new(filing: Service, by: As, volume: u16) -> Local {
        let open = |user: User, last| {
            let mut st = filing.activity.state.lock().unwrap();
            let token = st.fresh();
            st.sessions.insert(token, Session { user, volume, settled: true, last });
            token
        };
        let worker = match by {
            As::Server => Worker::Server,
            As::Service(user) => Worker::Service(open(user, None)),
            As::User(user) => {
                let shown = format!("{}:{}:{}", user[2], user[1], user[0]);
                let named = filing.tree().volumes.get(usize::from(volume)).cloned().unwrap_or_default();
                let token = open(user, Some(std::time::Instant::now()));
                filing.activity.opened(token, shown, named);
                Worker::User(token)
            }
        };
        Local { filing, worker }
    }

    pub fn tree(&self) -> Arc<Tree> {
        self.filing.tree()
    }

    /// Its session, 0 for the server's own work.
    fn session(&self) -> u32 {
        match self.worker {
            Worker::User(s) | Worker::Service(s) => s,
            Worker::Server => 0,
        }
    }

    fn require(&self, n: &Node, need: u8) -> Result<()> {
        match self.worker {
            Worker::User(s) => self.filing.require(n, s, need),
            Worker::Service(_) | Worker::Server => Ok(()),
        }
    }

    /// Whether the files of `dir` may be listed.
    pub fn may_list(&self, dir: &Node) -> Result<()> {
        self.require(dir, rights::READ)
    }

    /// Whether `n` may be retrieved.
    pub fn may_read(&self, n: &Node) -> Result<()> {
        self.require(n, rights::READ)?;
        self.filing.implicit(&[Some(n)], self.session(), false)
    }

    /// The rights (`volumes::rights` bits) there are to `n`.
    pub fn rights(&self, n: &Node) -> u8 {
        match self.worker {
            Worker::User(s) => self.filing.rights(n, &self.filing.who(s)).rights,
            Worker::Service(_) | Worker::Server => rights::ALL,
        }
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
        match self.worker {
            Worker::User(s) | Worker::Service(s) => self.filing.mark_read(n, s),
            Worker::Server => {}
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
        self.filing.implicit(&[Some(dir)], self.session(), true)
    }

    /// Make a file or directory in `dir`, as Filing's Store and Create do.
    pub fn store(&self, dir: &Node, attrs: &[Attribute], content: Option<Spool>) -> Result<Node> {
        forbidden::check(forbidden::CREATE, attrs)?;
        self.may_add_to(dir)?;
        self.filing.room(dir, content.as_ref().map_or(0, Spool::len), None)?;
        self.filing.create(dir, attrs, self.session(), content)
    }

    /// Change attributes of `n`, as Filing's ChangeAttributes does.
    pub fn change(&self, n: &Node, attrs: Vec<Attribute>) -> Result<()> {
        forbidden::check(forbidden::CHANGE, &attrs)?;
        let s = self.session();
        self.filing.implicit(&[Some(n), self.tree().parent(n).as_ref()], s, true)?;
        // The null handle has every right the user has.
        let checked = matches!(self.worker, Worker::User(_)).then_some(0);
        self.filing.change_attributes(n, checked, attrs, s)
    }

    /// Copy `n` into `dir`, as Filing's Copy does; the copy.
    pub fn copy(&self, n: &Node, dir: &Node) -> Result<Node> {
        let s = self.session();
        self.may_add_to(dir)?;
        if matches!(self.worker, Worker::User(_)) {
            self.filing.require_subtree(n, s, rights::READ)?;
        }
        self.filing.implicit(&[Some(n)], s, false)?;
        self.filing.relocate(n, dir, &[], Relocation::Copy, s)
    }

    /// Move `n` into `dir`, as Filing's Move does; where it is then.
    pub fn relocate(&self, n: &Node, dir: &Node) -> Result<Node> {
        let s = self.session();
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

    /// How far the clock of the machine with processor number `host` is
    /// from the server's.
    pub fn clock_of(&self, host: [u8; 6]) -> crate::time::Shift {
        self.filing.dir.db.clock_of(host)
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
        let s = self.session();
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
        if self.filing.in_use(n, self.session()) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        let tree = self.tree();
        let drawer = matches!(tree.parent(n), Some(Node::Root(_)) | None);
        match self.worker {
            Worker::User(s) => self.filing.delete(n, s),
            Worker::Service(_) if drawer => self.filing.delete_drawer(n),
            // The server's own jobs work on what is in the drawers.
            Worker::Server if drawer => Err(Fail::Access(AccessProblem::AccessRightsInsufficient)),
            Worker::Service(_) | Worker::Server => self.filing.take_away(n),
        }
    }

    pub fn serialize(&self, n: &Node) -> Result<Vec<u8>> {
        let session = match self.worker {
            Worker::User(s) => {
                self.filing.require_subtree(n, s, rights::READ)?;
                Some(s)
            }
            Worker::Service(_) | Worker::Server => None,
        };
        serial::serialize(&self.filing, n, session)
    }

    /// Make a serialized file's tree in `dir`, as Filing's Deserialize does.
    pub fn deserialize(&self, dir: &Node, over: &[Attribute], data: &[u8]) -> Result<Node> {
        forbidden::check(forbidden::DESERIALIZE, over)?;
        self.may_add_to(dir)?;
        self.filing.room(dir, data.len() as u64, None)?;
        serial::deserialize(&self.filing, dir, over, data, self.session())
    }

    /// The file `path` names on a volume, `Drawer/Folder/File!1`; the
    /// volume's root if it names none.
    pub fn named(&self, volume: u16, path: &str) -> Result<Node> {
        self.named_in(&Node::Root(volume), path)
    }

    /// The file `path` names from `dir` down.
    pub fn named_in(&self, dir: &Node, path: &str) -> Result<Node> {
        if path.is_empty() {
            return Ok(dir.clone());
        }
        let bytes: Vec<u8> = path.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
        self.filing.walk(dir, &bytes)
    }

    /// The name of a file from its drawer down, with the versions.
    pub fn pathname(&self, n: &Node) -> String {
        self.filing.pathname(n).into_iter().map(char::from).collect()
    }

    /// What is in a directory, one its children cannot be told of left out.
    pub fn children(&self, dir: &Node) -> Vec<(Node, Child)> {
        let tree = self.tree();
        tree.children(dir).into_iter().filter_map(|c| Some((tree.child_node(dir, &c.host)?, c))).collect()
    }

    /// Make an empty file named `name` in `dir`, with these attributes.
    pub fn make_file(&self, dir: &Node, name: &[u8], attrs: Vec<Attribute>) -> Result<Node> {
        self.may_add(dir, 0)?;
        self.filing.create(dir, &with_name(name, attrs), self.session(), None)
    }

    /// Make a folder in `dir`, a drawer at a volume's root.
    pub fn make_folder(&self, dir: &Node, name: &[u8]) -> Result<Node> {
        self.require(dir, rights::ADD)?;
        let attrs = with_name(name, vec![Attribute { kind: IS_DIRECTORY, value: bool_value(true) }]);
        self.filing.create(dir, &attrs, self.session(), None)
    }

    /// Give `n` another name, in another directory if `dir` is one: where
    /// it is now.
    pub fn rename(&self, n: &Node, dir: &Node, name: &[u8]) -> Result<Node> {
        let tree = self.tree();
        let from = tree.parent(n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
        self.require(n, rights::WRITE)?;
        self.require(&from, rights::REMOVE)?;
        self.require(dir, rights::ADD)?;
        if self.filing.in_use(n, self.session()) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        let attrs = with_name(name, Vec::new());
        if tree.drawer(n).is_some() && from == *dir {
            self.filing.change_drawer(n, attrs)?;
            return Ok(n.clone());
        }
        let how = if from == *dir { Relocation::Rename } else { Relocation::Move };
        self.filing.relocate(n, dir, &attrs, how, self.session())
    }

    /// Hold a file open, for other sessions to see that it is: to be read
    /// beside others, or `alone`.
    pub fn hold(&self, n: &Node, alone: bool) -> Result<u32> {
        let controls = Controls { lock: if alone { 2 } else { 1 }, ..Controls::default() };
        self.filing.handle_on(n.clone(), self.session(), controls, false)
    }

    /// Hold a file differently.
    pub fn hold_again(&self, handle: u32, alone: bool) -> Result<()> {
        let n = self.held(handle).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let lock = if alone { 2 } else { 1 };
        if !self.filing.lockable(&n, lock, self.session()) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        if let Some(h) = self.filing.activity.state.lock().unwrap().handles.get_mut(&handle) {
            h.controls.lock = lock;
        }
        Ok(())
    }

    /// The file held with `handle`, wherever it is now; None once deleted.
    pub fn held(&self, handle: u32) -> Option<Node> {
        self.filing.activity.state.lock().unwrap().handles.get(&handle).map(|h: &Handle| h.node.clone())
    }

    pub fn let_go(&self, handle: u32) {
        self.filing.activity.state.lock().unwrap().handles.remove(&handle);
    }

    /// The bytes of a file's content.
    pub fn size(&self, n: &Node) -> Result<u64> {
        Ok(self.filing.content_path(n)?.metadata()?.len())
    }

    /// Up to `count` bytes of a file's content from `at`.
    pub fn read(&self, n: &Node, at: u64, count: u64) -> Result<Vec<u8>> {
        self.require(n, rights::READ)?;
        let mut f = std::fs::File::open(self.filing.content_path(n)?)?;
        f.seek(SeekFrom::Start(at))?;
        let mut data = Vec::new();
        f.take(count).read_to_end(&mut data)?;
        Ok(data)
    }

    /// Put `data` in a file's content at `at`.  Its dates stay until
    /// [`Local::written`].
    pub fn write(&self, n: &Node, at: u64, data: &[u8]) -> Result<()> {
        self.grow(n, at + data.len() as u64)?;
        let mut f = std::fs::File::options().write(true).open(self.filing.content_path(n)?)?;
        f.seek(SeekFrom::Start(at))?;
        Ok(f.write_all(data)?)
    }

    /// Make a file's content `size` bytes, what is added being zeros.
    pub fn set_size(&self, n: &Node, size: u64) -> Result<()> {
        self.grow(n, size)?;
        Ok(std::fs::File::options().write(true).open(self.filing.content_path(n)?)?.set_len(size)?)
    }

    /// Whether a file may be written and be `size` bytes long.
    fn grow(&self, n: &Node, size: u64) -> Result<()> {
        self.require(n, rights::WRITE)?;
        match size.saturating_sub(self.size(n)?) {
            0 => Ok(()),
            more => self.filing.room(n, more, None),
        }
    }

    /// The bytes free under the limit above `n` that leaves the least, and
    /// that limit; None if there is no limit.
    pub fn least_room(&self, n: &Node) -> Option<(u64, u64)> {
        self.filing.limits(n, None).map(|(used, limit)| (limit.saturating_sub(used), limit)).min()
    }

    /// A file's content was changed: by its user, now.
    pub fn written(&self, n: &Node) -> Result<()> {
        Ok(self.tree().change_meta(n, |meta| self.filing.touch_content(meta, self.session()))?)
    }

    /// A file's content was read: by its user, now.
    pub fn was_read(&self, n: &Node) {
        self.filing.mark_read(n, self.session());
    }
}

/// Attributes with a name before them.
fn with_name(name: &[u8], mut attrs: Vec<Attribute>) -> Vec<Attribute> {
    attrs.insert(0, Attribute { kind: NAME, value: string_value(name) });
    attrs
}

impl Drop for Local {
    fn drop(&mut self) {
        if let Worker::User(s) | Worker::Service(s) = self.worker {
            self.filing.activity.end(&[s], None);
        }
    }
}
