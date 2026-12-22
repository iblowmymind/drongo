//! The Mail Service's log, as its lines in the server log.  Whether it is
//! logging is one setting, which LogWatch (program 32) and the Mail
//! Service's network management (program 135) both ask for and set.

use std::sync::OnceLock;

/// What became of a mailbox (`MailboxMgrImpl.LogMailboxChange`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mailbox {
    Created,
    /// It is to go, with what is in it.
    Destroyed,
    /// It is to go, its messages to the user's mailbox elsewhere.
    Remailed,
    /// It is gone.
    Removed,
}

impl Mailbox {
    pub fn line(self, name: &str) -> String {
        format!("{self:?} mailbox {name}")
    }
}

/// Where the lines go: the server, once it runs.
pub trait Sink: Send + Sync {
    fn logging(&self) -> bool;
    fn set_logging(&self, on: bool);
    fn write(&self, line: &str);
}

#[derive(Default)]
pub struct Log(OnceLock<Box<dyn Sink>>);

impl Log {
    /// Say where the lines go, once.
    pub fn attach(&self, sink: impl Sink + 'static) {
        let _ = self.0.set(Box::new(sink));
    }

    pub fn logging(&self) -> bool {
        self.0.get().is_some_and(|s| s.logging())
    }

    pub fn set_logging(&self, on: bool) {
        if let Some(s) = self.0.get() {
            s.set_logging(on);
        }
    }

    /// Write a line, made only if the service is logging.
    pub fn write(&self, line: impl FnOnce() -> String) {
        if let Some(s) = self.0.get().filter(|s| s.logging()) {
            s.write(&line());
        }
    }
}
