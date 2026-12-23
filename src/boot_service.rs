//! The Boot Service: the configuration profile that gives files of the
//! File Service their boot file numbers, and the statistics List Boot
//! Statistics shows.
//!
//! The profile (`BootService.profile` in the server's working directory,
//! the prefix's `boot/`) has an entry for each file, in the Boot Service
//! booklet's form:
//!
//! ```text
//! -- comment
//! Key: DLion Germ 25200000030 [Cyan]<Boot>DLion.germ
//! ```
//!
//! type of hardware, type of file (Microcode, Germ or Boot), the boot file
//! number in octal, and the file: `[Volume]<Drawer>Folder>Name`, found when
//! a machine asks for it.  It is read each time the service starts; an
//! entry with a bad field, or whose file is a plain name (a Services boot
//! server keeps its files in its working directory; Drongo does not), is
//! left out with a message in the server log.
//!
//! Drongo adds hardware types for the Pup boot server: `Alto`, `Dolphin`
//! and `Dorado` entries are EFTP boot files, numbered in octal as Alto
//! boot files are (`Key: Alto Boot 10 [IO]<Murray>NetExec.boot`).  Add
//! Boot Preset writes entries from the catalogue in `presets/`.

pub mod presets;
pub mod requests;

use crate::store::{FileStore, Request};
use crate::BootFile;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The name of the server's own profile, in its working directory.
pub const PROFILE_FILE: &str = "BootService.profile";
/// The largest file put in the working directory.
const MAX_BOOT_FILE: usize = 16 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    Microcode,
    Germ,
    Boot,
}

/// One profile entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub hardware: String,
    pub file_type: FileType,
    /// XNS (48-bit) or Pup (16-bit) boot file number.
    pub xns: bool,
    pub number: u64,
    pub name: String,
}

/// Drongo adds Duke and Bounty (the ViewBoard's XGV-PC) to the booklet's.
const XNS_HARDWARE: &[&str] = &["DLion", "DLionTrident", "Dove", "DLight", "Duke", "Bounty"];
const PUP_HARDWARE: &[&str] = &["Alto", "Dolphin", "Dorado"];

impl Entry {
    /// The entry as a profile line: `Key: DLion Boot 25200001000 X.boot`.
    pub fn line(&self) -> String {
        let kind = match self.file_type {
            FileType::Microcode => "Microcode",
            FileType::Germ => "Germ",
            FileType::Boot => "Boot",
        };
        format!("Key: {} {kind} {:o} {}", self.hardware, self.number, self.name)
    }

    /// Take its file from `place`. A file with a path keeps its drawer on a
    /// volume alone, and is in a folder by its own name. A plain name, as
    /// in the profile of a Services boot server, becomes the path of the
    /// file of that name there; it stays plain when there is none.
    pub fn place(&mut self, place: &Place, store: &FileStore) {
        let path = self.name.split_once(']').map_or(self.name.as_str(), |(_, path)| path);
        let volume = &place.volume;
        if path.starts_with('<') && place.folders.is_empty() {
            self.name = format!("[{volume}]{path}");
        } else if let Some(found) = place.find(path, store) {
            self.name = found;
        } else if let Some((_, file)) = path.rsplit_once('>') {
            self.name = place.path(&place.folders, file);
        }
    }
}

/// Where the files of a preset or a profile are: `[Volume]<Drawer>Folder>`,
/// with any number of folders, or a volume alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub volume: String,
    /// The drawer, then the folders in it.
    pub folders: Vec<String>,
}

impl Place {
    /// From what was typed; the brackets of a volume alone and the last `>`
    /// can be left out.
    pub fn parse(text: &str) -> Option<Place> {
        let text = text.trim();
        let (volume, path) = match text.strip_prefix('[') {
            Some(rest) => rest.split_once(']')?,
            None => (text, ""),
        };
        let volume = volume.split(':').next()?.trim();
        let path = path.trim();
        let folders: Vec<String> = match path.strip_prefix('<') {
            Some(p) => p.strip_suffix('>').unwrap_or(p).split('>').map(|f| f.trim().to_string()).collect(),
            None if path.is_empty() => Vec::new(),
            None => return None,
        };
        // "--" starts a comment in a profile, and the store reads the others
        // as patterns, versions or paths of the host.
        let usable = |n: &str| !n.is_empty() && n != "." && n != ".." && !n.contains("--") && !n.contains(['[', ']', '<', '>', '*', '#', '!', ';', '/', '\\', ':']) && !n.contains(char::is_control);
        (usable(volume) && folders.iter().all(|f| usable(f))).then(|| Place { volume: volume.to_string(), folders })
    }

    fn path(&self, folders: &[String], file: &str) -> String {
        let (drawer, rest) = folders.split_first().map_or(("", &[][..]), |(d, rest)| (d.as_str(), rest));
        let rest: String = rest.iter().map(|f| format!("{f}>")).collect();
        format!("[{}]<{drawer}>{rest}{file}", self.volume)
    }

    /// The path of the file there that `path` (`<Drawer>Folder>File`, or a
    /// plain name) names: the one in the folder itself, or else the one
    /// below it whose folders are most like those of `path`.
    fn find(&self, path: &str, store: &FileStore) -> Option<String> {
        let mut parts: Vec<&str> = path.trim_start_matches('<').split('>').collect();
        let file = parts.pop()?;
        let mut comps = self.folders.clone();
        // A pattern's "*" takes in the folders below.
        comps.push("*".into());
        if self.folders.is_empty() {
            comps.push(file.to_string());
        }
        let alike = |dirs: &[String]| dirs.iter().rev().zip(parts.iter().rev()).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
        let found = store.lookup(Some(&self.volume), &Request { comps, version: String::new() });
        let found = found.into_iter().filter(|f| f.name.eq_ignore_ascii_case(file) && !f.dirs.iter().any(|d| d.contains("--")));
        let best = found.min_by_key(|f| {
            let below = f.dirs.len().saturating_sub(self.folders.len());
            (below != 0, std::cmp::Reverse(alike(&f.dirs)), below)
        })?;
        Some(self.path(&best.dirs, &best.name))
    }
}

/// The entries of a profile, and a message for each line left out.
pub fn parse_profile(text: &str) -> (Vec<Entry>, Vec<String>) {
    let (mut entries, mut problems) = (Vec::new(), Vec::new());
    for line in text.split(['\r', '\n']) {
        let line = line.split("--").next().unwrap_or("").trim();
        // A Services profile names its section, "[Boot Service]", as the
        // one on the Standard Etherboot floppies does.
        if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
            continue;
        }
        let Some(rest) = line.strip_prefix("Key:").or_else(|| line.strip_prefix("key:")) else {
            problems.push(format!("Invalid profile entry: {line}"));
            continue;
        };
        let mut rest = rest.trim();
        let mut field = || {
            let (f, after) = rest.split_once(char::is_whitespace)?;
            rest = after.trim_start();
            Some(f)
        };
        // A path of the File Service may have spaces in it.
        let (Some(hardware), Some(file_type), Some(number), name) = (field(), field(), field(), rest) else {
            problems.push(format!("Invalid profile entry: {line}"));
            continue;
        };
        if name.is_empty() || (name.contains(char::is_whitespace) && !name.starts_with(['[', '<'])) {
            problems.push(format!("Invalid profile entry: {line}"));
            continue;
        }
        let hardware = hardware.trim_end_matches(':');
        let xns = if let Some(h) = XNS_HARDWARE.iter().find(|h| h.eq_ignore_ascii_case(hardware)) {
            Some((true, *h))
        } else {
            PUP_HARDWARE.iter().find(|h| h.eq_ignore_ascii_case(hardware)).map(|h| (false, *h))
        };
        let Some((xns, hardware)) = xns else {
            problems.push(format!("Invalid type of hardware in profile entry: {line}"));
            continue;
        };
        let file_type = match file_type.to_ascii_lowercase().as_str() {
            "microcode" => FileType::Microcode,
            "germ" => FileType::Germ,
            "boot" => FileType::Boot,
            _ => {
                problems.push(format!("Invalid type of file in profile entry: {line}"));
                continue;
            }
        };
        let max = if xns { 0xffff_ffff_ffff } else { 0xffff };
        match u64::from_str_radix(number, 8).ok().filter(|n| *n <= max) {
            Some(number) => entries.push(Entry { hardware: hardware.to_string(), file_type, xns, number, name: name.to_string() }),
            None => problems.push(format!("Invalid boot file number format in profile entry. {line}")),
        }
    }
    (entries, problems)
}

/// List Boot Statistics' counts, since the service started.
#[derive(Debug, Default)]
pub struct Stats {
    pub boot_requested: AtomicU64,
    pub boot_sent: AtomicU64,
    pub microcode_requested: AtomicU64,
    pub microcode_sent: AtomicU64,
    microcode: Mutex<HashSet<(bool, u64)>>,
    /// Each request heard, with what became of it.
    pub requests: requests::Requests,
}

impl Stats {
    /// A request for a boot file, and whether this server had it.
    pub fn count(&self, xns: bool, number: u64, found: bool) {
        let microcode = self.microcode.lock().unwrap_or_else(|p| p.into_inner()).contains(&(xns, number));
        let (asked, sent) = if microcode { (&self.microcode_requested, &self.microcode_sent) } else { (&self.boot_requested, &self.boot_sent) };
        asked.fetch_add(1, Ordering::Relaxed);
        if found {
            sent.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn reset(&self, microcode: HashSet<(bool, u64)>) {
        for c in [&self.boot_requested, &self.boot_sent, &self.microcode_requested, &self.microcode_sent] {
            c.store(0, Ordering::Relaxed);
        }
        *self.microcode.lock().unwrap_or_else(|p| p.into_inner()) = microcode;
    }
}

pub struct BootService {
    dir: PathBuf,
    pub stats: std::sync::Arc<Stats>,
    files: Mutex<Vec<BootFile>>,
}

impl BootService {
    pub fn open(dir: &Path) -> std::io::Result<BootService> {
        std::fs::create_dir_all(dir)?;
        Ok(BootService { dir: dir.to_path_buf(), stats: Default::default(), files: Mutex::new(Vec::new()) })
    }

    /// The working directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A working-directory file by name, without regard to case.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        self.list("*").into_iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name)).map(|(n, _, _)| self.dir.join(n))
    }

    /// Working-directory files matching `pattern`: name, created (Unix
    /// seconds) and bytes, by name.
    pub fn list(&self, pattern: &str) -> Vec<(String, i64, u64)> {
        let mut v: Vec<(String, i64, u64)> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
                let name = e.file_name().into_string().ok()?;
                let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                crate::chs::matches(pattern, &name).then_some((name, t, m.len()))
            })
            .collect();
        v.sort_by_key(|(n, _, _)| n.to_ascii_lowercase());
        v
    }

    /// Put a file in the server's working directory (replacing one of that
    /// name); Err says why it was refused.  Used by CMS logs, Adobe
    /// descriptions, and Executive working-directory commands.
    pub fn put(&self, name: &str, data: &[u8]) -> Result<(), String> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') || name.len() > 100 {
            return Err("a working-directory file name is 1 to 100 characters, without slashes".into());
        }
        if data.len() > MAX_BOOT_FILE {
            return Err(format!("a file is at most {MAX_BOOT_FILE} bytes"));
        }
        crate::fs::write_atomic(&self.dir.join(name), data).map_err(|e| e.to_string())
    }

    /// Read the profile and set up the database, as at Boot Service
    /// startup; each message goes to `log`.
    pub fn activate(&self, profile: &str, log: &dyn Fn(&str)) {
        log("Activating Files In Database.");
        let text = match self.find(profile).map(std::fs::read) {
            Some(Ok(b)) => String::from_utf8_lossy(&b).into_owned(),
            _ => {
                log(&format!("{profile} is not on this disk."));
                String::new()
            }
        };
        let (entries, problems) = parse_profile(&text);
        for p in problems {
            log(&p);
        }
        let mut files = Vec::new();
        let mut microcode = HashSet::new();
        for e in entries {
            if !e.name.starts_with(['[', '<']) {
                log(&format!("{} of (#{:o}) must be a File Service path ([Volume]<Drawer>File).", e.name, e.number));
                continue;
            }
            files.retain(|f: &BootFile| !(f.xns == e.xns && f.number == e.number));
            files.push(BootFile { xns: e.xns, number: e.number, file: e.name.clone() });
            if e.file_type == FileType::Microcode {
                microcode.insert((e.xns, e.number));
            }
        }
        self.stats.reset(microcode);
        *self.files.lock().unwrap_or_else(|p| p.into_inner()) = files;
    }

    /// Add `lines` (profile `Key:` entries) to the profile `profile` in the
    /// working directory, under a `-- heading` comment if given, replacing entries
    /// with the same boot file numbers and keeping everything else.
    pub fn merge_entries(&self, profile: &str, lines: &[String], heading: Option<&str>) -> Result<(), String> {
        let (new, problems) = parse_profile(&lines.join("\n"));
        if let Some(p) = problems.into_iter().next() {
            return Err(p);
        }
        let path = self.find(profile).unwrap_or_else(|| self.dir.join(profile));
        let old = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut text: String = old
            .split_inclusive(['\r', '\n'])
            .filter(|line| {
                let (e, _) = parse_profile(line);
                !e.iter().any(|e| new.iter().any(|n| n.xns == e.xns && n.number == e.number))
            })
            .collect();
        if !text.is_empty() && !text.ends_with(['\r', '\n']) {
            text.push('\n');
        }
        if let Some(heading) = heading {
            text.push_str(&format!("-- {heading}\n"));
        }
        for e in lines {
            text.push_str(e.trim());
            text.push('\n');
        }
        crate::fs::write_atomic(&path, text.as_bytes()).map_err(|e| format!("Cannot write {profile}: {e}"))
    }

    /// Take the entries with boot file number `number` (XNS or Pup) out
    /// of the profile `profile` in the working directory, keeping
    /// everything else; false if it had none.
    pub fn remove_entries(&self, profile: &str, xns: bool, number: u64) -> Result<bool, String> {
        let Some(path) = self.find(profile) else { return Ok(false) };
        let old = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| format!("Cannot read {profile}: {e}"))?;
        let text: String = old
            .split_inclusive(['\r', '\n'])
            .filter(|line| {
                let (e, _) = parse_profile(line);
                !e.iter().any(|e| e.xns == xns && e.number == number)
            })
            .collect();
        if text.len() == old.len() {
            return Ok(false);
        }
        crate::fs::write_atomic(&path, text.as_bytes()).map_err(|e| format!("Cannot write {profile}: {e}"))?;
        Ok(true)
    }

    /// The database as last activated.
    pub fn files(&self) -> Vec<BootFile> {
        self.files.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

#[cfg(test)]
mod tests;
