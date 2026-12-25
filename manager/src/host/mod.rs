//! What the manager asks of the computer it runs on, which a browser
//! answers its own way: files, the time, work beside the window, the
//! file pickers, printing.  The rest of the manager is the same code in
//! both; nothing outside this folder asks which one it is in, but for the
//! few places that say why.
//!
//! In a browser "this computer" is a tree kept in the page (`web/files.rs`):
//! the files and folders picked or dropped there, and what is saved, which
//! the browser downloads.

#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(any(target_family = "wasm", test))]
mod zip;

#[cfg(not(target_family = "wasm"))]
pub use native::*;
#[cfg(target_family = "wasm")]
pub use web::*;

pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

use std::path::PathBuf;

/// Whether the computer's own files are there to look through.  A page has
/// only the files given to it.
pub const SEES_DISKS: bool = cfg!(not(target_family = "wasm"));

/// What a picker is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    File,
    Files,
    /// Folders, each with everything in it.
    Folders,
}

/// What was dropped on the window from another program: the files and
/// folders, and the names of those that could not be read, with why.
#[derive(Default)]
pub struct Dropped {
    pub paths: Vec<PathBuf>,
    pub unread: Vec<(String, String)>,
}

/// A file picker that is open: what was picked comes later, since a
/// browser says it only after the frame.
pub struct Picking(pub(crate) Picked);

impl Picking {
    /// What was picked, once: None while it is still open.  Nothing picked
    /// is an empty list.
    pub fn take(&mut self) -> Option<Vec<PathBuf>> {
        self.0.take()
    }
}
