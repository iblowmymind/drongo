//! "This computer" in a browser: a tree in the page, called like
//! `std::fs`.  A file picked or dropped stays the browser's and is read
//! when it is needed; one written is held here, and once nothing more is
//! being written the browser downloads it (`give_out`), several as one ZIP.

use super::super::zip;
use super::super::{Dropped, SystemTime, UNIX_EPOCH};
use super::{failed, js};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use wasm_bindgen::prelude::*;

/// The top of the tree, which can't be left.
const HOME: &str = "/This Computer";

#[derive(Clone)]
enum Content {
    /// Picked: the browser reads it from the disk.
    Picked(web_sys::File),
    Written(Rc<Vec<u8>>),
}

#[derive(Clone)]
enum Node {
    Folder,
    File(Content),
}

#[derive(Clone)]
struct Entry {
    node: Node,
    modified: SystemTime,
}

#[derive(Default)]
struct Tree {
    entries: BTreeMap<PathBuf, Entry>,
    /// Files written that the browser has not been given yet.
    new: BTreeSet<PathBuf>,
}

thread_local! {
    static TREE: RefCell<Tree> = RefCell::new(Tree { entries: [(PathBuf::from(HOME), folder())].into(), new: BTreeSet::new() });
    static OVER: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
    static DROPPED: RefCell<Dropped> = RefCell::default();
}

fn folder() -> Entry {
    Entry { node: Node::Folder, modified: SystemTime::now() }
}

pub fn home() -> PathBuf {
    PathBuf::from(HOME)
}

/// Put what was picked in the tree, in place of what has the same path;
/// the topmost files and folders of it.
pub(super) fn take_in(picked: &js_sys::Array) -> Vec<PathBuf> {
    let mut tops: Vec<PathBuf> = Vec::new();
    for pair in picked.iter() {
        let pair = js_sys::Array::from(&pair);
        let Some(name) = pair.get(0).as_string() else { continue };
        let parts: PathBuf = Path::new(&name).components().filter(|c| matches!(c, Component::Normal(_))).collect();
        let Some(top) = parts.components().next().map(|c| home().join(c)) else { continue };
        if !tops.contains(&top) {
            let _ = remove_dir_all(&top);
            tops.push(top);
        }
        let path = home().join(&parts);
        let entry = match pair.get(1).dyn_into::<web_sys::File>() {
            Ok(f) => {
                let modified = UNIX_EPOCH + Duration::from_millis(f.last_modified().max(0.) as u64);
                Entry { node: Node::File(Content::Picked(f)), modified }
            }
            Err(_) => folder(),
        };
        if let Some(up) = path.parent() {
            let _ = create_dir_all(up);
        }
        TREE.with_borrow_mut(|t| t.entries.insert(path, entry));
    }
    tops
}

pub(super) fn watch_drops() {
    let over = Closure::new(|x, y| OVER.set(Some((x, y))));
    let dropped = Closure::new(|files: js_sys::Array, unread: js_sys::Array| {
        let paths = take_in(&files);
        let unread = unread.iter().map(|u| js_sys::Array::from(&u)).map(|u| (u.get(0).as_string().unwrap_or_default(), u.get(1).as_string().unwrap_or_default()));
        DROPPED.with_borrow_mut(|d| {
            d.paths.extend(paths);
            d.unread.extend(unread);
        });
        super::wake();
    });
    js::watch_drops(&over, &dropped);
    // For as long as the page.
    over.forget();
    dropped.forget();
}

pub(super) fn take_dropped() -> Dropped {
    DROPPED.take()
}

pub(super) fn over() -> Option<(f32, f32)> {
    OVER.get()
}

/// Have the browser download the files written since the last time: one as
/// it is, several as one ZIP with their folders.  Those `kept_back` stay
/// for later.
pub fn give_out(kept_back: impl Fn(&Path) -> bool) {
    let files: Vec<(PathBuf, zip::Entry)> = TREE.with_borrow_mut(|t| {
        let (later, now): (BTreeSet<_>, BTreeSet<_>) = std::mem::take(&mut t.new).into_iter().partition(|p| kept_back(p));
        t.new = later;
        now.into_iter()
            .filter_map(|p| match t.entries.get(&p) {
                Some(Entry { node: Node::File(Content::Written(b)), modified }) => {
                    let path = p.strip_prefix(HOME).unwrap_or(&p).to_string_lossy().into_owned();
                    let entry = zip::Entry { path, modified: modified.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64), bytes: b.clone() };
                    Some((p, entry))
                }
                Some(_) | None => None,
            })
            .collect()
    });
    let one = |(path, e): &(PathBuf, zip::Entry)| js::download(&path.file_name().unwrap_or_default().to_string_lossy(), &e.bytes);
    if let [file] = files.as_slice() {
        return one(file);
    }
    if files.is_empty() {
        return;
    }
    let (paths, entries): (Vec<_>, Vec<_>) = files.into_iter().unzip();
    match zip::write(&entries) {
        Some(whole) => js::download(&zip_name(&entries), &whole),
        None => paths.into_iter().zip(entries).for_each(|f| one(&f)),
    }
}

/// The folder all of them are in, else a plain name.
fn zip_name(entries: &[zip::Entry]) -> String {
    let top = |e: &zip::Entry| e.path.split_once('/').map(|(t, _)| t.to_string());
    let first = entries.first().and_then(top);
    match first.filter(|t| entries.iter().all(|e| top(e).as_ref() == Some(t))) {
        Some(folder) => format!("{folder}.zip"),
        None => format!("{}.zip", t!("file-manager-files")),
    }
}

// --- as std::fs has them ---

fn missing() -> io::Error {
    ErrorKind::NotFound.into()
}

fn entry(p: &Path) -> io::Result<Entry> {
    TREE.with_borrow(|t| t.entries.get(p).cloned()).ok_or_else(missing)
}

pub struct Metadata {
    folder: bool,
    len: u64,
    modified: SystemTime,
}

impl Metadata {
    pub fn is_dir(&self) -> bool {
        self.folder
    }

    pub fn is_file(&self) -> bool {
        !self.folder
    }

    #[expect(clippy::len_without_is_empty, reason = "as std::fs has it")]
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        Ok(self.modified)
    }
}

pub fn metadata(p: &Path) -> io::Result<Metadata> {
    let e = entry(p)?;
    let len = match &e.node {
        Node::Folder => 0,
        Node::File(Content::Picked(f)) => f.size() as u64,
        Node::File(Content::Written(b)) => b.len() as u64,
    };
    Ok(Metadata { folder: matches!(e.node, Node::Folder), len, modified: e.modified })
}

/// There are no links.
pub fn symlink_metadata(p: &Path) -> io::Result<Metadata> {
    metadata(p)
}

pub fn is_dir(p: &Path) -> bool {
    metadata(p).is_ok_and(|m| m.is_dir())
}

pub fn is_file(p: &Path) -> bool {
    metadata(p).is_ok_and(|m| m.is_file())
}

pub struct DirEntry(PathBuf);

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.0.clone()
    }

    pub fn file_name(&self) -> OsString {
        self.0.file_name().unwrap_or_default().to_os_string()
    }
}

pub fn read_dir(p: &Path) -> io::Result<impl Iterator<Item = io::Result<DirEntry>>> {
    if !matches!(entry(p)?.node, Node::Folder) {
        return Err(ErrorKind::NotADirectory.into());
    }
    let inside: Vec<_> = TREE.with_borrow(|t| t.entries.keys().filter(|k| k.parent() == Some(p)).map(|k| Ok(DirEntry(k.clone()))).collect());
    Ok(inside.into_iter())
}

pub fn read(p: &Path) -> io::Result<Vec<u8>> {
    match entry(p)?.node {
        Node::Folder => Err(ErrorKind::IsADirectory.into()),
        Node::File(Content::Written(b)) => Ok(b.to_vec()),
        Node::File(Content::Picked(f)) => js::read_now(&f, 0., f.size()).map_err(|e| failed(&e)),
    }
}

fn put(p: &Path, bytes: Vec<u8>, modified: SystemTime) {
    TREE.with_borrow_mut(|t| {
        t.entries.insert(p.to_path_buf(), Entry { node: Node::File(Content::Written(Rc::new(bytes))), modified });
        t.new.insert(p.to_path_buf());
    });
}

/// Replace a file whole.
pub fn replace(p: &Path, bytes: &[u8]) -> io::Result<()> {
    if !p.parent().is_some_and(is_dir) {
        return Err(missing());
    }
    put(p, bytes.to_vec(), SystemTime::now());
    Ok(())
}

pub fn remove_file(p: &Path) -> io::Result<()> {
    TREE.with_borrow_mut(|t| {
        t.new.remove(p);
        t.entries.remove(p).map(|_| ()).ok_or_else(missing)
    })
}

pub fn remove_dir_all(p: &Path) -> io::Result<()> {
    if p == Path::new(HOME) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    entry(p)?;
    TREE.with_borrow_mut(|t| {
        t.entries.retain(|k, _| !k.starts_with(p));
        t.new.retain(|k| !k.starts_with(p));
    });
    Ok(())
}

pub fn create_dir(p: &Path) -> io::Result<()> {
    if entry(p).is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    if !p.parent().is_some_and(is_dir) {
        return Err(missing());
    }
    TREE.with_borrow_mut(|t| t.entries.insert(p.to_path_buf(), folder()));
    Ok(())
}

fn create_dir_all(p: &Path) -> io::Result<()> {
    if is_dir(p) {
        return Ok(());
    }
    create_dir_all(p.parent().ok_or_else(missing)?)?;
    create_dir(p)
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    entry(from)?;
    TREE.with_borrow_mut(|t| {
        let moved: Vec<PathBuf> = t.entries.keys().filter(|k| k.starts_with(from)).cloned().collect();
        for old in moved {
            let Ok(rest) = old.strip_prefix(from) else { continue };
            // A path joined to nothing would end in a slash.
            let new = if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) };
            if t.new.remove(&old) {
                t.new.insert(new.clone());
            }
            if let Some(e) = t.entries.remove(&old) {
                t.entries.insert(new, e);
            }
        }
    });
    Ok(())
}

/// Fill a new file with what `from` holds, and its time.  One picked stays
/// the browser's, which has it already and need not download it.
pub fn fill(new: &mut File, from: &Path, _facts: &Metadata) -> io::Result<()> {
    let e = entry(from)?;
    TREE.with_borrow_mut(|t| {
        t.new.remove(&new.path);
        t.entries.insert(new.path.clone(), e);
    });
    Ok(())
}

/// An open file: one being read, or a new one being written.
pub struct File {
    path: PathBuf,
    at: u64,
}

impl File {
    pub fn open(p: &Path) -> io::Result<File> {
        entry(p).map(|_| File { path: p.to_path_buf(), at: 0 })
    }

    pub fn create_new(p: &Path) -> io::Result<File> {
        if entry(p).is_ok() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        replace(p, &[])?;
        File::open(p)
    }

    pub fn set_modified(&self, time: SystemTime) -> io::Result<()> {
        TREE.with_borrow_mut(|t| t.entries.get_mut(&self.path).map(|e| e.modified = time)).ok_or_else(missing)
    }

}

/// How much of a picked file is read at a time.
const PIECE: usize = 4 << 20;

impl io::Read for File {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let Node::File(content) = entry(&self.path)?.node else { return Err(ErrorKind::IsADirectory.into()) };
        let n = match content {
            Content::Written(b) => {
                let rest = b.get(self.at as usize..).unwrap_or_default();
                let n = rest.len().min(into.len());
                if let (Some(to), Some(from)) = (into.get_mut(..n), rest.get(..n)) {
                    to.copy_from_slice(from);
                }
                n
            }
            Content::Picked(f) => {
                let left = (f.size() as u64).saturating_sub(self.at);
                let n = into.len().min(PIECE).min(usize::try_from(left).unwrap_or(usize::MAX));
                if n == 0 {
                    return Ok(0);
                }
                let piece = js::read_now(&f, self.at as f64, (self.at + n as u64) as f64).map_err(|e| failed(&e))?;
                if let Some(to) = into.get_mut(..piece.len()) {
                    to.copy_from_slice(&piece);
                }
                piece.len()
            }
        };
        self.at += n as u64;
        Ok(n)
    }
}

impl io::Write for File {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Entry { node: Node::File(Content::Written(b)), modified } = entry(&self.path)? else { return Err(ErrorKind::PermissionDenied.into()) };
        let mut all = b.to_vec();
        all.extend(bytes);
        put(&self.path, all, modified);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
