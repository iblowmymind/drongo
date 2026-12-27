//! Bulk data written to disk as it arrives, as the SDS File Service
//! does (FS_Store reads the stream 10000 bytes at a time into the file):
//! no limit but the disk's.  The spool is a hidden file in the directory
//! the data goes to, so putting it in place is a rename; one that is
//! never put in place is removed.

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The start of every spool file's name: a dot, so directory listings
/// pass it by.
pub const PREFIX: &str = ".drongo-spool-";

static NEXT: AtomicU32 = AtomicU32::new(0);

/// Remove what a server that ended in the middle of a transfer left in
/// `dir`.
pub fn sweep(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(PREFIX) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub struct Spool {
    path: PathBuf,
    file: Option<BufWriter<File>>,
    len: u64,
    kept: bool,
}

impl Spool {
    /// A new, empty spool in `dir`.
    pub fn create(dir: &Path) -> io::Result<Spool> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{PREFIX}{}-{n}", std::process::id()));
        let file = File::create(&path)?;
        Ok(Spool { path, file: Some(BufWriter::with_capacity(64 * 1024, file)), len: 0, kept: false })
    }

    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        let f = self.file.as_mut().ok_or_else(|| io::Error::other("spool closed"))?;
        f.write_all(data)?;
        self.len += data.len() as u64;
        Ok(())
    }

    /// Everything written is on disk.
    pub fn close(&mut self) -> io::Result<()> {
        match self.file.take() {
            Some(f) => f.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all(),
            None => Ok(()),
        }
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Everything written, to read from the start.
    pub fn reopen(&mut self) -> io::Result<File> {
        self.close()?;
        File::open(&self.path)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Put `patches` in place of the bytes from each one's place on.
    pub fn patch(&mut self, patches: &[(u64, [u8; 4])]) -> io::Result<()> {
        use std::io::{Seek, SeekFrom};
        self.close()?;
        if patches.is_empty() {
            return Ok(());
        }
        let mut f = File::options().write(true).open(&self.path)?;
        for (at, bytes) in patches {
            f.seek(SeekFrom::Start(*at))?;
            f.write_all(bytes)?;
        }
        f.sync_all()
    }

    /// Put the data at `to`, in place of anything there.
    pub fn keep(mut self, to: &Path) -> io::Result<()> {
        self.close()?;
        std::fs::rename(&self.path, to)?;
        self.kept = true;
        Ok(())
    }

    /// The data in memory, for a use that needs it whole; at most `limit`
    /// bytes, else None.
    pub fn read(&mut self, limit: usize) -> io::Result<Option<Vec<u8>>> {
        self.close()?;
        if self.len > limit as u64 {
            return Ok(None);
        }
        let mut v = Vec::with_capacity(self.len as usize);
        File::open(&self.path)?.take(limit as u64).read_to_end(&mut v)?;
        Ok(Some(v))
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        if !self.kept {
            self.file = None;
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl std::fmt::Debug for Spool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Spool({} bytes)", self.len)
    }
}

impl Write for Spool {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Spool::write(self, buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("drongo-spool-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_spool_kept_becomes_the_file_and_one_dropped_leaves_nothing() {
        let d = dir("keep");
        let mut s = Spool::create(&d).unwrap();
        s.write(b"abc").unwrap();
        s.write(b"de").unwrap();
        assert_eq!(s.len(), 5);
        s.keep(&d.join("f")).unwrap();
        assert_eq!(std::fs::read(d.join("f")).unwrap(), b"abcde");
        let mut s = Spool::create(&d).unwrap();
        s.write(b"x").unwrap();
        drop(s);
        let names: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["f"]);
        let mut s = Spool::create(&d).unwrap();
        s.write(&[7; 10]).unwrap();
        assert_eq!(s.read(9).unwrap(), None, "more than the limit");
        assert_eq!(s.read(10).unwrap(), Some(vec![7; 10]));
        let _ = std::fs::remove_dir_all(&d);
    }
}
