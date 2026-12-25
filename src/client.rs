//! What a person logged on to Drongo in a web browser can reach: the files
//! of the File Service's volumes, their stored desktop, their mail and
//! their printing, each under the rights the Clearinghouse and the access
//! lists give them.
//!
//! Files are reached directly ([`crate::xns::filing::local`]), so the File
//! Service need not be started, and access lists, locks and page limits
//! hold as they do for a workstation.

pub mod api;
mod desktop;
pub mod documents;
pub mod files;
pub mod http;
pub(crate) mod letters;
pub mod mail;
pub mod print;
pub mod store;
#[cfg(test)]
mod tests;

use crate::chs::Name;
use crate::pcfa::{self, Item};
use crate::server::Server;
use crate::xns::filing::tree::XEROX_EPOCH;
use std::sync::Arc;

/// A person at work, as the Clearinghouse named them at logon.
pub struct Client {
    server: Arc<Server>,
    user: Name,
}

impl Client {
    pub fn new(server: Arc<Server>, user: Name) -> Client {
        Client { server, user }
    }

    pub fn user(&self) -> &Name {
        &self.user
    }

    /// Whether they administer the server's domain now.
    fn administers(&self) -> bool {
        self.server.administered_by(&self.user)
    }

    /// A file or folder as a PC File Access file, the form every download
    /// takes unless the person chose raw files.
    pub fn wrapped(&self, item: &Item) -> Vec<u8> {
        pcfa::write(item, self.server.file_time())
    }

    /// A time of the File Service's in seconds since 1970, without the
    /// server's Clock Offset.
    fn unix(&self, xerox: u32) -> i64 {
        i64::from(xerox) - self.server.clock_offset() - XEROX_EPOCH
    }

    /// The other way round.
    fn xerox(&self, unix: i64) -> u32 {
        u32::try_from(unix.saturating_add(self.server.clock_offset() + XEROX_EPOCH).max(0)).unwrap_or(u32::MAX)
    }
}
