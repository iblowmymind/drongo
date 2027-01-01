//! The file service's tree on the host: the shared folders, each a file
//! drawer in the service's root, their subfolders directories and their
//! files files.
//!
//! A file's content is the host file, as it is, and its version is the end
//! of the host name: `Memo!3` ([`split_version`]).  What the host cannot
//! hold (the Xerox name with any character, the file type, the dates and
//! users, and every attribute a client stores that the service
//! does not interpret, such as ViewPoint's) is kept beside it, in the
//! directory's `.xns-attributes`: one line a child, its host name and then
//! `key=value` fields separated by tabs, with `%XX` escapes.  A file put in
//! a folder on the host has no line: it is version 1 of its host name, of
//! type unspecified, dated by its modification time, and its file ID comes
//! from its place, so nothing is written until a client changes it.

use super::attributes::POSITION;
use super::hold::{hold, Held};
use super::position;
use crate::store::Share;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

/// The directory file each directory keeps its children's attributes in.
pub const SIDECAR: &str = ".xns-attributes";
/// The file a directory keeps its own content in (SDS `.XNSDirContent`):
/// in Filing a directory may have content as a file does.
pub const DIR_CONTENT: &str = ".xns-content";
/// The key a drawer's own metadata has in its sidecar.
pub const DRAWER_SELF: &str = ".";
/// The most children read from one directory, and lines from its sidecar.
pub const MAX_CHILDREN: usize = 20_000;
/// The most bytes of a sidecar read.
const MAX_SIDECAR: u64 = 16 << 20;
/// Seconds between the Xerox epoch (1901) and the Unix epoch.
pub const XEROX_EPOCH: i64 = 2_177_452_800;

/// A file ID: five words, the first two zero (so it never equals a
/// handle's words by accident), the rest a hash or a counter.
pub type FileId = [u16; 5];
pub const NULL_ID: FileId = [0; 5];
pub const ROOT_ID: FileId = [0, 0, 0, 0, 1];

/// A user's name as the service records it: organization, domain, object.
pub type User = [String; 3];

/// A file of the tree: the root, or a path under one of the drawers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// The root of a volume (an index into the tree's volumes): its
    /// children are the volume's file drawers.
    Root(u16),
    /// The drawer `share` (an index into the service's shares) and the
    /// host path under it, empty for the drawer itself.
    In { share: usize, rel: PathBuf },
}

impl Node {
    /// Whether this is `dir` or a file somewhere under it, in one drawer.
    pub fn is_in(&self, dir: &Node) -> bool {
        match (self, dir) {
            (Node::In { share: a, rel }, Node::In { share: b, rel: under }) => a == b && rel.starts_with(under),
            _ => false,
        }
    }
}

/// What the sidecar holds for one child.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub id: Option<FileId>,
    /// The Xerox name, when the host name does not say it.
    pub name: Option<Vec<u8>>,
    pub file_type: Option<u32>,
    pub created_on: Option<u32>,
    pub modified_on: Option<u32>,
    pub read_on: Option<u32>,
    pub created_by: Option<User>,
    pub modified_by: Option<User>,
    pub read_by: Option<User>,
    pub temporary: bool,
    /// Attributes kept as the client gave them, by type.
    pub extra: BTreeMap<u32, Vec<u16>>,
}

impl Meta {
    /// Take a position (a Position attribute's value), or have none until
    /// the directory gives it one.
    pub fn stand(&mut self, position: Option<Vec<u16>>) {
        match position {
            Some(p) => self.extra.insert(POSITION, p),
            None => self.extra.remove(&POSITION),
        };
    }
}

/// A directory's sidecar: its children's metadata by host name.
pub type Sidecar = BTreeMap<String, Meta>;

fn escape(b: &[u8]) -> String {
    let mut s = String::new();
    for &c in b {
        if c.is_ascii_graphic() && c != b'%' && c != b'=' {
            s.push(c as char);
        } else {
            s.push_str(&format!("%{c:02X}"));
        }
    }
    s
}

pub(crate) fn unescape(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(out)
}

fn hex_words(w: &[u16]) -> String {
    w.iter().map(|x| format!("{x:04x}")).collect()
}

fn parse_words(s: &str) -> Option<Vec<u16>> {
    if !s.len().is_multiple_of(4) || s.len() > 4 * 0xffff {
        return None;
    }
    (0..s.len()).step_by(4).map(|i| u16::from_str_radix(s.get(i..i + 4)?, 16).ok()).collect()
}

fn user_field(u: &User) -> String {
    u.iter().map(|p| escape(p.as_bytes())).collect::<Vec<_>>().join(":")
}

fn parse_user(s: &str) -> Option<User> {
    let mut parts = s.split(':').map(|p| unescape(p).map(|b| String::from_utf8_lossy(&b).into_owned()));
    let u = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(u)
}

/// The sidecar of the host directory `dir`, empty when it has none.
pub fn sidecar_of(dir: &Path) -> Sidecar {
    let f = dir.join(SIDECAR);
    match std::fs::metadata(&f) {
        Ok(m) if m.len() <= MAX_SIDECAR => std::fs::read_to_string(&f).map(|t| parse_sidecar(&t)).unwrap_or_default(),
        _ => Sidecar::new(),
    }
}

/// Parse a sidecar; a line that does not parse is skipped.
pub fn parse_sidecar(text: &str) -> Sidecar {
    let mut out = Sidecar::new();
    for line in text.lines().take(MAX_CHILDREN) {
        let mut fields = line.split('\t');
        let Some(host) = fields.next().and_then(unescape).and_then(|b| String::from_utf8(b).ok()) else { continue };
        // "." is the drawer's own line (DRAWER_SELF); no child is named so.
        if host.is_empty() || host.contains(['/', '\\']) || host == ".." {
            continue;
        }
        let mut m = Meta::default();
        for f in fields {
            let Some((k, v)) = f.split_once('=') else { continue };
            let num = || v.parse::<u32>().ok();
            match k {
                "id" => m.id = parse_words(v).and_then(|w| <FileId>::try_from(w).ok()),
                "name" => m.name = unescape(v).filter(|n| n.len() <= 100),
                "type" => m.file_type = num(),
                "createdOn" => m.created_on = num(),
                "modifiedOn" => m.modified_on = num(),
                "readOn" => m.read_on = num(),
                "createdBy" => m.created_by = parse_user(v),
                "modifiedBy" => m.modified_by = parse_user(v),
                "readBy" => m.read_by = parse_user(v),
                "temporary" => m.temporary = v == "1",
                _ => {
                    if let (Some(t), Some(w)) = (k.strip_prefix("attr.").and_then(|t| t.parse().ok()), parse_words(v)) {
                        m.extra.insert(t, w);
                    }
                }
            }
        }
        out.insert(host, m);
    }
    out
}

pub fn format_sidecar(s: &Sidecar) -> String {
    let mut out = String::new();
    for (host, m) in s {
        out.push_str(&escape(host.as_bytes()));
        let mut f = |k: &str, v: String| {
            out.push('\t');
            out.push_str(k);
            out.push('=');
            out.push_str(&v);
        };
        if let Some(id) = m.id {
            f("id", hex_words(&id));
        }
        if let Some(n) = &m.name {
            f("name", escape(n));
        }
        for (k, v) in [("type", m.file_type), ("createdOn", m.created_on), ("modifiedOn", m.modified_on), ("readOn", m.read_on)] {
            if let Some(v) = v {
                f(k, v.to_string());
            }
        }
        for (k, u) in [("createdBy", &m.created_by), ("modifiedBy", &m.modified_by), ("readBy", &m.read_by)] {
            if let Some(u) = u {
                f(k, user_field(u));
            }
        }
        if m.temporary {
            f("temporary", "1".into());
        }
        for (t, w) in &m.extra {
            f(&format!("attr.{t}"), hex_words(w));
        }
        out.push('\n');
    }
    out
}

/// Change the attributes file of the folder `dir`, holding the folder.
/// One that is there but cannot be read is an error: what it says would
/// be lost.
pub fn change_sidecar(dir: &Path, change: impl FnOnce(&mut Sidecar)) -> io::Result<()> {
    let _held = hold([dir]);
    let file = dir.join(SIDECAR);
    let old = match std::fs::metadata(&file) {
        Ok(m) if m.len() > MAX_SIDECAR => return Err(io::Error::other(format!("{} is too large", file.display()))),
        Ok(_) => String::from_utf8_lossy(&std::fs::read(&file)?).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut side = parse_sidecar(&old);
    change(&mut side);
    let new = format_sidecar(&side);
    if new == old {
        Ok(())
    } else if new.is_empty() {
        std::fs::remove_file(&file)
    } else {
        crate::fs::write_atomic(&file, new.as_bytes())
    }
}

/// Files and folders the host's own systems leave in a folder, which no
/// workstation or manager should see: anything starting with "." (the
/// service's attribute file, macOS's .DS_Store and ._ AppleDouble files,
/// .Spotlight-V100, .Trashes, .fseventsd, .TemporaryItems, Linux's
/// .directory and .Trash-*, editors' .swp files), and by name, in any case,
/// Windows's Thumbs.db, ehthumbs.db, ehthumbs_vista.db, desktop.ini,
/// $RECYCLE.BIN and System Volume Information, macOS's Icon\r, Network
/// Trash Folder and Temporary Items, and lost+found.
pub fn is_clutter(host: &str) -> bool {
    const NAMES: [&str; 10] = ["thumbs.db", "ehthumbs.db", "ehthumbs_vista.db", "desktop.ini", "$recycle.bin", "system volume information", "icon\r", "network trash folder", "temporary items", "lost+found"];
    host.starts_with('.') || NAMES.iter().any(|n| n.eq_ignore_ascii_case(host))
}

/// Whether deleting the folder `dir` loses nothing: no file, nor parts of
/// one from floppies.
pub fn is_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut r| r.all(|e| e.is_ok_and(|e| is_clutter(&e.file_name().to_string_lossy())))) && crate::floppy::incomplete::list(dir).is_empty()
}

/// The Xerox name of a host file that has none in its folder's sidecar,
/// such as one copied in on the host: what `host_name` escaped is read
/// back.  A name `host_name` would not have written is taken as it is.
pub fn name_of_host(host: &str) -> Vec<u8> {
    unescape(host).filter(|name| host_name(name) == host).unwrap_or_else(|| host.as_bytes().to_vec())
}

/// A host name without the version it ends in, and that version: `Memo!3`
/// is version 3 of `Memo`.  Rule: this is the only place a version is kept,
/// for Filing and Pup alike.  Only the last `!` counts, before a number
/// from 1 to 65534 (0 and 65535 stand for the lowest and the highest) as
/// Drongo writes it, with no zeros before it.  A name with no such end is
/// version 1 of itself, as one copied in on the host is.  Every file
/// Drongo makes has its version in its name, the first too, so a Xerox
/// name `Memo!3` is `Memo!3!1` and is never misread.
pub fn split_version(host: &str) -> (&str, Option<u16>) {
    let (name, version) = split_version_at(b'!', host.as_bytes());
    (&host[..name.len()], version)
}

/// The same for a name whose version stands after another `mark`: Lisp and
/// Smalltalk write `Memo;3`.
pub fn split_version_at(mark: u8, name: &[u8]) -> (&[u8], Option<u16>) {
    let Some(at) = name.iter().rposition(|b| *b == mark).filter(|at| *at > 0) else { return (name, None) };
    let digits = str::from_utf8(&name[at + 1..]).ok().filter(|v| v.starts_with(|c| matches!(c, '1'..='9')) && v.bytes().all(|b| b.is_ascii_digit()));
    match digits.and_then(|v| v.parse().ok()) {
        Some(v @ 1..=65534) => (&name[..at], Some(v)),
        Some(_) | None => (name, None),
    }
}

/// The version a file with this host name is.
pub fn version_of(host: &str) -> u16 {
    split_version(host).1.unwrap_or(1)
}

/// The other host name that is the same version of the same name: version 1
/// has two, with its version and, from the host, without.
pub fn twin(host: &str) -> Option<String> {
    match split_version(host) {
        (name, Some(1)) => (split_version(name).1.is_none()).then(|| name.to_string()),
        (_, Some(_)) => None,
        (name, None) => Some(format!("{name}!1")),
    }
}

/// The longest host name given to a file: the 255 bytes hosts take, less
/// room for a version (`!65534`) and a suffix while it is written.
const MAX_HOST_NAME: usize = 240;

/// A host name for a Xerox name: characters a host file system may not
/// take, and `%` itself, as `%XX`.  A name that gets too long for a host
/// that way (Japanese ones do) is cut and ends in a number made from the
/// whole of it; its sidecar keeps the name itself (SDS MakeFileName cuts
/// the UNIX name to what the disk takes).
pub fn host_name(name: &[u8]) -> String {
    let s = escaped(name);
    if s.len() <= MAX_HOST_NAME { s } else { numbered(name) }
}

/// The start of a Xerox name's host name and a number made from the whole.
fn numbered(name: &[u8]) -> String {
    let s = escaped(name);
    let mut end = s.len().min(MAX_HOST_NAME - 9);
    // Not in the middle of a `%XX`.
    while end < s.len() && s.as_bytes()[end - 2..end].contains(&b'%') {
        end -= 1;
    }
    let whole = name.iter().fold(0x811c_9dc5_u32, |h, &c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193));
    format!("{}~{whole:08x}", &s[..end])
}

fn escaped(name: &[u8]) -> String {
    let mut s = String::new();
    for &c in name {
        let bad = !(0x20..0x7f).contains(&c) || matches!(c, b'/' | b'\\' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|' | b'%');
        if bad {
            s.push_str(&format!("%{c:02X}"));
        } else {
            s.push(c as char);
        }
    }
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() || s.starts_with('.') {
        return format!("%2E{}", s.trim_start_matches('.'));
    }
    // A Xerox file named like host clutter ("Thumbs.db") is kept under a
    // name the listings don't leave out.
    match s.chars().next() {
        Some(c) if is_clutter(&s) => format!("%{:02X}{}", u32::from(c), &s[c.len_utf8()..]),
        Some(_) | None => s,
    }
}

/// A child of a directory, as the service sees it.
#[derive(Clone, Debug)]
pub struct Child {
    pub host: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: u32,
    pub meta: Meta,
}

impl Child {
    pub fn name(&self) -> Vec<u8> {
        self.meta.name.clone().unwrap_or_else(|| name_of_host(split_version(&self.host).0))
    }
    pub fn version(&self) -> u16 {
        version_of(&self.host)
    }
    /// Its position's words, once it has one.
    pub fn position(&self) -> Option<&[u16]> {
        self.meta.extra.get(&POSITION).and_then(|v| position::words(v))
    }
}

fn xerox_time(t: std::time::SystemTime) -> u32 {
    let unix = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    (unix + XEROX_EPOCH).clamp(0, u32::MAX as i64) as u32
}

/// The File Service's time: the host's moved by the server's Clock Offset,
/// so that dates agree with the clock workstations take from it.
pub fn now(clock_offset: i64) -> u32 {
    (crate::store::now_unix() + clock_offset + XEROX_EPOCH).clamp(0, u32::MAX as i64) as u32
}

/// A stable ID from a place: the drawer's name and the host path.
pub fn hashed_id(volume: &str, rel: &Path) -> FileId {
    // FNV-1a, 48 bits.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in volume.to_ascii_lowercase().bytes().chain([0]).chain(rel.to_string_lossy().bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let w = |k: u32| (h >> (16 * k)) as u16;
    [0, 0, w(2) | 0x8000, w(1), w(0)]
}

/// An ID no file has had: a file made where another was (moved away with
/// its ID, or deleted) is another file, and so is each file of a copy.
pub fn new_id() -> FileId {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut id = hashed_id(&now.to_string(), Path::new(&MADE.fetch_add(1, Ordering::Relaxed).to_string()));
    // Apart from every ID taken from a place.
    id[1] = 1;
    id
}

/// What a drawer of a server's volumes is known by while the service runs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Known {
    /// Its number in the server's volumes; None once it is deleted or its
    /// volume is off-line, when nothing finds it.
    id: Option<i64>,
    first_name: String,
}

/// Which IDs [`Tree::keep_ids`] gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ids {
    New,
    Same,
}

/// The tree: the drawers' folders.
#[derive(Clone)]
pub struct Tree {
    pub shares: Vec<Share>,
    /// The volumes (file services), by name: the shares' servers.
    pub volumes: Vec<String>,
    /// Each share's policy, if it has one.
    pub policy: Vec<Option<crate::services::DrawerPolicy>>,
    /// Which drawer each share is, in a tree that follows the server's
    /// volumes; None in one of fixed folders.
    known: Option<Vec<Known>>,
    /// The volumes that are off-line now, their places kept.
    offline: Vec<String>,
}

impl Tree {
    pub fn new(shares: Vec<Share>) -> Tree {
        let mut volumes: Vec<String> = Vec::new();
        for s in &shares {
            if !volumes.iter().any(|v| v.eq_ignore_ascii_case(&s.server)) {
                volumes.push(s.server.clone());
            }
        }
        let policy = vec![None; shares.len()];
        Tree { shares, volumes, policy, known: None, offline: Vec::new() }
    }

    /// The tree of one folder, whatever is in it.
    pub(crate) fn of(share: Share) -> Tree {
        Tree { volumes: vec![share.server.clone()], policy: vec![None], shares: vec![share], known: None, offline: Vec::new() }
    }

    /// The tree with these volumes too, drawers or not: an empty volume
    /// is a File Service with nothing in it yet.
    pub fn with_volumes(mut self, names: &[String]) -> Tree {
        for n in names {
            if !self.volumes.iter().any(|v| v.eq_ignore_ascii_case(n)) {
                self.volumes.push(n.clone());
            }
        }
        self
    }

    /// The tree with each drawer's access list and page limit.
    pub fn with_policy(mut self, policy: &[crate::services::DrawerPolicy]) -> Tree {
        self.policy = self.shares.iter().map(|s| policy.iter().find(|p| p.dir == s.dir).cloned()).collect();
        self
    }

    /// The tree with the server's volumes as they are now.  Every drawer
    /// and volume keeps its place, renamed or not, so the nodes of open
    /// handles stay right; one that is gone keeps an empty place.
    pub fn following(&self, served: Vec<crate::volumes::Served>, online: &[String]) -> Tree {
        let mut t = if self.known.is_some() { self.clone() } else { Tree::new(Vec::new()) };
        let mut known = t.known.take().unwrap_or_default();
        for (k, policy) in known.iter_mut().zip(&mut t.policy) {
            if !k.id.is_some_and(|id| served.iter().any(|s| s.id == id)) {
                (k.id, *policy) = (None, None);
            }
        }
        for s in served {
            let drawer = Known { id: Some(s.id), first_name: s.first_name };
            match known.iter().position(|k| k.id == drawer.id) {
                Some(i) => (t.shares[i], t.policy[i], known[i]) = (s.share, Some(s.policy), drawer),
                None => {
                    t.shares.push(s.share);
                    t.policy.push(Some(s.policy));
                    known.push(drawer);
                }
            }
        }
        t.known = Some(known);
        t = t.with_volumes(online);
        t.offline = t.volumes.iter().filter(|v| !online.iter().any(|o| o.eq_ignore_ascii_case(v))).cloned().collect();
        t
    }

    fn known(&self, share: usize) -> Option<&Known> {
        self.known.as_ref()?.get(share)
    }

    /// Whether the drawer `share` is served.
    fn there(&self, share: usize) -> bool {
        self.known(share).is_none_or(|k| k.id.is_some())
    }

    /// The volume's drawer a node is, with what it allows, in a tree that
    /// follows the server's volumes.
    pub fn drawer(&self, n: &Node) -> Option<(&Share, &crate::services::DrawerPolicy)> {
        let Node::In { share, rel } = n else { return None };
        if !rel.as_os_str().is_empty() || self.known(*share)?.id.is_none() {
            return None;
        }
        Some((self.shares.get(*share)?, self.policy.get(*share)?.as_ref()?))
    }

    /// The volumes that can be logged on to.
    pub fn online(&self) -> Vec<u16> {
        (0..self.volumes.len()).filter(|&i| !self.offline.contains(&self.volumes[i])).filter_map(|i| u16::try_from(i).ok()).collect()
    }

    /// The volume a client names; with one volume, whatever name it gives.
    /// With no name it is the first (Services 11.2 NSFileCourierServerImpl
    /// 24: a null service is the system volume's).
    pub fn volume_named(&self, name: &str) -> Option<u16> {
        self.volume_index(name).or_else(|| match self.online()[..] {
            [one] => Some(one),
            [first, ..] if name.is_empty() => Some(first),
            [] if self.known.is_none() => Some(0),
            _ => None,
        })
    }

    /// The volume whose object name is `name`.
    pub fn volume_index(&self, name: &str) -> Option<u16> {
        self.online().into_iter().find(|&i| self.volumes[usize::from(i)].split(':').next().unwrap_or("").eq_ignore_ascii_case(name))
    }

    /// The volume of a full name.
    pub fn volume_fully_named(&self, name: &str) -> Option<u16> {
        self.online().into_iter().find(|&i| self.volumes[usize::from(i)].eq_ignore_ascii_case(name))
    }

    /// The volume a drawer is on.
    fn volume_of(&self, share: usize) -> u16 {
        let Some(s) = self.shares.get(share) else { return 0 };
        self.volumes.iter().position(|v| v.eq_ignore_ascii_case(&s.server)).map_or(0, |i| i as u16)
    }

    /// Every volume's root.
    pub fn roots(&self) -> impl Iterator<Item = Node> {
        (0..self.volumes.len().max(1)).map(|v| Node::Root(v as u16))
    }

    pub fn path(&self, n: &Node) -> Option<PathBuf> {
        match n {
            Node::Root(_) => None,
            Node::In { share, rel } => self.there(*share).then(|| self.shares.get(*share).map(|s| s.dir.join(rel))).flatten(),
        }
    }

    /// Where a file's content is on the host: the file itself, or for a
    /// directory its content file (SDS get_data_filename, GetDataFile).
    pub fn data_path(&self, n: &Node) -> Option<PathBuf> {
        let p = self.path(n)?;
        Some(if self.is_dir(n) { p.join(DIR_CONTENT) } else { p })
    }

    pub fn is_dir(&self, n: &Node) -> bool {
        match n {
            Node::Root(_) => true,
            n @ Node::In { .. } => self.path(n).is_some_and(|p| p.is_dir()),
        }
    }

    pub fn parent(&self, n: &Node) -> Option<Node> {
        match n {
            Node::Root(_) => None,
            Node::In { share, rel } if rel.as_os_str().is_empty() => Some(Node::Root(self.volume_of(*share))),
            Node::In { share, rel } => Some(Node::In { share: *share, rel: rel.parent().map(Path::to_path_buf).unwrap_or_default() }),
        }
    }

    pub fn child_node(&self, dir: &Node, host: &str) -> Option<Node> {
        match dir {
            Node::Root(v) => (0..self.shares.len())
                .find(|&i| self.there(i) && self.shares[i].volume == host && self.volume_of(i) == *v)
                .map(|share| Node::In { share, rel: PathBuf::new() }),
            Node::In { share, rel } => Some(Node::In { share: *share, rel: rel.join(host) }),
        }
    }

    pub fn sidecar(&self, dir: &Node) -> Sidecar {
        self.path(dir).map_or_else(Sidecar::new, |p| sidecar_of(&p))
    }

    /// [`change_sidecar`] of the directory `dir`.
    pub fn change_sidecar(&self, dir: &Node, change: impl FnOnce(&mut Sidecar)) -> io::Result<()> {
        change_sidecar(&self.path(dir).ok_or_else(|| io::Error::other("the root keeps no attributes"))?, change)
    }

    /// Where a node's metadata is: a directory and the line in its
    /// sidecar.  A drawer keeps its own, under `DRAWER_SELF` (no child's
    /// host name).
    fn line(&self, n: &Node) -> Option<(Node, String)> {
        let Node::In { rel, .. } = n else { return None };
        Some(match self.parent(n)? {
            Node::Root(_) => (n.clone(), DRAWER_SELF.to_string()),
            parent @ Node::In { .. } => (parent, rel.file_name()?.to_string_lossy().into_owned()),
        })
    }

    /// Hold these directories.
    pub fn hold(&self, dirs: &[&Node]) -> Held {
        hold(dirs.iter().filter_map(|d| self.path(d)))
    }

    /// Hold the directory a node's metadata is in.
    pub fn hold_meta(&self, n: &Node) -> Held {
        hold(self.line(n).and_then(|(dir, _)| self.path(&dir)))
    }

    /// The metadata of one node.
    pub fn meta(&self, n: &Node) -> Meta {
        self.line(n).and_then(|(dir, host)| self.sidecar(&dir).remove(&host)).unwrap_or_default()
    }

    pub fn change_meta(&self, n: &Node, change: impl FnOnce(&mut Meta)) -> io::Result<()> {
        let Some((dir, host)) = self.line(n) else { return Ok(()) };
        self.change_sidecar(&dir, |s| {
            let mut m = s.remove(&host).unwrap_or_default();
            change(&mut m);
            if m != Meta::default() {
                s.insert(host, m);
            }
        })
    }

    pub fn set_meta(&self, n: &Node, meta: Meta) -> io::Result<()> {
        self.change_meta(n, |m| *m = meta)
    }

    pub fn file_id(&self, n: &Node) -> FileId {
        match n {
            Node::Root(0) => ROOT_ID,
            Node::Root(v) => [0, 0, 0, *v, 1],
            Node::In { .. } => self.meta(n).id.unwrap_or_else(|| self.first_id(n)),
        }
    }

    /// The ID a file gets where it is made: from the name its drawer was
    /// made with, so renaming the drawer changes no file's ID.
    pub fn first_id(&self, n: &Node) -> FileId {
        match n {
            Node::Root(_) => self.file_id(n),
            Node::In { share, rel } => {
                let drawer = self.known(*share).map(|k| k.first_name.as_str()).or_else(|| self.volume(n));
                hashed_id(drawer.unwrap_or(""), rel)
            }
        }
    }

    /// Give everything under `dir` IDs that stay its own: new ones to the
    /// files of a copy, and to those about to move with it the ones they
    /// have, where these came from their place.
    pub fn keep_ids(&self, dir: &Node, ids: Ids) -> io::Result<()> {
        let mut stack = vec![dir.clone()];
        while let Some(d) = stack.pop() {
            self.change_sidecar(&d, |side| {
                for c in self.children(&d) {
                    let Some(n) = self.child_node(&d, &c.host) else { continue };
                    let meta = side.entry(c.host).or_default();
                    meta.id = Some(match (ids, meta.id) {
                        (Ids::New, _) => new_id(),
                        (Ids::Same, Some(id)) => id,
                        (Ids::Same, None) => self.first_id(&n),
                    });
                    if c.is_dir {
                        stack.push(n);
                    }
                }
            })?;
        }
        Ok(())
    }

    /// The children of a directory, in host name order.
    pub fn children(&self, dir: &Node) -> Vec<Child> {
        match dir {
            Node::Root(v) => self
                .shares
                .iter()
                .enumerate()
                .filter(|(i, _)| self.there(*i) && self.volume_of(*i) == *v)
                .map(|(i, s)| Child {
                    host: s.volume.clone(),
                    path: s.dir.clone(),
                    is_dir: true,
                    size: 0,
                    mtime: std::fs::metadata(&s.dir).and_then(|m| m.modified()).map_or(0, xerox_time),
                    meta: self.meta(&Node::In { share: i, rel: PathBuf::new() }),
                })
                .collect(),
            Node::In { .. } => {
                let Some(p) = self.path(dir) else { return Vec::new() };
                let Ok(rd) = std::fs::read_dir(&p) else { return Vec::new() };
                // The names before the attributes: a file's line is written
                // before the file is there.
                let entries: Vec<_> = rd.flatten().take(MAX_CHILDREN).collect();
                let mut side = self.sidecar(dir);
                let mut out: Vec<Child> = entries
                    .into_iter()
                    .filter_map(|e| {
                        let host = e.file_name().to_str()?.to_string();
                        if is_clutter(&host) {
                            return None;
                        }
                        let md = e.metadata().ok()?;
                        let meta = side.remove(&host).unwrap_or_default();
                        Some(Child { host, path: e.path(), is_dir: md.is_dir(), size: md.len(), mtime: md.modified().map_or(0, xerox_time), meta })
                    })
                    .collect();
                out.sort_by(|a, b| a.host.cmp(&b.host));
                out
            }
        }
    }

    /// The host name for `version` of `name` in `dir`, a new child's or
    /// that of `moving`, one of the tree's; None if another file has it.
    /// Two names a host cannot tell apart (`Memo` and `Memo.`) are kept
    /// apart by a number.  A directory's first version goes without its
    /// version, unless its name would be misread.
    pub fn new_host_name(&self, dir: &Node, name: &[u8], version: u16, is_dir: bool, moving: Option<&Node>) -> Option<String> {
        let p = self.path(dir)?;
        let own = moving.and_then(|n| self.path(n)?.canonicalize().ok());
        let free = |h: &str| p.join(h).canonicalize().map_or_else(|_| std::fs::symlink_metadata(p.join(h)).is_err(), |at| Some(at) == own);
        [host_name(name), numbered(name)].into_iter().map(|base| if is_dir && version == 1 && split_version(&base).1.is_none() { base } else { format!("{base}!{version}") }).find(|h| free(h))
    }

    /// `name` as [`Meta::name`] keeps it for the file `host`.
    pub fn name_beside(host: &str, name: Vec<u8>) -> Option<Vec<u8>> {
        (name_of_host(split_version(host).0) != name).then_some(name)
    }

    pub fn volume(&self, n: &Node) -> Option<&str> {
        match n {
            Node::Root(_) => None,
            Node::In { share, .. } => Some(&self.shares.get(*share)?.volume),
        }
    }

    /// The node's place under its drawer, for a hashed ID.
    pub fn rel<'a>(&self, n: &'a Node) -> Option<&'a Path> {
        match n {
            Node::Root(_) => None,
            Node::In { rel, .. } => Some(rel),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sidecar_line_keeps_every_field_through_a_round_trip() {
        let mut s = Sidecar::new();
        let mut m = Meta { id: Some([0, 0, 1, 2, 3]), name: Some(b"Letters: 1986\t%".to_vec()), file_type: Some(4353), ..Meta::default() };
        m.created_by = Some(["Xerox".into(), "Dunnock".into(), "John Smith".into()]);
        m.created_on = Some(2_700_000_000);
        m.temporary = true;
        m.extra.insert(4938, vec![1, 0xffff]);
        s.insert("Letters%3A 1986".into(), m);
        assert_eq!(parse_sidecar(&format_sidecar(&s)), s);
    }

    #[test]
    fn a_damaged_sidecar_line_is_skipped_and_bad_fields_dropped() {
        let s = parse_sidecar("ok\ttype=2\tversion=2\tid=zz\n../x\ttype=1\n\ttype=1\nbad%G\n");
        assert_eq!(s.len(), 1);
        assert_eq!(s["ok"].file_type, Some(2));
        assert_eq!(s["ok"].id, None);
    }

    #[test]
    fn host_names_escape_what_a_host_cannot_hold() {
        assert_eq!(host_name(b"Memo"), "Memo");
        assert_eq!(host_name(b"a/b:c"), "a%2Fb%3Ac");
        assert_eq!(host_name(b".hidden"), "%2Ehidden");
        assert_eq!(host_name(b"..."), "%2E");
        assert_eq!(host_name(&[0xe9]), "%E9");
        assert_eq!(host_name(b"Thumbs.db"), "%54humbs.db", "a Xerox file named like host clutter is still listed");
        assert_eq!(host_name(b"desktop.ini"), "%64esktop.ini");
        assert!(!is_clutter(&host_name(b"Thumbs.db")));
    }

    #[test]
    fn the_version_is_the_end_of_the_host_name() {
        for (host, name, version) in [("Memo", "Memo", None), ("Memo!1", "Memo", Some(1)), ("Memo!65534", "Memo", Some(65534)), ("Memo!3!1", "Memo!3", Some(1)), ("Yes!No!2", "Yes!No", Some(2))] {
            assert_eq!(split_version(host), (name, version));
        }
        for whole in ["Memo!", "!3", "Memo!0", "Memo!65535", "Memo!99999999999", "Memo!03", "Memo!+3", "Memo!1_", "Memo!x", ""] {
            assert_eq!(split_version(whole), (whole, None));
        }
        assert_eq!(["Memo", "Memo!1", "Memo!2", "Memo!3!1"].map(twin), [Some("Memo!1".to_string()), Some("Memo".to_string()), None, None]);
    }

    #[test]
    fn names_the_host_cannot_tell_apart_and_names_ending_in_a_version_stay_their_own() {
        let dir = std::env::temp_dir().join(format!("drongo-host-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Plans")).unwrap();
        std::fs::write(dir.join("Memo!1"), b"x").unwrap();
        let tree = Tree::new(vec![Share { server: String::new(), volume: "Drawer".into(), dir: dir.clone() }]);
        let top = Node::In { share: 0, rel: PathBuf::new() };
        let new = |name: &[u8], version, is_dir| tree.new_host_name(&top, name, version, is_dir, None);
        assert_eq!(new(b"Plan", 1, false).as_deref(), Some("Plan!1"));
        assert_eq!(new(b"Plan!7", 1, false).as_deref(), Some("Plan!7!1"));
        assert_eq!((new(b"Folder", 1, true).as_deref(), new(b"Folder", 2, true).as_deref(), new(b"Folder!7", 1, true).as_deref()), (Some("Folder"), Some("Folder!2"), Some("Folder!7!1")));
        let dotted = new(b"Memo.", 1, false).unwrap();
        assert!(dotted.starts_with("Memo~") && dotted.ends_with("!1"), "{dotted}");
        let memo = Node::In { share: 0, rel: "Memo!1".into() };
        assert_eq!(tree.new_host_name(&top, b"Memo", 1, false, Some(&memo)).as_deref(), Some("Memo!1"), "a file may keep its own");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_too_long_for_the_host_once_escaped_is_cut_and_stays_its_own() {
        let japanese = |last: u8| [[0x30, 0xa2].repeat(49), vec![0x30, last]].concat();
        let hosts = [1, 2].map(|last| host_name(&[&[0xe0; 60][..], &japanese(last)[60..]].concat()));
        assert!(hosts.iter().all(|h| h.len() <= MAX_HOST_NAME), "{hosts:?}");
        assert_ne!(hosts[0], hosts[1]);
        for filler in 0..3 {
            let h = host_name(&[&b"abc"[..filler], &[0xe0; 97]].concat());
            assert!(unescape(h.split_once('~').unwrap().0).is_some(), "{h}: no escape is cut in two");
        }
    }

    #[test]
    fn a_file_copied_in_on_the_host_is_listed_by_its_xerox_name() {
        assert_eq!(name_of_host("ViewPoint%3A 6085.Dovescript"), b"ViewPoint: 6085.Dovescript");
        assert_eq!(name_of_host("%E9t%E9"), [0xe9, b't', 0xe9]);
        for own in ["Memo", "ViewPoint: 6085", "100% done", "50%41", "%+1", "caf\u{e9}"] {
            assert_eq!(name_of_host(own), own.as_bytes());
        }
    }

    /// Rule: what macOS, Windows and Linux leave in a folder is never a
    /// file of the File Service: listings (and so enumerate, serialize,
    /// copy and the manager's Browse Files) leave it out.
    #[test]
    fn host_clutter_in_a_drawer_is_not_listed() {
        let dir = std::env::temp_dir().join(format!("drongo-clutter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Plans")).unwrap();
        for f in [".DS_Store", "._Memo", "Thumbs.db", "THUMBS.DB", "ehthumbs.db", "desktop.ini", "Icon\r", ".directory", ".swp", "Memo", "Plans/.DS_Store", "Plans/Desktop.ini", "Plans/Report"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        for d in [".Spotlight-V100", ".Trashes", ".fseventsd", ".TemporaryItems", ".Trash-1000", "$RECYCLE.BIN", "System Volume Information", "lost+found", "Network Trash Folder", "Temporary Items"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let tree = Tree::new(vec![Share { server: String::new(), volume: "Drawer".into(), dir: dir.clone() }]);
        let top = Node::In { share: 0, rel: PathBuf::new() };
        let names: Vec<String> = tree.children(&top).into_iter().map(|c| c.host).collect();
        assert_eq!(names, ["Memo", "Plans"]);
        let plans = Node::In { share: 0, rel: PathBuf::from("Plans") };
        let names: Vec<String> = tree.children(&plans).into_iter().map(|c| c.host).collect();
        assert_eq!(names, ["Report"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
