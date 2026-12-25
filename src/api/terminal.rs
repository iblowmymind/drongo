//! Executives opened through the management API: a session that lives
//! between calls, so a command's questions can be answered as at a
//! terminal.  `executive.open` starts one, `executive.send` types keys
//! into it, `executive.read` collects what it has shown since, and
//! `executive.close` ends it.  The Executive echoes and edits as it does
//! over Telnet, so passwords show as stars and "?" lists choices.

use crate::exec::term::Term;
use crate::server::Server;
use std::collections::HashMap;
use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The most API Executives open at once on a server.
pub const MAX_OPEN: usize = 8;
/// An Executive nobody types into for this long is logged off.
const IDLE: Duration = Duration::from_secs(30 * 60);
/// Output kept for a reader that has not collected it; past this the
/// oldest is dropped.
const MAX_PENDING: usize = 1024 * 1024;
/// The most keys in one `executive.send`.
pub const MAX_KEYS: usize = 64 * 1024;

/// What an Executive has shown and not yet been collected, and whether
/// it is still running.
#[derive(Default)]
struct Screen {
    pending: String,
    ended: bool,
}

/// One open Executive: the keys going in, the screen coming out, and the
/// session that opened it (only that person may use it).
struct Open {
    owner: String,
    keys: Mutex<Sender<u8>>,
    screen: Arc<(Mutex<Screen>, Condvar)>,
}

/// The API's open Executives, by id.
#[derive(Default)]
pub struct Terminals {
    open: Mutex<HashMap<u64, Arc<Open>>>,
    next: Mutex<u64>,
}

/// Why a call on an API Executive failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    TooMany,
    NoSuchSession,
    CannotStart(String),
}

/// What an Executive showed, and whether it is still open.
pub struct Shown {
    pub output: String,
    pub open: bool,
}

/// The terminal an API Executive runs on: keys from a channel, output to
/// a shared screen.  The Executive echoes and edits itself.
struct Channel {
    keys: Receiver<u8>,
    screen: Arc<(Mutex<Screen>, Condvar)>,
}

impl Term for Channel {
    fn put(&mut self, s: &str) -> io::Result<()> {
        let (lock, ready) = &*self.screen;
        let mut sc = lock.lock().map_err(|_| io::Error::other("screen poisoned"))?;
        sc.pending.push_str(s);
        if sc.pending.len() > MAX_PENDING {
            let cut = sc.pending.len() - MAX_PENDING / 2;
            let cut = (cut..sc.pending.len()).find(|i| sc.pending.is_char_boundary(*i)).unwrap_or(sc.pending.len());
            sc.pending.drain(..cut);
        }
        ready.notify_all();
        Ok(())
    }

    fn key(&mut self) -> io::Result<u8> {
        match self.keys.recv_timeout(IDLE) {
            Ok(k) => Ok(k),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }

    /// The window scrolls back: output never stops at "(More)".
    fn page(&self) -> usize {
        0
    }
    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        match self.keys.recv_timeout(wait) {
            Ok(k) => Ok(Some(k)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

impl Terminals {
    /// Start an Executive, logged on and enabled as the caller, and return
    /// its id.
    pub fn open(&self, server: &Arc<Server>, caller: &str) -> Result<u64, Refusal> {
        let mut open = self.open.lock().map_err(|_| Refusal::CannotStart("poisoned".into()))?;
        if open.len() >= MAX_OPEN {
            return Err(Refusal::TooMany);
        }
        let id = {
            let mut n = self.next.lock().map_err(|_| Refusal::CannotStart("poisoned".into()))?;
            *n += 1;
            *n
        };
        let (tx, rx) = mpsc::channel();
        let screen = Arc::new((Mutex::new(Screen::default()), Condvar::new()));
        let mut term = Channel { keys: rx, screen: screen.clone() };
        let (srv, name) = (server.clone(), caller.to_string());
        let ended = screen.clone();
        std::thread::Builder::new()
            .name("management executive".into())
            .spawn(move || {
                {
                    let mut s = crate::exec::Session::new(srv, &mut term, format!("management API ({name})"), true);
                    let user = crate::exec::User { name: name.clone(), admin: true, key: None };
                    s.info.set_user(Some(user.clone()), true);
                    s.logon = crate::exec::Logon::Enabled(user);
                    s.did("logged on");
                    s.run();
                }
                let (lock, ready) = &*ended;
                if let Ok(mut sc) = lock.lock() {
                    sc.ended = true;
                }
                ready.notify_all();
            })
            .map_err(|e| Refusal::CannotStart(e.to_string()))?;
        open.insert(id, Arc::new(Open { owner: caller.to_string(), keys: Mutex::new(tx), screen }));
        Ok(id)
    }

    fn get(&self, id: u64, caller: &str) -> Result<Arc<Open>, Refusal> {
        let open = self.open.lock().map_err(|_| Refusal::NoSuchSession)?;
        open.get(&id).filter(|o| o.owner == caller).cloned().ok_or(Refusal::NoSuchSession)
    }

    /// Type `keys` (a line ends with RETURN, `\r`; `\n` is taken as one),
    /// then collect what the Executive shows within `wait`.
    pub fn send(&self, id: u64, caller: &str, keys: &str, wait: Duration) -> Result<Shown, Refusal> {
        let o = self.get(id, caller)?;
        {
            let tx = o.keys.lock().map_err(|_| Refusal::NoSuchSession)?;
            for b in keys.bytes() {
                // A closed Executive shows as ended on the read below.
                let _ = tx.send(if b == b'\n' { b'\r' } else { b });
            }
        }
        self.read(id, caller, wait)
    }

    /// What the Executive has shown since the last call: waits up to
    /// `wait` for something, then a moment more while output still comes.
    /// An ended Executive is forgotten once its last output is read.
    pub fn read(&self, id: u64, caller: &str, wait: Duration) -> Result<Shown, Refusal> {
        let o = self.get(id, caller)?;
        let (lock, ready) = &*o.screen;
        let until = Instant::now() + wait;
        let mut sc = lock.lock().map_err(|_| Refusal::NoSuchSession)?;
        while sc.pending.is_empty() && !sc.ended {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            sc = ready.wait_timeout(sc, left).map_err(|_| Refusal::NoSuchSession)?.0;
        }
        // Let a burst of output finish, so a screen arrives whole.
        let mut seen = sc.pending.len();
        while !sc.pending.is_empty() && !sc.ended {
            sc = ready.wait_timeout(sc, Duration::from_millis(30)).map_err(|_| Refusal::NoSuchSession)?.0;
            if sc.pending.len() == seen || Instant::now() > until + Duration::from_millis(500) {
                break;
            }
            seen = sc.pending.len();
        }
        let shown = Shown { output: std::mem::take(&mut sc.pending), open: !sc.ended };
        drop(sc);
        if !shown.open {
            self.forget(id);
        }
        Ok(shown)
    }

    /// End an Executive: it is logged off as if the line dropped.
    pub fn close(&self, id: u64, caller: &str) -> Result<(), Refusal> {
        self.get(id, caller)?;
        self.forget(id);
        Ok(())
    }

    fn forget(&self, id: u64) {
        // Dropping the sender ends the session's next key().
        if let Ok(mut open) = self.open.lock() {
            open.remove(&id);
        }
    }
}
