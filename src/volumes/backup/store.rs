//! What a backup is written to and read from: an archive file (.tar.gz)
//! or, for the Services' rigid disk backup, a folder in a backup file
//! drawer.  Both hold the same things in the same order:
//!
//! - `Backup.json`, the manifest: the volume, when, and its file drawers
//!   with their owners, page limits and access lists;
//! - `Files.txt`, the index: every file and directory there was, held or
//!   backed up before, each path a JSON string on a line of its own;
//! - a folder a file drawer, holding its files under their host names,
//!   each directory's attributes file (`.xns-attributes`) before them, so
//!   names, types and every other Filing attribute come back on restore.
//!
//! An archive opens in any program that reads tar.gz files.

use super::super::Drawer;
use super::Stopped;
use crate::xns::filing::tree::{host_name, is_clutter, name_of_host, parse_sidecar, split_version, Meta, Sidecar, DIR_CONTENT, SIDECAR};
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MANIFEST: &str = "Backup.json";
const INDEX: &str = "Files.txt";
/// The folder of a rigid disk increment its files are in.
pub const DATA: &str = "Data";
/// The most bytes of a manifest or an attributes file read.
const MAX_SMALL: u64 = 16 << 20;
/// The most bytes of an index read.
const MAX_INDEX: u64 = 256 << 20;
/// The most files and directories one backup holds, and the deepest
/// directory followed.
const MAX_ENTRIES: usize = 1_000_000;
const MAX_DEPTH: usize = 64;

/// Where a backup is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Archive(PathBuf),
    /// An increment's folder in a backup file drawer.
    Folder(PathBuf),
}

impl Place {
    pub fn path(&self) -> &Path {
        match self {
            Place::Archive(p) | Place::Folder(p) => p,
        }
    }
}

/// What a backup says it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The volume backed up.
    pub volume: String,
    /// The file drawer or container backed up; empty for the volume.
    pub container: String,
    /// Unix seconds.
    pub started: i64,
    /// Every file, or only those changed since the backup before.
    pub full: bool,
    pub files: u64,
    pub drawers: Vec<Drawer>,
}

impl Manifest {
    fn json(&self) -> Value {
        json!({
            "format": 1, "volume": self.volume, "container": self.container, "started": self.started, "full": self.full, "files": self.files,
            "drawers": self.drawers.iter().map(|d| json!({"name": d.name, "owner": d.owner, "pageLimit": d.page_limit, "access": d.access})).collect::<Vec<_>>(),
        })
    }

    fn parse(text: &[u8]) -> Option<Manifest> {
        let v: Value = serde_json::from_slice(text).ok()?;
        let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        if v["format"].as_i64()? != 1 {
            return None;
        }
        let drawers = v["drawers"].as_array()?.iter().map(|d| Drawer {
            name: s(d, "name"),
            owner: s(d, "owner"),
            page_limit: d["pageLimit"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
            access: d["access"].as_array().into_iter().flatten().filter_map(|a| Some((a[0].as_str()?.to_string(), u8::try_from(a[1].as_u64()?).ok()?))).collect(),
            host: None,
        });
        Some(Manifest { drawers: drawers.collect(), volume: s(&v, "volume"), container: s(&v, "container"), started: v["started"].as_i64()?, full: v["full"].as_bool()?, files: v["files"].as_u64()? })
    }

    /// The drawer whose folder in the backup is `folder`.
    pub fn drawer(&self, folder: &str) -> Option<&Drawer> {
        self.drawers.iter().find(|d| host_name(d.name.as_bytes()) == folder)
    }
}

// --- what there is to back up ---

/// A file or directory to back up: its path in the backup (the drawer's
/// folder first) and on the host.
pub struct Item {
    pub path: String,
    pub src: PathBuf,
    pub is_dir: bool,
    /// Unix seconds.
    pub modified: i64,
}

fn seconds(t: io::Result<SystemTime>) -> i64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// Everything under the drawer folder `dir`, each directory before what
/// is in it, below the backup path `path`.
pub fn collect(dir: &Path, path: &str, out: &mut Vec<Item>) -> Result<(), Stopped> {
    walk(dir, path, 0, out)
}

fn walk(dir: &Path, path: &str, depth: usize, out: &mut Vec<Item>) -> Result<(), Stopped> {
    if depth > MAX_DEPTH {
        return Err(Stopped::Failed(format!("{path} is nested too deeply")));
    }
    let modified = |p: &Path| seconds(std::fs::metadata(p).and_then(|m| m.modified()));
    out.push(Item { path: path.to_string(), src: dir.to_path_buf(), is_dir: true, modified: modified(dir) });
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut dirs = Vec::new();
    for e in entries {
        let Ok(host) = e.file_name().into_string() else { continue };
        if is_clutter(&host) && host != DIR_CONTENT {
            continue;
        }
        let child = format!("{path}/{host}");
        // A link is followed as the File Service follows it.
        let Ok(md) = std::fs::metadata(e.path()) else { continue };
        if md.is_dir() {
            dirs.push((e.path(), child));
        } else {
            if out.len() >= MAX_ENTRIES {
                return Err(Stopped::Failed(format!("there are more than {MAX_ENTRIES} files")));
            }
            out.push(Item { path: child, src: e.path(), is_dir: false, modified: seconds(md.modified()) });
        }
    }
    for (p, child) in dirs {
        walk(&p, &child, depth + 1, out)?;
    }
    Ok(())
}

// --- writing ---

/// A backup being written.  Until `finish`, an archive is a hidden file
/// beside where it will be; dropped before that, it is removed.
pub enum Sink {
    Archive { tar: Option<tar::Builder<GzEncoder<BufWriter<File>>>>, part: PathBuf, path: PathBuf },
    Folder(PathBuf),
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}{suffix}"))
}

fn header(kind: tar::EntryType, size: u64, modified: i64) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(kind);
    h.set_mode(if kind.is_dir() { 0o755 } else { 0o644 });
    h.set_size(size);
    h.set_mtime(u64::try_from(modified).unwrap_or(0));
    h
}

/// What became of a file to be backed up.
pub enum Put {
    /// Written, so many bytes.
    Held(u64),
    /// Gone since it was listed.
    Gone,
    /// There, but it cannot be read.
    Unread,
}

impl Sink {
    pub fn create(place: &Place) -> io::Result<Sink> {
        match place {
            Place::Archive(path) => {
                let part = beside(path, ".part");
                let gz = GzEncoder::new(BufWriter::new(File::create(&part)?), Compression::default());
                Ok(Sink::Archive { tar: Some(tar::Builder::new(gz)), part, path: path.clone() })
            }
            Place::Folder(dir) => {
                std::fs::create_dir_all(dir.join(DATA))?;
                Ok(Sink::Folder(dir.clone()))
            }
        }
    }

    fn bytes(&mut self, path: &str, data: &[u8], modified: i64) -> io::Result<()> {
        match self {
            Sink::Archive { tar: Some(t), .. } => t.append_data(&mut header(tar::EntryType::Regular, data.len() as u64, modified), path, data),
            Sink::Archive { tar: None, .. } => Err(io::Error::other("the archive is finished")),
            Sink::Folder(dir) => std::fs::write(if [MANIFEST, INDEX].contains(&path) { dir.join(path) } else { dir.join(DATA).join(path) }, data),
        }
    }

    pub fn manifest(&mut self, m: &Manifest) -> io::Result<()> {
        let mut text = serde_json::to_vec_pretty(&m.json())?;
        text.push(b'\n');
        self.bytes(MANIFEST, &text, m.started)
    }

    /// The index, straight after the manifest.
    pub fn index(&mut self, paths: &[String], started: i64) -> io::Result<()> {
        let mut text = String::new();
        for p in paths {
            text.push_str(&Value::from(p.as_str()).to_string());
            text.push('\n');
        }
        self.bytes(INDEX, text.as_bytes(), started)
    }

    /// A directory and its attributes file.
    pub fn directory(&mut self, i: &Item) -> io::Result<()> {
        match self {
            Sink::Archive { tar: Some(t), .. } => t.append_data(&mut header(tar::EntryType::Directory, 0, i.modified), format!("{}/", i.path), io::empty())?,
            Sink::Archive { tar: None, .. } => {}
            Sink::Folder(dir) => std::fs::create_dir_all(dir.join(DATA).join(&i.path))?,
        }
        match std::fs::read(i.src.join(SIDECAR)) {
            Ok(b) => self.bytes(&format!("{}/{SIDECAR}", i.path), &b, i.modified),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub fn file(&mut self, i: &Item) -> io::Result<Put> {
        let f = match File::open(&i.src) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Put::Gone),
            Err(_) => return Ok(Put::Unread),
        };
        let size = f.metadata()?.len();
        match self {
            Sink::Archive { tar: Some(t), .. } => {
                // A file cut short while it is read is made up with zeros:
                // the archive already says how long it is.
                let whole = f.chain(io::repeat(0)).take(size);
                t.append_data(&mut header(tar::EntryType::Regular, size, i.modified), &i.path, whole)?;
            }
            Sink::Archive { tar: None, .. } => {}
            Sink::Folder(dir) => put_file(&dir.join(DATA).join(&i.path), &mut { f }, i.modified)?,
        }
        Ok(Put::Held(size))
    }

    pub fn finish(mut self) -> io::Result<()> {
        if let Sink::Archive { tar, part, path } = &mut self {
            if let Some(t) = tar.take() {
                let file = t.into_inner()?.finish()?.into_inner().map_err(io::IntoInnerError::into_error)?;
                file.sync_all()?;
                std::fs::rename(&*part, &*path)?;
            }
        }
        Ok(())
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        if let Sink::Archive { tar, part, .. } = self {
            // Closed first: Windows removes no open file.
            drop(tar.take());
            let _ = std::fs::remove_file(part);
        }
    }
}

/// Write a file whole (a hidden file beside it, then renamed over it),
/// dated `modified`.
pub fn put_file(path: &Path, data: &mut dyn Read, modified: i64) -> io::Result<()> {
    let part = beside(path, ".part");
    let r = (|| {
        let mut f = File::create(&part)?;
        io::copy(data, &mut f)?;
        f.flush()?;
        f.set_modified(UNIX_EPOCH + Duration::from_secs(u64::try_from(modified).unwrap_or(0)))?;
        drop(f);
        std::fs::rename(&part, path)
    })();
    r.inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

// --- reading ---

/// A file or directory in a backup.
pub struct Entry<'a> {
    /// The drawer's folder and the host names below it.
    pub path: Vec<String>,
    pub is_dir: bool,
    pub size: u64,
    pub modified: i64,
    /// Its line in its directory's attributes file (a drawer has none).
    pub meta: Option<Meta>,
    /// The attributes of the directories it is in and its own, read so
    /// far, by path.
    attributes: &'a HashMap<String, Sidecar>,
    pub data: &'a mut dyn Read,
}

impl Entry<'_> {
    /// Its path as the Services show one: `Drawer!1/Folder!1/File!3`.
    pub fn shown(&self) -> String {
        shown(&self.path, self.attributes)
    }

    /// A drawer's own attributes, from its folder's attributes file.
    pub fn own_attributes(&self) -> Option<&Sidecar> {
        self.attributes.get(&self.path.join("/"))
    }
}

/// A path of a backup as the Services show one, names as the attributes
/// of its directories give them.
fn shown(path: &[String], attributes: &HashMap<String, Sidecar>) -> String {
    let mut out = String::new();
    for (n, host) in path.iter().enumerate() {
        let meta = (n > 0).then(|| attributes.get(&path[..n].join("/")).and_then(|s| s.get(host))).flatten();
        // A drawer has no versions.
        let (base, version) = if n > 0 { split_version(host) } else { (host.as_str(), None) };
        let name = meta.and_then(|m| m.name.clone()).unwrap_or_else(|| name_of_host(base));
        if n > 0 {
            out.push('/');
        }
        out.push_str(&format!("{}!{}", String::from_utf8_lossy(&name), version.unwrap_or(1)));
    }
    out
}

fn not_a_backup() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "This is not a Drongo backup archive.")
}

fn small(r: &mut dyn Read) -> io::Result<Vec<u8>> {
    let mut b = Vec::new();
    r.take(MAX_SMALL).read_to_end(&mut b)?;
    Ok(b)
}

fn archive(path: &Path) -> io::Result<tar::Archive<MultiGzDecoder<BufReader<File>>>> {
    Ok(tar::Archive::new(MultiGzDecoder::new(BufReader::new(File::open(path)?))))
}

/// A backup's manifest; a rigid disk increment made before manifests has
/// none.
pub fn manifest(place: &Place) -> io::Result<Option<Manifest>> {
    match place {
        Place::Archive(path) => {
            let mut a = archive(path)?;
            let mut first = a.entries()?.next().ok_or_else(not_a_backup)?.map_err(|_| not_a_backup())?;
            if first.path()?.as_ref() != Path::new(MANIFEST) {
                return Err(not_a_backup());
            }
            Manifest::parse(&small(&mut first)?).ok_or_else(not_a_backup).map(Some)
        }
        Place::Folder(dir) => match File::open(dir.join(MANIFEST)) {
            Ok(mut f) => Ok(Manifest::parse(&small(&mut f)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound && dir.join(DATA).is_dir() => Ok(None),
            Err(e) => Err(e),
        },
    }
}

/// A backup's index: the paths of every file and directory there was, in
/// order; none for a copied container and other archives without one.
pub fn index(place: &Place) -> io::Result<Option<Vec<String>>> {
    let read = |r: &mut dyn Read| -> io::Result<Vec<String>> {
        let mut text = String::new();
        r.take(MAX_INDEX).read_to_string(&mut text)?;
        text.lines().map(|l| serde_json::from_str(l).map_err(|_| not_a_backup())).collect()
    };
    match place {
        Place::Archive(path) => {
            let mut a = archive(path)?;
            let Some(second) = a.entries()?.nth(1) else { return Ok(None) };
            let mut second = second?;
            if second.path()?.as_ref() == Path::new(INDEX) { read(&mut second).map(Some) } else { Ok(None) }
        }
        Place::Folder(dir) => match File::open(dir.join(INDEX)) {
            Ok(mut f) => read(&mut f).map(Some),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        },
    }
}

/// A file or directory a backup lists.
pub struct Listed {
    /// Its path as the Services show one: `Drawer!1/Folder!1/File!3`.
    pub shown: String,
    pub is_dir: bool,
    /// When a file the backup holds was last changed; none for one that an
    /// earlier backup holds.
    pub modified: Option<i64>,
}

/// Everything a backup lists, each directory before what is in it.
pub fn contents(place: &Place) -> io::Result<Vec<Listed>> {
    let mut held = Vec::new();
    let mut attributes = HashMap::new();
    each(place, &mut |e: Entry| {
        let path = e.path.join("/");
        if let Some(own) = e.own_attributes().filter(|_| e.is_dir) {
            attributes.insert(path.clone(), own.clone());
        }
        held.push((path, Listed { shown: e.shown(), is_dir: e.is_dir, modified: (!e.is_dir).then_some(e.modified) }));
        Ok::<_, io::Error>(Next::Go)
    })?;
    let Some(index) = index(place)? else { return Ok(held.into_iter().map(|(_, l)| l).collect()) };
    let mut held: HashMap<String, Listed> = held.into_iter().collect();
    Ok(index
        .into_iter()
        .map(|path| {
            held.remove(&path).unwrap_or_else(|| {
                let parts: Vec<String> = path.split('/').map(str::to_string).collect();
                Listed { shown: shown(&parts, &attributes), is_dir: false, modified: None }
            })
        })
        .collect())
}

/// The parts of a path inside a backup; none if it is not a plain path
/// down from a drawer's folder.
fn parts(p: &Path) -> Option<Vec<String>> {
    let v: Option<Vec<String>> = p.components().map(|c| match c {
        Component::Normal(s) => s.to_str().map(str::to_string),
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => None,
    }).collect();
    v.filter(|v| !v.is_empty() && v.len() <= MAX_DEPTH + 2 && v.iter().all(|s| !s.contains(['\\', '\0'])))
}

/// What `each` decides after an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Go,
    Enough,
}

/// Call `f` with every file and directory of a backup, each directory
/// before what is in it.
pub fn each<E: From<io::Error>>(place: &Place, f: &mut dyn FnMut(Entry) -> Result<Next, E>) -> Result<(), E> {
    match place {
        Place::Archive(path) => {
            manifest(place)?;
            let mut attributes = HashMap::new();
            // A directory is handed on once its attributes file, which
            // follows it, has been read.
            let mut waiting: Option<(Vec<String>, i64)> = None;
            let mut a = archive(path)?;
            for (n, e) in a.entries()?.enumerate() {
                let mut e = e?;
                let kind = e.header().entry_type();
                let Some(p) = parts(&e.path()?) else { continue };
                if n == 0 || n == 1 && p == [INDEX] || n > 2 * MAX_ENTRIES || !(kind.is_file() || kind.is_dir()) {
                    continue;
                }
                let (size, modified) = (e.size(), e.header().mtime()? as i64);
                let own = p.last().is_some_and(|l| l == SIDECAR);
                if own {
                    let text = small(&mut e)?;
                    attributes.insert(p[..p.len() - 1].join("/"), parse_sidecar(&String::from_utf8_lossy(&text)));
                }
                if let Some((path, modified)) = waiting.take() {
                    if hand(f, &attributes, path, true, 0, modified, &mut io::empty())? == Next::Enough {
                        return Ok(());
                    }
                }
                if kind.is_dir() {
                    waiting = Some((p, modified));
                } else if !own && hand(f, &attributes, p, false, size, modified, &mut e)? == Next::Enough {
                    return Ok(());
                }
            }
            if let Some((path, modified)) = waiting {
                hand(f, &attributes, path, true, 0, modified, &mut io::empty())?;
            }
            Ok(())
        }
        Place::Folder(dir) => {
            let mut items = Vec::new();
            let data = dir.join(DATA);
            let mut drawers: Vec<_> = std::fs::read_dir(&data)?.flatten().filter(|e| e.path().is_dir()).collect();
            drawers.sort_by_key(std::fs::DirEntry::file_name);
            for d in drawers {
                collect(&d.path(), &d.file_name().to_string_lossy(), &mut items).map_err(|e| E::from(io::Error::other(e.to_string())))?;
            }
            let mut attributes = HashMap::new();
            for i in items {
                let Some(p) = parts(Path::new(&i.path)) else { continue };
                let next = if i.is_dir {
                    if let Ok(mut s) = File::open(i.src.join(SIDECAR)) {
                        attributes.insert(i.path.clone(), parse_sidecar(&String::from_utf8_lossy(&small(&mut s)?)));
                    }
                    hand(f, &attributes, p, true, 0, i.modified, &mut io::empty())?
                } else {
                    let mut file = File::open(&i.src)?;
                    let size = file.metadata()?.len();
                    hand(f, &attributes, p, false, size, i.modified, &mut file)?
                };
                if next == Next::Enough {
                    break;
                }
            }
            Ok(())
        }
    }
}

fn hand<E>(f: &mut dyn FnMut(Entry) -> Result<Next, E>, attributes: &HashMap<String, Sidecar>, path: Vec<String>, is_dir: bool, size: u64, modified: i64, data: &mut dyn Read) -> Result<Next, E> {
    let meta = match path.split_last() {
        Some((host, dir)) if !dir.is_empty() => attributes.get(&dir.join("/")).and_then(|s| s.get(host)).cloned(),
        Some(_) | None => None,
    };
    f(Entry { path, is_dir, size, modified, meta, attributes, data })
}
