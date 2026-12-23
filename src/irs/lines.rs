//! What a circuit's TCP connection carries: frames, each with its length
//! in two bytes in front.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::TcpStream;

/// The largest frame a line carries.
const MAX_FRAME: usize = 1500;

/// Frames as they arrive, in however many pieces.
#[derive(Default)]
pub struct Frames(Vec<u8>);

impl Frames {
    /// The next frame, or None when the stream's read timeout passes
    /// before all of it is here.
    pub fn next(&mut self, s: &mut impl Read) -> Result<Option<Vec<u8>>> {
        loop {
            let want = match self.0.first_chunk::<2>() {
                None => 2,
                Some(n) => 2 + usize::from(u16::from_be_bytes(*n)),
            };
            if want > 2 + MAX_FRAME {
                return Err(Error::new(ErrorKind::InvalidData, "a frame too long for a circuit"));
            }
            if self.0.len() >= 2 && self.0.len() == want {
                let frame = self.0.split_off(2);
                self.0.clear();
                return Ok(Some(frame));
            }
            let mut piece = [0; MAX_FRAME];
            match s.read(&mut piece[..want - self.0.len()]) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.0.extend_from_slice(&piece[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
}

/// Send one frame.
pub fn send(s: &mut TcpStream, frame: &[u8]) -> Result<()> {
    let len = u16::try_from(frame.len()).map_err(|_| ErrorKind::InvalidInput)?;
    s.write_all(&[&len.to_be_bytes()[..], frame].concat())
}
