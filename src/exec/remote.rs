//! The working directory's remote commands, as on a Services 11 server
//! (ServerCmdsImpl): Set Remote Directory names a directory on a File
//! Service, `(Service:Domain:Organization)Drawer/Directory/...`; List,
//! Delete, Retrieve and Store work on it.  Show Files and Run Files work
//! on the working directory.
//!
//! A File Service of this server's (a coresident one) is reached
//! directly; another server's through Filing, as the logged-on user,
//! found through the Clearinghouse.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::Run;
use crate::xns::client::filing::{Filing, Handle};
use crate::xns::client::{clearinghouse, Who};
use crate::xns::filing::attributes::{read_long, read_string, read_word, string_value, long_value, Attribute, CREATED_ON, IS_DIRECTORY, NAME, VERSION};
use crate::xns::filing::tree::{self, Child, Meta, Node, Tree};

const fn cmd(words: &'static str, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access: Access::Enabled, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Delete Remote Files", delete_remote),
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
    pub tree: Tree,
    pub dir: Node,
}

/// A remote directory, reached.
pub enum Place {
    Local(Found),
    /// On another server: the Filing session and the directory's handle.
    Remote { filing: Box<Filing>, dir: Handle },
}

/// A file or directory in a remote directory.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub version: u16,
    /// Xerox time.
    pub created: u32,
    pub is_dir: bool,
    local: Option<Child>,
}

impl Entry {
    fn from_child(c: Child) -> Entry {
        Entry { name: String::from_utf8_lossy(&c.name()).into_owned(), version: c.version(), created: c.meta.created_on.unwrap_or(c.mtime), is_dir: c.is_dir, local: Some(c) }
    }

    fn from_attributes(attrs: &[Attribute]) -> Option<Entry> {
        let get = |k: u32| attrs.iter().find(|a| a.kind == k).map(|a| a.value.as_slice());
        Some(Entry {
            name: String::from_utf8_lossy(&read_string(get(NAME)?).ok()?).into_owned(),
            version: get(VERSION).and_then(|v| read_word(v).ok()).unwrap_or(1),
            created: get(CREATED_ON).and_then(|v| read_long(v).ok()).unwrap_or(0),
            is_dir: get(IS_DIRECTORY).and_then(|v| read_word(v).ok()).is_some_and(|b| b != 0),
            local: None,
        })
    }
}

impl Place {
    /// Everything in the directory, every version.
    pub fn entries(&mut self) -> Result<Vec<Entry>, String> {
        match self {
            Place::Local(f) => Ok(f.tree.children(&f.dir).into_iter().map(Entry::from_child).collect()),
            Place::Remote { filing, dir } => {
                let v = filing.list(*dir, &[NAME, VERSION, CREATED_ON, IS_DIRECTORY]).map_err(|e| e.message().to_string())?;
                Ok(v.iter().filter_map(|a| Entry::from_attributes(a)).collect())
            }
        }
    }

    /// The entries whose names match `pattern`.
    pub fn matching(&mut self, pattern: &str) -> Result<Vec<Entry>, String> {
        Ok(self.entries()?.into_iter().filter(|e| crate::chs::matches(pattern, &e.name)).collect())
    }

    /// The highest version of the file `name` (any case).
    pub fn highest(&mut self, name: &str) -> Option<Entry> {
        self.entries().ok()?.into_iter().filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(name)).max_by_key(|e| e.version)
    }

    pub fn read(&mut self, e: &Entry) -> Result<Vec<u8>, String> {
        match (self, &e.local) {
            (Place::Local(_), Some(c)) => std::fs::read(&c.path).map_err(|e| e.to_string()),
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(|e| e.message().to_string())?;
                let r = filing.retrieve(h).map_err(|e| e.message().to_string());
                let _ = filing.close(h);
                r
            }
            (Place::Local(_), None) => Err("File not found.".into()),
        }
    }

    pub fn delete(&mut self, e: &Entry) -> Result<(), String> {
        match (self, &e.local) {
            (Place::Local(f), Some(c)) => {
                std::fs::remove_file(&c.path).map_err(|e| e.to_string())?;
                let mut side = f.tree.sidecar(&f.dir);
                side.remove(&c.host);
                f.tree.write_sidecar(&f.dir, &side).map_err(|e| e.to_string())
            }
            (Place::Remote { filing, dir }, _) => {
                let h = filing.open_in(*dir, &e.name, e.version).map_err(|e| e.message().to_string())?;
                filing.delete(h).map_err(|e| e.message().to_string())
            }
            (Place::Local(_), None) => Err("File not found.".into()),
        }
    }

    /// Put `data` in the directory as a new version of `name`, created on
    /// `created` (Xerox time) by `who`; then keep at most `keep` versions
    /// of it (0: all).  Err says why not.
    pub fn store_version(&mut self, name: &str, data: &[u8], created: u32, who: Option<tree::User>, keep: usize) -> Result<(), String> {
        match self {
            Place::Local(f) => store_local(f, name, data, created, who)?,
            Place::Remote { filing, dir } => {
                let attrs = [Attribute { kind: NAME, value: string_value(name.as_bytes()) }, Attribute { kind: CREATED_ON, value: long_value(created) }];
                let h = filing.store(*dir, &attrs, data).map_err(|e| e.message().to_string())?;
                let _ = filing.close(h);
            }
        }
        if keep > 0 {
            let mut same: Vec<Entry> = self.entries()?.into_iter().filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(name)).collect();
            same.sort_by_key(|e| e.version);
            for old in same.iter().take(same.len().saturating_sub(keep)) {
                self.delete(old)?;
            }
        }
        Ok(())
    }

    /// Done with the directory: log off another server's File Service.
    pub fn finish(self) {
        if let Place::Remote { filing, .. } = self {
            filing.logoff();
        }
    }
}

fn store_local(f: &Found, name: &str, data: &[u8], created: u32, who: Option<tree::User>) -> Result<(), String> {
    let version = child(&f.tree, &f.dir, name.as_bytes()).map_or(1, |c| c.version().saturating_add(1));
    let host = f.tree.new_host_name(&f.dir, name.as_bytes(), version).ok_or("A file by that name already exists in the directory.")?;
    let dir = f.tree.path(&f.dir).ok_or("A directory is required for that operation.")?;
    crate::fs::write_atomic(&dir.join(&host), data).map_err(|e| e.to_string())?;
    let meta = Meta {
        name: (host != name).then(|| name.as_bytes().to_vec()),
        version: Some(version),
        created_on: Some(created),
        modified_on: Some(tree::now()),
        created_by: who.clone(),
        modified_by: who,
        ..Meta::default()
    };
    let node = f.tree.child_node(&f.dir, &host).ok_or("File not found.")?;
    f.tree.set_meta(&node, meta).map_err(|e| e.to_string())
}

/// Find `path`, or the Services message for why not.
pub fn resolve(s: &Session, path: &str) -> Result<Place, &'static str> {
    let (service, rest) = path.trim().strip_prefix('(').and_then(|r| r.split_once(')')).ok_or("Illegal pathname specified.")?;
    let (d, o) = s.server.domain();
    let name = Name::parse(service.trim(), &Name::new("", &d, &o));
    if name.object.is_empty() {
        return Err("Illegal service name specified.");
    }
    let rest = rest.trim();
    if !rest.is_empty() && rest.split('/').any(str::is_empty) {
        return Err("Illegal pathname specified.");
    }
    let full = format!("{}:{}:{}", name.object, name.domain, name.organization);
    let tree = Tree::new(s.server.fs.shares());
    if let Some(v) = tree.volumes.iter().position(|v| v.eq_ignore_ascii_case(&full)) {
        if s.server.state(Service::File) != Some(Run::Started) {
            return Err("Service unavailable.");
        }
        let mut dir = Node::Root(u16::try_from(v).map_err(|_| "Service unavailable or unknown.")?);
        for part in rest.split('/').filter(|p| !p.is_empty()) {
            let c = child(&tree, &dir, part.as_bytes()).ok_or("File not found.")?;
            if !c.is_dir {
                return Err("A directory is required for that operation.");
            }
            dir = tree.child_node(&dir, &c.host).ok_or("File not found.")?;
        }
        return Ok(Place::Local(Found { tree, dir }));
    }
    // Another server's File Service, as the logged-on user.
    let who = s.user().and_then(|u| u.key.map(|key| Who { name: Name::parse(&u.name, &Name::default()), key }));
    let Some((found, at)) = clearinghouse::locate(&s.server.client, &s.server.chs, &name, who.as_ref()) else {
        return Err("Service unavailable or unknown.");
    };
    let mut filing = Filing::logon(&s.server.client, at, &found, who.as_ref()).map_err(|e| e.message())?;
    let dir = if rest.is_empty() {
        0
    } else {
        match filing.open(rest) {
            Ok(h) => h,
            Err(e) => {
                filing.logoff();
                return Err(e.message());
            }
        }
    };
    let mut place = Place::Remote { filing: Box::new(filing), dir };
    // A file is not a directory: listing it says so.
    if let Err(why) = place.entries() {
        place.finish();
        return Err(if why == "Unexpected problem." { "A directory is required for that operation." } else { static_message(&why) });
    }
    Ok(place)
}

/// One of the Filing client's messages, as the static text it is.
fn static_message(why: &str) -> &'static str {
    ["Service unavailable.", "Communication error.", "File not found.", "Access rights insufficient.", "Invalid name and password.", "A directory is required for that operation.", "Service unavailable or unknown.", "Insufficient space."]
        .into_iter()
        .find(|m| *m == why)
        .unwrap_or("Unexpected problem.")
}

/// The child named `name` (any case), its highest version.
fn child(tree: &Tree, dir: &Node, name: &[u8]) -> Option<Child> {
    tree.children(dir).into_iter().filter(|c| c.name().eq_ignore_ascii_case(name)).max_by_key(Child::version)
}

/// The remote directory, or None (and the reason said) if it is not set
/// or cannot be reached.
fn remote(s: &mut Session) -> Result<Option<(Place, String)>, Stop> {
    let Some(path) = s.remote_dir.clone() else {
        s.say("Remote directory not set.")?;
        return Ok(None);
    };
    match resolve(s, &path) {
        Ok(f) => Ok(Some((f, path))),
        Err(why) => {
            s.say(why)?;
            Ok(None)
        }
    }
}

/// The remote directory's files matching the pattern asked for, or None
/// (and why said).
fn files(s: &mut Session) -> Result<Option<(Place, Vec<Entry>)>, Stop> {
    let Some((mut f, path)) = remote(s)? else { return Ok(None) };
    let pattern = s.ask_default("File List", "*")?;
    match f.matching(&pattern) {
        Ok(v) if !v.is_empty() => Ok(Some((f, v))),
        Ok(_) => {
            f.finish();
            s.say(&format!("{pattern} not found on {path}"))?;
            Ok(None)
        }
        Err(why) => {
            f.finish();
            s.say(&why)?;
            Ok(None)
        }
    }
}

fn unix(xerox: u32) -> i64 {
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
        Err(why) => s.say(why)?,
    }
    Ok(())
}

fn list_remote(s: &mut Session) -> Outcome {
    let Some((f, v)) = files(s)? else { return Ok(()) };
    for e in v {
        s.say(&format::file_line(&e.name, unix(e.created)))?;
    }
    f.finish();
    Ok(())
}

fn delete_remote(s: &mut Session) -> Outcome {
    let Some((mut f, v)) = files(s)? else { return Ok(()) };
    for e in v {
        if e.is_dir {
            s.say(&format!("{} ... Cannot perform that operation on a directory.", e.name))?;
            continue;
        }
        match f.delete(&e) {
            Ok(()) => s.say(&format!("{} ... deleted", e.name))?,
            Err(_) => s.say(&format!("{} ... unable to delete file", e.name))?,
        }
    }
    f.finish();
    Ok(())
}

/// Retrieve Files: copy remote files to the working directory.
fn retrieve(s: &mut Session) -> Outcome {
    let Some((mut f, v)) = files(s)? else { return Ok(()) };
    for e in v {
        if e.is_dir {
            s.say(&format!("{} ... Cannot perform that operation on a directory.", e.name))?;
            continue;
        }
        match f.read(&e).and_then(|data| s.server.boot.put(&e.name, &data)) {
            Ok(()) => s.say(&format!("{} ... retrieved", e.name))?,
            Err(why) => s.say(&format!("{} ... {why}", e.name))?,
        }
    }
    f.finish();
    Ok(())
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
    let Some((mut f, _)) = remote(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let files = s.server.boot.list(&pattern);
    if files.is_empty() {
        f.finish();
        return s.say(&format!("{pattern} not found on Working Directory")).map_err(Stop::from);
    }
    let who = filing_user(s);
    for (name, t, _) in files {
        let created = u32::try_from(t + tree::XEROX_EPOCH).unwrap_or_else(|_| tree::now());
        let r = std::fs::read(s.server.boot.dir().join(&name)).map_err(|e| e.to_string()).and_then(|data| f.store_version(&name, &data, created, who.clone(), 0));
        match r {
            Ok(()) => s.say(&format!("{name} ... stored"))?,
            Err(why) => s.say(&format!("{name} ... {why}"))?,
        }
    }
    f.finish();
    Ok(())
}

/// Show Files: each working-directory file's name and contents.
fn show_files(s: &mut Session) -> Outcome {
    let pattern = s.ask_default("File List", "*")?;
    let files = s.server.boot.list(&pattern);
    if files.is_empty() {
        return s.say(&format!("{pattern} not found on Working Directory")).map_err(Stop::from);
    }
    for (name, _, bytes) in files {
        s.say(&name)?;
        let data = std::fs::read(s.server.boot.dir().join(&name)).unwrap_or_default();
        let shown = &data[..data.len().min(MAX_SHOWN as usize)];
        let text: String = shown.iter().map(|&b| if b == b'\r' { '\n' } else if b == b'\n' || b == b'\t' || (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
        s.say(&text)?;
        if bytes > MAX_SHOWN {
            s.say("...")?;
        }
    }
    Ok(())
}

/// Run Files: a Services server loaded the Mesa programs named; Drongo
/// runs no Mesa code, so each is refused.
fn run_files(s: &mut Session) -> Outcome {
    let pattern = s.ask("File List")?;
    if pattern.is_empty() {
        return Ok(());
    }
    let files = s.server.boot.list(&pattern);
    if files.is_empty() {
        return s.say(&format!("{pattern} not found on Working Directory")).map_err(Stop::from);
    }
    for (name, _, _) in files {
        s.say(&format!("{name} ... not run: Drongo runs no Mesa programs."))?;
    }
    Ok(())
}
