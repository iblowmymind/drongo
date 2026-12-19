//! The working directory's remote commands, as on a Services 11 server
//! (ServerCmdsImpl): Set Remote Directory names a directory on a File
//! Service, `(Service:Domain:Organization)Drawer/Directory/...`; List,
//! Delete, Retrieve and Store work on it.  Show Files and Run Files work
//! on the working directory.
//!
//! The remote directory is reached on a File Service of this server's
//! (a coresident one); another server's answers "Service unavailable or
//! unknown." until Drongo has a Filing client.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::Run;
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

/// A remote directory, found.
pub struct Found {
    pub tree: Tree,
    pub dir: Node,
}

/// Find `path` on a File Service of this server's, or the Services
/// message for why not.
pub fn resolve(s: &Session, path: &str) -> Result<Found, &'static str> {
    let (service, rest) = path.trim().strip_prefix('(').and_then(|r| r.split_once(')')).ok_or("Illegal pathname specified.")?;
    let (d, o) = s.server.domain();
    let name = Name::parse(service.trim(), &Name::new("", &d, &o));
    if name.object.is_empty() {
        return Err("Illegal service name specified.");
    }
    let full = format!("{}:{}:{}", name.object, name.domain, name.organization);
    let tree = Tree::new(s.server.fs.shares());
    let Some(v) = tree.volumes.iter().position(|v| v.eq_ignore_ascii_case(&full)) else {
        return Err("Service unavailable or unknown.");
    };
    if s.server.state(Service::File) != Some(Run::Started) {
        return Err("Service unavailable.");
    }
    let mut dir = Node::Root(u16::try_from(v).map_err(|_| "Service unavailable or unknown.")?);
    let rest = rest.trim();
    if !rest.is_empty() {
        for part in rest.split('/') {
            if part.is_empty() {
                return Err("Illegal pathname specified.");
            }
            let c = child(&tree, &dir, part.as_bytes()).ok_or("File not found.")?;
            if !c.is_dir {
                return Err("A directory is required for that operation.");
            }
            dir = tree.child_node(&dir, &c.host).ok_or("File not found.")?;
        }
    }
    Ok(Found { tree, dir })
}

/// The child named `name` (any case), its highest version.
fn child(tree: &Tree, dir: &Node, name: &[u8]) -> Option<Child> {
    tree.children(dir).into_iter().filter(|c| c.name().eq_ignore_ascii_case(name)).max_by_key(Child::version)
}

/// The remote directory, or None (and the reason said) if it is not set
/// or cannot be reached.
fn remote(s: &mut Session) -> Result<Option<(Found, String)>, Stop> {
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

/// The files of `dir` whose names match `pattern`.
fn matching(f: &Found, pattern: &str) -> Vec<Child> {
    f.tree.children(&f.dir).into_iter().filter(|c| crate::chs::matches(pattern, &String::from_utf8_lossy(&c.name()))).collect()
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
        Ok(_) => s.remote_dir = Some(path.trim().to_string()),
        Err(why) => s.say(why)?,
    }
    Ok(())
}

fn list_remote(s: &mut Session) -> Outcome {
    let Some((f, path)) = remote(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let v = matching(&f, &pattern);
    if v.is_empty() {
        return s.say(&format!("{pattern} not found on {path}")).map_err(Stop::from);
    }
    for c in v {
        let t = c.meta.created_on.unwrap_or(c.mtime);
        s.say(&format::file_line(&String::from_utf8_lossy(&c.name()), unix(t)))?;
    }
    Ok(())
}

fn delete_remote(s: &mut Session) -> Outcome {
    let Some((f, path)) = remote(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let v = matching(&f, &pattern);
    if v.is_empty() {
        return s.say(&format!("{pattern} not found on {path}")).map_err(Stop::from);
    }
    let mut side = f.tree.sidecar(&f.dir);
    for c in v {
        let name = String::from_utf8_lossy(&c.name()).into_owned();
        if c.is_dir {
            s.say(&format!("{name} ... Cannot perform that operation on a directory."))?;
            continue;
        }
        match std::fs::remove_file(&c.path) {
            Ok(()) => {
                side.remove(&c.host);
                s.say(&format!("{name} ... deleted"))?;
            }
            Err(_) => s.say(&format!("{name} ... unable to delete file"))?,
        }
    }
    let _ = f.tree.write_sidecar(&f.dir, &side);
    Ok(())
}

/// Retrieve Files: copy remote files to the working directory.
fn retrieve(s: &mut Session) -> Outcome {
    let Some((f, path)) = remote(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let v = matching(&f, &pattern);
    if v.is_empty() {
        return s.say(&format!("{pattern} not found on {path}")).map_err(Stop::from);
    }
    for c in v {
        let name = String::from_utf8_lossy(&c.name()).into_owned();
        if c.is_dir {
            s.say(&format!("{name} ... Cannot perform that operation on a directory."))?;
            continue;
        }
        let r = std::fs::read(&c.path).map_err(|e| e.to_string()).and_then(|data| s.server.boot.put(&name, &data));
        match r {
            Ok(()) => s.say(&format!("{name} ... retrieved"))?,
            Err(why) => s.say(&format!("{name} ... {why}"))?,
        }
    }
    Ok(())
}

/// A remote file: the highest version of `name` in `f`'s directory.
pub fn highest(f: &Found, name: &str) -> Option<Child> {
    child(&f.tree, &f.dir, name.as_bytes()).filter(|c| !c.is_dir)
}

/// Put `data` in `f`'s directory as a new version of `name`, created on
/// `created` (Xerox time) by `who`; then keep at most `keep` versions
/// of it (0: all).  Err says why not.
pub fn store_version(f: &Found, name: &str, data: &[u8], created: u32, who: Option<tree::User>, keep: usize) -> Result<(), String> {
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
    f.tree.set_meta(&node, meta).map_err(|e| e.to_string())?;
    if keep > 0 {
        let mut same: Vec<Child> = f.tree.children(&f.dir).into_iter().filter(|c| !c.is_dir && c.name().eq_ignore_ascii_case(name.as_bytes())).collect();
        same.sort_by_key(Child::version);
        let mut side = f.tree.sidecar(&f.dir);
        for old in same.iter().take(same.len().saturating_sub(keep)) {
            let _ = std::fs::remove_file(&old.path);
            side.remove(&old.host);
        }
        f.tree.write_sidecar(&f.dir, &side).map_err(|e| e.to_string())?;
    }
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
    let Some((f, _)) = remote(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let files = s.server.boot.list(&pattern);
    if files.is_empty() {
        return s.say(&format!("{pattern} not found on Working Directory")).map_err(Stop::from);
    }
    let who = filing_user(s);
    for (name, t, _) in files {
        let created = u32::try_from(t + tree::XEROX_EPOCH).unwrap_or_else(|_| tree::now());
        let r = std::fs::read(s.server.boot.dir().join(&name)).map_err(|e| e.to_string()).and_then(|data| store_version(&f, &name, &data, created, who.clone(), 0));
        match r {
            Ok(()) => s.say(&format!("{name} ... stored"))?,
            Err(why) => s.say(&format!("{name} ... {why}"))?,
        }
    }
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
