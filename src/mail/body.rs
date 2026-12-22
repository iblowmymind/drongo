//! What a body part holds, from the time it comes until the store keeps
//! it: bytes in memory, or a stretch of a file it was written to as it
//! came, so a message of any size passes without being held.

use crate::xns::spool::Spool;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum Body {
    Memory(Vec<u8>),
    /// `len` bytes from byte `start` of a spool, which goes with the last
    /// body that uses it.
    Spooled { spool: Arc<Spool>, start: u64, len: u64 },
}

impl From<Vec<u8>> for Body {
    fn from(b: Vec<u8>) -> Body {
        Body::Memory(b)
    }
}

impl From<Spool> for Body {
    /// Everything written to a closed spool.
    fn from(s: Spool) -> Body {
        let len = s.len();
        Body::Spooled { spool: Arc::new(s), start: 0, len }
    }
}

impl Default for Body {
    fn default() -> Body {
        Body::Memory(Vec::new())
    }
}

impl Body {
    pub fn len(&self) -> u64 {
        match self {
            Body::Memory(b) => b.len() as u64,
            Body::Spooled { len, .. } => *len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `len` bytes of it from byte `start`; None if it does not have them.
    pub fn slice(&self, start: u64, len: u64) -> Option<Body> {
        let end = start.checked_add(len).filter(|e| *e <= self.len())?;
        Some(match self {
            Body::Memory(b) => Body::Memory(b[start as usize..end as usize].to_vec()),
            Body::Spooled { spool, start: at, .. } => Body::Spooled { spool: spool.clone(), start: at + start, len },
        })
    }

    /// All of it in memory.
    pub fn read(&self) -> io::Result<Vec<u8>> {
        match self {
            Body::Memory(b) => Ok(b.clone()),
            Body::Spooled { len, .. } => {
                let mut v = Vec::new();
                if self.reader()?.read_to_end(&mut v)? as u64 != *len {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                Ok(v)
            }
        }
    }

    fn reader(&self) -> io::Result<Box<dyn Read + Send + '_>> {
        Ok(match self {
            Body::Memory(b) => Box::new(b.as_slice()),
            Body::Spooled { spool, start, len } => {
                let mut f = std::fs::File::open(spool.path())?;
                f.seek(SeekFrom::Start(*start))?;
                Box::new(f.take(*len))
            }
        })
    }

    /// Keep it in a file of its own.
    pub fn save(&self, to: &Path) -> io::Result<()> {
        match self {
            Body::Memory(b) => crate::fs::write_atomic(to, b),
            Body::Spooled { len, .. } => {
                let mut copy = Spool::create(to.parent().unwrap_or(Path::new(".")))?;
                if io::copy(&mut self.reader()?, &mut copy)? != *len {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                copy.keep(to)
            }
        }
    }
}
