//! The Boot Service: the files in its database (the server's working
//! directory, the prefix's `boot/`), the configuration profile that
//! numbers them, and the statistics List Boot Statistics shows.
//!
//! The profile (`BootService.profile`, as on the Standard Etherboot Files
//! floppies; one imported from there is merged into the server's own)
//! has an entry for each file, as the Boot Service booklet gives it:
//!
//! ```text
//! -- comment
//! Key: DLion Germ 25200000030 DLion.germ
//! ```
//!
//! type of hardware, type of file (Microcode, Germ or Boot), the boot file
//! number in octal, and the file's name.  It is read each time the service
//! starts; an entry with a bad field, or whose file is not in the working
//! directory, is left out with a message in the server log.
//!
//! Drongo adds hardware types for the Pup boot server: `Alto`, `Dolphin`
//! and `Dorado` entries are EFTP boot files, numbered in octal as Alto
//! boot files are (`Key: Alto Boot 10 NetExec.boot`).  A file name may
//! also name a file on a file volume, `[Server]<Drawer>Dir>Name`, found
//! when a machine asks for it; Add Boot Preset writes such entries from
//! the catalogue in `presets/`.

pub mod presets;

use crate::BootFile;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The name of the server's own profile, in its working directory.
pub const PROFILE_FILE: &str = "BootService.profile";
/// The largest boot file the management API puts in the working directory.
pub const MAX_BOOT_FILE: usize = 16 << 20;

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
        let f: Vec<&str> = rest.split_whitespace().collect();
        let [hardware, file_type, number, name] = f[..] else {
            problems.push(format!("Invalid profile entry: {line}"));
            continue;
        };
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

    /// Read the profile and set up the database, as at Boot Service
    /// startup; each message goes to `log`.
    /// Put a boot file in the working directory (replacing one of that
    /// name); Err says why it was refused.
    pub fn put(&self, name: &str, data: &[u8]) -> Result<(), String> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') || name.len() > 100 {
            return Err("a boot file name is 1 to 100 characters, without slashes".into());
        }
        if data.len() > MAX_BOOT_FILE {
            return Err(format!("a boot file is at most {MAX_BOOT_FILE} bytes"));
        }
        crate::fs::write_atomic(&self.dir.join(name), data).map_err(|e| e.to_string())
    }

    /// Delete a boot file from the working directory; false if there is none.
    pub fn delete(&self, name: &str) -> std::io::Result<bool> {
        let Some(p) = self.find(name) else { return Ok(false) };
        std::fs::remove_file(p)?;
        Ok(true)
    }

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
            // A file on a file volume is found when it is asked for.
            if e.name.starts_with(['[', '<']) {
                files.retain(|f: &BootFile| !(f.xns == e.xns && f.number == e.number));
                files.push(BootFile { xns: e.xns, number: e.number, file: e.name.clone() });
                if e.file_type == FileType::Microcode {
                    microcode.insert((e.xns, e.number));
                }
                continue;
            }
            let Some(path) = self.find(&e.name) else {
                log(&format!("{} of (#{:o}) is not on this disk.", e.name, e.number));
                continue;
            };
            if e.file_type == FileType::Microcode {
                microcode.insert((e.xns, e.number));
            }
            files.retain(|f: &BootFile| !(f.xns == e.xns && f.number == e.number));
            files.push(BootFile { xns: e.xns, number: e.number, file: path.to_string_lossy().into_owned() });
        }
        self.stats.reset(microcode);
        *self.files.lock().unwrap_or_else(|p| p.into_inner()) = files;
    }

    /// Add `lines` (profile `Key:` entries) to the profile `profile` in the
    /// working directory under a `-- heading` comment, replacing entries
    /// with the same boot file numbers and keeping everything else.
    pub fn merge_entries(&self, profile: &str, lines: &[String], heading: &str) -> Result<(), String> {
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
        text.push_str(&format!("-- {heading}\n"));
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
