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
/// not there copies as an empty one).
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<Copied> {
    fn go(from: &Path, to: &Path, depth: usize, c: &mut Copied) -> io::Result<()> {
        if from.is_file() {
            c.bytes += std::fs::copy(from, to)?;
            c.files += 1;
            return Ok(());
        }
        std::fs::create_dir_all(to)?;
        if depth >= MAX_DEPTH {
            return Ok(());
        }
        let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
        for e in entries.flatten().take(MAX_ENTRIES) {
            go(&e.path(), &to.join(e.file_name()), depth + 1, c)?;
        }
        Ok(())
    }
    let mut c = Copied::default();
    go(from, to, 0, &mut c)?;
    Ok(c)
}
