//! The backups on the disk: each a folder in `<prefix>/backup/` named by
//! when it was made, with a copy of each database where the prefix has it
//! and a `manifest.json` that says what it holds.  The folder is its
//! owner's alone, since the databases hold sealed passwords and keys.

use crate::prefix::{Error, Result};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

/// The prefix's folder of backups.
pub(super) const FOLDER: &str = "backup";
const MANIFEST: &str = "manifest.json";
/// What a backup's folder ends in until it is finished.
const PARTIAL: &str = ".partial";

/// Why a backup was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Maintenance,
    /// The databases a restore replaced, as they were.
    BeforeRestore,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Maintenance => "maintenance",
            Kind::BeforeRestore => "before restore",
        }
    }

    fn parse(s: &str) -> Option<Kind> {
        [Kind::Maintenance, Kind::BeforeRestore].into_iter().find(|k| k.name() == s)
    }
}

/// One of a server's databases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    /// What it is called to people: "Clearinghouse Service".
    pub title: String,
    /// Its file, from the prefix, with `/` between folders.
    pub path: String,
}

/// A backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    /// Its folder's name.
    pub id: String,
    /// When it was made (Unix seconds).
    pub made: i64,
    pub kind: Kind,
    pub databases: Vec<Database>,
    /// The databases it lacks because they were damaged; before a restore,
    /// those it has though they are, which it was made to mend.
    pub damaged: Vec<Database>,
}

impl Set {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(FOLDER).join(&self.id)
    }

    fn write(&self, dir: &Path) -> Result<()> {
        let list = |v: &[Database]| v.iter().map(|d| json!({"title": d.title, "path": d.path})).collect::<Vec<_>>();
        let v = json!({"made": self.made, "kind": self.kind.name(), "databases": list(&self.databases), "damaged": list(&self.damaged)});
        Ok(crate::fs::write_atomic(&dir.join(MANIFEST), v.to_string().as_bytes())?)
    }

    fn read(dir: &Path) -> Option<Set> {
        let id = dir.file_name()?.to_str()?.to_string();
        if id.ends_with(PARTIAL) {
            return None;
        }
        parse(id, &std::fs::read(dir.join(MANIFEST)).ok()?)
    }
}

/// A manifest as `Set::write` writes it; none if it is anything else.  Its
/// paths stay inside the prefix.
pub fn parse(id: String, text: &[u8]) -> Option<Set> {
    let v: Value = serde_json::from_slice(text).ok()?;
    let list = |key: &str| -> Option<Vec<Database>> {
        v[key].as_array()?.iter().map(|d| Some(Database { title: d["title"].as_str()?.to_string(), path: d["path"].as_str().filter(|p| inside(p))?.to_string() })).collect()
    };
    Some(Set { id, made: v["made"].as_i64()?, kind: Kind::parse(v["kind"].as_str()?)?, databases: list("databases")?, damaged: list("damaged")? })
}

/// Whether a path is of a file below the prefix.
pub fn inside(path: &str) -> bool {
    !path.is_empty() && !path.contains('\\') && Path::new(path).components().all(|c| matches!(c, Component::Normal(_)))
}

/// `<prefix>/backup/`, made if it is not there.
pub fn folder(root: &Path) -> Result<PathBuf> {
    let d = root.join(FOLDER);
    #[cfg(unix)]
    let made = std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&d);
    #[cfg(not(unix))]
    let made = std::fs::create_dir(&d);
    match made {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e.into()),
        Ok(()) | Err(_) => Ok(d),
    }
}

/// The backups of the prefix `root`, newest first.
pub fn list(root: &Path) -> Vec<Set> {
    let mut v: Vec<Set> = std::fs::read_dir(root.join(FOLDER)).into_iter().flatten().flatten().filter_map(|e| Set::read(&e.path())).collect();
    v.sort_by(|a, b| (b.made, &b.id).cmp(&(a.made, &a.id)));
    v
}

/// Of the backups `all`, newest first, the newest made by `until` that has a
/// good copy of the database `path`.
pub fn last_good<'a>(all: &'a [Set], path: &str, until: i64) -> Option<&'a Set> {
    all.iter().find(|s| s.kind == Kind::Maintenance && s.made <= until && s.databases.iter().any(|d| d.path == path))
}

/// When a backup made `now` counts as made, always after the others (whose
/// order says which go first, though the host's clock was put back), and its
/// name, the server's date and time then.
pub fn new_id(root: &Path, now: i64) -> (i64, String) {
    let first = list(root).first().map_or(now, |s| now.max(s.made + 1));
    let name = |t: i64| {
        let d = crate::time::DateTime::from_unix(t + crate::time::HostZone::at(t).east);
        format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", d.year, d.month, d.day, d.hour, d.minute, d.second)
    };
    // The hour a clock goes through twice has names twice.
    (first..).map(|t| (t, name(t))).find(|(_, id)| !root.join(FOLDER).join(id).exists()).unwrap_or_default()
}

/// Make a backup: `fill` puts the copies in the folder it is given, and says
/// which databases they are and which are damaged.  If it fails, nothing of
/// the backup stays.
pub fn create(root: &Path, now: i64, fill: impl FnOnce(&Path) -> Result<(Vec<Database>, Vec<Database>)>) -> Result<Set> {
    let folder = folder(root)?;
    let (made, id) = new_id(root, now);
    let partial = folder.join(format!("{id}{PARTIAL}"));
    let write = || -> Result<Set> {
        std::fs::create_dir(&partial)?;
        let (databases, damaged) = fill(&partial)?;
        let set = Set { id, made, kind: Kind::Maintenance, databases, damaged };
        set.write(&partial)?;
        std::fs::rename(&partial, set.dir(root))?;
        Ok(set)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&partial);
    })
}

/// Begin the backup of what a restore is about to replace: its folder,
/// already on the list, for the databases to be moved into.
pub fn set_aside(root: &Path, id: &str, made: i64, databases: Vec<Database>, damaged: Vec<Database>) -> Result<PathBuf> {
    folder(root)?;
    let set = Set { id: id.to_string(), made, kind: Kind::BeforeRestore, databases, damaged };
    let dir = set.dir(root);
    std::fs::create_dir_all(&dir)?;
    set.write(&dir)?;
    Ok(dir)
}

/// Delete the backups there is no more need of: all but the newest `keep`
/// whole ones, those with a damaged database but the last since then, and
/// what restores replaced longer ago than the oldest kept.  So damage, for
/// however many nights, never pushes out a good backup.
pub fn prune(root: &Path, keep: usize) -> Result<()> {
    let all = list(root);
    let whole: Vec<&Set> = all.iter().filter(|s| s.kind == Kind::Maintenance && s.damaged.is_empty()).collect();
    let (newest, oldest) = (whole.first().map(|s| s.made), whole.iter().take(keep).next_back().map(|s| s.made));
    let last_damaged = all.iter().find(|s| s.kind == Kind::Maintenance && !s.damaged.is_empty()).filter(|s| newest.is_none_or(|n| s.made > n));
    let wanted = |s: &Set| match s.kind {
        Kind::Maintenance if s.damaged.is_empty() => whole.iter().take(keep).any(|w| w.id == s.id),
        Kind::Maintenance => last_damaged.is_some_and(|d| d.id == s.id),
        Kind::BeforeRestore => oldest.is_none_or(|o| s.made >= o),
    };
    for s in all.iter().filter(|s| !wanted(s)) {
        std::fs::remove_dir_all(s.dir(root))?;
    }
    Ok(())
}

/// Delete what a backup cut short by a crash left.
pub fn sweep(root: &Path) -> Result<()> {
    for e in std::fs::read_dir(folder(root)?)?.flatten() {
        if e.file_name().to_string_lossy().ends_with(PARTIAL) {
            std::fs::remove_dir_all(e.path())?;
        }
    }
    Ok(())
}

/// Copy a database into a backup's folder, and make sure of the copy.
pub fn save(dir: &Path, path: &str, copy: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let to = dir.join(path);
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    copy(&to).and_then(|()| crate::prefix::check(&to)).inspect_err(|e| {
        if matches!(e, Error::Damaged(_)) {
            let _ = std::fs::remove_file(&to);
        }
    })
}
