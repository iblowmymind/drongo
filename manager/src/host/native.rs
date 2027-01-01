//! The manager as a program of its own.

mod fixed;
mod pointer;

pub use fixed::{draws_letters, fixed_font};
pub use pointer::during_drag as dragged_at;

use super::{Dropped, Pick};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

/// The system's files.
pub mod fs {
    pub use std::fs::*;
    use std::io::Result;
    use std::path::Path;

    pub fn is_dir(p: &Path) -> bool {
        p.is_dir()
    }

    pub fn is_file(p: &Path) -> bool {
        p.is_file()
    }

    /// Fill a new file with what `from` holds, and its time and permissions.
    pub fn fill(new: &mut File, from: &Path, facts: &Metadata) -> Result<()> {
        std::io::copy(&mut File::open(from)?, new)?;
        new.set_modified(facts.modified()?)?;
        new.set_permissions(facts.permissions())
    }

    /// Replace a file whole.
    pub fn replace(p: &Path, bytes: &[u8]) -> Result<()> {
        drongo::fs::write_atomic(p, bytes)
    }

    /// Files written are where they belong already.
    pub fn give_out(_kept_back: impl Fn(&Path) -> bool) {}
}

/// A program opens on its first page.
pub fn shown() -> String {
    String::new()
}

/// Only a browser loads a page again.
pub fn show(_name: &str) {}

/// Do `work` beside the window: on a thread of its own, where what it
/// waits for simply blocks.
pub fn spawn(name: String, work: impl FnOnce() -> Work + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new().name(name).spawn(move || now(work())).map(drop)
}

/// What `spawn` does.
pub type Work = std::pin::Pin<Box<dyn Future<Output = ()>>>;

/// The outcome of `work`.  Nothing here waits but by blocking, so one look
/// is enough; `Client`'s calls and `Inbox` are such.
pub fn now<T>(work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(done) = work.as_mut().poll(&mut context) {
            return done;
        }
        std::thread::yield_now();
    }
}

/// Where work beside the window hears of what to do.
pub struct Inbox<T>(mpsc::Receiver<T>);
pub struct Outbox<T>(mpsc::Sender<T>);

pub fn channel<T>() -> (Outbox<T>, Inbox<T>) {
    let (tx, rx) = mpsc::channel();
    (Outbox(tx), Inbox(rx))
}

impl<T> Outbox<T> {
    /// False when nobody listens any more.
    pub fn send(&self, t: T) -> bool {
        self.0.send(t).is_ok()
    }
}

/// What an `Inbox` heard.
pub enum Heard<T> {
    Got(T),
    /// Nothing, until the time given.
    Late,
    /// Nobody sends any more.
    Closed,
}

impl<T> Inbox<T> {
    pub async fn next(&mut self, until: Instant) -> Heard<T> {
        match self.0.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(t) => Heard::Got(t),
            Err(mpsc::RecvTimeoutError::Timeout) => Heard::Late,
            Err(mpsc::RecvTimeoutError::Disconnected) => Heard::Closed,
        }
    }
}

/// The picker's answer, which the system's gives at once.
pub(crate) struct Picked(Option<Vec<PathBuf>>);

impl Picked {
    pub(crate) fn take(&mut self) -> Option<Vec<PathBuf>> {
        self.0.take()
    }
}

/// Open the system's file picker.
pub fn pick(title: &str, what: Pick) -> super::Picking {
    let dialog = rfd::FileDialog::new().set_title(title);
    super::Picking(Picked(Some(match what {
        Pick::File => dialog.pick_file().into_iter().collect(),
        Pick::Files => dialog.pick_files().unwrap_or_default(),
        Pick::Folders => dialog.pick_folders().unwrap_or_default(),
    })))
}

/// Pick the path of a file to open or `save`.
pub fn pick_path(filter: (&str, &[&str]), save: bool) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new().add_filter(filter.0, filter.1);
    if save { dialog.save_file() } else { dialog.pick_file() }
}

/// What was dropped on the window since the last frame.
pub fn take_dropped(ctx: &eframe::egui::Context) -> Dropped {
    let paths = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
    Dropped { paths, unread: Vec::new() }
}

/// Save a new file where the person says in the system's Save As dialog,
/// which asks before replacing one; None when it is cancelled.
pub fn save_as(title: &str, name: &str, filter: (&str, &[&str]), bytes: &[u8]) -> io::Result<Option<PathBuf>> {
    let mut dialog = rfd::FileDialog::new().set_title(title).set_file_name(name).add_filter(filter.0, filter.1);
    if let Some(dir) = downloads() {
        dialog = dialog.set_directory(dir);
    }
    let Some(path) = dialog.save_file() else { return Ok(None) };
    std::fs::write(&path, bytes).map(|()| Some(path))
}

pub fn home() -> PathBuf {
    home_folder().unwrap_or_else(|| PathBuf::from("/"))
}

fn home_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// The Downloads folder, else the home folder.
pub fn downloads() -> Option<PathBuf> {
    let home = home_folder()?;
    let d = home.join("Downloads");
    Some(if d.is_dir() { d } else { home })
}

/// The languages the person reads, best first (`LC_ALL`, `LC_MESSAGES`,
/// `LANG`, as `tr_TR.UTF-8`).
pub fn languages() -> Vec<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).filter(|v| !v.is_empty() && v != "C" && v != "POSIX").collect()
}

/// Give `then` the clipboard's text; false when it could not be read.
pub fn paste(then: impl FnOnce(String)) -> bool {
    let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok().filter(|t| !t.is_empty());
    text.map(then).is_some()
}

/// The most a settings file may be.
const MAX_KEPT: u64 = 4 * 1024 * 1024;

/// What `keep` kept in the file `path`; None when there is none.
pub fn kept(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(m) if m.len() > MAX_KEPT => Err(io::ErrorKind::FileTooLarge.into()),
        Ok(_) => std::fs::read(path).map(Some),
    }
}

/// Keep something between runs.
pub fn keep(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    drongo::fs::write_atomic(path, bytes)
}

/// The settings file: `$XDG_CONFIG_HOME/drongo-manager/settings.json`,
/// `~/Library/Application Support/…` on macOS, `%APPDATA%\…` on Windows.
pub fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        home_folder().map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home_folder().map(|h| h.join(".config")))
    };
    base.map(|b| b.join("drongo-manager").join("settings.json"))
}

/// Print a PDF on this computer (`system_print`).
pub fn print_pdf(name: &str, data: &str, dialog: bool) -> Result<(), String> {
    let dir = crate::system_print::folder()?;
    let path: &Path = &crate::ui::kit::save_in(&dir, name, data, None)?;
    crate::system_print::print(path, dialog)
}
