//! The Filing service, program 10 versions 4 to 6 (SNSS 108605 for
//! version 6; the Courier declarations of versions 4 and 5 differ in the
//! credentials Logon takes, in AuthenticationError's arguments, and in
//! the procedures they have: SetService only in 4, RetrieveBytes and
//! ReplaceBytes from 5), over the shared folders (see `tree`).
//!
//! Everyone who logs on may do anything: access lists are given as
//! granting full access to all and kept as clients store them; locks and
//! timeouts are taken and given back but hold nothing.  Bulk data goes
//! only to and from immediate sinks and sources (the call's own
//! connection), as workstations use them.

pub mod activity;
pub mod attributes;
pub mod serial;
pub mod tree;

use super::authentication::{self, Credentials};
use super::Directory;
use crate::chs::Name;
use super::courier::{Aborted, Bulk, Finish, Malformed, Outcome, Reader, Reject, Writer, MAX_BULK};
use attributes::*;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tree::{Child, FileId, Meta, Node, Tree, User, NULL_ID};

pub const PROGRAM: u32 = 10;
pub const VERSIONS: (u16, u16) = (4, 6);
/// Seconds a session lasts without a call (what Continue tells).
const CONTINUANCE: u16 = 600;
/// The most sessions and open handles kept; the oldest go first.
const MAX_SESSIONS: usize = 256;
const MAX_HANDLES: usize = 4096;
/// How many files a search by file ID looks through.
const MAX_SEARCH: usize = 100_000;

/// The remote errors (with their arguments).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    AttributeType(Problem, u32),
    AttributeValue(Problem, u32),
    ControlType(Problem, u16),
    ControlValue(Problem, u16),
    ScopeType(u16, u16),
    ScopeValue(u16, u16),
    Access(AccessProblem),
    Authentication(authentication::Problem),
    Handle(HandleProblem),
    Insertion(InsertionProblem),
    Range(Problem),
    Service(ServiceProblem),
    Session,
    Space(SpaceProblem),
    Transfer(TransferProblem),
    Undefined(u16),
}

/// ArgumentProblem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Illegal = 0,
    Disallowed = 1,
    Unreasonable = 2,
    Unimplemented = 3,
    Duplicated = 4,
    Missing = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessProblem {
    AccessRightsInsufficient = 0,
    FileNotFound = 5,
    FileOpen = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleProblem {
    Invalid = 0,
    NullDisallowed = 1,
    DirectoryRequired = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionProblem {
    FileNotUnique = 1,
    LoopInHierarchy = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceProblem {
    ServiceFull = 1,
    ServiceUnavailable = 2,
    /// Filing 5 and 6 only.
    ServiceUnknown = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceProblem {
    /// The drawer's page limit.
    AllocationExceeded = 0,
    MediumFull = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferProblem {
    Aborted = 0,
    FormatIncorrect = 2,
    NoRendezvous = 3,
}

impl Fail {
    fn outcome(self, version: u16) -> Outcome {
        let mut w = Writer::default();
        let error = match self {
            Fail::AttributeType(p, t) => {
                w.word(p as u16).long(t);
                0
            }
            Fail::AttributeValue(p, t) => {
                w.word(p as u16).long(t);
                1
            }
            Fail::ControlType(p, t) => {
                w.word(p as u16).word(t);
                2
            }
            Fail::ControlValue(p, t) => {
                w.word(p as u16).word(t);
                3
            }
            Fail::ScopeType(p, t) => {
                w.word(p).word(t);
                4
            }
            Fail::ScopeValue(p, t) => {
                w.word(p).word(t);
                5
            }
            Fail::Access(p) => {
                w.word(p as u16);
                6
            }
            Fail::Authentication(p) => {
                w.word(p as u16);
                // Version 6 adds the secondary credentials type wanted.
                if version >= 6 {
                    w.word(0);
                }
                7
            }
            Fail::Handle(p) => {
                w.word(p as u16);
                9
            }
            Fail::Insertion(p) => {
                w.word(p as u16);
                10
            }
            Fail::Service(p) => {
                w.word(p as u16);
                11
            }
            Fail::Session => {
                w.word(0);
                12
            }
            Fail::Space(p) => {
                w.word(p as u16);
                13
            }
            Fail::Transfer(p) => {
                w.word(p as u16);
                14
            }
            Fail::Undefined(p) => {
                w.word(p);
                15
            }
            Fail::Range(p) => {
                w.word(p as u16);
                16
            }
        };
        Outcome::Abort { error, args: w.done() }
    }
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Fail {
        match e.kind() {
            io::ErrorKind::NotFound => Fail::Access(AccessProblem::FileNotFound),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Fail::Access(AccessProblem::AccessRightsInsufficient),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge => Fail::Space(SpaceProblem::MediumFull),
            io::ErrorKind::AlreadyExists => Fail::Insertion(InsertionProblem::FileNotUnique),
            _ => Fail::Undefined(0),
        }
    }
}

/// What a procedure did, before it is a Courier outcome.
enum Done {
    Return(Vec<u8>),
    Bulk(Vec<u8>, Vec<u8>),
    Receive(Box<dyn FnOnce(&Service, Vec<u8>) -> Result<Vec<u8>, Fail> + Send>),
    NoSuchProcedure,
}

type Result<T, E = Fail> = std::result::Result<T, E>;

/// A logged-on client.
struct Session {
    user: User,
    verifier: Vec<u16>,
    /// The volume logged on to.
    volume: u16,
}

/// The transient controls of an open handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Controls {
    lock: u16,
    timeout: u16,
}

struct Handle {
    node: Node,
    session: u32,
    controls: Controls,
}

#[derive(Default)]
struct State {
    sessions: HashMap<u32, Session>,
    handles: HashMap<u32, Handle>,
    next: u32,
    /// File IDs seen, where they were.
    ids: HashMap<FileId, Node>,
}

impl State {
    fn fresh(&mut self) -> u32 {
        loop {
            self.next = self.next.wrapping_add(0x0001_0003);
            if self.next != 0 && !self.sessions.contains_key(&self.next) && !self.handles.contains_key(&self.next) {
                return self.next;
            }
        }
    }
}

/// The file service.
pub struct Service {
    pub tree: Tree,
    dir: Arc<Directory>,
    state: Mutex<State>,
    /// The connections and statistics the activity commands show; the
    /// server's, kept while the service is put back on the network.
    pub activity: Arc<activity::Activity>,
}

fn handle_value(h: u32) -> [u16; 2] {
    [(h >> 16) as u16, h as u16]
}

fn read_handle(r: &mut Reader) -> Result<u32, Malformed> {
    r.long()
}

/// Controls as a call gives them.
fn read_controls(r: &mut Reader) -> Result<Result<Controls, Fail>, Malformed> {
    let n = r.word()?;
    let mut c = Controls::default();
    let mut seen = [false; 3];
    let mut fail = None;
    for _ in 0..n {
        let kind = r.word()?;
        let slot = seen.get_mut(usize::from(kind)).ok_or(Malformed)?;
        if *slot {
            fail.get_or_insert(Fail::ControlType(Problem::Duplicated, kind));
        }
        *slot = true;
        match kind {
            0 => {
                c.lock = r.word()?;
                if c.lock > 2 {
                    fail.get_or_insert(Fail::ControlValue(Problem::Illegal, 0));
                }
            }
            1 => c.timeout = r.word()?,
            _ => {
                // An access sequence: what the client means to do.
                r.words()?;
            }
        }
    }
    Ok(fail.map_or(Ok(c), Err))
}

/// A pathname: components split at unquoted `/`, each with a version
/// after an unquoted `!` (none: the highest); `'` quotes the next byte.
pub fn parse_pathname(p: &[u8]) -> Option<Vec<(Vec<u8>, u16)>> {
    let mut out = Vec::new();
    let mut name = Vec::new();
    let mut version: Option<Vec<u8>> = None;
    let mut i = 0;
    let mut push = |name: &mut Vec<u8>, version: &mut Option<Vec<u8>>| -> Option<()> {
        let v = match version.take() {
            None => VERSION_HIGHEST,
            Some(v) if v == b"+" => VERSION_HIGHEST,
            Some(v) if v == b"-" => VERSION_LOWEST,
            Some(v) => std::str::from_utf8(&v).ok()?.parse().ok()?,
        };
        if name.is_empty() {
            return None;
        }
        out.push((std::mem::take(name), v));
        Some(())
    };
    while i < p.len() {
        match p[i] {
            b'\'' => {
                i += 1;
                let c = *p.get(i)?;
                match &mut version {
                    Some(v) => v.push(c),
                    None => name.push(c),
                }
            }
            b'/' => push(&mut name, &mut version)?,
            b'!' if version.is_none() => version = Some(Vec::new()),
            c => match &mut version {
                Some(v) => v.push(c),
                None => name.push(c),
            },
        }
        i += 1;
    }
    if !name.is_empty() || version.is_some() {
        push(&mut name, &mut version)?;
    }
    Some(out)
}

fn quote_path_part(name: &[u8], out: &mut Vec<u8>) {
    for &c in name {
        if matches!(c, b'/' | b'!' | b'\'' | b'*' | b'#') {
            out.push(b'\'');
        }
        out.push(c);
    }
}

/// The version that `wanted` picks among `versions` (lowest, highest, or
/// that one).
fn pick(children: Vec<Child>, name: &[u8], wanted: u16) -> Option<Child> {
    let mut same: Vec<Child> = children.into_iter().filter(|c| c.name().eq_ignore_ascii_case(name)).collect();
    same.sort_by_key(Child::version);
    match wanted {
        VERSION_HIGHEST => same.pop(),
        VERSION_LOWEST => same.into_iter().next(),
        v => same.into_iter().find(|c| c.version() == v),
    }
}

/// Copy a host tree.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir(to)?;
        for e in std::fs::read_dir(from)?.flatten().take(tree::MAX_CHILDREN) {
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Bytes a file has, at most MAX_BULK.
fn read_content(p: &Path) -> Result<Vec<u8>> {
    let md = std::fs::metadata(p)?;
    if md.is_dir() {
        return Ok(Vec::new());
    }
    if md.len() > MAX_BULK as u64 {
        return Err(Fail::Space(SpaceProblem::MediumFull));
    }
    Ok(std::fs::read(p)?)
}

impl Service {
    pub fn new(tree: Tree, dir: Arc<Directory>) -> Service {
        Service { tree, dir, state: Mutex::new(State { next: (crate::store::now_unix() as u32) << 8, ..State::default() }), activity: Arc::default() }
    }

    pub fn with_activity(mut self, activity: Arc<activity::Activity>) -> Service {
        self.activity = activity;
        self
    }

    pub fn call(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
            return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
        }
        let mut r = Reader::new(args);
        let done = match self.serve(version, procedure, &mut r) {
            Ok(Ok(done)) => done,
            Ok(Err(fail)) => return fail.outcome(version),
            Err(Malformed) => return Outcome::Reject(Reject::InvalidArguments),
        };
        match done {
            Done::Return(b) => Outcome::Return(b),
            Done::NoSuchProcedure => Outcome::Reject(Reject::NoSuchProcedure),
            Done::Bulk(bulk, results) => Outcome::ReturnWithBulk { bulk, results },
            Done::Receive(then) => {
                let me = self.clone();
                Finish::outcome(move |got| match got {
                    Ok(data) => match then(&me, data) {
                        Ok(results) => Outcome::Return(results),
                        Err(f) => f.outcome(version),
                    },
                    Err(Aborted) => Fail::Transfer(TransferProblem::Aborted).outcome(version),
                })
            }
        }
    }

    /// The session a call names, checked; Err for one unknown or with the
    /// wrong verifier.
    fn session(&self, r: &mut Reader) -> Result<Result<u32>, Malformed> {
        let token = r.long()?;
        let verifier = r.words()?;
        let st = self.state.lock().unwrap();
        Ok(match st.sessions.get(&token) {
            None => Err(Fail::Session),
            Some(s) if !s.verifier.is_empty() && !verifier.is_empty() && s.verifier != verifier => {
                Err(Fail::Authentication(authentication::Problem::VerifierInvalid))
            }
            Some(_) => Ok(token),
        })
    }

    /// Fail unless the session's user has every right in `need` (as
    /// `volumes::rights` bits) to `n`: its drawer's access list says.
    fn require(&self, n: &Node, session: u32, need: u8) -> Result<()> {
        let Node::In { share, .. } = n else {
            // The root lists the drawers; nothing is made or changed there.
            return if need & !crate::volumes::rights::READ == 0 { Ok(()) } else { Err(Fail::Access(AccessProblem::AccessRightsInsufficient)) };
        };
        let Some(Some(p)) = self.tree.policy.get(*share) else { return Ok(()) };
        let [o, d, obj] = self.user(session);
        let who = Name::new(&obj, &d, &o);
        let mut have = 0;
        for (member, r) in &p.access {
            let m = Name::parse(member, &self.dir.server);
            let is = crate::chs::covers(&m, &who)
                || (!m.object.contains('*') && self.dir.db.is_member(&m, crate::chs::property::MEMBERS, crate::chs::property::MEMBERS, &who).is_ok_and(|(y, _)| y));
            if is {
                have |= r;
            }
        }
        if have & need == need { Ok(()) } else { Err(Fail::Access(AccessProblem::AccessRightsInsufficient)) }
    }

    /// Fail if `more` bytes would take a drawer past its page limit.
    fn room(&self, n: &Node, more: usize) -> Result<()> {
        let Node::In { share, .. } = n else { return Ok(()) };
        let Some(Some(p)) = self.tree.policy.get(*share) else { return Ok(()) };
        if p.page_limit == 0 {
            return Ok(());
        }
        let used = crate::volumes::pages_under(&p.dir);
        if used + (more as u64).div_ceil(512) > u64::from(p.page_limit) {
            return Err(Fail::Space(SpaceProblem::AllocationExceeded));
        }
        Ok(())
    }

    fn user(&self, session: u32) -> User {
        self.state.lock().unwrap().sessions.get(&session).map(|s| s.user.clone()).unwrap_or_default()
    }

    /// The file a handle names (the null handle: the root, if allowed).
    fn handle(&self, h: u32, session: u32, null_ok: bool) -> Result<Node> {
        if h == 0 {
            let volume = self.state.lock().unwrap().sessions.get(&session).map_or(0, |s| s.volume);
            return if null_ok { Ok(Node::Root(volume)) } else { Err(Fail::Handle(HandleProblem::NullDisallowed)) };
        }
        let st = self.state.lock().unwrap();
        match st.handles.get(&h) {
            Some(o) if o.session == session => Ok(o.node.clone()),
            _ => Err(Fail::Handle(HandleProblem::Invalid)),
        }
    }

    fn directory(&self, h: u32, session: u32) -> Result<Node> {
        let n = self.handle(h, session, true)?;
        if self.tree.is_dir(&n) { Ok(n) } else { Err(Fail::Handle(HandleProblem::DirectoryRequired)) }
    }

    fn open_handle(&self, node: Node, session: u32, controls: Controls) -> Result<Vec<u8>> {
        let mut st = self.state.lock().unwrap();
        if st.handles.len() >= MAX_HANDLES {
            return Err(Fail::Service(ServiceProblem::ServiceFull));
        }
        let h = st.fresh();
        let id = self.tree.file_id(&node);
        st.ids.insert(id, node.clone());
        st.handles.insert(h, Handle { node, session, controls });
        let v = handle_value(h);
        Ok(Writer::default().word(v[0]).word(v[1]).done())
    }

    /// Point open handles at a file's new place (after a move or rename),
    /// and forget handles on what was deleted.
    fn moved(&self, from: &Node, to: Option<&Node>) {
        let mut st = self.state.lock().unwrap();
        let under = |n: &Node| match (n, from) {
            (Node::In { share: a, rel: r }, Node::In { share: b, rel: f }) => a == b && r.starts_with(f),
            _ => false,
        };
        let remap = |n: &Node| -> Option<Node> {
            match (n, from, to) {
                (Node::In { rel, .. }, Node::In { rel: f, .. }, Some(Node::In { share, rel: t })) => {
                    let rest = rel.strip_prefix(f).ok()?;
                    Some(Node::In { share: *share, rel: if rest.as_os_str().is_empty() { t.clone() } else { t.join(rest) } })
                }
                _ => None,
            }
        };
        let mut drop = Vec::new();
        for (k, h) in st.handles.iter_mut() {
            if under(&h.node) {
                match remap(&h.node) {
                    Some(n) => h.node = n,
                    None => drop.push(*k),
                }
            }
        }
        for k in drop {
            st.handles.remove(&k);
        }
        st.ids.retain(|_, n| !under(n));
    }

    /// Find a file by its ID: those seen first, then a search.
    fn by_id(&self, id: FileId) -> Option<Node> {
        if let Some(n) = self.state.lock().unwrap().ids.get(&id).cloned() {
            if self.tree.path(&n).is_some_and(|p| p.exists()) && self.tree.file_id(&n) == id {
                return Some(n);
            }
        }
        if let Some(root) = self.tree.roots().find(|r| self.tree.file_id(r) == id) {
            return Some(root);
        }
        let mut stack: Vec<Node> = self.tree.roots().collect();
        let mut seen = 0;
        while let Some(dir) = stack.pop() {
            for c in self.tree.children(&dir) {
                seen += 1;
                if seen > MAX_SEARCH {
                    return None;
                }
                let Some(n) = self.tree.child_node(&dir, &c.host) else { continue };
                let cid = c.meta.id.unwrap_or_else(|| self.tree.file_id(&n));
                if cid == id {
                    self.state.lock().unwrap().ids.insert(id, n.clone());
                    return Some(n);
                }
                if c.is_dir {
                    stack.push(n);
                }
            }
        }
        None
    }

    fn child(&self, dir: &Node, name: &[u8], version: u16) -> Option<(Node, Child)> {
        let c = pick(self.tree.children(dir), name, version)?;
        Some((self.tree.child_node(dir, &c.host)?, c))
    }

    fn walk(&self, from: &Node, path: &[u8]) -> Result<Node> {
        let parts = parse_pathname(path).ok_or(Fail::AttributeValue(Problem::Illegal, PATHNAME))?;
        let mut at = from.clone();
        for (name, version) in parts {
            if !self.tree.is_dir(&at) {
                return Err(Fail::Access(AccessProblem::FileNotFound));
            }
            at = self.child(&at, &name, version).ok_or(Fail::Access(AccessProblem::FileNotFound))?.0;
        }
        Ok(at)
    }

    /// The file a set of identifying attributes names, from `dir`.
    fn identify(&self, dir: &Node, attrs: &[Attribute]) -> Result<Node> {
        let mut id = None;
        let mut parent = None;
        let mut name = None;
        let mut path = None;
        let mut version = VERSION_HIGHEST;
        let mut kind = None;
        for a in attrs {
            let bad = || Fail::AttributeValue(Problem::Illegal, a.kind);
            match a.kind {
                FILE_ID => id = Some(read_file_id(&a.value).map_err(|_| bad())?),
                PARENT_ID => parent = Some(read_file_id(&a.value).map_err(|_| bad())?),
                NAME => name = Some(read_string(&a.value).map_err(|_| bad())?),
                PATHNAME => path = Some(read_string(&a.value).map_err(|_| bad())?),
                VERSION => version = read_word(&a.value).map_err(|_| bad())?,
                TYPE => kind = Some(read_long(&a.value).map_err(|_| bad())?),
                t => return Err(Fail::AttributeType(Problem::Disallowed, t)),
            }
        }
        let parent_node = match parent {
            Some(NULL_ID) | None => None,
            Some(p) => Some(self.by_id(p).ok_or(Fail::Access(AccessProblem::FileNotFound))?),
        };
        let found = if let Some(id) = id {
            let n = self.by_id(id).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
            if parent_node.as_ref().is_some_and(|p| self.tree.parent(&n).as_ref() != Some(p)) {
                return Err(Fail::Access(AccessProblem::FileNotFound));
            }
            n
        } else {
            let base = parent_node.unwrap_or_else(|| dir.clone());
            match (path, name) {
                (Some(p), _) => self.walk(&base, &p)?,
                (None, Some(n)) => self.child(&base, &n, version).ok_or(Fail::Access(AccessProblem::FileNotFound))?.0,
                (None, None) => base,
            }
        };
        if let Some(t) = kind {
            if self.attribute(&found, TYPE, None).is_some_and(|v| read_long(&v).ok() != Some(t)) {
                return Err(Fail::Access(AccessProblem::FileNotFound));
            }
        }
        Ok(found)
    }

    fn pathname(&self, n: &Node) -> Vec<u8> {
        let mut parts = Vec::new();
        let mut at = n.clone();
        while let Some(p) = self.tree.parent(&at) {
            let host = match &at {
                Node::In { rel, .. } if rel.as_os_str().is_empty() => self.tree.volume(&at).unwrap_or("").to_string(),
                Node::In { rel, .. } => rel.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                Node::Root(_) => break,
            };
            let meta = if matches!(p, Node::Root(_)) { Meta::default() } else { self.tree.meta(&at) };
            parts.push((meta.name.clone().unwrap_or_else(|| host.into_bytes()), meta.version.unwrap_or(1)));
            at = p;
        }
        let mut out = Vec::new();
        for (k, (name, version)) in parts.iter().rev().enumerate() {
            if k > 0 {
                out.push(b'/');
            }
            quote_path_part(name, &mut out);
            out.extend_from_slice(format!("!{version}").as_bytes());
        }
        out
    }

    /// One attribute of a file; None if it has none of that type.
    fn attribute(&self, n: &Node, kind: u32, child: Option<&Child>) -> Option<Vec<u16>> {
        let owned;
        let c = match (child, n) {
            (Some(c), _) => Some(c),
            (None, Node::Root(_)) => None,
            (None, Node::In { rel, .. }) => {
                let path = self.tree.path(n)?;
                let md = std::fs::metadata(&path).ok()?;
                let host = if rel.as_os_str().is_empty() { self.tree.volume(n)?.to_string() } else { rel.file_name()?.to_string_lossy().into_owned() };
                owned = Child {
                    host,
                    path,
                    is_dir: md.is_dir(),
                    size: md.len(),
                    mtime: md.modified().map_or(0, |t| (t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + tree::XEROX_EPOCH) as u32),
                    meta: self.tree.meta(n),
                };
                Some(&owned)
            }
        };
        let is_dir = c.is_none_or(|c| c.is_dir);
        let server = || [self.dir.server.organization.clone(), self.dir.server.domain.clone(), self.dir.server.object.clone()];
        let m = c.map(|c| &c.meta);
        Some(match kind {
            CHECKSUM => vec![0xffff],
            CHILDREN_UNIQUELY_NAMED => bool_value(false),
            CREATED_BY => user_value(&m.and_then(|m| m.created_by.clone()).unwrap_or_else(server)),
            MODIFIED_BY => user_value(&m.and_then(|m| m.modified_by.clone()).unwrap_or_else(server)),
            READ_BY => user_value(&m.and_then(|m| m.read_by.clone()).unwrap_or_else(server)),
            CREATED_ON => long_value(m.and_then(|m| m.created_on).unwrap_or(c.map_or(0, |c| c.mtime))),
            MODIFIED_ON => long_value(m.and_then(|m| m.modified_on).unwrap_or(c.map_or(0, |c| c.mtime))),
            READ_ON => long_value(m.and_then(|m| m.read_on).unwrap_or(c.map_or(0, |c| c.mtime))),
            FILE_ID => self.tree.file_id(n).to_vec(),
            IS_DIRECTORY => bool_value(is_dir),
            IS_TEMPORARY => bool_value(m.is_some_and(|m| m.temporary)),
            NAME => string_value(&c.map_or_else(Vec::new, Child::name)),
            NUMBER_OF_CHILDREN => vec![if is_dir { self.tree.children(n).len().min(0xffff) as u16 } else { 0 }],
            ORDERING if is_dir => m.and_then(|m| m.extra.get(&ORDERING).cloned()).unwrap_or_else(|| Order::default().value()),
            PARENT_ID => self.tree.parent(n).map_or(NULL_ID, |p| self.tree.file_id(&p)).to_vec(),
            POSITION => long_value(m.and_then(|m| m.seq).unwrap_or(0)),
            DATA_SIZE => long_value(if is_dir { 0 } else { c.map_or(0, |c| c.size.min(u32::MAX as u64) as u32) }),
            STORED_SIZE => long_value(if is_dir { 0 } else { c.map_or(0, |c| (c.size.div_ceil(512) * 512).min(u32::MAX as u64) as u32) }),
            SUBTREE_SIZE => long_value(c.map_or(0, |c| if c.is_dir { 0 } else { c.size.min(u32::MAX as u64) as u32 })),
            SUBTREE_SIZE_LIMIT => long_value(u32::MAX),
            TYPE => long_value(m.and_then(|m| m.file_type).unwrap_or(if is_dir { T_DIRECTORY } else { T_UNSPECIFIED })),
            VERSION => vec![c.map_or(1, Child::version)],
            ACCESS_LIST => m.and_then(|m| m.extra.get(&ACCESS_LIST).cloned()).unwrap_or_else(open_access_list),
            DEFAULT_ACCESS_LIST if is_dir => m.and_then(|m| m.extra.get(&DEFAULT_ACCESS_LIST).cloned()).unwrap_or_else(open_access_list),
            PATHNAME => string_value(&self.pathname(n)),
            ORDERING | DEFAULT_ACCESS_LIST => return None,
            other => m?.extra.get(&other)?.clone(),
        })
    }

    fn attributes(&self, n: &Node, types: &[u32], child: Option<&Child>) -> Vec<Attribute> {
        let all = types == [ALL];
        let mut kinds: Vec<u32> = if all { INTERPRETED.to_vec() } else { types.to_vec() };
        if all {
            let extra = match child {
                Some(c) => c.meta.extra.keys().copied().collect::<Vec<_>>(),
                None => self.tree.meta(n).extra.keys().copied().collect(),
            };
            kinds.extend(extra.into_iter().filter(|k| !interpreted(*k)));
        }
        kinds.into_iter().filter_map(|k| Some(Attribute { kind: k, value: self.attribute(n, k, child)? })).collect()
    }

    /// Apply attributes a client gives (to a new file or one it changes).
    fn apply(&self, meta: &mut Meta, attrs: &[Attribute], creating: bool) -> Result<()> {
        for a in attrs {
            let bad = || Fail::AttributeValue(Problem::Illegal, a.kind);
            match a.kind {
                NAME => {
                    let n = read_string(&a.value).map_err(|_| bad())?;
                    if n.is_empty() || n.len() > 100 {
                        return Err(bad());
                    }
                    meta.name = Some(n);
                }
                VERSION => meta.version = Some(read_word(&a.value).map_err(|_| bad())?),
                TYPE => meta.file_type = Some(read_long(&a.value).map_err(|_| bad())?),
                CREATED_ON => meta.created_on = Some(read_long(&a.value).map_err(|_| bad())?),
                MODIFIED_ON => meta.modified_on = Some(read_long(&a.value).map_err(|_| bad())?),
                READ_ON => meta.read_on = Some(read_long(&a.value).map_err(|_| bad())?),
                CREATED_BY => meta.created_by = Some(read_user(&a.value).map_err(|_| bad())?),
                MODIFIED_BY => meta.modified_by = Some(read_user(&a.value).map_err(|_| bad())?),
                READ_BY => meta.read_by = Some(read_user(&a.value).map_err(|_| bad())?),
                IS_TEMPORARY => meta.temporary = read_word(&a.value).map_err(|_| bad())? != 0,
                ACCESS_LIST | DEFAULT_ACCESS_LIST | POSITION | ORDERING | CHILDREN_UNIQUELY_NAMED | SUBTREE_SIZE_LIMIT => {
                    if a.kind == ORDERING {
                        Order::from_value(&a.value).map_err(|_| bad())?;
                    }
                    meta.extra.insert(a.kind, a.value.clone());
                }
                IS_DIRECTORY | DATA_SIZE | CHECKSUM if creating => {}
                FILE_ID | PARENT_ID | PATHNAME | NUMBER_OF_CHILDREN | STORED_SIZE | SUBTREE_SIZE | IS_DIRECTORY | DATA_SIZE | CHECKSUM => {
                    return Err(Fail::AttributeType(Problem::Disallowed, a.kind));
                }
                t => {
                    if a.value.len() > 0x7fff {
                        return Err(Fail::Space(SpaceProblem::MediumFull));
                    }
                    meta.extra.insert(t, a.value.clone());
                }
            }
        }
        Ok(())
    }

    /// Make a file or directory in `dir` from attributes; its node.
    fn create(&self, dir: &Node, attrs: &[Attribute], session: u32, content: Option<&[u8]>) -> Result<Node> {
        if matches!(dir, Node::Root(_)) {
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        let is_dir = attrs.iter().find(|a| a.kind == IS_DIRECTORY).is_some_and(|a| a.value.first().is_some_and(|w| *w != 0))
            || attrs.iter().any(|a| a.kind == TYPE && read_long(&a.value) == Ok(T_DIRECTORY));
        let user = self.user(session);
        let now = tree::now();
        let mut meta = Meta { created_on: Some(now), modified_on: Some(now), created_by: Some(user.clone()), modified_by: Some(user), ..Meta::default() };
        self.apply(&mut meta, attrs, true)?;
        let name = meta.name.clone().ok_or(Fail::AttributeType(Problem::Missing, NAME))?;
        let siblings = self.tree.children(dir);
        let same: Vec<u16> = siblings.iter().filter(|c| c.name().eq_ignore_ascii_case(&name)).map(Child::version).collect();
        let version = match meta.version {
            None | Some(VERSION_HIGHEST) => same.iter().max().map_or(1, |v| v.saturating_add(1)),
            Some(v) if same.contains(&v) => return Err(Fail::Insertion(InsertionProblem::FileNotUnique)),
            Some(v) => v,
        };
        meta.version = Some(version);
        meta.seq = Some(siblings.iter().filter_map(|c| c.meta.seq).max().map_or(siblings.len() as u32, |s| s + 1));
        let host = self.tree.new_host_name(dir, &name, version).ok_or(Fail::Insertion(InsertionProblem::FileNotUnique))?;
        let node = self.tree.child_node(dir, &host).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let path = self.tree.path(&node).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        if is_dir {
            std::fs::create_dir(&path)?;
        } else {
            crate::fs::write_atomic(&path, content.unwrap_or(&[]))?;
        }
        if meta.name.as_deref() == Some(host.as_bytes()) {
            meta.name = None;
        }
        if version == 1 {
            meta.version = None;
        }
        if is_dir && meta.file_type == Some(T_DIRECTORY) {
            meta.file_type = None;
        }
        let rel = self.tree.rel(&node).map(Path::to_path_buf).unwrap_or_default();
        let id = tree::hashed_id(self.tree.volume(&node).unwrap_or(""), &rel);
        meta.id = Some(id);
        self.tree.set_meta(&node, meta)?;
        self.state.lock().unwrap().ids.insert(id, node.clone());
        Ok(node)
    }

    fn delete(&self, n: &Node) -> Result<()> {
        let path = self.tree.path(n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
        if matches!(self.tree.parent(n), Some(Node::Root(_))) {
            // A drawer is the user's folder on the host: never removed.
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        if path.is_dir() { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
        self.tree.set_meta(n, Meta::default())?;
        self.moved(n, None);
        Ok(())
    }

    /// Move or copy `n` into `dir`, with attributes changed; the new node.
    fn relocate(&self, n: &Node, dir: &Node, attrs: &[Attribute], copy: bool, session: u32) -> Result<Node> {
        if matches!(dir, Node::Root(_)) || matches!(self.tree.parent(n), Some(Node::Root(_)) | None) {
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        if let (Node::In { share: a, rel: r }, Node::In { share: b, rel: d }) = (n, dir) {
            if a == b && d.starts_with(r) {
                return Err(Fail::Insertion(InsertionProblem::LoopInHierarchy));
            }
        }
        let mut meta = self.tree.meta(n);
        let host_now = self.tree.rel(n).and_then(Path::file_name).map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
        let old_name = meta.name.clone().unwrap_or_else(|| host_now.clone().into_bytes());
        meta.name = Some(old_name);
        meta.version.get_or_insert(1);
        self.apply(&mut meta, attrs, false)?;
        let name = meta.name.clone().unwrap_or_default();
        let version = meta.version.unwrap_or(1);
        if pick(self.tree.children(dir), &name, version).is_some_and(|c| self.tree.child_node(dir, &c.host).as_ref() != Some(n)) {
            return Err(Fail::Insertion(InsertionProblem::FileNotUnique));
        }
        let host = self.tree.new_host_name(dir, &name, version).ok_or(Fail::Insertion(InsertionProblem::FileNotUnique))?;
        let to = self.tree.child_node(dir, &host).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let (from_path, to_path) = (self.tree.path(n).unwrap_or_default(), self.tree.path(&to).unwrap_or_default());
        if copy {
            copy_tree(&from_path, &to_path)?;
            let rel = self.tree.rel(&to).map(Path::to_path_buf).unwrap_or_default();
            meta.id = Some(tree::hashed_id(self.tree.volume(&to).unwrap_or(""), &rel));
            let user = self.user(session);
            meta.created_on = Some(tree::now());
            meta.created_by = Some(user);
        } else {
            if std::fs::rename(&from_path, &to_path).is_err() {
                // Across drawers on different host volumes.
                copy_tree(&from_path, &to_path)?;
                if from_path.is_dir() { std::fs::remove_dir_all(&from_path)? } else { std::fs::remove_file(&from_path)? }
            }
            meta.id = Some(self.tree.file_id(n));
            self.tree.set_meta(n, Meta::default())?;
            self.moved(n, Some(&to));
        }
        if meta.name.as_deref() == Some(host.as_bytes()) {
            meta.name = None;
        }
        if meta.version == Some(1) {
            meta.version = None;
        }
        self.tree.set_meta(&to, meta)?;
        Ok(to)
    }

    /// The children of `dir` a scope passes, in its order (to the scope's
    /// depth), with their nodes.
    fn select(&self, dir: &Node, scope: &Scope) -> Vec<(Node, Child)> {
        let order = Order::from_value(&self.attribute(dir, ORDERING, None).unwrap_or_default()).unwrap_or_default();
        let mut out = Vec::new();
        let mut stack = vec![(dir.clone(), 1u16)];
        while let Some((d, depth)) = stack.pop() {
            let mut kids: Vec<(Node, Child)> = self.tree.children(&d).into_iter().filter_map(|c| Some((self.tree.child_node(&d, &c.host)?, c))).collect();
            kids.sort_by(|(na, a), (nb, b)| {
                let (x, y) = (self.attribute(na, order.key, Some(a)), self.attribute(nb, order.key, Some(b)));
                let how = if interpreted(order.key) { Interpretation::of(order.key) } else { order.interpretation };
                let o = match (x, y) {
                    (Some(x), Some(y)) => how.compare(&x, &y).unwrap_or(std::cmp::Ordering::Equal),
                    (x, y) => x.is_some().cmp(&y.is_some()),
                };
                let o = o.then_with(|| a.version().cmp(&b.version()));
                if order.ascending { o } else { o.reverse() }
            });
            for (n, c) in kids {
                if c.is_dir && (scope.depth == 0xffff || depth < scope.depth) {
                    stack.push((n.clone(), depth + 1));
                }
                let pass = scope.filter.passes(&|k| self.attribute(&n, k, Some(&c)));
                if pass {
                    out.push((n, c));
                }
                if out.len() >= MAX_SEARCH {
                    break;
                }
            }
        }
        if scope.backward {
            out.reverse();
        }
        out.truncate(usize::from(scope.count));
        out
    }

    fn serve(&self, version: u16, procedure: u16, r: &mut Reader) -> Result<Result<Done>, Malformed> {
        macro_rules! session {
            () => {
                match self.session(r)? {
                    Ok(s) => {
                        self.activity.called(s, procedure);
                        s
                    }
                    Err(f) => return Ok(Err(f)),
                }
            };
        }
        macro_rules! try_ {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(f) => return Ok(Err(f)),
                }
            };
        }
        let empty = || Writer::default().done();
        Ok(Ok(match procedure {
            // Logon [service, credentials, verifier] -> session.
            0 => {
                let service = Name::read(r)?;
                let (kind, value) = (r.word()?, r.words()?);
                if version >= 6 {
                    // Secondary credentials: none, simple items, or encrypted.
                    match r.word()? {
                        0 => {}
                        1 => {
                            let n = r.word()?;
                            for _ in 0..n {
                                r.long()?;
                                r.words()?;
                            }
                        }
                        2 => {
                            r.words()?;
                        }
                        _ => return Err(Malformed),
                    }
                }
                let verifier = r.words()?;
                let creds = Credentials::from_parts(kind, &value, &verifier)?;
                // The volume named; with one volume, whatever name a client gives.
                let volume = match self.tree.volume_index(&service.object) {
                    Some(v) => v,
                    None if self.tree.volumes.len() <= 1 => 0,
                    None if version >= 5 => return Ok(Err(Fail::Service(ServiceProblem::ServiceUnknown))),
                    None => return Ok(Err(Fail::Service(ServiceProblem::ServiceUnavailable))),
                };
                let recipient = self.tree.volumes.get(usize::from(volume)).map_or_else(|| self.dir.server.clone(), |v| Name::parse(v, &self.dir.server));
                let agent = try_!(authentication::check_for(&self.dir, &creds, &recipient).map_err(Fail::Authentication));
                let who = agent.name.unwrap_or_else(|| self.dir.db.complete(&Name::default()));
                let user = [who.organization, who.domain, who.object];
                // A strong verifier differs on every call; simple ones repeat.
                let verifier_kept = if agent.conversation.is_some() { Vec::new() } else { verifier.clone() };
                let mut st = self.state.lock().unwrap();
                if st.sessions.len() >= MAX_SESSIONS {
                    // Forget the oldest session (the lowest token) and its handles.
                    if let Some(&old) = st.sessions.keys().min() {
                        st.sessions.remove(&old);
                        st.handles.retain(|_, h| h.session != old);
                        self.activity.closed(old);
                    }
                }
                let token = st.fresh();
                let shown = format!("{}:{}:{}", user[2], user[1], user[0]);
                let volume_name = self.tree.volumes.get(usize::from(volume)).cloned().unwrap_or_default();
                st.sessions.insert(token, Session { user, verifier: verifier_kept, volume });
                self.activity.opened(token, shown, volume_name);
                let mut w = Writer::default();
                w.long(token).words(&verifier);
                Done::Return(w.done())
            }
            // Logoff [session].
            1 => {
                let s = session!();
                let mut st = self.state.lock().unwrap();
                st.sessions.remove(&s);
                st.handles.retain(|_, h| h.session != s);
                self.activity.closed(s);
                Done::Return(empty())
            }
            // Open [attributes, directory, controls, session] -> file.
            2 => {
                let attrs = read_sequence(r)?;
                let dir = read_handle(r)?;
                let controls = read_controls(r)?;
                let s = session!();
                let controls = try_!(controls);
                let base = try_!(self.handle(dir, s, true));
                let n = try_!(self.identify(&base, &attrs));
                Done::Return(try_!(self.open_handle(n, s, controls)))
            }
            // Close [file, session].
            3 => {
                let h = read_handle(r)?;
                let s = session!();
                try_!(self.handle(h, s, false));
                self.state.lock().unwrap().handles.remove(&h);
                Done::Return(empty())
            }
            // Create [directory, attributes, controls, session] -> file.
            4 => {
                let dir = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let controls = read_controls(r)?;
                let s = session!();
                let controls = try_!(controls);
                let d = try_!(self.directory(dir, s));
                try_!(self.require(&d, s, crate::volumes::rights::ADD));
                let n = try_!(self.create(&d, &attrs, s, None));
                Done::Return(try_!(self.open_handle(n, s, controls)))
            }
            // Delete [file, session].
            5 => {
                let h = read_handle(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                try_!(self.require(&n, s, crate::volumes::rights::REMOVE));
                try_!(self.delete(&n));
                Done::Return(empty())
            }
            // GetControls [file, types, session] -> controls.
            6 => {
                let h = read_handle(r)?;
                let n = r.word()?;
                let types: Vec<u16> = (0..n).map(|_| r.word()).collect::<Result<_, _>>()?;
                let s = session!();
                try_!(self.handle(h, s, false));
                let c = self.state.lock().unwrap().handles.get(&h).map(|h| h.controls).unwrap_or_default();
                let mut w = Writer::default();
                w.word(types.len() as u16);
                for t in types {
                    match t {
                        0 => w.word(0).word(c.lock),
                        1 => w.word(1).word(c.timeout),
                        2 => w.word(2).word(1).word(0xffff),
                        t => return Ok(Err(Fail::ControlType(Problem::Illegal, t))),
                    };
                }
                Done::Return(w.done())
            }
            // ChangeControls [file, controls, session].
            7 => {
                let h = read_handle(r)?;
                let controls = read_controls(r)?;
                let s = session!();
                let controls = try_!(controls);
                try_!(self.handle(h, s, false));
                if let Some(o) = self.state.lock().unwrap().handles.get_mut(&h) {
                    o.controls = controls;
                }
                Done::Return(empty())
            }
            // GetAttributes [file, types, session] -> attributes.
            8 => {
                let h = read_handle(r)?;
                let types = read_types(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let mut w = Writer::default();
                write_sequence(&mut w, &self.attributes(&n, &types, None));
                Done::Return(w.done())
            }
            // ChangeAttributes [file, attributes, session].
            9 => {
                let h = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let owner = attrs.iter().any(|a| a.kind == ACCESS_LIST || a.kind == DEFAULT_ACCESS_LIST);
                try_!(self.require(&n, s, if owner { crate::volumes::rights::OWNER } else { crate::volumes::rights::WRITE }));
                let renames = attrs.iter().any(|a| a.kind == NAME || a.kind == VERSION);
                if renames {
                    let parent = try_!(self.tree.parent(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)));
                    try_!(self.relocate(&n, &parent, &attrs, false, s));
                } else {
                    let mut meta = self.tree.meta(&n);
                    try_!(self.apply(&mut meta, &attrs, false));
                    meta.modified_on = Some(tree::now());
                    try_!(self.tree.set_meta(&n, meta).map_err(Fail::from));
                }
                Done::Return(empty())
            }
            // Copy [file, destinationDirectory, attributes, controls, session] -> newFile.
            10 => {
                let h = read_handle(r)?;
                let dest = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let controls = read_controls(r)?;
                let s = session!();
                let controls = try_!(controls);
                let n = try_!(self.handle(h, s, false));
                let d = try_!(self.directory(dest, s));
                try_!(self.require(&n, s, crate::volumes::rights::READ));
                try_!(self.require(&d, s, crate::volumes::rights::ADD));
                let new = try_!(self.relocate(&n, &d, &attrs, true, s));
                Done::Return(try_!(self.open_handle(new, s, controls)))
            }
            // Move [file, destinationDirectory, attributes, session].
            11 => {
                let h = read_handle(r)?;
                let dest = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let d = try_!(self.directory(dest, s));
                try_!(self.require(&n, s, crate::volumes::rights::REMOVE));
                try_!(self.require(&d, s, crate::volumes::rights::ADD));
                try_!(self.relocate(&n, &d, &attrs, false, s));
                Done::Return(empty())
            }
            // Store [directory, attributes, controls, content, session] -> file.
            12 | 16 => {
                let dir = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let controls = read_controls(r)?;
                let source = r.bulk()?;
                let s = session!();
                let controls = try_!(controls);
                let d = try_!(self.directory(dir, s));
                try_!(self.require(&d, s, crate::volumes::rights::ADD));
                let serialized = procedure == 16;
                let finish = move |me: &Service, data: Vec<u8>| -> Result<Vec<u8>> {
                    me.room(&d, data.len())?;
                    let n = if serialized { serial::deserialize(me, &d, &attrs, &data, s)? } else { me.create(&d, &attrs, s, Some(&data))? };
                    me.open_handle(n, s, controls)
                };
                match source {
                    Bulk::Null => Done::Return(try_!(finish(self, Vec::new()))),
                    Bulk::Immediate => Done::Receive(Box::new(finish)),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            // Retrieve [file, content, session], Serialize [file, serializedFile, session].
            13 | 15 => {
                let h = read_handle(r)?;
                let sink = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                try_!(self.require(&n, s, crate::volumes::rights::READ));
                let data = if procedure == 15 {
                    try_!(serial::serialize(self, &n))
                } else {
                    try_!(read_content(&try_!(self.tree.path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)))))
                };
                if procedure == 13 {
                    let mut meta = self.tree.meta(&n);
                    meta.read_on = Some(tree::now());
                    meta.read_by = Some(self.user(s));
                    let _ = self.tree.set_meta(&n, meta);
                }
                match sink {
                    Bulk::Null => Done::Return(empty()),
                    Bulk::Immediate => Done::Bulk(data, empty()),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            // Replace [file, attributes, content, session].
            14 => {
                let h = read_handle(r)?;
                let attrs = read_sequence(r)?;
                let source = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                if self.tree.is_dir(&n) {
                    return Ok(Err(Fail::Access(AccessProblem::AccessRightsInsufficient)));
                }
                try_!(self.require(&n, s, crate::volumes::rights::WRITE));
                let finish = move |me: &Service, data: Vec<u8>| -> Result<Vec<u8>> {
                    me.room(&n, data.len())?;
                    let path = me.tree.path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
                    crate::fs::write_atomic(&path, &data)?;
                    let mut meta = me.tree.meta(&n);
                    me.apply(&mut meta, &attrs, false)?;
                    meta.modified_on = Some(tree::now());
                    meta.modified_by = Some(me.user(s));
                    me.tree.set_meta(&n, meta)?;
                    Ok(Vec::new())
                };
                match source {
                    Bulk::Null => Done::Return(try_!(finish(self, Vec::new()))),
                    Bulk::Immediate => Done::Receive(Box::new(finish)),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            // Find [directory, scope, controls, session] -> file.
            17 => {
                let dir = read_handle(r)?;
                let scope = read_scope(r)?;
                let controls = read_controls(r)?;
                let s = session!();
                let scope = try_!(scope.map_err(scope_fail));
                let controls = try_!(controls);
                let d = try_!(self.directory(dir, s));
                let found = self.select(&d, &Scope { count: 1, ..scope });
                let (n, _) = try_!(found.into_iter().next().ok_or(Fail::Access(AccessProblem::FileNotFound)));
                Done::Return(try_!(self.open_handle(n, s, controls)))
            }
            // List [directory, types, scope, listing, session].
            18 => {
                let dir = read_handle(r)?;
                let types = read_types(r)?;
                let scope = read_scope(r)?;
                let sink = r.bulk()?;
                let s = session!();
                let scope = try_!(scope.map_err(scope_fail));
                let d = try_!(self.directory(dir, s));
                let mut w = Writer::default();
                let hits = self.select(&d, &scope);
                {
                    let mut st = self.state.lock().unwrap();
                    for (n, c) in &hits {
                        let id = c.meta.id.unwrap_or_else(|| self.tree.file_id(n));
                        st.ids.insert(id, n.clone());
                    }
                }
                // One last segment of all the attribute sequences.
                w.word(1).word(hits.len().min(0xffff) as u16);
                for (n, c) in hits.iter().take(0xffff) {
                    write_sequence(&mut w, &self.attributes(n, &types, Some(c)));
                }
                match sink {
                    Bulk::Null => Done::Return(empty()),
                    Bulk::Immediate => Done::Bulk(w.done(), empty()),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            // Continue [session] -> continuance.
            19 => {
                session!();
                Done::Return(Writer::default().word(CONTINUANCE).done())
            }
            // UnifyAccessLists [directory, session]: every list is open.
            20 => {
                let dir = read_handle(r)?;
                let s = session!();
                try_!(self.directory(dir, s));
                Done::Return(empty())
            }
            // SetService [service, session] (version 4).
            21 if version == 4 => {
                Name::read(r)?;
                session!();
                Done::Return(empty())
            }
            // RetrieveBytes [file, range, sink, session].
            22 if version >= 5 => {
                let h = read_handle(r)?;
                let (first, count) = (r.long()?, r.long()?);
                let sink = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let data = try_!(read_content(&try_!(self.tree.path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)))));
                let start = first as usize;
                if start > data.len() {
                    return Ok(Err(Fail::Range(Problem::Unreasonable)));
                }
                let end = if count == u32::MAX { data.len() } else { start.saturating_add(count as usize).min(data.len()) };
                match sink {
                    Bulk::Null => Done::Return(empty()),
                    Bulk::Immediate => Done::Bulk(data[start..end].to_vec(), empty()),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            // ReplaceBytes [file, range, source, session].
            23 if version >= 5 => {
                let h = read_handle(r)?;
                let (first, count) = (r.long()?, r.long()?);
                let source = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                if self.tree.is_dir(&n) {
                    return Ok(Err(Fail::Access(AccessProblem::AccessRightsInsufficient)));
                }
                let finish = move |me: &Service, bytes: Vec<u8>| -> Result<Vec<u8>> {
                    let path = me.tree.path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
                    let mut data = read_content(&path)?;
                    let start = if first == u32::MAX { data.len() } else { first as usize };
                    if start > data.len() {
                        return Err(Fail::Range(Problem::Unreasonable));
                    }
                    let count = if count == u32::MAX { bytes.len() } else { count as usize };
                    let end = start.saturating_add(count);
                    if end > MAX_BULK {
                        return Err(Fail::Space(SpaceProblem::MediumFull));
                    }
                    if data.len() < end {
                        data.resize(end, 0);
                    }
                    let n_copy = bytes.len().min(count);
                    data[start..start + n_copy].copy_from_slice(&bytes[..n_copy]);
                    crate::fs::write_atomic(&path, &data)?;
                    let mut meta = me.tree.meta(&n);
                    meta.modified_on = Some(tree::now());
                    meta.modified_by = Some(me.user(s));
                    me.tree.set_meta(&n, meta)?;
                    Ok(Vec::new())
                };
                match source {
                    Bulk::Null => Done::Return(try_!(finish(self, Vec::new()))),
                    Bulk::Immediate => Done::Receive(Box::new(finish)),
                    Bulk::Elsewhere => return Ok(Err(Fail::Transfer(TransferProblem::NoRendezvous))),
                }
            }
            _ => Done::NoSuchProcedure,
        }))
    }

    /// The host path of a node, for tests and serialization.
    pub fn host_path(&self, n: &Node) -> Option<PathBuf> {
        self.tree.path(n)
    }
}

fn scope_fail(p: ScopeProblem) -> Fail {
    if p.value { Fail::ScopeValue(p.problem, p.kind) } else { Fail::ScopeType(p.problem, p.kind) }
}

#[cfg(test)]
mod tests;
