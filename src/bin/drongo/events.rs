//! The server log on standard output, a line an event: for a terminal, a
//! file or a service manager's journal.  The log itself is the prefix's;
//! this only shows what is written to it.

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
    pub fn show(&self, source: &str, message: &str) {
        if self.paused.load(Ordering::SeqCst) {
            return;
        }
        let time = self.stamped.then(|| drongo::exec::format::local_date(drongo::store::now_unix()));
        let _ = writeln!(std::io::stdout(), "{}", line(time.as_deref(), source, message));
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }
}

/// An event as one line.  Machines on the network word some messages, so
/// control characters (line ends, terminal escapes) become spaces.
fn line(time: Option<&str>, source: &str, message: &str) -> String {
    let text: String = format!("{source}: {message}").chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text = text.trim_end();
    match time {
        Some(t) => format!("{t}  {text}"),
        None => text.to_string(),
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
    fn an_event_is_one_line_whatever_a_machine_on_the_network_put_in_it() {
        assert_eq!(line(None, "Network Management", "one\rtwo\n\u{1b}[2Jthree\u{9b}\r\n"), "Network Management: one two  [2Jthree");
        assert_eq!(line(Some("21-Dec-26 13:00:00"), "Server", "Server stopped."), "21-Dec-26 13:00:00  Server: Server stopped.");
    }
}
