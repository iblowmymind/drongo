//! The SSH hosts the ports have reached and the key each showed the first
//! time.  A host that shows another later is not the one it was, and is
//! refused until an administrator has its key forgotten.

use super::{Port, Ports, Protocol, Result};
use rusqlite::{params, OptionalExtension};

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS ssh_hosts (address TEXT PRIMARY KEY, key TEXT NOT NULL, fingerprint TEXT NOT NULL);";

/// A host's public key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKey {
    /// As OpenSSH writes it: its algorithm, a space and its bytes in
    /// base 64.
    pub key: String,
    /// What an administrator compares, `SHA256:...`.
    pub fingerprint: String,
}

/// What a session is told of its host's key.
#[derive(Default)]
pub struct Known {
    pub key: Option<HostKey>,
    /// Keeps the key of a host reached for the first time.
    pub learn: Option<Box<dyn FnOnce(&HostKey) + Send>>,
}

/// A host's address in full: `host`, `host:port`, `[ipv6]` or
/// `[ipv6]:port`, at SSH's port 22 where none is given.
pub(crate) fn address(host: &str) -> String {
    let host = host.trim();
    let has_port = match host.strip_prefix('[').and_then(|h| h.split_once(']')) {
        Some((_, after)) => after.starts_with(':'),
        None => host.matches(':').count() == 1,
    };
    if host.is_empty() || has_port {
        host.to_string()
    } else if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:22")
    } else {
        format!("{host}:22")
    }
}

/// How the table knows a host: names have no case.
fn row(host: &str) -> String {
    address(host).to_ascii_lowercase()
}

impl Ports {
    /// The key of a port's SSH host, once it has been reached.
    pub fn host_key(&self, p: &Port) -> Option<HostKey> {
        if p.protocol != Protocol::Ssh {
            return None;
        }
        let q = "SELECT key, fingerprint FROM ssh_hosts WHERE address = ?1";
        self.db.lock().query_row(q, params![row(&p.host)], |r| Ok(HostKey { key: r.get(0)?, fingerprint: r.get(1)? })).optional().ok().flatten()
    }

    pub fn learn_host_key(&self, host: &str, k: &HostKey) -> Result<()> {
        self.db.lock().execute("INSERT OR IGNORE INTO ssh_hosts (address, key, fingerprint) VALUES (?1, ?2, ?3)", params![row(host), k.key, k.fingerprint])?;
        Ok(())
    }

    /// Forget the key of a port's host: the next one it shows is taken.
    pub fn forget_host_key(&self, p: &Port) -> Result<()> {
        self.db.lock().execute("DELETE FROM ssh_hosts WHERE address = ?1", params![row(&p.host)])?;
        Ok(())
    }

    /// Forget the hosts no port reaches any more.
    pub(super) fn prune_host_keys(&self) -> Result<()> {
        let used: Vec<String> = self.ports()?.iter().filter(|p| p.protocol == Protocol::Ssh).map(|p| row(&p.host)).collect();
        let c = self.db.lock();
        let mut q = c.prepare("SELECT address FROM ssh_hosts")?;
        let kept: Vec<String> = q.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        for a in kept.iter().filter(|a| !used.contains(a)) {
            c.execute("DELETE FROM ssh_hosts WHERE address = ?1", params![a])?;
        }
        Ok(())
    }
}
