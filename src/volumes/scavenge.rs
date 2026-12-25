//! The scavenger: Scavenge (and Run Scavenger) check a volume that is not
//! online and put right what is wrong with it, recording each problem in
//! a scavenger log, as a Services 11 server's scavenger did (its errors
//! and log lines are ScavengerLogMessagesImpl's).
//!
//! A Drongo volume is a folder of drawer folders whose files keep their
//! attributes in each directory's sidecar, so what can go wrong is: the
//! volume's folder gone (Error 37, a new root), a drawer's folder gone
//! (Error 16, its contents missing), a folder in the volume that no
//! drawer owns (Error 17, an orphan, moved to a `Scavenge of <date>`
//! drawer made for orphans, Error 38), a sidecar line that does not
//! parse (Error 8) or names a file that is not there (Error 31, the
//! directory's children miscounted), a name too long for Filing (Error
//! 27, truncated), and, in a page-level scavenge, a file that cannot be read
//! (Error 29). Temporary files a stop of the server left are deleted.

use super::{Result, Volumes};
use crate::xns::filing::tree::{self, SIDECAR};
use std::path::{Path, PathBuf};

/// The longest name Filing allows (NSFile names are at most 100 bytes).
const MAX_NAME: usize = 100;
/// The deepest a directory is followed.
const MAX_DEPTH: usize = 64;
/// The most scavenger logs kept; the oldest go first.
const MAX_LOGS: usize = 32;
/// The most bytes of a log read back.
const MAX_LOG_BYTES: u64 = 4 << 20;

/// One thing found wrong with a file, and put right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    MissingPages,
    OrphanFile,
    InvalidAttributeValue { line: String },
    /// Another file of the directory has its name and version.
    VersionTaken,
    StringTooLong { attribute: &'static str },
    UnreadablePages,
    WrongNumberOfChildren { old: usize, new: usize },
    NewRoot,
    OrphanDirectoryCreated,
}

impl Fault {
    fn lines(&self) -> Vec<String> {
        match self {
            Fault::MissingPages => vec!["Error 16 - missing pages".into()],
            Fault::OrphanFile => vec!["Error 17 - orphan file".into()],
            Fault::InvalidAttributeValue { line } => vec!["Error 8 - invalid attribute value".into(), "  attribute type: unknown attribute type".into(), format!("  attribute value: {line}")],
            Fault::VersionTaken => vec!["Error 8 - invalid attribute value".into(), "  attribute type: version".into()],
            Fault::StringTooLong { attribute } => vec!["Error 27 - string is too long".into(), format!("  attribute type: {attribute}")],
            Fault::UnreadablePages => vec!["Error 29 - unreadable pages".into()],
            Fault::WrongNumberOfChildren { old, new } => vec!["Error 31 - wrong number of children".into(), format!("  Old count: {old}"), format!("  New count: {new}")],
            Fault::NewRoot => vec!["Error 37 - new root created".into()],
            Fault::OrphanDirectoryCreated => vec!["Error 38 - orphan directory created".into()],
        }
    }
}

/// A file with problems.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub name: String,
    /// Its file type as the log names it (serverRoot, fileDrawer,
    /// directory, unspecified).
    pub kind: &'static str,
    pub faults: Vec<Fault>,
}

/// What a scavenge did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub volume: String,
    pub started: i64,
    pub elapsed: i64,
    pub files: u64,
    pub page_level: bool,
    pub extended: bool,
    pub problems: Vec<Problem>,
}

impl Report {
    pub fn problem_count(&self) -> usize {
        self.problems.iter().map(|p| p.faults.len()).sum()
    }

    /// The log, as Show Scavenger Log shows it (Services 11.2
    /// NSFileSupportBImpl entries 9 and 13).
    pub fn text(&self, date: &dyn Fn(i64) -> String) -> String {
        use crate::exec::format::{elapsed, Finest};
        let page_level = if self.page_level { "A" } else { "No" };
        let mut v = vec![format!("Scavenge of {} {}", self.volume, date(self.started)), format!("Total elapsed time for scavenge: {}", elapsed(self.elapsed, Finest::Seconds))];
        if self.extended {
            v.push("An extended scavenge was done.".into());
        }
        v.push(format!("{page_level} page-level scavenge was requested."));
        v.push(format!(" {page_level} page-level scavenge was done."));
        v.push("The scavenge was complete".into());
        v.push(format!("Total files on volume: {}", self.files));
        if self.problem_count() > 0 {
            v.push(format!("Total problems on volume: {}", self.problem_count()));
        }
        for p in &self.problems {
            v.push(" --------------------------------".into());
            v.push(p.name.clone());
            v.push(format!("Type: {}", p.kind));
            v.push(format!("Total problems: {}", p.faults.len()));
            for f in &p.faults {
                v.extend(f.lines());
            }
        }
        v.push(self.ending().into());
        v.join("\n") + "\n"
    }

    /// The last line Show Scavenger Log shows (entry 18).
    fn ending(&self) -> &'static str {
        if self.problems.is_empty() {
            "No problems found."
        } else {
            "End of log."
        }
    }
}

/// A scavenger log kept in the prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    /// Its first line, `Scavenge of <volume> <date>`.
    pub title: String,
    pub path: PathBuf,
}

impl Volumes {
    fn logs_dir(&self) -> PathBuf {
        self.root.join("scavenger")
    }

    /// Scavenge `volume`, with a page-level scavenge (every file read)
    /// and an extended one if asked, and keep its log.
    pub fn scavenge(&self, volume: &str, page_level: bool, extended: bool, date: &dyn Fn(i64) -> String) -> Result<Report> {
        let started = crate::store::now_unix();
        let clock = std::time::Instant::now();
        let mut r = Report { volume: volume.to_string(), started, elapsed: 0, files: 0, page_level, extended, problems: Vec::new() };
        let root = self.dir(volume);
        if !root.is_dir() {
            std::fs::create_dir_all(&root)?;
            r.problems.push(Problem { name: volume.to_string(), kind: "serverRoot", faults: vec![Fault::NewRoot] });
        }
        let drawers = self.drawers(volume)?;
        for d in &drawers {
            let dir = self.drawer_dir(volume, &d.name);
            if !dir.is_dir() {
                if d.host.is_some() {
                    // A host drawer's folder is the host's; it is not made.
                    r.problems.push(Problem { name: d.name.clone(), kind: "fileDrawer", faults: vec![Fault::MissingPages] });
                    continue;
                }
                std::fs::create_dir_all(&dir)?;
                r.problems.push(Problem { name: d.name.clone(), kind: "fileDrawer", faults: vec![Fault::MissingPages] });
            }
            r.files += 1;
            walk(&dir, &d.name, page_level, 0, &mut r);
        }
        // Folders of the volume no drawer owns are orphans.
        let owned: Vec<PathBuf> = drawers.iter().map(|d| self.drawer_dir(volume, &d.name)).collect();
        let orphans: Vec<PathBuf> = std::fs::read_dir(&root)?
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && !owned.contains(&e.path()))
            .map(|e| e.path())
            .collect();
        if !orphans.is_empty() {
            let name = format!("Scavenge of {}", date(started));
            if self.add_drawer(volume, &name, "", 0)? == super::Added::Yes {
                r.problems.push(Problem { name: name.clone(), kind: "fileDrawer", faults: vec![Fault::OrphanDirectoryCreated] });
            }
            let into = self.drawer_dir(volume, &name);
            for o in orphans {
                let host = o.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                std::fs::rename(&o, into.join(&host))?;
                r.problems.push(Problem { name: format!("{name}/{host}"), kind: if into.join(&host).is_dir() { "directory" } else { "unspecified" }, faults: vec![Fault::OrphanFile] });
                r.files += 1;
            }
        }
        r.elapsed = clock.elapsed().as_secs() as i64;
        self.keep_log(&r, date)?;
        Ok(r)
    }

    fn keep_log(&self, r: &Report, date: &dyn Fn(i64) -> String) -> Result<()> {
        let dir = self.logs_dir();
        std::fs::create_dir_all(&dir)?;
        let base = format!("{}-{}", r.started, tree::host_name(r.volume.as_bytes()));
        let file = (1..).map(|n| dir.join(if n == 1 { format!("{base}.log") } else { format!("{base}-{n}.log") })).find(|f| !f.exists()).unwrap_or_default();
        crate::fs::write_atomic(&file, r.text(date).as_bytes())?;
        let logs = self.scavenger_logs();
        for old in logs.iter().take(logs.len().saturating_sub(MAX_LOGS)) {
            let _ = std::fs::remove_file(&old.path);
        }
        Ok(())
    }

    /// The scavenger logs kept, oldest first.
    pub fn scavenger_logs(&self) -> Vec<Log> {
        let mut v: Vec<(i64, Log)> = std::fs::read_dir(self.logs_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().into_string().ok()?;
                let t: i64 = n.strip_suffix(".log")?.split('-').next()?.parse().ok()?;
                let title = read_log(&e.path()).ok()?.lines().next()?.to_string();
                Some((t, Log { title, path: e.path() }))
            })
            .collect();
        v.sort_by(|(t, a), (u, b)| t.cmp(u).then_with(|| a.path.as_os_str().len().cmp(&b.path.as_os_str().len())).then_with(|| a.path.cmp(&b.path)));
        v.into_iter().map(|(_, l)| l).collect()
    }
}

/// A log's text, bounded.
pub fn read_log(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(path)?.take(MAX_LOG_BYTES).read_to_string(&mut s)?;
    Ok(s)
}

/// Give each file whose name and version another of its directory has the
/// next version nobody has, renamed so, and return their new host names (the Services 11.2
/// scavenger, NSScavIndexImpl; on a host, `Memo` and `memo` are two files
/// but one name).
fn part_versions(dir: &Path, side: &mut tree::Sidecar) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut hosts: Vec<String> = rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|h| !tree::is_clutter(h)).take(tree::MAX_CHILDREN).collect();
    hosts.sort();
    let mut names: std::collections::HashMap<Vec<u8>, Vec<(u16, String)>> = std::collections::HashMap::new();
    for host in hosts {
        let (base, version) = tree::split_version(&host);
        let name = side.get(&host).and_then(|m| m.name.clone()).unwrap_or_else(|| tree::name_of_host(base)).to_ascii_lowercase();
        names.entry(name).or_default().push((version.unwrap_or(1), host));
    }
    let mut parted = Vec::new();
    for files in names.into_values() {
        let mut taken: std::collections::BTreeSet<u16> = files.iter().map(|(v, _)| *v).collect();
        let mut seen = std::collections::BTreeSet::new();
        for (version, host) in files {
            if seen.insert(version) {
                continue;
            }
            let base = tree::split_version(&host).0;
            let Some(free) = (version..u16::MAX).find(|v| !taken.contains(v) && !dir.join(format!("{base}!{v}")).exists()) else { continue };
            let new = format!("{base}!{free}");
            if std::fs::rename(dir.join(&host), dir.join(&new)).is_err() {
                continue;
            }
            taken.insert(free);
            if let Some(meta) = side.remove(&host) {
                side.insert(new.clone(), meta);
            }
            parted.push(new);
        }
    }
    parted.sort();
    parted
}

/// Check a directory and what is under it.
fn walk(dir: &Path, name: &str, page_level: bool, depth: usize, r: &mut Report) {
    if depth > MAX_DEPTH {
        return;
    }
    let _held = crate::xns::filing::hold::hold([dir]);
    let mut faults = Vec::new();
    let side_path = dir.join(SIDECAR);
    let text = std::fs::read_to_string(&side_path).unwrap_or_default();
    let mut side = tree::parse_sidecar(&text);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut changed = false;
    for l in lines.iter().filter(|l| tree::parse_sidecar(l).is_empty()) {
        faults.push(Fault::InvalidAttributeValue { line: l.chars().take(80).collect() });
        changed = true;
    }
    // Temporary files go: nobody has one open on a volume that is not
    // online (NSScavTableImpl 20). A stop of the server can leave some.
    side.retain(|host, m| {
        let path = dir.join(host);
        let gone = m.temporary && host_child(host) && if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) }.is_ok();
        changed |= gone;
        !gone
    });
    let old = side.len();
    side.retain(|host, _| dir.join(host).exists());
    if side.len() != old {
        faults.push(Fault::WrongNumberOfChildren { old, new: side.len() });
        changed = true;
    }
    // A name too long is dropped as the sidecar is read; it is kept
    // truncated instead.
    for l in &lines {
        let mut fields = l.split('\t');
        let Some(host) = fields.next().and_then(tree::unescape).and_then(|b| String::from_utf8(b).ok()) else { continue };
        let long = fields.filter_map(|f| f.strip_prefix("name=")).filter_map(tree::unescape).find(|n| n.len() > MAX_NAME);
        if let (Some(mut n), Some(meta)) = (long, side.get_mut(&host)) {
            n.truncate(MAX_NAME);
            meta.name = Some(n);
            r.problems.push(Problem { name: format!("{name}/{host}"), kind: "unspecified", faults: vec![Fault::StringTooLong { attribute: "name" }] });
            changed = true;
        }
    }
    for host in part_versions(dir, &mut side) {
        r.problems.push(Problem { name: format!("{name}/{host}"), kind: "unspecified", faults: vec![Fault::VersionTaken] });
        changed = true;
    }
    if changed {
        let _ = crate::fs::write_atomic(&side_path, tree::format_sidecar(&side).as_bytes());
    }
    if !faults.is_empty() {
        r.problems.push(Problem { name: name.to_string(), kind: if depth == 0 { "fileDrawer" } else { "directory" }, faults });
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().filter(|e| !tree::is_clutter(&e.file_name().to_string_lossy())).take(tree::MAX_CHILDREN).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let child = format!("{name}/{}", e.file_name().to_string_lossy());
        r.files += 1;
        // A link leads out of the volume, or back into it: what it names
        // is not this directory's to put right (SDS DeleteExtraAttrFiles).
        if e.file_type().is_ok_and(|t| t.is_symlink()) {
            continue;
        }
        if e.path().is_dir() {
            walk(&e.path(), &child, page_level, depth + 1, r);
        } else if page_level && !readable(&e.path()) {
            r.problems.push(Problem { name: child, kind: "unspecified", faults: vec![Fault::UnreadablePages] });
        }
    }
}

/// Whether a sidecar's host name is a file of the directory itself.
fn host_child(host: &str) -> bool {
    let mut parts = Path::new(host).components();
    matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(_)), None))
}

/// Whether every byte of a file can be read.
fn readable(path: &Path) -> bool {
    std::fs::File::open(path).and_then(|mut f| std::io::copy(&mut f, &mut std::io::sink())).is_ok()
}
