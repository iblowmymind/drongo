//! The File Service's volumes and file drawers (`fs/config.db`), as the
//! File Service booklet describes them.  A volume is a file service of its
//! own, registered in the Clearinghouse under its name; its file drawers
//! are the folders `fs/<volume>/<drawer>/`, each with an owner, a page
//! limit and an access list.  The files in them are kept as the Filing
//! tree keeps them (see `xns::filing::tree`).

use crate::prefix::{Db, Error};
use crate::xns::filing::tree::host_name;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};

mod backup;
mod listing;
mod scavenge;
pub use backup::{archive_file, each as each_in_backup, manifest as backup_manifest, Destination, Existing, Increment, Manifest, Medium, Next, Params as BackupParams, Place, Progress, Restore, Stopped, Target, Verdict, MAX_CYCLE};
mod usage;
pub use listing::{Entries, Grant, Summary, EVERYONE};
pub use scavenge::{read_log, Fault, Log, Problem, Report};
pub use usage::{Desktop, OldVersion, Usage};

pub type Result<T> = std::result::Result<T, Error>;

/// Where a volume is: Create Volume leaves it open (mounted but not
/// served), Online Volume serves it, Offline Volume takes it back, and
/// Close Volume puts it away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Closed,
    Open,
    Online,
}

impl State {
    pub const ALL: [State; 3] = [State::Closed, State::Open, State::Online];

    pub fn text(self) -> &'static str {
        match self {
            State::Closed => "closed",
            State::Open => "open",
            State::Online => "online",
        }
    }

    fn parse(s: &str) -> State {
        match s {
            "online" => State::Online,
            "open" => State::Open,
            _ => State::Closed,
        }
    }

    /// A state as typed, if it is one.
    pub fn named(s: &str) -> Option<State> {
        State::ALL.into_iter().find(|x| x.text().eq_ignore_ascii_case(s.trim()))
    }
}

/// Access rights, as Filing's AccessType bits.
pub mod rights {
    pub const READ: u8 = 1;
    pub const WRITE: u8 = 2;
    /// Change the access list.
    pub const OWNER: u8 = 4;
    pub const ADD: u8 = 8;
    pub const REMOVE: u8 = 16;
    pub const ALL: u8 = READ | WRITE | OWNER | ADD | REMOVE;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// The volume's name, "object:domain:organization".
    pub name: String,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawer {
    pub name: String,
    pub owner: String,
    /// Disk pages; 0 is no limit.
    pub page_limit: u32,
    pub access: Vec<(String, u8)>,
    /// A host folder outside the prefix that the drawer serves in place
    /// (Add Host File Drawer), if any.
    pub host: Option<PathBuf>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS volumes (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    state TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS drawers (
    volume TEXT NOT NULL COLLATE NOCASE REFERENCES volumes(name) ON DELETE CASCADE ON UPDATE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE,
    owner TEXT NOT NULL,
    page_limit INTEGER NOT NULL,
    PRIMARY KEY (volume, name)
);
CREATE TABLE IF NOT EXISTS access (
    volume TEXT NOT NULL COLLATE NOCASE,
    drawer TEXT NOT NULL COLLATE NOCASE,
    member TEXT NOT NULL COLLATE NOCASE,
    rights INTEGER NOT NULL,
    PRIMARY KEY (volume, drawer, member),
    FOREIGN KEY (volume, drawer) REFERENCES drawers(volume, name) ON DELETE CASCADE ON UPDATE CASCADE
);
";

/// The directory at each volume's root that holds the 6085/8010
/// desktops users store on the File Service. SDS 14's fsadm5 makes it
/// with every volume (CreateDesktopsDirAttributes): created by
/// Administrator:System Dom:System Org, `*:*:*` may read, add and
/// remove, and it cannot be deleted.
pub const DESKTOPS: &str = "Desktops";
pub const DESKTOPS_OWNER: &str = "Administrator:System Dom:System Org";
pub const DESKTOPS_RIGHTS: u8 = rights::READ | rights::ADD | rights::REMOVE;

/// The most volumes, and drawers on one, a prefix holds.
pub const MAX_VOLUMES: usize = 1000;
pub const MAX_DRAWERS: usize = 10_000;

/// A new drawer name's longest (SDS 14 fsadm5 GetDrawerName: GetText of
/// at most 100 characters).
pub const MAX_DRAWER_NAME: usize = 100;

/// What is wrong with a new drawer name, in SDS 14 fsadm5's words, or
/// none.  GetDrawerName refuses the characters IsIllegalChar names
/// (`# : ; < ' > [ * ] ,`) in a new name; Drongo refuses `/` and `\`
/// as well (SDS allows `/` there), since a drawer is a host folder and
/// `/` parts a Filing pathname.
pub fn drawer_name_problem(name: &str) -> Option<String> {
    if name.chars().any(|c| "#:;<'>[*],/\\".contains(c)) {
        Some("Illegal character.".into())
    } else if name.chars().count() > MAX_DRAWER_NAME {
        Some(format!("Maximum number of characters is {MAX_DRAWER_NAME}"))
    } else {
        None
    }
}

pub struct Volumes {
    db: Db,
    root: PathBuf,
    counted: std::sync::Mutex<listing::Counted>,
}

impl Volumes {
    /// Open `fs/config.db` under the prefix folder `root` (`fs/`).
    pub fn open(root: &Path) -> Result<Volumes> {
        std::fs::create_dir_all(root)?;
        let db = Db::open(&root.join("config.db"), SCHEMA)?;
        {
            // Prefixes made before host drawers have no host column.
            let c = db.lock();
            let has: bool = c.prepare("SELECT 1 FROM pragma_table_info('drawers') WHERE name = 'host'")?.exists([])?;
            if !has {
                c.execute("ALTER TABLE drawers ADD COLUMN host TEXT", [])?;
            }
            c.execute_batch(backup::SCHEMA)?;
        }
        let v = Volumes { db, root: root.to_path_buf(), counted: Default::default() };
        // Volumes made before the desktop directory have none.
        for vol in v.volumes()? {
            v.ensure_desktops(&vol.name)?;
        }
        Ok(v)
    }

    /// Give a volume its desktop directory if it has none.
    pub fn ensure_desktops(&self, volume: &str) -> Result<()> {
        if self.drawer(volume, DESKTOPS)?.is_none() && self.add_drawer(volume, DESKTOPS, DESKTOPS_OWNER, 0)? {
            self.set_access(volume, DESKTOPS, "*:*:*", DESKTOPS_RIGHTS)?;
        }
        Ok(())
    }

    /// Rename a volume and its folder.
    pub fn rename(&self, name: &str, new_name: &str) -> Result<bool> {
        if self.volume(name)?.is_none() || (self.volume(new_name)?.is_some() && !name.eq_ignore_ascii_case(new_name)) {
            return Ok(false);
        }
        let (from, to) = (self.dir(name), self.dir(new_name));
        if from != to && from.exists() {
            std::fs::rename(&from, &to)?;
        }
        let c = self.db.lock();
        c.execute("UPDATE volumes SET name = ?2 WHERE name = ?1", params![name, new_name])?;
        Volumes::rename_backups(&c, name, new_name)?;
        Ok(true)
    }

    /// Delete a volume, its drawers and its own files; host drawers' folders
    /// are left as they are.
    pub fn delete(&self, name: &str) -> Result<()> {
        let d = self.dir(name);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        self.db.lock().execute("DELETE FROM volumes WHERE name = ?1", [name])?;
        Ok(())
    }

    /// Whether a volume holds any file: a drawer's or a desktop.
    pub fn is_empty(&self, name: &str) -> bool {
        self.drawers(name).unwrap_or_default().iter().all(|d| std::fs::read_dir(self.drawer_dir(name, &d.name)).map(|mut r| r.all(|e| e.is_ok_and(|e| crate::xns::filing::tree::is_clutter(&e.file_name().to_string_lossy())))).unwrap_or(true))
    }

    /// The host folder of a volume.
    pub fn dir(&self, volume: &str) -> PathBuf {
        self.root.join(host_name(volume.as_bytes()))
    }

    /// The host folder of a file drawer: its own folder in the volume, or
    /// the outside folder it serves.
    pub fn drawer_dir(&self, volume: &str, drawer: &str) -> PathBuf {
        self.host_folder(volume, drawer).unwrap_or_else(|| self.own_dir(volume, drawer))
    }

    fn own_dir(&self, volume: &str, drawer: &str) -> PathBuf {
        self.dir(volume).join(host_name(drawer.as_bytes()))
    }

    fn host_folder(&self, volume: &str, drawer: &str) -> Option<PathBuf> {
        let c = self.db.lock();
        c.query_row("SELECT host FROM drawers WHERE volume = ?1 AND name = ?2", params![volume, drawer], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten().map(PathBuf::from)
    }

    pub fn volumes(&self) -> Result<Vec<Volume>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, state FROM volumes ORDER BY name LIMIT ?1")?;
        let v = q.query_map([MAX_VOLUMES as i64], |r| Ok(Volume { name: r.get(0)?, state: State::parse(&r.get::<_, String>(1)?) }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn volume(&self, name: &str) -> Result<Option<Volume>> {
        let c = self.db.lock();
        Ok(c.query_row("SELECT name, state FROM volumes WHERE name = ?1", [name], |r| Ok(Volume { name: r.get(0)?, state: State::parse(&r.get::<_, String>(1)?) })).optional()?)
    }

    /// Make a volume (open, with no drawers); false if there is one by that name.
    pub fn create(&self, name: &str) -> Result<bool> {
        if self.volume(name)?.is_some() || self.volumes()?.len() >= MAX_VOLUMES {
            return Ok(false);
        }
        std::fs::create_dir_all(self.dir(name))?;
        self.db.lock().execute("INSERT INTO volumes (name, state) VALUES (?1, ?2)", params![name, State::Open.text()])?;
        self.ensure_desktops(name)?;
        Ok(true)
    }

    pub fn set_state(&self, name: &str, state: State) -> Result<()> {
        self.db.lock().execute("UPDATE volumes SET state = ?2 WHERE name = ?1", params![name, state.text()])?;
        Ok(())
    }

    pub fn drawers(&self, volume: &str) -> Result<Vec<Drawer>> {
        self.read_drawers(volume, None)
    }

    /// A volume's drawers, or the one named.
    fn read_drawers(&self, volume: &str, name: Option<&str>) -> Result<Vec<Drawer>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, owner, page_limit, host FROM drawers WHERE volume = ?1 AND (?3 IS NULL OR name = ?3) ORDER BY name LIMIT ?2")?;
        let mut v: Vec<Drawer> = q
            .query_map(params![volume, MAX_DRAWERS as i64, name], |r| {
                Ok(Drawer { name: r.get(0)?, owner: r.get(1)?, page_limit: r.get(2)?, access: Vec::new(), host: r.get::<_, Option<String>>(3)?.map(PathBuf::from) })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut a = c.prepare("SELECT member, rights FROM access WHERE volume = ?1 AND drawer = ?2 ORDER BY rowid")?;
        for d in &mut v {
            d.access = a.query_map(params![volume, d.name], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        }
        Ok(v)
    }

    pub fn drawer(&self, volume: &str, name: &str) -> Result<Option<Drawer>> {
        Ok(self.read_drawers(volume, Some(name))?.into_iter().next())
    }

    /// Add a drawer, its owner granted full access; false if it exists.
    pub fn add_drawer(&self, volume: &str, name: &str, owner: &str, page_limit: u32) -> Result<bool> {
        if self.drawer(volume, name)?.is_some() || self.drawers(volume)?.len() >= MAX_DRAWERS {
            return Ok(false);
        }
        std::fs::create_dir_all(self.drawer_dir(volume, name))?;
        let c = self.db.lock();
        c.execute("INSERT INTO drawers (volume, name, owner, page_limit) VALUES (?1, ?2, ?3, ?4)", params![volume, name, owner, page_limit])?;
        c.execute("INSERT INTO access (volume, drawer, member, rights) VALUES (?1, ?2, ?3, ?4)", params![volume, name, owner, rights::ALL])?;
        Ok(true)
    }

    /// Add a drawer that serves the existing host folder `folder` in place;
    /// false if the drawer exists.
    pub fn add_host_drawer(&self, volume: &str, name: &str, owner: &str, folder: &Path) -> Result<bool> {
        if !folder.is_dir() {
            return Err(Error::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "no such host folder")));
        }
        if self.drawer(volume, name)?.is_some() || self.drawers(volume)?.len() >= MAX_DRAWERS {
            return Ok(false);
        }
        let folder = folder.canonicalize()?;
        let c = self.db.lock();
        c.execute("INSERT INTO drawers (volume, name, owner, page_limit, host) VALUES (?1, ?2, ?3, 0, ?4)", params![volume, name, owner, folder.to_string_lossy()])?;
        c.execute("INSERT INTO access (volume, drawer, member, rights) VALUES (?1, ?2, ?3, ?4)", params![volume, name, owner, rights::ALL])?;
        Ok(true)
    }

    /// Rename a drawer (its folder too) and set its owner and page limit.
    pub fn change_drawer(&self, volume: &str, name: &str, new_name: &str, owner: &str, page_limit: u32) -> Result<()> {
        let own = self.host_folder(volume, name).is_none();
        if own && (!new_name.eq_ignore_ascii_case(name) || host_name(new_name.as_bytes()) != host_name(name.as_bytes())) {
            std::fs::rename(self.own_dir(volume, name), self.own_dir(volume, new_name))?;
        }
        self.db.lock().execute(
            "UPDATE drawers SET name = ?3, owner = ?4, page_limit = ?5 WHERE volume = ?1 AND name = ?2",
            params![volume, name, new_name, owner, page_limit],
        )?;
        Ok(())
    }

    /// Give `member` `rights` to a drawer (none: take it off the list).
    pub fn set_access(&self, volume: &str, drawer: &str, member: &str, r: u8) -> Result<()> {
        let c = self.db.lock();
        if r == 0 {
            c.execute("DELETE FROM access WHERE volume = ?1 AND drawer = ?2 AND member = ?3", params![volume, drawer, member])?;
        } else {
            c.execute(
                "INSERT INTO access (volume, drawer, member, rights) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO UPDATE SET rights = excluded.rights",
                params![volume, drawer, member, r],
            )?;
        }
        Ok(())
    }

    /// Remove a drawer and everything in it; a host drawer's folder is
    /// left as it is.
    pub fn delete_drawer(&self, volume: &str, name: &str) -> Result<()> {
        let d = self.own_dir(volume, name);
        if self.host_folder(volume, name).is_none() && d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        self.db.lock().execute("DELETE FROM drawers WHERE volume = ?1 AND name = ?2", params![volume, name])?;
        Ok(())
    }

    /// Copy Volume: make `to` a copy of `from`, its drawers (with owners,
    /// page limits and access lists) and their files; what `to` held is
    /// destroyed.  A host drawer is copied into a folder of `to`'s own.
    pub fn copy_volume(&self, from: &str, to: &str) -> Result<crate::fs::Copied> {
        for d in self.drawers(to)? {
            self.delete_drawer(to, &d.name)?;
        }
        let mut total = crate::fs::Copied::default();
        for d in self.drawers(from)? {
            let c = crate::fs::copy_tree(&self.drawer_dir(from, &d.name), &self.own_dir(to, &d.name))?;
            total.files += c.files;
            total.bytes += c.bytes;
            let db = self.db.lock();
            db.execute("INSERT INTO drawers (volume, name, owner, page_limit) VALUES (?1, ?2, ?3, ?4)", params![to, d.name, d.owner, d.page_limit])?;
            for (member, r) in &d.access {
                db.execute("INSERT OR REPLACE INTO access (volume, drawer, member, rights) VALUES (?1, ?2, ?3, ?4)", params![to, d.name, member, r])?;
            }
        }
        Ok(total)
    }

    /// Disk pages (512 bytes) a drawer's files take.
    pub fn pages(&self, volume: &str, drawer: &str) -> u64 {
        pages_under(&self.drawer_dir(volume, drawer))
    }

    /// What each drawer of the online volumes allows.
    pub fn policy(&self) -> Vec<crate::services::DrawerPolicy> {
        let mut v = Vec::new();
        for vol in self.volumes().unwrap_or_default().into_iter().filter(|v| v.state == State::Online) {
            for d in self.drawers(&vol.name).unwrap_or_default() {
                v.push(crate::services::DrawerPolicy { dir: self.drawer_dir(&vol.name, &d.name), access: d.access, page_limit: d.page_limit, owner: d.owner });
            }
        }
        v
    }

    /// The drawers of the online volumes, as the Filing tree serves them.
    pub fn shares(&self) -> Vec<crate::store::Share> {
        let mut v = Vec::new();
        for vol in self.volumes().unwrap_or_default().into_iter().filter(|v| v.state == State::Online) {
            for d in self.drawers(&vol.name).unwrap_or_default() {
                v.push(crate::store::Share { server: vol.name.clone(), volume: d.name.clone(), dir: self.drawer_dir(&vol.name, &d.name) });
            }
        }
        v
    }
}


/// Disk pages (512 bytes) the files under a folder take.
pub fn pages_under(dir: &Path) -> u64 {
    fn walk(p: &Path, depth: usize, files: &mut usize) -> u64 {
        let Ok(rd) = std::fs::read_dir(p) else { return 0 };
        let mut n = 0;
        for e in rd.flatten() {
            *files += 1;
            if *files > 1_000_000 || depth > 64 {
                break;
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => n += walk(&e.path(), depth + 1, files),
                Ok(m) => n += m.len().div_ceil(512),
                Err(_) => {}
            }
        }
        n
    }
    walk(dir, 0, &mut 0)
}

#[cfg(test)]
mod tests;
