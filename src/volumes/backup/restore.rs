//! Putting files back from backups: each file into its file drawer and
//! folder, made again if they are gone, with its Filing attributes.

use super::super::{Added, Volumes};
use super::store::{self, each, Entry, Manifest, Next, Place};
use super::{Progress, Stopped};
use crate::store::Share;
use crate::xns::filing::tree::{change_sidecar, host_name, name_of_host, parse_sidecar, split_version, twin, unescape, FileId, Meta, Node, Tree, DRAWER_SELF, SIDECAR, XEROX_EPOCH};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What becomes of a file that is on the volume and in the backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Existing {
    /// The later of the two stays.
    KeepNewer,
    /// The volume becomes as it was at that time (Unix seconds), as the
    /// Services' own restore has it: files changed since then give way to
    /// the backup's, files made or changed since then stay out of it, and
    /// a file whose file ID is elsewhere on the volume was moved.
    AsOf(i64),
    /// The backup's takes its place.
    Overwrite,
    /// Both stay, the backup's as the newest version, unless they are the
    /// same.
    NewVersion,
}

/// A file of a backup that is about to be restored or passed over, by its
/// name as the Services show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found<'a> {
    File(&'a str),
    /// It is elsewhere on the volume; the answer matters only if it is to
    /// stop.
    Duplicate(&'a str),
}

/// The answer to whether to restore a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Restore,
    Skip,
    Stop,
}

/// A container as typed (`Drawer/Folder/File`, a `'` before a character
/// that would mean something else) as the host names of its parts; empty
/// for everything.
pub fn wanted(container: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut chars = container.trim().chars();
    while let Some(c) = chars.next() {
        match (c, parts.last_mut()) {
            ('/', _) => parts.push(String::new()),
            ('\'', Some(p)) => p.extend(chars.next()),
            (c, Some(p)) => p.push(c),
            (_, None) => {}
        }
    }
    parts.iter().filter(|p| !p.is_empty()).map(|p| host_name(p.as_bytes())).collect()
}

/// Whether `path` is `container` or in it; a part of `container` with no
/// version is any version of it.
pub fn inside(path: &[String], container: &[String]) -> bool {
    path.len() >= container.len() && on_the_way(path, container)
}

/// Whether `path` is `container`, in it or a directory it is in.
pub fn on_the_way(path: &[String], container: &[String]) -> bool {
    path.iter().zip(container).all(|(host, wanted)| {
        let ((name, version), (wanted, w)) = (split_version(host), split_version(wanted));
        name.eq_ignore_ascii_case(wanted) && w.is_none_or(|w| version.unwrap_or(1) == w)
    })
}

/// A restore onto a volume, from one backup or several, newest first.
pub struct Restore<'a> {
    volumes: &'a Volumes,
    volume: &'a str,
    container: Vec<String>,
    existing: Existing,
    pub files: u64,
    /// The files of the container the backups had, restored or not.
    pub found: u64,
    /// Files a later backup settled.
    seen: HashSet<String>,
    /// The files there were, as the latest backup lists them; the others
    /// in earlier ones had been deleted or moved.
    listed: Option<HashSet<String>>,
    /// Whether a backup has been gone through: directories nothing is in
    /// come from the latest only.
    later: bool,
    /// The directories' attributes, as the backups have them.
    dirs: HashMap<String, Meta>,
    /// Where directories known to exist are.
    places: HashMap<String, PathBuf>,
    /// Attributes to be written into one directory.
    pending: Option<(PathBuf, Vec<(String, Meta)>)>,
    /// The file IDs in use on the volume.
    ids: HashSet<FileId>,
}

impl<'a> Restore<'a> {
    /// Restore what is in `container` (everything if empty) onto `volume`.
    pub fn new(volumes: &'a Volumes, volume: &'a str, container: &str, existing: Existing) -> Restore<'a> {
        let mut ids = HashSet::new();
        for d in volumes.drawers(volume).unwrap_or_default() {
            ids_under(&volumes.drawer_dir(volume, &d.name), 0, &mut ids);
        }
        Restore {
            volumes,
            volume,
            container: wanted(container),
            existing,
            files: 0,
            found: 0,
            seen: HashSet::new(),
            listed: None,
            later: false,
            dirs: HashMap::new(),
            places: HashMap::new(),
            pending: None,
            ids,
        }
    }

    /// Restore from one backup.  `ask` is told of each file found and
    /// decides.  True unless it said to stop.
    pub fn from(&mut self, place: &Place, progress: &Progress, ask: &mut dyn FnMut(Found) -> Verdict) -> Result<bool, Stopped> {
        let manifest = store::manifest(place)?;
        if !self.later {
            self.listed = store::index(place)?.map(|paths| paths.iter().map(|p| any_twin(p)).collect());
        }
        let mut go = true;
        let r: Result<(), Stopped> = each(place, &mut |e| {
            progress.check()?;
            let next = self.entry(manifest.as_ref(), e, progress, ask)?;
            go = next == Next::Go;
            Ok(next)
        });
        let written = self.write_attributes();
        self.later = true;
        self.dirs.clear();
        r?;
        written?;
        Ok(go)
    }

    fn entry(&mut self, m: Option<&Manifest>, e: Entry, progress: &Progress, ask: &mut dyn FnMut(Found) -> Verdict) -> Result<Next, Stopped> {
        let key = e.path.join("/");
        let wanted = inside(&e.path, &self.container);
        if e.is_dir {
            let own = if e.path.len() == 1 { e.own_attributes().and_then(|s| s.get(DRAWER_SELF)).cloned() } else { e.meta.clone() };
            if let Some(own) = own {
                self.dirs.insert(key, own);
            }
            if wanted && !self.later {
                self.directory(m, &e.path)?;
            }
            return Ok(Next::Go);
        }
        self.found += u64::from(wanted);
        let same = any_twin(&key);
        if !wanted || self.seen.contains(&same) || self.listed.as_ref().is_some_and(|l| !l.contains(&same)) {
            return Ok(Next::Go);
        }
        // One changed after the time wanted may be there from before it in
        // an earlier backup.
        if !matches!(self.existing, Existing::AsOf(t) if e.modified > t) {
            self.seen.insert(same);
        }
        let failed = |x: std::io::Error| Stopped::Failed(format!("{key}: {x}"));
        let Some((host, dir)) = e.path.split_last().filter(|(_, d)| !d.is_empty()) else { return Ok(Next::Go) };
        // Where it goes is only looked at: nothing is made for a file that
        // is then skipped.
        // Version 1 may be there with its version in the host name or not.
        let there = self.look(m, dir).and_then(|d| [Some(host.clone()), twin(host)].into_iter().flatten().find(|h| d.join(h).exists()).map(|h| (d.join(&h), h)));
        let (target, host) = match there {
            Some((path, own)) => (Some(path), own),
            None => (None, host.clone()),
        };
        let now = target.as_deref().map(|p| {
            let md = std::fs::metadata(p);
            (md.as_ref().map_or(0, std::fs::Metadata::len), md.and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64))
        });
        let skip = now.is_some_and(|(size, modified)| match self.existing {
            Existing::KeepNewer => modified >= e.modified,
            Existing::AsOf(t) => e.modified > t || modified <= t && modified >= e.modified,
            Existing::Overwrite => false,
            Existing::NewVersion => (size, modified) == (e.size, e.modified),
        });
        if skip {
            return Ok(Next::Go);
        }
        if let (Existing::AsOf(t), None, Some(meta)) = (self.existing, &target, &e.meta) {
            if meta.created_on.is_some_and(|c| i64::from(c) - XEROX_EPOCH > t) {
                return Ok(Next::Go);
            }
            if meta.id.is_some_and(|id| self.ids.contains(&id)) {
                return Ok(if ask(Found::Duplicate(&e.shown())) == Verdict::Stop { Next::Enough } else { Next::Go });
            }
        }
        match ask(Found::File(&e.shown())) {
            Verdict::Restore => {}
            Verdict::Skip => return Ok(Next::Go),
            Verdict::Stop => return Ok(Next::Enough),
        }
        let parent = self.directory(m, dir)?;
        let mut meta = e.meta.clone().unwrap_or_default();
        let mut host = host;
        if target.is_none() {
            // Its file ID may have gone to the file's new place.
            meta.id = meta.id.filter(|id| self.ids.insert(*id));
        } else if self.existing == Existing::NewVersion {
            self.write_attributes()?;
            let name = meta.name.clone().unwrap_or_else(|| name_of_host(split_version(&host).0));
            let (tree, node) = self.tree(dir, &parent);
            let version = tree.children(&node).iter().filter(|c| c.name().eq_ignore_ascii_case(&name)).map(crate::xns::filing::tree::Child::version).max().unwrap_or(0).saturating_add(1);
            host = tree.new_host_name(&node, &name, version, false, None).ok_or_else(|| Stopped::Failed(format!("{key}: there are too many versions of it")))?;
            meta = Meta { id: None, name: Tree::name_beside(&host, name), ..meta };
        } else {
            let old = std::fs::read_to_string(parent.join(SIDECAR)).map(|t| parse_sidecar(&t)).unwrap_or_default().remove(&host);
            meta.id = old.and_then(|m| m.id).or(meta.id);
        }
        store::put_file(&parent.join(&host), e.data, e.modified).map_err(failed)?;
        self.files += 1;
        progress.add(e.size);
        self.attributes(&parent, host, meta)?;
        Ok(Next::Go)
    }

    /// A tree of the one directory `parent`, for its children's names.
    fn tree(&self, dir: &[String], parent: &Path) -> (Tree, Node) {
        let share = Share { server: self.volume.to_string(), volume: dir.join("/"), dir: parent.to_path_buf() };
        (Tree::of(share), Node::In { share: 0, rel: PathBuf::new() })
    }

    /// The drawer whose folder in a backup is `folder`, by name.
    fn drawer_name(&self, m: Option<&Manifest>, folder: &str) -> String {
        m.and_then(|m| m.drawer(folder)).map(|d| d.name.clone()).unwrap_or_else(|| unescape(folder).map_or_else(|| folder.to_string(), |b| String::from_utf8_lossy(&b).into_owned()))
    }

    /// Where a directory of a backup is on the volume, if it is there.
    fn look(&self, m: Option<&Manifest>, path: &[String]) -> Option<PathBuf> {
        if let Some(p) = self.places.get(&path.join("/")) {
            return Some(p.clone());
        }
        let (folder, below) = path.split_first()?;
        let d = self.volumes.drawer(self.volume, &self.drawer_name(m, folder)).ok()??;
        Some(below.iter().fold(self.volumes.drawer_dir(self.volume, &d.name), |p, s| p.join(s)))
    }

    /// Where a directory of a backup is on the volume, the drawer and
    /// folders that are gone made again.
    fn directory(&mut self, m: Option<&Manifest>, path: &[String]) -> Result<PathBuf, Stopped> {
        let key = path.join("/");
        if let Some(p) = self.places.get(&key) {
            return Ok(p.clone());
        }
        let Some((last, above)) = path.split_last() else { return Err(Stopped::Failed("a file outside every file drawer".into())) };
        let place = if above.is_empty() {
            let name = self.drawer_name(m, last);
            if self.volumes.drawer(self.volume, &name)?.is_none() {
                let was = m.and_then(|m| m.drawer(last));
                if self.volumes.add_drawer(self.volume, &name, was.map_or("", |d| d.owner.as_str()), was.map_or(0, |d| d.page_limit))? != Added::Yes {
                    return Err(Stopped::Failed(format!("file drawer {name} cannot be added")));
                }
                for (member, rights) in was.into_iter().flat_map(|d| &d.access) {
                    self.volumes.set_access(self.volume, &name, member, *rights)?;
                }
                let dir = self.volumes.drawer_dir(self.volume, &name);
                if let Some(own) = self.dirs.get(&key).cloned() {
                    self.attributes(&dir, DRAWER_SELF.to_string(), own)?;
                }
            }
            self.volumes.drawer_dir(self.volume, &name)
        } else {
            let parent = self.directory(m, above)?;
            let p = parent.join(last);
            if !p.is_dir() {
                std::fs::create_dir(&p).map_err(|e| Stopped::Failed(format!("{key}: {e}")))?;
                if let Some(mut own) = self.dirs.get(&key).cloned() {
                    own.id = own.id.filter(|id| self.ids.insert(*id));
                    self.attributes(&parent, last.clone(), own)?;
                }
            }
            p
        };
        self.places.insert(key, place.clone());
        Ok(place)
    }

    /// Keep the attributes of `host` in `dir` until files of another
    /// directory follow.
    fn attributes(&mut self, dir: &Path, host: String, meta: Meta) -> Result<(), Stopped> {
        if self.pending.as_ref().is_some_and(|(d, _)| d != dir) {
            self.write_attributes()?;
        }
        if meta != Meta::default() {
            self.pending.get_or_insert_with(|| (dir.to_path_buf(), Vec::new())).1.push((host, meta));
        }
        Ok(())
    }

    fn write_attributes(&mut self) -> Result<(), Stopped> {
        let Some((dir, metas)) = self.pending.take() else { return Ok(()) };
        Ok(change_sidecar(&dir, |side| side.extend(metas))?)
    }
}

/// The path of a file, the same whether version 1 has its version in the
/// host name or not.
fn any_twin(path: &str) -> String {
    let (dir, host) = path.rsplit_once('/').unwrap_or(("", path));
    let (name, version) = split_version(host);
    format!("{dir}/{name}!{}", version.unwrap_or(1))
}

/// The file IDs the attributes files under `dir` give.
fn ids_under(dir: &Path, depth: usize, out: &mut HashSet<FileId>) {
    if let Ok(b) = std::fs::read(dir.join(SIDECAR)) {
        out.extend(parse_sidecar(&String::from_utf8_lossy(&b)).values().filter_map(|m| m.id));
    }
    if depth >= 64 {
        return;
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            ids_under(&e.path(), depth + 1, out);
        }
    }
}
