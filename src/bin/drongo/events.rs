//! The server log on standard output, in the lines Show Server Log gives, as
//! they are written: for a terminal, a
//! file or a service manager's journal.  The log itself is the prefix's;
//! this only shows what is written to it.

use drongo::exec::format;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Events {
    /// Each line starts with the time, unless what reads it keeps the time
    /// of each line itself.
    stamped: bool,
    /// The Executive has the terminal.
    paused: AtomicBool,
}

impl Events {
    pub fn to_stdout() -> Events {
        Events { stamped: !to_journal(), paused: AtomicBool::new(false) }
    }

    /// Show one event.  Standard output going away does not stop a server.
    pub fn show(&self, time: i64, source: &str, message: &str) {
        if !self.paused.load(Ordering::SeqCst) {
            let _ = writeln!(std::io::stdout(), "{}", self.line(time, source, message));
        }
    }

    fn line(&self, time: i64, source: &str, message: &str) -> String {
        if self.stamped {
            format::log_line(time, source, message)
        } else {
            format::event(source, message)
        }
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }
}

/// Whether standard output is the systemd journal: JOURNAL_STREAM names
/// its device and inode.  The variable alone is not enough, as programs
/// started from a desktop session inherit it.
#[cfg(unix)]
fn to_journal() -> bool {
    use std::os::{fd::AsFd, unix::fs::MetadataExt};
    let Ok(stream) = std::env::var("JOURNAL_STREAM") else { return false };
    let Ok(out) = std::io::stdout().as_fd().try_clone_to_owned() else { return false };
    std::fs::File::from(out).metadata().is_ok_and(|m| stream == format!("{}:{}", m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn to_journal() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_the_lines_show_server_log_gives_and_the_journal_times_them_itself() {
        let shown = |stamped| Events { stamped, paused: AtomicBool::new(false) }.line(0, "Server", "Mail Service enabled.");
        assert_eq!(shown(true), format!("{}  Server: Mail Service enabled.", format::local_date(0)));
        assert_eq!(shown(false), "Server: Mail Service enabled.");
    }
}
