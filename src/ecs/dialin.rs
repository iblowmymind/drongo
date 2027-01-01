//! The addresses dial-in ports are called at, listened to while the
//! External Communication Service runs.  A port that changes moves its
//! own listener and no other.

use super::{lock, Port};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often a listener looks whether it is to stop.
const LOOK: Duration = Duration::from_millis(100);

/// One port's line, and how listening at its address went.
struct Listener {
    line: u16,
    address: String,
    state: State,
}

enum State {
    Listening { stop: Arc<AtomicBool>, thread: JoinHandle<()> },
    Failed(String),
}

impl Listener {
    fn serves(&self, p: &Port) -> bool {
        self.line == p.line && self.address == p.dial_in && matches!(&self.state, State::Listening { thread, .. } if !thread.is_finished())
    }

    fn open<F: Fn(TcpStream, u16) + Send + 'static>(p: &Port, answer: F) -> Listener {
        let (line, address) = (p.line, p.dial_in.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = TcpListener::bind(&address).and_then(|l| {
            l.set_nonblocking(true)?;
            std::thread::Builder::new().name("dial-in".into()).spawn(move || {
                while !stopped.load(Ordering::Relaxed) {
                    match l.accept() {
                        Ok((c, _)) => answer(c, line),
                        // A call that failed before it was taken stops no other.
                        Err(_) => std::thread::sleep(LOOK),
                    }
                }
            })
        });
        let state = match thread {
            Ok(thread) => State::Listening { stop, thread },
            Err(e) => State::Failed(e.to_string()),
        };
        Listener { line, address, state }
    }
}

/// Stop listeners and wait until their addresses are free again.
fn close(gone: Vec<Listener>) {
    for l in &gone {
        if let State::Listening { stop, .. } = &l.state {
            stop.store(true, Ordering::Relaxed);
        }
    }
    for l in gone {
        if let State::Listening { thread, .. } = l.state {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub struct Listeners(Mutex<Vec<Listener>>);

impl Listeners {
    /// Listen at the addresses of `ports` and no others; each call is given
    /// to `answer` with the port's line.  The ports whose address could not
    /// be had, and why not, each told once.
    pub fn listen<F: Fn(TcpStream, u16) + Clone + Send + 'static>(&self, ports: &[Port], answer: F) -> Vec<(Port, String)> {
        let mut all = lock(&self.0);
        let wanted: Vec<&Port> = ports.iter().filter(|p| p.dial_in() && !p.dial_in.is_empty()).collect();
        let (kept, gone): (Vec<_>, Vec<_>) = all.drain(..).partition(|l| wanted.iter().any(|p| l.serves(p)));
        *all = kept;
        let told: Vec<(u16, String, String)> = gone.iter().filter_map(|l| if let State::Failed(why) = &l.state { Some((l.line, l.address.clone(), why.clone())) } else { None }).collect();
        close(gone);
        let mut failed = Vec::new();
        for p in wanted {
            if all.iter().any(|l| l.line == p.line) {
                continue;
            }
            let l = Listener::open(p, answer.clone());
            if let State::Failed(why) = &l.state {
                if !told.contains(&(l.line, l.address.clone(), why.clone())) {
                    failed.push((p.clone(), why.clone()));
                }
            }
            all.push(l);
        }
        failed
    }

    /// The service is stopping.
    pub fn stop(&self) {
        close(lock(&self.0).drain(..).collect());
    }

    /// Why the port on `line` can't be called, if its address could not be
    /// had.
    pub fn problem(&self, line: u16) -> Option<String> {
        lock(&self.0).iter().find(|l| l.line == line).and_then(|l| if let State::Failed(why) = &l.state { Some(why.clone()) } else { None })
    }
}
