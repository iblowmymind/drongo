//! The working directory's remote commands, as on a Services 11 server
//! (ServerCmdsImpl): Set Remote Directory names a directory on a File
//! Service, `(Service:Domain:Organization)Drawer/Directory/...`; List,
//! Delete, Retrieve and Store work on it.  Show Files and Run Files work
//! on the working directory.
//!
//! A File Service of this server's (a coresident one) is reached
//! directly, its access lists and page limits as for any other session
//! of the user's; another server's through Filing, as the logged-on user,
//! found through the Clearinghouse.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, Name, PropertyProblem};
use crate::server::Run;
use crate::xns::authentication::Conversation;
use crate::xns::client::filing::{Failure, Filing, Handle, Identity};
use crate::xns::client::{clearinghouse, Error, Who};
use crate::xns::filing::attributes::{long_value, read_long, read_string, read_word, string_value, Attribute, CREATED_BY, CREATED_ON, DATA_SIZE, IS_DIRECTORY, MODIFIED_ON, NAME, TYPE, T_DIRECTORY, T_UNSPECIFIED, VERSION, VERSION_HIGHEST};
use crate::xns::courier::{Outcome as Answer, Reader};
use crate::xns::filing::local::{As, Local};
use crate::xns::filing::tree::{self, Child, Meta, Node, Tree};
use crate::xns::spool::Spool;
use std::path::Path;

const fn cmd(words: &'static str, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access: Access::Enabled, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Delete Files", delete_files),
    cmd("Delete Remote Files", delete_remote),
    cmd("List Files", list_files),
    cmd("List Remote Files", list_remote),
    cmd("Retrieve Files", retrieve),
    cmd("Run Files", run_files),
    cmd("Set Remote Directory", set_remote),
    cmd("Show Files", show_files),
    cmd("Store Files", store),
];

/// The most bytes of one file Show Files shows.
const MAX_SHOWN: u64 = 1 << 20;

/// A directory on a coresident File Service.
pub struct Found {
    /// The files, as the one the directory was reached for may use them.
    pub files: Local,
    pub dir: Node,
}

impl Found {
    fn node(&self, c: &Child) -> Result<Node, Why> {
        self.files.tree().child_node(&self.dir, &c.host).ok_or_else(missing)
    }
}

/// Why a File Service did not do something: the Executive's message, and
/// what the service answered where it was the one to refuse.
#[derive(Clone, Debug)]
pub struct Why {
    pub text: String,
    pub failure: Option<Failure>,
}

impl From<Failure> for Why {
    fn from(f: Failure) -> Why {
        Why { text: f.message().to_string(), failure: Some(f) }
    }
}

impl From<String> for Why {
    fn from(text: String) -> Why {
        Why { text, failure: None }
    }
}

impl From<&str> for Why {
    fn from(text: &str) -> Why {
        text.to_string().into()
    }
}

impl From<Why> for String {
    fn from(w: Why) -> String {
        w.text
    }
}

impl std::ops::Deref for Why {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// What Filing answers for a file that is not there (AccessError
/// `[fileNotFound]`).
fn missing() -> Why {
    Failure::Remote { error: 6, problem: 5 }.into()
}

/// InsertionError `[fileNotUnique]`, which here has words of its own.
fn exists() -> Why {
    Why { text: "A file by that name already exists in the directory.".into(), failure: Some(Failure::Remote { error: 10, problem: 1 }) }
}

/// What the File Service here refused, as another server's would say it.
fn refused(f: crate::xns::filing::Fail) -> Why {
    match f.outcome(5) {
        Answer::Abort { error, args } => Failure::Remote { error, problem: Reader::new(&args).word().unwrap_or(0) }.into(),
        _ => Failure::Protocol.into(),
    }
}

/// A remote directory, reached.
pub enum Place {
    Local(Found),
    /// On another server: the Filing session and the directory's handle.
    Remote { filing: Box<Filing>, dir: Handle },
}

/// Why a remote file was not copied: what its File Service said, or this
/// server's own disk.
pub enum Unread {
    There(String),
    Here(std::io::Error),
}

impl From<Failure> for Unread {
    fn from(f: Failure) -> Unread {
        match f {
            Failure::Net(Error::Unwritable(kind)) => Unread::Here(kind.into()),
            f => Unread::There(f.message().to_string()),
        }
    }
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unread::There(why) => f.write_str(why),
            Unread::Here(e) => e.fmt(f),
        }
    }
}

/// A file or directory in a remote directory.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub version: u16,
    /// Xerox time.
    pub created: u32,
    pub is_dir: bool,
    /// Bytes of content, the Filing file type and the last change (Xerox
    /// time).
    pub size: u64,
    pub file_type: u32,
    pub modified: u32,
    /// Who made it (`object:domain:organization`), if known.
    pub created_by: String,
    local: Option<Child>,
}

/// A Courier Clearinghouse name (organization, domain, object) as
/// `object:domain:organization`.
fn name_value(v: &[u16]) -> Option<String> {
    let mut parts = Vec::new();
    let mut at = 0;
    for _ in 0..3 {
        let n = usize::from(*v.get(at)?);
        let words = v.get(at + 1..at + 1 + n.div_ceil(2))?;
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).take(n).collect();
        parts.push(String::from_utf8_lossy(&bytes).into_owned());
        at += 1 + n.div_ceil(2);
    }
    Some(format!("{}:{}:{}", parts[2], parts[1], parts[0]))
}

impl Entry {
    fn from_child(c: Child) -> Entry {
        let file_type = c.meta.file_type.unwrap_or(if c.is_dir { T_DIRECTORY } else { T_UNSPECIFIED });
        Entry {
            name: String::from_utf8_lossy(&c.name()).into_owned(),
            version: c.version(),
            created: c.meta.created_on.unwrap_or(c.mtime),
            is_dir: c.is_dir,
            size: c.size,
            file_type,
            modified: c.meta.modified_on.unwrap_or(c.mtime),
            created_by: c.meta.created_by.as_ref().map(|u| format!("{}:{}:{}", u[2], u[1], u[0])).unwrap_or_default(),
            local: Some(c),
        }
    }

    fn from_attributes(attrs: &[Attribute]) -> Option<Entry> {
        let get = |k: u32| attrs.iter().find(|a| a.kind == k).map(|a| a.value.as_slice());
        Some(Entry {
            name: String::from_utf8_lossy(&read_string(get(NAME)?).ok()?).into_owned(),
            version: get(VERSION).and_then(|v| read_word(v).ok()).unwrap_or(1),
            created: get(CREATED_ON).and_then(|v| read_long(v).ok()).unwrap_or(0),
            is_dir: get(IS_DIRECTORY).and_then(|v| read_word(v).ok()).is_some_and(|b| b != 0),
            size: get(DATA_SIZE).and_then(|v| read_long(v).ok()).map_or(0, u64::from),
            file_type: get(TYPE).and_then(|v| read_long(v).ok()).unwrap_or(T_UNSPECIFIED),
            modified: get(MODIFIED_ON).and_then(|v| read_long(v).ok()).unwrap_or(0),
            created_by: get(CREATED_BY).and_then(name_value).unwrap_or_default(),
            local: None,
        })
    }
}

impl Place {
    /// Everything in the directory, every version.
    pub fn entries(&mut self) -> Result<Vec<Entry>, Why> {
        match self {
            Place::Local(f) => {
                f.files.may_list(&f.dir).map_err(refused)?;
                Ok(f.files.tree().children(&f.dir).into_iter().map(Entry::from_child).collect())
            }
            Place::Remote { filing, dir } => {
                let v = filing.list(*dir, &[NAME, VERSION, CREATED_ON, IS_DIRECTORY, DATA_SIZE, TYPE, MODIFIED_ON, CREATED_BY]).map_err(Why::from)?;
                Ok(v.iter().filter_map(|a| Entry::from_attributes(a)).collect())
            }
        }
    }

    /// The entries whose names match `pattern`.
    pub fn matching(&mut self, pattern: &str) -> Result<Vec<Entry>, Why> {
        Ok(self.entries()?.into_iter().filter(|e| crate::chs::matches(pattern, &e.name)).collect())
    }

    /// The highest version of the file `name` (any case).
    pub fn highest(&mut self, name: &str) -> Option<Entry> {
        self.entries().ok()?.into_iter().filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(name)).max_by_key(|e| e.version)
    }

    pub fn read(&mut self, e: &Entry) -> Result<Vec<u8>, Why> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => {
                f.files.may_read(&f.node(c)?).map_err(refused)?;
                std::fs::read(&c.path).map_err(|e| Why::from(e.to_string()))
            }
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(Why::from)?;
                let r = filing.retrieve(h).map_err(Why::from);
                let _ = filing.close(h);
                r
            }
            (Place::Local(_), None) => Err(missing()),
        }
    }

    /// Copy a file's content to the host file `to`, whatever its size.
    pub fn read_to(&mut self, e: &Entry, to: &Path) -> Result<(), Unread> {
        let mut copy = Spool::create(to.parent().unwrap_or(Path::new("."))).map_err(Unread::Here)?;
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => {
                let node = f.node(c).map_err(|e| Unread::There(e.text))?;
                f.files.may_read(&node).map_err(|e| Unread::There(refused(e).text))?;
                let mut from = std::fs::File::open(&c.path).map_err(|e| Unread::There(e.to_string()))?;
                std::io::copy(&mut from, &mut copy).map_err(Unread::Here)?;
            }
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version)?;
                let r = filing.retrieve_to(h, &mut copy);
                let _ = filing.close(h);
                r?;
            }
            (Place::Local(_), None) => return Err(Unread::There(missing().text)),
        }
        copy.keep(to).map_err(Unread::Here)
    }

    /// Put `data` in place of a file's content (Filing's Replace): it takes
    /// the right to write the file, but not to add or remove any.
    pub fn replace(&mut self, e: &Entry, data: &[u8]) -> Result<(), Why> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => f.files.replace(&f.node(c)?, data).map_err(refused),
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(Why::from)?;
                let r = filing.replace(h, data).map_err(Why::from);
                let _ = filing.close(h);
                r
            }
            (Place::Local(_), None) => Err(missing()),
        }
    }

    pub fn delete(&mut self, e: &Entry) -> Result<(), Why> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => f.files.delete(&f.node(c)?).map_err(refused),
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(Why::from)?;
                filing.delete(h).map_err(Why::from)
            }
            (Place::Local(_), None) => Err(missing()),
        }
    }

    /// Put `data` in the directory as a new version of `name`, created on
    /// `created` (Xerox time) by `who`; then keep at most `keep` versions
    /// of it (0: all).  Err says why not.
    pub fn store_version(&mut self, name: &str, data: &[u8], created: u32, who: Option<tree::User>, keep: usize) -> Result<(), Why> {
        self.store_typed(name, data, created, who, None)?;
        if keep == 0 {
            return Ok(());
        }
        self.keep_newest(name, keep)
    }

    /// Delete all but the `keep` newest versions of the file `name`.
    pub fn keep_newest(&mut self, name: &str, keep: usize) -> Result<(), Why> {
        let mut same: Vec<Entry> = self.entries()?.into_iter().filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(name)).collect();
        same.sort_by_key(|e| e.version);
        for old in same.iter().take(same.len().saturating_sub(keep)) {
            self.delete(old)?;
        }
        Ok(())
    }

    /// Put `data` in the directory as a new version of `name`, of Filing
    /// type `file_type` (unspecified when None).
    pub fn store_typed(&mut self, name: &str, data: &[u8], created: u32, who: Option<tree::User>, file_type: Option<u32>) -> Result<(), Why> {
        match self {
            Place::Local(f) => store_local(f, name, data, created, who, file_type),
            Place::Remote { filing, dir } => {
                let mut attrs = vec![Attribute { kind: NAME, value: string_value(name.as_bytes()) }, Attribute { kind: CREATED_ON, value: long_value(created) }];
                if let Some(t) = file_type {
                    attrs.push(Attribute { kind: TYPE, value: long_value(t) });
                }
                let h = filing.store(*dir, &attrs, data).map_err(Why::from)?;
                let _ = filing.close(h);
                Ok(())
            }
        }
    }

    /// Make a file in the directory with these attributes, as Filing's
    /// Store does.
    pub fn store(&mut self, attrs: &[Attribute], data: &[u8]) -> Result<(), Why> {
        match self {
            Place::Local(f) => {
                let mut content = f.files.receive(&f.dir).map_err(refused)?;
                content.write(data).map_err(|e| Why::from(e.to_string()))?;
                f.files.store(&f.dir, attrs, Some(content)).map(|_| ()).map_err(refused)
            }
            Place::Remote { filing, dir } => {
                let h = filing.store(*dir, attrs, data)?;
                let _ = filing.close(h);
                Ok(())
            }
        }
    }

    /// An attribute of a file in the directory, if it has it.
    pub fn attribute(&mut self, e: &Entry, kind: u32) -> Option<Vec<u16>> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => f.files.attribute(&f.node(c).ok()?, kind, Some(c)),
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).ok()?;
                let got = filing.attributes(h, &[kind]);
                let _ = filing.close(h);
                got.ok()?.into_iter().find(|a| a.kind == kind).map(|a| a.value)
            }
            (Place::Local(_), None) => None,
        }
        .filter(|v| !v.is_empty())
    }

    /// Make a directory `name` in this one.
    pub fn make_dir(&mut self, name: &str, who: Option<tree::User>) -> Result<(), Why> {
        if let Place::Local(f) = self {
            if child(&f.files.tree(), &f.dir, name.as_bytes()).is_some() {
                return Err(exists());
            }
        }
        self.make_dir_beside(name, who)
    }

    /// Make a directory, as another version where the name is taken.
    pub fn make_dir_beside(&mut self, name: &str, who: Option<tree::User>) -> Result<(), Why> {
        let version = match self {
            Place::Local(_) => self.entries()?.iter().filter(|e| e.name.eq_ignore_ascii_case(name)).map(|e| e.version).max().map_or(1, |v| v.saturating_add(1)),
            Place::Remote { .. } => 1,
        };
        match self {
            Place::Local(f) => {
                f.files.may_add(&f.dir, 0).map_err(refused)?;
                let tree = f.files.tree();
                let _held = tree.hold(&[&f.dir]);
                let host = tree.new_host_name(&f.dir, name.as_bytes(), version, true, None).ok_or_else(exists)?;
                let dir = tree.path(&f.dir).ok_or("A directory is required for that operation.")?;
                std::fs::create_dir(dir.join(&host)).map_err(|e| Why::from(e.to_string()))?;
                let now = f.files.now();
                let meta = Meta { name: Tree::name_beside(&host, name.as_bytes().to_vec()), file_type: Some(T_DIRECTORY), created_on: Some(now), modified_on: Some(now), created_by: who.clone(), modified_by: who, ..Meta::default() };
                let node = tree.child_node(&f.dir, &host).ok_or_else(missing)?;
                tree.set_meta(&node, meta).map_err(|e| Why::from(e.to_string()))
            }
            Place::Remote { filing, dir } => {
                let attrs = [
                    Attribute { kind: NAME, value: string_value(name.as_bytes()) },
                    Attribute { kind: IS_DIRECTORY, value: vec![0, 1] },
                    Attribute { kind: TYPE, value: long_value(T_DIRECTORY) },
                ];
                let h = filing.store(*dir, &attrs, &[]).map_err(Why::from)?;
                let _ = filing.close(h);
                Ok(())
            }
        }
    }

    /// Delete a directory and everything in it.
    pub fn delete_dir(&mut self, e: &Entry) -> Result<(), Why> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => f.files.delete(&f.node(c)?).map_err(refused),
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(Why::from)?;
                filing.delete(h).map_err(Why::from)
            }
            (Place::Local(_), None) => Err(missing()),
        }
    }

    /// A file or directory with everything in it, in Filing's serialized
    /// form (Filing's Serialize).
    pub fn serialize(&mut self, e: &Entry) -> Result<Vec<u8>, Why> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => {
                f.files.serialize(&f.node(c)?).map_err(refused)
            }
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(Why::from)?;
                let r = filing.serialize(h).map_err(Why::from);
                let _ = filing.close(h);
                r
            }
            (Place::Local(_), None) => Err(missing()),
        }
    }

    /// Make a serialized file in the directory (Filing's Deserialize),
    /// named `name` when given.
    pub fn deserialize(&mut self, name: Option<&str>, data: &[u8]) -> Result<(), Why> {
        let over: Vec<Attribute> = name.map(|n| Attribute { kind: NAME, value: string_value(n.as_bytes()) }).into_iter().collect();
        self.deserialize_with(&over, data)
    }

    /// Make a serialized file with these attributes in place of its own.
    pub fn deserialize_with(&mut self, over: &[Attribute], data: &[u8]) -> Result<(), Why> {
        match self {
            Place::Local(f) => f.files.deserialize(&f.dir, over, data).map(|_| ()).map_err(refused),
            Place::Remote { filing, dir } => {
                let h = filing.deserialize(*dir, over, data).map_err(Why::from)?;
                let _ = filing.close(h);
                Ok(())
            }
        }
    }

    /// Done with the directory: log off another server's File Service.
    pub fn finish(self) {
        if let Place::Remote { filing, .. } = self {
            filing.logoff();
        }
    }
}

fn store_local(f: &Found, name: &str, data: &[u8], created: u32, who: Option<tree::User>, file_type: Option<u32>) -> Result<(), Why> {
    f.files.may_add(&f.dir, data.len() as u64).map_err(refused)?;
    let tree = f.files.tree();
    let _held = tree.hold(&[&f.dir]);
    let version = child(&tree, &f.dir, name.as_bytes()).map_or(1, |c| c.version().saturating_add(1));
    let host = tree.new_host_name(&f.dir, name.as_bytes(), version, false, None).ok_or_else(exists)?;
    let dir = tree.path(&f.dir).ok_or("A directory is required for that operation.")?;
    crate::fs::write_atomic(&dir.join(&host), data).map_err(|e| Why::from(e.to_string()))?;
    let meta = Meta {
        name: Tree::name_beside(&host, name.as_bytes().to_vec()),
        file_type,
        created_on: Some(created),
        modified_on: Some(f.files.now()),
        created_by: who.clone(),
        modified_by: who,
        ..Meta::default()
    };
    let node = tree.child_node(&f.dir, &host).ok_or_else(missing)?;
    tree.set_meta(&node, meta).map_err(|e| Why::from(e.to_string()))
}

/// This server's File Service over `tree`, for work done on the server's
/// own behalf (the Executive, the management API).
pub(crate) fn filing_over(server: &crate::server::Server, tree: Tree) -> crate::xns::filing::Service {
    let dir = crate::xns::Directory {
        db: server.chs.clone(),
        server: Name::parse(&server.name(), &Name::default()),
        address: server.courier_address(),
        clock_offset: server.clock_offset(),
        shift: crate::time::Shift::NONE,
        counters: std::sync::Arc::default(),
    };
    crate::xns::filing::Service::new(tree, std::sync::Arc::new(dir))
}

/// Find `path` as the session's user.
pub fn resolve(s: &Session, path: &str) -> Result<Place, Unreached> {
    resolve_for(&s.server, s.user(), path)
}

/// Who a directory is reached for: whose credentials another server's File
/// Service is given.
#[derive(Clone, Copy)]
pub enum Caller<'a> {
    /// A user; None for this server's own jobs, which its own File Service
    /// asks nothing and another's takes as nobody's.
    User(Option<&'a super::User>),
    /// This server itself, with its own strong credentials; its own File
    /// Service looks at the access lists for it as another's does.
    Server,
}

/// Why a directory can't be had.
#[derive(Debug)]
pub enum Unreached {
    /// Not a pathname, or not a service's name.
    Malformed(&'static str),
    /// The File Service here is stopped.
    Stopped,
    /// No Clearinghouse gives its address: what this server's own said.
    Unknown(chs::Error),
    /// This server has no key for it, so no credentials it would take.
    NoKey,
    NotFound,
    NotADirectory,
    Filing(Failure),
}

impl std::fmt::Display for Unreached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl Unreached {
    /// The Services Executive's message for it (Services 11.2
    /// `MsgOpsBImpl`, with `NSFilingControlBImpl`'s errors for a service
    /// the Clearinghouse does not give).
    pub fn message(&self) -> &'static str {
        match self {
            Unreached::Malformed(why) => why,
            Unreached::Stopped => "Service unavailable.",
            Unreached::Unknown(why) => match why {
                chs::Error::Property(..) => "Illegal service name specified.",
                chs::Error::Update { .. } | chs::Error::Other(_) => "Clearinghouse problem.",
                chs::Error::Argument(..) | chs::Error::Access => super::selfreg::clearinghouse_problem(why),
            },
            Unreached::NoKey => "Invalid name and password.",
            Unreached::NotFound => "File not found.",
            Unreached::NotADirectory => "A directory is required for that operation.",
            Unreached::Filing(f) => f.message(),
        }
    }
}

/// Find `path` as `user` (another server's File Service is logged on to
/// with their credentials).
pub fn resolve_for(server: &crate::server::Server, user: Option<&super::User>, path: &str) -> Result<Place, Unreached> {
    resolve_as(server, Caller::User(user), path)
}

/// The key `password` gives `user`, or why Services makes no credentials of
/// them.  Only a domain kept here says whether they are right; elsewhere
/// the File Service does when it is logged on to.
pub fn credentials(server: &crate::server::Server, user: &str, password: &str) -> Result<u16, &'static str> {
    if password.is_empty() {
        return Err("Unable to create credentials because the password field is empty.");
    }
    let name = Name::parse(user, &Name::default());
    if server.chs.domain_exists(&name.organization, &name.domain) {
        if server.chs.distinguished(&name).is_none() {
            return Err("Unable to create credentials because the user is not registered in the Clearinghouse.");
        }
        if !server.chs.check_password(&name, password) {
            return Err("Unable to create credentials because the password is invalid.");
        }
    }
    Ok(crate::xns::authentication::hash(password))
}

/// The file `name` in a folder of a printer's Remote Alternate directory
/// (`FRM/name`), its highest version.
pub fn printer_file(server: &crate::server::Server, from: &crate::print::spooler::RemoteDirectory, folder: &str, name: &str) -> Option<Vec<u8>> {
    let user = (!from.user.is_empty()).then(|| super::User { name: from.user.clone(), admin: false, key: from.key });
    let path = if from.path.trim_end().ends_with(')') { format!("{}{folder}", from.path) } else { format!("{}/{folder}", from.path) };
    let mut place = resolve_for(server, user.as_ref(), &path).ok()?;
    let data = place.highest(name).and_then(|e| place.read(&e).ok());
    place.finish();
    data
}

fn as_user(name: &str) -> As {
    let n = Name::parse(name, &Name::default());
    As::User([n.organization, n.domain, n.object])
}

/// Find `path` for `caller`.
pub fn resolve_as(server: &crate::server::Server, caller: Caller, path: &str) -> Result<Place, Unreached> {
    let (service, rest) = path.trim().strip_prefix('(').and_then(|r| r.split_once(')')).ok_or(Unreached::Malformed("Illegal pathname specified."))?;
    let (d, o) = server.domain();
    let name = Name::parse(service.trim(), &Name::new("", &d, &o));
    if name.object.is_empty() {
        return Err(Unreached::Malformed("Illegal service name specified."));
    }
    let rest = rest.trim();
    if !rest.is_empty() && rest.split('/').any(str::is_empty) {
        return Err(Unreached::Malformed("Illegal pathname specified."));
    }
    let full = format!("{}:{}:{}", name.object, name.domain, name.organization);
    let service = filing_over(server, Tree::new(Vec::new())).with_activity(server.filing_activity.clone());
    let tree = service.tree();
    if let Some(volume) = tree.volume_fully_named(&full) {
        if server.state(Service::File) != Some(Run::Started) {
            return Err(Unreached::Stopped);
        }
        let mut dir = Node::Root(volume);
        for part in rest.split('/').filter(|p| !p.is_empty()) {
            // The name as it is, or with a `'` before each `*` and the
            // like, as a pathname has it on another server.
            let quoted = || match crate::xns::filing::parse_pathname(part.as_bytes())?.as_slice() {
                [(name, version)] => child(&tree, &dir, name).filter(|c| [VERSION_HIGHEST, c.version()].contains(version)),
                _ => None,
            };
            let c = child(&tree, &dir, part.as_bytes()).or_else(|| part.contains('\'').then(quoted).flatten()).ok_or(Unreached::NotFound)?;
            if !c.is_dir {
                return Err(Unreached::NotADirectory);
            }
            dir = tree.child_node(&dir, &c.host).ok_or(Unreached::NotFound)?;
        }
        let by = match caller {
            Caller::User(Some(u)) => as_user(&u.name),
            Caller::User(None) => As::Server,
            Caller::Server => as_user(&server.name()),
        };
        return Ok(Place::Local(Found { files: Local::new(service, by, volume), dir }));
    }
    // Another server's File Service.
    let who = match caller {
        Caller::User(user) => user.and_then(|u| u.key.map(|key| Who { name: Name::parse(&u.name, &Name::default()), key })),
        Caller::Server => None,
    };
    let Some((found, at)) = clearinghouse::locate(&server.client, &server.chs, &name, who.as_ref()) else {
        let none = chs::Error::Property(PropertyProblem::Missing, name.clone());
        return Err(Unreached::Unknown(server.chs.retrieve_item(&name, property::ADDRESS_LIST).err().unwrap_or(none)));
    };
    let identity = match caller {
        Caller::User(_) => Identity::Simple(who),
        Caller::Server => {
            let me = Name::parse(&server.name(), &Name::default());
            Identity::Strong(Box::new(Conversation::own(&server.chs, &me, &found, at.host, server.clock_offset()).ok_or(Unreached::NoKey)?))
        }
    };
    let mut filing = Filing::logon(&server.client, at, &found, identity).map_err(Unreached::Filing)?;
    let dir = if rest.is_empty() {
        0
    } else {
        match filing.open(rest) {
            Ok(h) => h,
            Err(e) => {
                filing.logoff();
                return Err(Unreached::Filing(e));
            }
        }
    };
    // A file is not a directory: listing it says so.  One that may not be
    // listed may still take files.
    if let Err(why) = filing.list(dir, &[NAME]).or_else(|e| if matches!(e, Failure::Remote { error: 6, problem } if problem != 5) { Ok(Vec::new()) } else { Err(e) }) {
        filing.logoff();
        return Err(match why {
            Failure::Remote { error, .. } if !matches!(error, 6 | 7 | 9..=11 | 13) => Unreached::NotADirectory,
            _ => Unreached::Filing(why),
        });
    }
    Ok(Place::Remote { filing: Box::new(filing), dir })
}

/// The child named `name` (any case), its highest version.
fn child(tree: &Tree, dir: &Node, name: &[u8]) -> Option<Child> {
    tree.children(dir).into_iter().filter(|c| c.name().eq_ignore_ascii_case(name)).max_by_key(Child::version)
}

/// The remote directory, or None (and the reason said) if it is not set
/// or cannot be reached.
fn remote(s: &mut Session) -> Result<Option<(Place, String)>, Stop> {
    let Some(path) = s.remote_dir.clone() else {
        s.indented("Remote directory not set.")?;
        return Ok(None);
    };
    match resolve(s, &path) {
        Ok(f) => Ok(Some((f, path))),
        Err(why) => {
            s.indented(why.message())?;
            Ok(None)
        }
    }
}

/// Which versions of a file a command takes (SCSFileMgmtImpl entry 75).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Versions {
    All,
    Lowest,
    Highest,
}

/// The patterns of a file list, "*.bcd, Notes.txt" (entry 20).
fn patterns(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|p| !p.is_empty())
}

/// Ask for a file list, `offered` typed in (List Files alone offers "*"),
/// and do `act` on each file of the remote directory it names.
fn each_remote(s: &mut Session, offered: &str, versions: Versions, mut act: impl FnMut(&mut Session, &mut Place, &Entry) -> Outcome) -> Outcome {
    let Some((mut place, path)) = remote(s)? else { return Ok(()) };
    let list = s.ask_default("File List", offered)?;
    for pattern in patterns(&list) {
        let mut found = match place.matching(pattern) {
            Ok(v) => v,
            Err(why) => {
                s.indented(&why)?;
                break;
            }
        };
        if found.is_empty() {
            s.indented(&format!("{pattern} not found on {path}"))?;
        }
        found.sort_by_key(|e| (e.name.to_ascii_lowercase(), e.version));
        let same = |a: &Entry, b: &Entry| a.name.eq_ignore_ascii_case(&b.name);
        match versions {
            Versions::All => {}
            Versions::Lowest => found.dedup_by(|later, kept| same(later, kept)),
            Versions::Highest => {
                found.reverse();
                found.dedup_by(|later, kept| same(later, kept));
                found.reverse();
            }
        }
        for e in &found {
            act(s, &mut place, e)?;
        }
    }
    place.finish();
    Ok(())
}

/// The same for the server's working directory: a file's name, when it was
/// made and its bytes.
fn each_local(s: &mut Session, offered: &str, mut act: impl FnMut(&mut Session, &str, i64, u64) -> Outcome) -> Outcome {
    let list = s.ask_default("File List", offered)?;
    for pattern in patterns(&list) {
        let found = s.server.boot.list(pattern);
        if found.is_empty() {
            s.indented(&format!("{pattern} not found on Working Directory"))?;
        }
        for (name, made, bytes) in found {
            act(s, &name, made, bytes)?;
        }
    }
    Ok(())
}

/// `<name> ... ` and what became of the file.
fn told(s: &mut Session, name: &str, what: &str) -> Outcome {
    s.say(&format!("{name} ... {what}")).map_err(Stop::from)
}

const ON_A_DIRECTORY: &str = "Cannot perform that operation on a directory.";

pub(super) fn unix(xerox: u32) -> i64 {
    i64::from(xerox) - tree::XEROX_EPOCH
}

fn set_remote(s: &mut Session) -> Outcome {
    let current = s.remote_dir.clone().unwrap_or_default();
    let path = s.ask_default("Remote Directory", &current)?;
    if path.trim().is_empty() {
        return Ok(());
    }
    match resolve(s, &path) {
        Ok(p) => {
            p.finish();
            s.remote_dir = Some(path.trim().to_string());
        }
        Err(why) => s.indented(why.message())?,
    }
    Ok(())
}

fn list_files(s: &mut Session) -> Outcome {
    each_local(s, "*", |s, name, made, _| s.say(&format::file_line(name, made)).map_err(Stop::from))
}

/// List Remote Files (entry 60): each version, "name!version", and a slash
/// after a directory.
fn list_remote(s: &mut Session) -> Outcome {
    each_remote(s, "*", Versions::All, |s, _, e| {
        let name = format!("{}!{}{}", e.name, e.version, if e.is_dir { "/" } else { "" });
        s.say(&format::file_line(&name, unix(e.created))).map_err(Stop::from)
    })
}

fn delete_files(s: &mut Session) -> Outcome {
    each_local(s, "", |s, name, _, _| {
        let gone = std::fs::remove_file(s.server.boot.dir().join(name));
        told(s, name, if gone.is_ok() { "deleted" } else { "unable to delete file" })
    })
}

/// Delete Remote Files: the oldest version of each.
fn delete_remote(s: &mut Session) -> Outcome {
    each_remote(s, "", Versions::Lowest, |s, place, e| {
        let what = match e.is_dir {
            true => ON_A_DIRECTORY,
            false if place.delete(e).is_ok() => "deleted",
            false => "unable to delete file",
        };
        told(s, &e.name, what)
    })
}

/// Retrieve Files: copy the newest version of each remote file to the
/// working directory.
fn retrieve(s: &mut Session) -> Outcome {
    each_remote(s, "", Versions::Highest, |s, place, e| {
        if e.is_dir {
            return told(s, &e.name, ON_A_DIRECTORY);
        }
        match place.read(e).and_then(|data| s.server.boot.put(&e.name, &data).map_err(Why::from)) {
            Ok(()) => told(s, &e.name, "retrieved"),
            Err(why) => told(s, &e.name, &why),
        }
    })
}

/// The logged-on user as Filing records a file's creator.
pub fn filing_user(s: &Session) -> Option<tree::User> {
    s.user().map(|u| {
        let n = Name::parse(&u.name, &Name::default());
        [n.organization, n.domain, n.object]
    })
}

/// Store Files: copy working-directory files to the remote directory,
/// each as a new version of its name there.
fn store(s: &mut Session) -> Outcome {
    let Some((mut place, _)) = remote(s)? else { return Ok(()) };
    let who = filing_user(s);
    each_local(s, "", |s, name, made, _| {
        let created = u32::try_from(made + tree::XEROX_EPOCH).unwrap_or_else(|_| s.server.file_time());
        let stored = std::fs::read(s.server.boot.dir().join(name)).map_err(|e| e.to_string()).and_then(|data| place.store_version(name, &data, created, who.clone(), 0).map_err(String::from));
        match stored {
            Ok(()) => told(s, name, "stored"),
            Err(why) => told(s, name, &why),
        }
    })?;
    place.finish();
    Ok(())
}

/// Show Files: each working-directory file's name and, below it, its
/// contents.
fn show_files(s: &mut Session) -> Outcome {
    each_local(s, "", |s, name, _, bytes| {
        told(s, name, "")?;
        let data = std::fs::read(s.server.boot.dir().join(name)).unwrap_or_default();
        let shown = &data[..data.len().min(MAX_SHOWN as usize)];
        let text: String = shown.iter().map(|&b| if b == b'\r' { '\n' } else if b == b'\n' || b == b'\t' || (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
        s.say(&text)?;
        if bytes > MAX_SHOWN {
            s.say("...")?;
        }
        Ok(())
    })
}

/// Run Files: a Services server loaded the Mesa programs named; Drongo
/// runs no Mesa code, so each is refused.
fn run_files(s: &mut Session) -> Outcome {
    each_local(s, "", |s, name, _, _| told(s, name, "not run: Drongo runs no Mesa programs."))
}
