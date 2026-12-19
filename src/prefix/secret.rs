//! Sealing secrets: passwords, keys and tokens are kept in the prefix's
//! databases only sealed (ChaCha20-Poly1305) with the prefix's own key,
//! a 32-byte file readable by its owner alone.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use std::io;
use std::path::Path;

const NONCE: usize = 12;

pub struct Sealer {
    cipher: ChaCha20Poly1305,
}

impl Sealer {
    pub fn from_key(key: [u8; 32]) -> Sealer {
        Sealer { cipher: ChaCha20Poly1305::new(&Key::from(key)) }
    }

    /// The key in `path`, or a new one written there.
    pub fn load_or_create(path: &Path) -> io::Result<Sealer> {
        match std::fs::read(path) {
            Ok(b) => {
                let key: [u8; 32] = b.as_slice().try_into().map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the key file is not 32 bytes"))?;
                Ok(Sealer::from_key(key))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let key = random::<32>()?;
                write_private(path, &key)?;
                Ok(Sealer::from_key(key))
            }
            Err(e) => Err(e),
        }
    }

    /// `plain` sealed: a fresh nonce, then the ciphertext and its tag.
    pub fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let nonce = random::<NONCE>().unwrap_or([0; NONCE]);
        let mut out = nonce.to_vec();
        out.extend(self.cipher.encrypt(&Nonce::from(nonce), plain).unwrap_or_default());
        out
    }

    /// What `sealed` holds, if this key sealed it and nothing changed it.
    pub fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < NONCE {
            return None;
        }
        let nonce: [u8; NONCE] = sealed[..NONCE].try_into().ok()?;
        self.cipher.decrypt(&Nonce::from(nonce), &sealed[NONCE..]).ok()
    }
}

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(b)
}

/// Write a file only its owner can read.
pub fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
        f.write_all(data)
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_secret_opens_with_its_key_and_not_when_changed() {
        let s = Sealer::from_key([7; 32]);
        let sealed = s.seal(b"secret");
        assert_ne!(&sealed[NONCE..NONCE + 6], b"secret");
        assert_eq!(s.open(&sealed).as_deref(), Some(&b"secret"[..]));
        let mut bad = sealed.clone();
        bad[NONCE] ^= 1;
        assert_eq!(s.open(&bad), None);
        assert_eq!(Sealer::from_key([8; 32]).open(&sealed), None);
    }
}
