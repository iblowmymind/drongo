//! Files of the Xerox PARC archive at the Computer History Museum, fetched
//! for the File Service to restore (Mirror from PARC Archive).
//!
//! `paths` reads what was asked for, `catalogue` finds it in the lists the
//! museum publishes, `fonts` adds Cyan's font drawers, and `download`
//! fetches it into one backup a volume (`Place::Folder`).  A "volume" is one
//! of PARC's file servers, such as Indigo.
//!
//! Everything that comes from the museum is bounded and checked: a name that
//! is no plain name ends the mirror, and a file counts only with the size
//! and CRC the museum lists.

mod catalogue;
mod dates;
mod download;
mod fonts;
mod paths;
#[cfg_attr(target_family = "wasm", path = "parc/no_site.rs")]
mod site;

pub use catalogue::{plan, Entry};
pub use download::{download, place, Totals};
pub use paths::Wanted;
pub use site::Site;

use crate::volumes::{Progress, Stopped};
use std::io::Read;
use std::time::Duration;

/// The museum's two sites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Archive {
    Parc,
    /// The earlier Alto archive.  All but 83 of its 14,680 files are in
    /// the PARC archive too, so only those it alone has come from here.
    Alto,
}

impl Archive {
    pub fn host(self) -> &'static str {
        match self {
            Archive::Parc => "xeroxparcarchive.computerhistory.org",
            Archive::Alto => "xeroxalto.computerhistory.org",
        }
    }
}

/// Why the museum did not give something.
#[derive(Debug)]
pub enum Refused {
    /// It does not have it.
    Gone,
    /// It may later: the connection failed, or the server is busy.
    Later(String),
    Never(String),
}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Refused {
        Refused::Later(e.to_string())
    }
}

/// Where files come from: the museum, or a test's own.
pub trait Museum: Send + Sync {
    /// The page or file at `path`, which begins with no `/`.
    fn get(&self, archive: Archive, path: &str) -> Result<Box<dyn Read>, Refused>;
}

/// How long to wait before each further try.
const PAUSES: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(5), Duration::from_secs(20)];

/// Do `work`, again after a pause while it may still succeed.  The outer
/// error ends the mirror.
fn patiently<T>(progress: &Progress, mut work: impl FnMut() -> Result<T, Refused>) -> Result<Result<T, Refused>, Stopped> {
    for pause in PAUSES {
        progress.check()?;
        match work() {
            Err(Refused::Later(_)) => {}
            r => return Ok(r),
        }
        let until = std::time::Instant::now() + pause;
        while std::time::Instant::now() < until {
            progress.check()?;
            std::thread::sleep(Duration::from_millis(50).min(pause));
        }
    }
    Ok(work())
}

fn unreachable(archive: Archive, why: &str) -> Stopped {
    Stopped::Failed(format!("{} did not answer: {why}.", archive.host()))
}

#[cfg(test)]
pub mod tests;
