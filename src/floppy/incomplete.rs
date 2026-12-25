//! Files of which only some parts have been copied from floppies, kept in
//! the folder of a volume they will be in.
//!
//! Each is one hidden file ([`Parts::encode`]) named `.incomplete-N`.
//! Rule: only the manager sees them.  Every service, backup and the
//! scavenger passes over names that start with a dot
//! ([`crate::xns::filing::tree::is_clutter`]), so nothing else is needed
//! to keep half a file from a workstation.

use super::parts::{Head, Mismatch, Parts};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

const PREFIX: &str = ".incomplete-";
/// The most of a file read for its head.
const MAX_HEAD: u64 = 1 << 20;

/// Where the folder `dir` keeps its incomplete file `number`.
pub fn path(dir: &Path, number: u32) -> PathBuf {
    dir.join(format!("{PREFIX}{number}"))
}

/// The incomplete files of `dir`, by number.  One that cannot be read is
/// left out.
pub fn list(dir: &Path) -> Vec<(u32, Head)> {
    let mut found: Vec<(u32, Head)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let e = e.ok()?;
            let number = e.file_name().to_str()?.strip_prefix(PREFIX)?.parse().ok()?;
            let mut start = Vec::new();
            std::fs::File::open(e.path()).ok()?.take(MAX_HEAD).read_to_end(&mut start).ok()?;
            Some((number, Head::read(&start)?.0))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found
}

/// The incomplete file `number` of `dir`.
pub fn read(dir: &Path, number: u32) -> Option<Parts> {
    Parts::decode(&std::fs::read(path(dir, number)).ok()?)
}

/// `parts` with what `dir` holds of the same file already, and that one's
/// number.  Pages that differ from the ones here are an error, and nothing
/// changes until [`keep`].
pub fn joined(dir: &Path, mut parts: Parts) -> Result<(Parts, Option<u32>), Mismatch> {
    let same = list(dir).into_iter().find(|(_, head)| head.file == parts.file);
    let Some((number, before)) = same.and_then(|(n, _)| Some((n, read(dir, n)?))) else { return Ok((parts, None)) };
    parts.add(before)?;
    Ok((parts, Some(number)))
}

/// Keep `parts` in `dir`, in place of the incomplete file `number` or as a
/// new one; its number.
pub fn keep(dir: &Path, parts: &Parts, number: Option<u32>) -> io::Result<u32> {
    let number = number.unwrap_or_else(|| (1..).find(|&n| !path(dir, n).exists()).unwrap_or(1));
    crate::fs::write_atomic(&path(dir, number), &parts.encode())?;
    Ok(number)
}
