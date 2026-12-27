//! The PC File Service while it runs: the PCs' sessions, the files they
//! have open, and each request done on the server's volumes (Services 11.0
//! `PCProtocolControlImpl`, `PCProtocolSessionServerImpl` and
//! `PCFileOpsAImpl` to `CImpl`).
//!
//! What a PC may do is what its net share allows: the access lists of
//! drawers and folders are not looked at, since a PC has no user.

use super::names;
use super::sharing::{Opening, Program, Users};
use super::smb::{attributes as dos, Access, Answer, Creation, Device, Entry, Fail, From, Mode, Request, Resume, Sharing};
use super::{NetShare, Shares};
use crate::time::{HostZone, Shift};
use crate::xns::filing::attributes::{long_value, Attribute, CREATED_ON, TYPE};
use crate::xns::filing::local::Local;
use crate::xns::filing::tree::{Child, Node, XEROX_EPOCH};
use crate::xns::filing::{self, AccessProblem, InsertionProblem};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The attribute the service keeps a file's DOS attributes in.
const DOS_ATTRIBUTES: u32 = 0o10006;
/// What a PC says for no time.
const NO_TIME: u32 = u32::MAX;
/// The most files, net shares and searches one session may have at once.
const MAX_FILES: usize = 1000;
const MAX_TREES: usize = 100;
const MAX_SEARCHES: usize = 100;
/// The most calls remembered until their connection opens.
const MAX_CALLS: usize = 200;

/// The operations the statistics count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Operations {
    pub connects: u64,
    pub opens: u64,
    pub lists: u64,
    pub creates: u64,
    pub deletes: u64,
    pub stores: u64,
    pub retrievals: u64,
}

impl Operations {
    /// Each with its name, in the order Show Statistics gives them.
    pub fn lines(&self) -> [(u64, &'static str); 7] {
        [
            (self.connects, "Start Connection"),
            (self.opens, "Open"),
            (self.lists, "List"),
            (self.creates, "Create"),
            (self.deletes, "Delete"),
            (self.stores, "Store"),
            (self.retrievals, "Retrieval"),
        ]
    }

    fn count(&mut self, r: &Request) {
        let n = match r {
            Request::Connect { .. } => &mut self.connects,
            Request::Open { .. } => &mut self.opens,
            Request::Search { .. } => &mut self.lists,
            Request::MakeDirectory(_) | Request::Create { .. } => &mut self.creates,
            Request::RemoveDirectory(_) | Request::Delete { .. } => &mut self.deletes,
            Request::Write { .. } => &mut self.stores,
            Request::Read { .. } => &mut self.retrievals,
            _ => return,
        };
        *n += 1;
    }
}

/// What the service has done since a moment (Unix seconds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub since: i64,
    /// Those that are over.
    pub sessions: u64,
    /// Lengths of the sessions that ended, in seconds.
    pub shortest: Option<i64>,
    pub longest: i64,
    total: i64,
    pub operations: Operations,
}

impl Statistics {
    fn from_now() -> Statistics {
        Statistics { since: crate::store::now_unix(), ..Statistics::default() }
    }

    pub fn average(&self) -> i64 {
        i64::try_from(self.sessions).ok().filter(|&n| n > 0).map_or(0, |n| self.total / n)
    }
}

/// A PC's session, as Show Activity lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    pub name: String,
    /// Unix seconds.
    pub start: i64,
    pub last: i64,
}

/// An open file, as List Open Files lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFile {
    pub name: String,
    pub volume: String,
    pub pathname: String,
    pub locks: usize,
    pub users: Vec<String>,
}

/// A net share a session uses.
struct Tree {
    share: NetShare,
    volume: u16,
    root: Node,
}

/// A search a PC may go on with.
struct Search {
    tree: u16,
    dir: Node,
    found: Vec<Found>,
}

/// A file a search found.
#[derive(Clone)]
struct Found {
    name: Vec<u8>,
    attributes: u8,
    time: u32,
    size: u32,
}

struct Session {
    /// The PC's processor number.
    host: [u8; 6],
    active: Active,
    /// The name the PC called the service by.
    called: String,
    trees: BTreeMap<u16, Tree>,
    searches: BTreeMap<u16, Search>,
    /// The last number given to a net share, a file or a search.
    last_id: u16,
}

impl Session {
    /// A number nothing of the session's has.
    fn fresh(&mut self, taken: impl Fn(u16) -> bool) -> u16 {
        loop {
            self.last_id = self.last_id.wrapping_add(1);
            let id = self.last_id;
            if !matches!(id, 0 | u16::MAX) && !self.trees.contains_key(&id) && !self.searches.contains_key(&id) && !taken(id) {
                return id;
            }
        }
    }
}

/// A file that is open.
struct Held {
    handle: u32,
    volume: u16,
    users: Users,
    /// What each opening has done with it.
    uses: Vec<Use>,
}

/// One opening's use of a file.
struct Use {
    session: u32,
    file: u16,
    tree: u16,
    at: u32,
    read: bool,
    written: bool,
}

struct Inner {
    /// A PC's name by its processor, from its call to its connection.
    calls: Vec<([u8; 6], Call)>,
    sessions: BTreeMap<u32, Session>,
    files: Vec<Held>,
    all: Statistics,
    volumes: BTreeMap<String, Statistics>,
    next: u32,
}

/// Who a PC calls, and as whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub called: String,
    pub caller: String,
}

pub struct Service {
    pub name: String,
    most: usize,
    shares: Arc<Shares>,
    files: Local,
    inner: Mutex<Inner>,
    /// Another machine said that a name is its own.
    claimed: AtomicBool,
}

type Result<T, E = Fail> = std::result::Result<T, E>;

fn failed(f: filing::Fail) -> Fail {
    match f {
        filing::Fail::Access(AccessProblem::FileNotFound | AccessProblem::VolumeNotFound) => Fail::NotFound,
        filing::Fail::Access(AccessProblem::FileInUse | AccessProblem::FileOpen) => Fail::Sharing,
        filing::Fail::Access(_) => Fail::AccessDenied,
        filing::Fail::Insertion(InsertionProblem::FileNotUnique) => Fail::Exists,
        filing::Fail::Insertion(_) => Fail::AccessDenied,
        filing::Fail::Space(_) => Fail::DiskFull,
        _ => Fail::Other,
    }
}

/// The attributes DOS may keep of a file.
fn dos_attributes(c: &Child) -> u8 {
    if c.is_dir {
        return dos::DIRECTORY;
    }
    let kept = c.meta.extra.get(&DOS_ATTRIBUTES).and_then(|v| v.first()).map_or(0, |&w| w as u8);
    kept & !(dos::VOLUME | dos::DIRECTORY)
}

fn dos_attribute(attributes: u8) -> Attribute {
    Attribute { kind: DOS_ATTRIBUTES, value: vec![u16::from(attributes & !(dos::VOLUME | dos::DIRECTORY))] }
}

/// Whether a search or change for files with `asked` takes one with
/// `has`: hidden and system files and folders only if they are asked for.
fn asked_for(has: u8, asked: u8) -> bool {
    const SPECIAL: u8 = dos::HIDDEN | dos::SYSTEM | dos::DIRECTORY;
    has & SPECIAL & !asked == 0
}

/// When a file was made, as a PC counts it: seconds since 1970 by the
/// clock on the server's wall, or by its own when that is `clock` from it.
fn pc_time(clock: Shift, created: u32) -> u32 {
    let unix = i64::from(clock.out(created)) - XEROX_EPOCH;
    u32::try_from(unix + HostZone::at(unix).east).unwrap_or(0)
}

fn xerox_time(clock: Shift, pc: u32) -> Option<u32> {
    if matches!(pc, 0 | NO_TIME) {
        return None;
    }
    let wall = i64::from(pc);
    // The zone at that hour, looked for from the zone near it.
    let unix = wall - HostZone::at(wall).east;
    u32::try_from(wall - HostZone::at(unix).east + XEROX_EPOCH).ok().map(|t| clock.back(t))
}

fn time_of(clock: Shift, c: &Child) -> u32 {
    pc_time(clock, super::created_on(c))
}

fn size_of(c: &Child) -> u32 {
    if c.is_dir { 0 } else { u32::try_from(c.size).unwrap_or(u32::MAX) }
}

/// The type a new file gets from a PC's name for it (`PCFileOpsAImpl.10`).
fn file_type(name: &[u8]) -> u32 {
    let extension = name.iter().position(|&c| c == b'.').map_or(&[][..], |at| &name[at + 1..]);
    match extension {
        b"860" => 0o12000,
        b"IP" => 0o10411,
        b"SDC" => 0o10401,
        b"SRF" => 0o10415,
        b"SSS" => 0o10435,
        b"COM" | b"EXE" => 0,
        _ => 2,
    }
}

/// The children of a directory with the name PCs see each by, those with
/// none left out.
pub(super) fn listed(children: Vec<(Node, Child)>) -> Vec<(Node, Child, Vec<u8>)> {
    let mut newest: BTreeMap<Vec<u8>, u16> = BTreeMap::new();
    for (_, c) in &children {
        let v = newest.entry(c.name().to_ascii_uppercase()).or_default();
        *v = (*v).max(c.version());
    }
    children
        .into_iter()
        .filter_map(|(n, c)| {
            let version = c.version();
            let shown = names::shown(&c.name(), version, newest.get(&c.name().to_ascii_uppercase()) == Some(&version))?;
            Some((n, c, shown.into_bytes()))
        })
        .collect()
}

impl Service {
    pub(super) fn new(name: String, most: usize, shares: Arc<Shares>, files: Local) -> Service {
        let inner = Inner { calls: Vec::new(), sessions: BTreeMap::new(), files: Vec::new(), all: Statistics::from_now(), volumes: BTreeMap::new(), next: 0 };
        Service { name, most, shares, files, inner: Mutex::new(inner), claimed: AtomicBool::new(false) }
    }

    /// Another machine says that the name asked for is its own.
    pub(super) fn claim(&self) {
        self.claimed.store(true, Ordering::SeqCst);
    }

    pub(super) fn forget_claims(&self) {
        self.claimed.store(false, Ordering::SeqCst);
    }

    pub(super) fn is_claimed(&self) -> bool {
        self.claimed.load(Ordering::SeqCst)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remember a PC's call: its connection comes next.
    pub(super) fn called(&self, host: [u8; 6], call: Call) {
        let mut st = self.lock();
        st.calls.retain(|(h, _)| *h != host);
        if st.calls.len() >= MAX_CALLS {
            st.calls.remove(0);
        }
        st.calls.push((host, call));
    }

    /// A connection opens: a session for it, if the PC there called and
    /// there are not too many.
    pub(super) fn begin(&self, host: [u8; 6]) -> Option<u32> {
        let mut st = self.lock();
        let call = st.calls.iter().find(|(h, _)| *h == host)?.1.clone();
        if st.sessions.len() >= self.most {
            return None;
        }
        st.next += 1;
        let (id, now) = (st.next, crate::store::now_unix());
        let active = Active { name: call.caller, start: now, last: now };
        st.sessions.insert(id, Session { host, active, called: call.called, trees: BTreeMap::new(), searches: BTreeMap::new(), last_id: 0 });
        Some(id)
    }

    /// A session is over: what it has open is closed.
    pub(super) fn end(&self, session: u32) {
        let mut st = self.lock();
        self.close(&mut st, |o, _| o.by.session == session);
        let Some(s) = st.sessions.remove(&session) else { return };
        let length = (crate::store::now_unix() - s.active.start).max(0);
        let all = &mut st.all;
        all.sessions += 1;
        all.total += length;
        all.longest = all.longest.max(length);
        all.shortest = Some(all.shortest.map_or(length, |l| l.min(length)));
    }

    pub fn sessions(&self) -> Vec<Active> {
        self.lock().sessions.values().map(|s| s.active.clone()).collect()
    }

    /// The statistics of a volume, of all of them for None.
    pub fn statistics(&self, volume: Option<&str>) -> Statistics {
        let st = self.lock();
        match volume {
            None => st.all.clone(),
            Some(v) => st.volumes.get(&v.to_ascii_lowercase()).cloned().unwrap_or(Statistics { since: st.all.since, ..Statistics::default() }),
        }
    }

    pub fn reset_statistics(&self, volume: Option<&str>) {
        let mut st = self.lock();
        match volume {
            Some(v) => drop(st.volumes.insert(v.to_ascii_lowercase(), Statistics::from_now())),
            None => {
                st.volumes.clear();
                st.all = Statistics::from_now();
            }
        }
    }

    /// The PCs that use a net share.
    pub fn users(&self, share: &str) -> Vec<String> {
        let st = self.lock();
        st.sessions.values().filter(|s| s.trees.values().any(|t| t.share.name.eq_ignore_ascii_case(share))).map(|s| s.active.name.clone()).collect()
    }

    /// Take a net share away from the PCs that use it.
    pub fn disconnect(&self, share: &str) {
        let mut st = self.lock();
        let mut gone = Vec::new();
        for (id, s) in &mut st.sessions {
            s.trees.retain(|tree, t| {
                let stays = !t.share.name.eq_ignore_ascii_case(share);
                if !stays {
                    gone.push((*id, *tree));
                }
                stays
            });
        }
        self.close(&mut st, |o, tree| gone.contains(&(o.by.session, tree)));
    }

    pub fn open_files(&self) -> Vec<OpenFile> {
        let st = self.lock();
        let volumes = &self.files.tree().volumes;
        st.files
            .iter()
            .filter_map(|h| {
                let n = self.files.held(h.handle)?;
                let pathname = self.files.pathname(&n);
                let mut users: Vec<String> = h.users.openings().iter().filter_map(|o| Some(st.sessions.get(&o.by.session)?.active.name.clone())).collect();
                users.dedup();
                let name = pathname.rsplit('/').next().unwrap_or(&pathname).to_string();
                Some(OpenFile { name, volume: volumes.get(usize::from(h.volume))?.clone(), pathname, locks: h.users.locks(), users })
            })
            .collect()
    }

    /// Close a file for every PC that has it open; false if none has.
    pub fn close_file(&self, n: &Node) -> bool {
        let mut st = self.lock();
        let Some(at) = self.index(&st, n) else { return false };
        let handle = st.files[at].handle;
        st.files[at].users.close(|_| true);
        self.files.let_go(handle);
        st.files.remove(at);
        true
    }

    /// Where `n` is among the open files.
    fn index(&self, st: &Inner, n: &Node) -> Option<usize> {
        st.files.iter().position(|h| self.files.held(h.handle).as_ref() == Some(n))
    }

    /// Close the openings that `which` picks (by opening and net share).
    fn close(&self, st: &mut Inner, which: impl Fn(&Opening, u16) -> bool) {
        st.files.retain_mut(|h| {
            let gone: Vec<(u32, u16)> = h.uses.iter().filter(|u| h.users.openings().iter().any(|o| o.by.session == u.session && o.file == u.file && which(o, u.tree))).map(|u| (u.session, u.file)).collect();
            if gone.is_empty() {
                return true;
            }
            if let Some(n) = self.files.held(h.handle) {
                let of = |u: &&Use| gone.contains(&(u.session, u.file));
                // A file that cannot be dated keeps the date it had.
                if h.uses.iter().filter(of).any(|u| u.written) {
                    let _ = self.files.written(&n);
                }
                if h.uses.iter().filter(of).any(|u| u.read) {
                    self.files.was_read(&n);
                }
            }
            h.uses.retain(|u| !gone.contains(&(u.session, u.file)));
            let open = h.users.close(|o| gone.contains(&(o.by.session, o.file)));
            if !open {
                self.files.let_go(h.handle);
            } else if !h.users.writes() {
                let _ = self.files.hold_again(h.handle, false);
            }
            open
        });
    }

    /// Do what a program of a PC's asks.
    pub(super) fn answer(&self, by: Program, tree: u16, r: &Request) -> Result<Answer> {
        let mut st = self.lock();
        let st = &mut *st;
        let s = st.sessions.get_mut(&by.session).ok_or(Fail::Other)?;
        s.active.last = crate::store::now_unix();
        st.all.operations.count(r);
        match r {
            Request::Negotiate(dialect) => return Ok(Answer::Dialect(dialect.unwrap_or(0))),
            Request::Exit => {
                self.close(st, |o, _| o.by == by);
                return Ok(Answer::Done);
            }
            Request::Message => return Err(Fail::Other),
            Request::Connect { share, password, device } => return self.connect(st, by, share, password, *device),
            _ => {}
        }
        let place = s.trees.get(&tree).ok_or(Fail::BadTree)?;
        let volumes = &self.files.tree().volumes;
        if let Some(v) = volumes.get(usize::from(place.volume)) {
            st.volumes.entry(v.to_ascii_lowercase()).or_insert_with(|| Statistics { since: st.all.since, ..Statistics::default() }).operations.count(r);
        }
        let at = At { root: place.root.clone(), volume: place.volume, share: place.share.clone(), tree, clock: self.files.clock_of(s.host) };
        // The directory of the net share may have been deleted since.
        if !matches!(r, Request::Disconnect | Request::Close { .. }) && !self.files.tree().is_dir(&at.root) {
            return Err(Fail::BadDevice);
        }
        self.on_share(st, by, &at, r)
    }

    fn connect(&self, st: &mut Inner, by: Program, share: &[u8], password: &[u8], device: Device) -> Result<Answer> {
        let s = st.sessions.get_mut(&by.session).ok_or(Fail::Other)?;
        let path = share.strip_prefix(b"\\\\").ok_or(Fail::NotAllowed)?;
        let end = path.iter().position(|&c| c == b'\\').unwrap_or(path.len());
        if !path[..end].eq_ignore_ascii_case(s.called.as_bytes()) {
            return Err(Fail::NotAllowed);
        }
        let name: String = path.get(end + 1..).ok_or(Fail::NoSuchShare)?.iter().map(|&b| char::from(b)).collect();
        if device != Device::Disk {
            return Err(Fail::BadDevice);
        }
        let share = self.shares.named(&name).ok_or(Fail::NoSuchShare)?;
        if !share.password.eq_ignore_ascii_case(&String::from_iter(password.iter().map(|&b| char::from(b)))) {
            return Err(Fail::BadPassword);
        }
        if s.trees.len() >= MAX_TREES {
            return Err(Fail::Other);
        }
        let volume = self.files.tree().volume_fully_named(&share.volume).ok_or(Fail::NoSuchShare)?;
        let root = self.files.named(volume, &share.pathname).map_err(|_| Fail::NoSuchShare)?;
        let id = s.fresh(|_| false);
        s.trees.insert(id, Tree { share, volume, root });
        Ok(Answer::Connected(id))
    }

    fn on_share(&self, st: &mut Inner, by: Program, at: &At, r: &Request) -> Result<Answer> {
        let creates = |ok: bool| if ok { Ok(()) } else { Err(Fail::NotAllowed) };
        match *r {
            Request::Disconnect => {
                self.close(st, |o, tree| o.by.session == by.session && tree == at.tree);
                if let Some(s) = st.sessions.get_mut(&by.session) {
                    s.trees.remove(&at.tree);
                    s.searches.retain(|_, x| x.tree != at.tree);
                }
                Ok(Answer::Done)
            }
            Request::MakeDirectory(path) => {
                creates(at.share.rights.creates())?;
                let parts = names::path(path)?;
                let (name, dirs) = parts.split_last().ok_or(Fail::AccessDenied)?;
                let dir = self.directory(&at.root, dirs)?;
                if self.find(&dir, name).is_some() {
                    return Err(Fail::AccessDenied);
                }
                if !names::may_be_made(name) {
                    return Err(Fail::BadPath);
                }
                self.files.make_folder(&dir, name).map_err(failed)?;
                Ok(Answer::Done)
            }
            Request::RemoveDirectory(path) => {
                creates(at.share.rights.creates())?;
                let parts = names::path(path)?;
                if parts.is_empty() {
                    return Err(Fail::AccessDenied);
                }
                let n = self.directory(&at.root, &parts)?;
                if !self.files.children(&n).is_empty() {
                    return Err(Fail::AccessDenied);
                }
                self.files.delete(&n).map_err(failed)?;
                Ok(Answer::Done)
            }
            Request::CheckDirectory(path) => self.directory(&at.root, &names::path(path)?).map(|_| Answer::Done),
            Request::Open { mode, path, .. } => self.open(st, by, at, mode, path),
            Request::Create { how, attributes, time, path } => {
                creates(at.share.rights.creates())?;
                self.create(st, by, at, how, attributes, time, path)
            }
            Request::Close { file, time } => {
                let (held, using) = self.using(st, by.session, file)?;
                let changed = std::mem::take(&mut st.files[held].uses[using].written);
                let n = self.files.held(st.files[held].handle);
                if let (Some(n), true) = (&n, changed) {
                    self.files.written(n).map_err(failed)?;
                }
                if let (Some(n), Some(t)) = (&n, xerox_time(at.clock, time)) {
                    self.files.change(n, vec![Attribute { kind: CREATED_ON, value: long_value(t) }]).map_err(failed)?;
                }
                self.close(st, |o, _| o.by.session == by.session && o.file == file);
                Ok(Answer::Done)
            }
            Request::Flush => Ok(Answer::Done),
            Request::Delete { attributes, path } => {
                creates(at.share.rights.creates())?;
                self.delete(st, at, attributes, path)
            }
            Request::Rename { attributes, from, to } => {
                creates(at.share.rights.creates())?;
                self.rename(st, at, attributes, from, to)
            }
            Request::GetAttributes(path) => {
                let parts = names::path(path)?;
                let Some((_, c)) = self.file(&at.root, &parts)? else {
                    return Ok(Answer::Attributes { attributes: dos::DIRECTORY, time: 0, size: 0 });
                };
                Ok(Answer::Attributes { attributes: dos_attributes(&c), time: time_of(at.clock, &c), size: size_of(&c) })
            }
            Request::SetAttributes { attributes, time, path } => {
                if attributes & (dos::DIRECTORY | dos::VOLUME) != 0 {
                    return Err(Fail::AccessDenied);
                }
                creates(at.share.rights.creates() || attributes & (dos::HIDDEN | dos::SYSTEM | dos::READ_ONLY) == 0)?;
                let (n, c) = self.file(&at.root, &names::path(path)?)?.ok_or(Fail::AccessDenied)?;
                if c.is_dir {
                    return Err(Fail::AccessDenied);
                }
                self.unused(st, &n)?;
                let mut changes = vec![dos_attribute(attributes)];
                changes.extend(xerox_time(at.clock, time).map(|t| Attribute { kind: CREATED_ON, value: long_value(t) }));
                self.files.change(&n, changes).map_err(failed)?;
                Ok(Answer::Done)
            }
            Request::Read { file, count, at } => self.read(st, by, file, count, at),
            Request::Write { file, count, at, data } => self.write(st, by, file, count, at, data),
            Request::Lock { file, count, at } => {
                let (held, _) = self.using(st, by.session, file)?;
                st.files[held].users.lock(by, file, at, count)?;
                Ok(Answer::Done)
            }
            Request::Unlock { file, count, at } => {
                let (held, _) = self.using(st, by.session, file)?;
                st.files[held].users.unlock(by, file, at, count)?;
                Ok(Answer::Done)
            }
            Request::Seek { file, from, by: distance } => {
                let (held, using) = self.using(st, by.session, file)?;
                let end = self.node(&st.files[held]).and_then(|n| self.files.size(&n).map_err(failed))?;
                let here = &mut st.files[held].uses[using].at;
                *here = match from {
                    From::Start => distance,
                    From::Here => here.wrapping_add(distance),
                    From::End => (end as u32).wrapping_add(distance),
                };
                Ok(Answer::At(*here))
            }
            Request::DiskSpace => Ok(self.space(&at.root)),
            Request::Search { count, attributes, path, resume } => self.search(st, by.session, at, count, attributes, path, resume),
            Request::Print => Err(Fail::BadDevice),
            Request::Negotiate(_) | Request::Connect { .. } | Request::Exit | Request::Message => Err(Fail::Other),
        }
    }

    /// The child of a directory a PC calls `name`: one named so, the
    /// newest, else the first whose translated name is that.
    fn find(&self, dir: &Node, name: &[u8]) -> Option<(Node, Child)> {
        let mut children = self.files.children(dir);
        let own = children.iter().enumerate().filter(|(_, (_, c))| c.name().eq_ignore_ascii_case(name)).max_by_key(|(_, (_, c))| c.version()).map(|(i, _)| i);
        if let Some(i) = own {
            return Some(children.swap_remove(i));
        }
        listed(children).into_iter().find(|(_, _, shown)| shown.eq_ignore_ascii_case(name)).map(|(n, c, _)| (n, c))
    }

    /// The directory a path leads to.
    fn directory(&self, root: &Node, parts: &[Vec<u8>]) -> Result<Node> {
        parts.iter().try_fold(root.clone(), |dir, part| {
            let (n, c) = self.find(&dir, part).ok_or(Fail::BadPath)?;
            if c.is_dir { Ok(n) } else { Err(Fail::BadPath) }
        })
    }

    /// The file or folder a path leads to; None for the net share's own
    /// directory.
    fn file(&self, root: &Node, parts: &[Vec<u8>]) -> Result<Option<(Node, Child)>> {
        let Some((name, dirs)) = parts.split_last() else { return Ok(None) };
        let dir = self.directory(root, dirs)?;
        self.find(&dir, name).map(Some).ok_or(Fail::NotFound)
    }

    /// Fail if a PC has `n`, or a file in it, open.
    fn unused(&self, st: &Inner, n: &Node) -> Result<()> {
        let open = st.files.iter().any(|h| self.files.held(h.handle).is_some_and(|f| f.is_in(n)));
        if open { Err(Fail::Sharing) } else { Ok(()) }
    }

    fn node(&self, h: &Held) -> Result<Node> {
        self.files.held(h.handle).ok_or(Fail::BadHandle)
    }

    /// Where a session's open file is, and its use of it.
    fn using(&self, st: &Inner, session: u32, file: u16) -> Result<(usize, usize)> {
        st.files
            .iter()
            .enumerate()
            .find_map(|(i, h)| Some((i, h.uses.iter().position(|u| u.session == session && u.file == file)?)))
            .ok_or(Fail::BadHandle)
    }

    /// Open `n` once more, for `opening`, whose number is to be given.
    fn hold(&self, st: &mut Inner, at: &At, n: &Node, mut opening: Opening) -> Result<u16> {
        let session = opening.by.session;
        let files = &st.files;
        let taken = |id| files.iter().any(|h| h.uses.iter().any(|u| u.session == session && u.file == id));
        if files.iter().flat_map(|h| &h.uses).filter(|u| u.session == session).count() >= MAX_FILES {
            return Err(Fail::Other);
        }
        opening.file = st.sessions.get_mut(&session).ok_or(Fail::Other)?.fresh(taken);
        let using = Use { session, file: opening.file, tree: at.tree, at: 0, read: false, written: false };
        if let Some(i) = self.index(st, n) {
            let h = &mut st.files[i];
            h.users.open(opening)?;
            if h.users.writes() {
                if let Err(e) = self.files.hold_again(h.handle, true) {
                    h.users.close(|o| o.by.session == session && o.file == opening.file);
                    return Err(failed(e));
                }
            }
            h.uses.push(using);
        } else {
            let mut users = Users::default();
            users.open(opening)?;
            let handle = self.files.hold(n, opening.access.writes()).map_err(failed)?;
            st.files.push(Held { handle, volume: at.volume, users, uses: vec![using] });
        }
        Ok(opening.file)
    }

    fn open(&self, st: &mut Inner, by: Program, at: &At, mode: Mode, path: &[u8]) -> Result<Answer> {
        let rights = at.share.rights;
        let (n, c) = self.file(&at.root, &names::path(path)?)?.ok_or(Fail::AccessDenied)?;
        if c.is_dir {
            return Err(Fail::AccessDenied);
        }
        let attributes = dos_attributes(&c);
        let read_only = attributes & dos::READ_ONLY != 0;
        let granted = match (rights.reads(), rights.writes() && !read_only) {
            (true, true) => Access::Both,
            (false, true) => Access::Write,
            _ => Access::Read,
        };
        let (access, sharing) = match mode {
            Mode::Of(access, sharing) => {
                if (access.reads() && !rights.reads()) || (access.writes() && !rights.writes()) {
                    return Err(Fail::NotAllowed);
                }
                if access.writes() && read_only {
                    return Err(Fail::AccessDenied);
                }
                (access, sharing)
            }
            Mode::ControlBlock if !rights.reads() && read_only => return Err(Fail::AccessDenied),
            Mode::ControlBlock => (granted, Sharing::Compatible),
        };
        // A program that opens a file through control blocks again goes on
        // with the opening it has.
        let again = (mode == Mode::ControlBlock)
            .then(|| self.index(st, &n))
            .flatten()
            .and_then(|i| st.files[i].users.openings().iter().find(|o| o.by == by && o.sharing == Sharing::Compatible && o.access == access).map(|o| o.file));
        let file = match again {
            Some(file) => file,
            None => self.hold(st, at, &n, Opening { by, file: 0, access, sharing })?,
        };
        Ok(Answer::Opened { file, attributes, time: time_of(at.clock, &c), size: size_of(&c), access: granted })
    }

    fn create(&self, st: &mut Inner, by: Program, at: &At, how: Creation, attributes: u8, time: u32, path: &[u8]) -> Result<Answer> {
        if attributes & (dos::DIRECTORY | dos::VOLUME) != 0 {
            return Err(Fail::AccessDenied);
        }
        let mut parts = names::path(path)?;
        let name = match how {
            Creation::Temporary => {
                let dir = self.directory(&at.root, &parts)?;
                let first = self.files.now();
                let name = (0..1000u32).map(|n| format!("{:08X}", first.wrapping_add(n)).into_bytes()).find(|n| self.find(&dir, n).is_none());
                name.ok_or(Fail::CannotMake)?
            }
            Creation::Over | Creation::New => parts.pop().ok_or(Fail::AccessDenied)?,
        };
        let dir = self.directory(&at.root, &parts)?;
        let mut attrs = vec![dos_attribute(attributes | dos::ARCHIVE)];
        attrs.extend(xerox_time(at.clock, time).map(|t| Attribute { kind: CREATED_ON, value: long_value(t) }));
        let n = match self.find(&dir, &name) {
            Some(_) if how == Creation::New => return Err(Fail::Exists),
            Some((n, c)) => {
                let has = dos_attributes(&c);
                if c.is_dir || has & dos::READ_ONLY != 0 || !asked_for(has, attributes) {
                    return Err(Fail::AccessDenied);
                }
                self.unused(st, &n)?;
                self.files.set_size(&n, 0).and_then(|()| self.files.written(&n)).and_then(|()| self.files.change(&n, attrs)).map_err(failed)?;
                n
            }
            None if !names::may_be_made(&name) => return Err(Fail::BadPath),
            None => {
                attrs.push(Attribute { kind: TYPE, value: long_value(file_type(&name)) });
                self.files.make_file(&dir, &name, attrs).map_err(failed)?
            }
        };
        let file = self.hold(st, at, &n, Opening { by, file: 0, access: Access::Both, sharing: Sharing::Compatible })?;
        Ok(match how {
            Creation::Temporary => Answer::CreatedTemporary { file, name },
            Creation::Over | Creation::New => Answer::Created(file),
        })
    }

    /// The opening of a file for bytes from `at`, if it is for that and
    /// nobody else locked them.
    fn reach(&self, st: &Inner, by: Program, file: u16, at: u32, count: u32, for_it: fn(Access) -> bool) -> Result<(usize, usize, Node)> {
        let (held, using) = self.using(st, by.session, file)?;
        let h = &st.files[held];
        let o = h.users.openings().iter().find(|o| o.by.session == by.session && o.file == file).ok_or(Fail::BadHandle)?;
        if !for_it(o.access) {
            return Err(Fail::AccessDenied);
        }
        if count > 0 && !h.users.may_reach(by, at, count) {
            return Err(if o.sharing == Sharing::Compatible { Fail::LockedCompatible } else { Fail::Locked });
        }
        Ok((held, using, self.node(h)?))
    }

    fn read(&self, st: &mut Inner, by: Program, file: u16, count: u16, at: u32) -> Result<Answer> {
        let (held, using, n) = self.reach(st, by, file, at, count.into(), Access::reads)?;
        let data = self.files.read(&n, at.into(), count.into()).map_err(failed)?;
        let u = &mut st.files[held].uses[using];
        u.at = at.wrapping_add(data.len() as u32);
        u.read = true;
        Ok(Answer::Data(data))
    }

    fn write(&self, st: &mut Inner, by: Program, file: u16, count: u16, at: u32, data: &[u8]) -> Result<Answer> {
        let (held, using, n) = self.reach(st, by, file, at, count.into(), Access::writes)?;
        if count == 0 {
            // No bytes: the file ends there.
            self.files.set_size(&n, at.into()).map_err(failed)?;
        } else {
            self.files.write(&n, at.into(), data).map_err(failed)?;
        }
        let u = &mut st.files[held].uses[using];
        u.at = at.wrapping_add(count.into());
        u.written = true;
        Ok(Answer::Written(count))
    }

    /// The files in the directory of `path` that its last part, which may
    /// have wildcards, picks for a change; none of them read-only.
    fn picked(&self, at: &At, attributes: u8, path: &[u8]) -> Result<(Node, Vec<(Node, Child, Vec<u8>)>)> {
        let mut parts = names::path(path)?;
        let name = parts.pop().ok_or(Fail::AccessDenied)?;
        let dir = self.directory(&at.root, &parts)?;
        let found = if names::has_wildcards(&name) {
            listed(self.files.children(&dir)).into_iter().filter(|(_, c, shown)| !c.is_dir && names::matches(&name, shown)).collect()
        } else {
            self.find(&dir, &name).map(|(n, c)| (n, c, name)).into_iter().collect::<Vec<_>>()
        };
        let found: Vec<_> = found.into_iter().filter(|(_, c, _)| asked_for(dos_attributes(c) & !dos::DIRECTORY, attributes)).collect();
        if found.is_empty() {
            return Err(Fail::NotFound);
        }
        let changeable: Vec<_> = found.into_iter().filter(|(_, c, _)| dos_attributes(c) & dos::READ_ONLY == 0).collect();
        if changeable.is_empty() { Err(Fail::AccessDenied) } else { Ok((dir, changeable)) }
    }

    fn delete(&self, st: &Inner, at: &At, attributes: u8, path: &[u8]) -> Result<Answer> {
        for (n, c, _) in self.picked(at, attributes, path)?.1 {
            if c.is_dir {
                return Err(Fail::AccessDenied);
            }
            self.unused(st, &n)?;
            self.files.delete(&n).map_err(failed)?;
        }
        Ok(Answer::Done)
    }

    fn rename(&self, st: &Inner, at: &At, attributes: u8, from: &[u8], to: &[u8]) -> Result<Answer> {
        let mut parts = names::path(to)?;
        let pattern = parts.pop().ok_or(Fail::AccessDenied)?;
        let into = self.directory(&at.root, &parts)?;
        let (_, files) = self.picked(at, attributes, from)?;
        for (n, _, shown) in files {
            let name = names::renamed(&pattern, &shown);
            if !names::may_be_made(&name) {
                return Err(Fail::BadPath);
            }
            if self.find(&into, &name).is_some_and(|(other, _)| other != n) {
                return Err(Fail::AccessDenied);
            }
            self.unused(st, &n)?;
            self.files.rename(&n, &into, &name).map_err(failed)?;
        }
        Ok(Answer::Done)
    }

    /// The room on the net share's disk: that under the least page limit
    /// above its directory.  A volume has none of its own, so then it is
    /// the most DOS can be told of.
    fn space(&self, root: &Node) -> Answer {
        let units = |bytes: u64| u16::try_from(bytes / (16 * 512)).unwrap_or(u16::MAX);
        match self.files.least_room(root) {
            Some((free, limit)) => Answer::Space { units: units(limit), free: units(free) },
            None => Answer::Space { units: u16::MAX, free: u16::MAX },
        }
    }

    fn search(&self, st: &mut Inner, session: u32, at: &At, count: u16, attributes: u8, path: &[u8], resume: Option<Resume>) -> Result<Answer> {
        let s = st.sessions.get_mut(&session).ok_or(Fail::Other)?;
        let (key, first) = match resume {
            Some(r) => (r, usize::from(r.index) + 1),
            None => {
                let mut parts = names::path(path)?;
                let pattern = parts.pop().unwrap_or_else(|| b"????????.???".to_vec());
                let dir = self.directory(&at.root, &parts)?;
                if attributes == dos::VOLUME {
                    return self.label(at, &pattern);
                }
                let id = s.fresh(|_| false);
                if s.searches.len() >= MAX_SEARCHES {
                    s.searches.pop_first();
                }
                let found = self.find_all(at, &dir);
                s.searches.insert(id, Search { tree: at.tree, dir, found });
                (Resume { pattern: spread(&pattern), attributes, index: 0, search: id, client: [0; 5] }, 0)
            }
        };
        let search = s.searches.get(&key.search).filter(|x| x.tree == at.tree).ok_or(Fail::NoMoreFiles)?;
        if !self.files.tree().is_dir(&search.dir) {
            return Err(Fail::NoMoreFiles);
        }
        let pattern = gathered(&key.pattern);
        let entries: Vec<Entry> = search
            .found
            .iter()
            .enumerate()
            .skip(first)
            .filter(|(_, f)| asked_for(f.attributes, key.attributes) && names::matches(&pattern, &f.name))
            .take(count.into())
            .filter_map(|(i, f)| Some(Entry { resume: Resume { index: u16::try_from(i).ok()?, ..key }, attributes: f.attributes, time: f.time, size: f.size, name: f.name.clone() }))
            .collect();
        if entries.is_empty() {
            s.searches.remove(&key.search);
            return Err(Fail::NoMoreFiles);
        }
        Ok(Answer::Found(entries))
    }

    /// All a search in `dir` can find: the two entries DOS has in every
    /// directory but the top one, and the files.
    fn find_all(&self, at: &At, dir: &Node) -> Vec<Found> {
        let own = pc_time(at.clock, self.files.now());
        let dots = [&b"."[..], b".."].into_iter().filter(|_| *dir != at.root).map(|name| Found { name: name.to_vec(), attributes: dos::DIRECTORY, time: own, size: 0 });
        dots.chain(listed(self.files.children(dir)).into_iter().map(|(_, c, name)| Found { attributes: dos_attributes(&c), time: time_of(at.clock, &c), size: size_of(&c), name })).collect()
    }

    /// The volume's name, as a PC lists a disk's label.
    fn label(&self, at: &At, pattern: &[u8]) -> Result<Answer> {
        let tree = self.files.tree();
        let volume = tree.volumes.get(usize::from(at.volume)).map(|v| v.split(':').next().unwrap_or(v)).ok_or(Fail::NoMoreFiles)?;
        let mut name = names::latin(volume);
        name.truncate(11);
        if name.len() > 8 {
            name.insert(8, b'.');
        }
        if !names::may_be_made(&name) || !names::matches(pattern, &name) {
            return Err(Fail::NoMoreFiles);
        }
        // Nothing comes after it: search 0 is none.
        let resume = Resume { pattern: spread(pattern), attributes: dos::VOLUME, index: 0, search: 0, client: [0; 5] };
        Ok(Answer::Found(vec![Entry { resume, attributes: dos::VOLUME | dos::ARCHIVE, time: pc_time(at.clock, self.files.now()), size: 0, name }]))
    }
}

/// Where a request works.
struct At {
    root: Node,
    volume: u16,
    share: NetShare,
    tree: u16,
    /// How far the PC's clock is from the server's.
    clock: Shift,
}

/// A pattern as a directory entry holds a name, blanks after its parts and
/// `*` as so many `?`.
fn spread(pattern: &[u8]) -> [u8; 11] {
    let mut out = [b' '; 11];
    let at = pattern.iter().position(|&c| c == b'.').unwrap_or(pattern.len());
    let (stem, extension) = (&pattern[..at], pattern.get(at + 1..).unwrap_or_default());
    let (first, second) = out.split_at_mut(8);
    for (part, field) in [(stem, first), (extension, second)] {
        let star = part.iter().position(|&c| c == b'*');
        for (to, c) in field.iter_mut().zip(&part[..star.unwrap_or(part.len())]) {
            *to = *c;
        }
        if let Some(rest) = star.and_then(|from| field.get_mut(from..)) {
            rest.fill(b'?');
        }
    }
    out
}

/// The pattern again.
fn gathered(name: &[u8; 11]) -> Vec<u8> {
    let part = |b: &[u8]| b.iter().copied().filter(|&c| c != b' ').collect::<Vec<u8>>();
    let (stem, extension) = (part(&name[..8]), part(&name[8..]));
    if extension.is_empty() { stem } else { [stem, b".".to_vec(), extension].concat() }
}
