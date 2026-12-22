//! Files on the host.

use std::io::{self, Write as _};
use std::path::Path;

/// Replace `path` with `bytes` in one step: the new contents go to a
/// temporary file beside it, which reaches the disk before it is renamed over
/// `path`.  A full disk, a crash, a kill or a power failure part-way leaves
/// the old file whole.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    let write = || {
        let mut f = std::fs::File::create(tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    write().and_then(|()| std::fs::rename(tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(tmp);
    })
}

/// What a copy copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    pub files: u64,
    pub bytes: u64,
}

/// The most entries of one folder copied, and the deepest folder.
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 64;

/// Copy a file, or a folder and everything under it (a folder that is
/// not there copies as an empty one).  What cannot be read, or is past the
/// limits, is an error, and what had been copied to a new place goes: a copy
/// is whole or fails.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<Copied> {
    fn go(from: &Path, to: &Path, depth: usize, c: &mut Copied) -> io::Result<()> {
        if from.is_file() {
            c.bytes += std::fs::copy(from, to)?;
            c.files += 1;
            return Ok(());
        }
        let entries = match std::fs::read_dir(from) {
            Ok(entries) => entries,
            Err(e) if depth == 0 && e.kind() == io::ErrorKind::NotFound => return std::fs::create_dir_all(to),
            Err(e) => return Err(e),
        };
        std::fs::create_dir_all(to)?;
        for (n, e) in entries.enumerate() {
            if depth >= MAX_DEPTH || n >= MAX_ENTRIES {
                return Err(io::Error::other(format!("{} is too large to copy", from.display())));
            }
            let e = e?;
            go(&e.path(), &to.join(e.file_name()), depth + 1, c)?;
        }
        Ok(())
    }
    let new = !to.exists();
    let mut c = Copied::default();
    go(from, to, 0, &mut c).inspect_err(|_| {
        if new {
            let _ = if to.is_dir() { std::fs::remove_dir_all(to) } else { std::fs::remove_file(to) };
        }
    })?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_would_leave_something_out_fails() {
        let d = std::env::temp_dir().join(format!("drongo-copy-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let deep = (0..MAX_DEPTH - 1).fold(d.join("from"), |p, _| p.join("f"));
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("memo"), b"text").unwrap();
        assert_eq!(copy_tree(&d.join("from"), &d.join("to")).unwrap(), Copied { files: 1, bytes: 4 });
        std::fs::create_dir(deep.join("f")).unwrap();
        std::fs::write(deep.join("f/memo"), b"text").unwrap();
        assert!(copy_tree(&d.join("from"), &d.join("again")).is_err());
        assert!(!d.join("again").exists(), "half a copy is not left behind");
        assert_eq!(copy_tree(&d.join("none"), &d.join("empty")).unwrap(), Copied::default());
        assert!(d.join("empty").is_dir());
    }
}
