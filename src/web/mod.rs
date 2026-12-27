//! What people reach over HTTP: a listener for each profile address, which
//! gives every request to its `App`, and what those share.  The Interactive
//! Terminal Service answers at such addresses too, over Telnet.
//!
//! - `http`: requests and answers.
//! - `sessions`: who is logged on, by cookie, and slowing down guesses.
//! - `door`: the addresses of a service that is started and stopped.
//! - `call`: requests to another server.
//! - `page`: the files of the web Manager and the web client, built into the
//!   program.
//!
//! Rules for an `App`:
//! - People log on with a Clearinghouse name and password.  Nothing else
//!   opens a session, and a session is only ever its cookie: `HttpOnly`,
//!   `SameSite=Strict`, with a name of the app's own, since a browser sends
//!   a cookie to every port of a computer.
//! - What changes something is not a GET, and one a page of another origin
//!   sent is refused here, before the app sees it.
//! - It speaks plain HTTP.  Its address is on the loopback interface
//!   unless someone changes it; beyond that a proxy with TLS goes in front.

pub mod call;
pub mod door;
pub mod http;
pub mod page;
pub mod sessions;

use http::{Answer, Request, Status};
use std::io::{self, BufReader};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The most connections an app has at once; more are turned away.
const MAX_CONNECTIONS: usize = 64;
/// How long a quiet connection is kept.
const IDLE: Duration = Duration::from_secs(60);

/// What answers the connections to an address.
pub trait Answers: Send + Sync + 'static {
    /// Talk over one until it closes; `stop` is set once the address is
    /// given up.
    fn talk(&self, conn: TcpStream, stop: &AtomicBool);
    /// There are too many already.
    fn turn_away(&self, conn: TcpStream);
}

/// What answers the requests to an address.
pub trait App: Send + Sync + 'static {
    fn answer(&self, req: &mut Request) -> io::Result<Answer>;
}

impl<A: App> Answers for A {
    fn talk(&self, conn: TcpStream, stop: &AtomicBool) {
        let _ = connection(self, conn, stop);
    }

    fn turn_away(&self, mut conn: TcpStream) {
        let _ = Answer::refusal(Status::UNAVAILABLE, "Too many connections.").send(&mut conn, true, false);
    }
}

/// An address being served, until this is dropped.
pub struct Listening {
    pub addr: SocketAddr,
    stopped: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Listening {
    /// Serve for as long as the program runs.
    pub fn forever(mut self) -> SocketAddr {
        self.thread = None;
        self.addr
    }
}

impl Drop for Listening {
    /// Stop, and wait until the address is free.
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else { return };
        self.stopped.store(true, Ordering::SeqCst);
        // The listener waits for a connection: this is one.
        let mut at = self.addr;
        if at.ip().is_unspecified() {
            at.set_ip(if at.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() });
        }
        if TcpStream::connect(at).is_ok() {
            let _ = thread.join();
        }
    }
}

/// Serve `app` at the listener's address, a thread to each connection.
pub fn serve(name: &str, l: TcpListener, app: Arc<dyn Answers>) -> io::Result<Listening> {
    let addr = l.local_addr()?;
    let stopped = Arc::new(AtomicBool::new(false));
    let (stop, open, each) = (stopped.clone(), Arc::new(AtomicUsize::new(0)), name.to_string());
    let thread = std::thread::Builder::new().name(format!("{name} listener")).spawn(move || {
        for conn in l.incoming() {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let Ok(conn) = conn else { continue };
            if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                open.fetch_sub(1, Ordering::SeqCst);
                app.turn_away(conn);
                continue;
            }
            let (app, stop, ended) = (app.clone(), stop.clone(), open.clone());
            let spawned = std::thread::Builder::new().name(each.clone()).spawn(move || {
                app.talk(conn, &stop);
                ended.fetch_sub(1, Ordering::SeqCst);
            });
            if spawned.is_err() {
                open.fetch_sub(1, Ordering::SeqCst);
            }
        }
    })?;
    Ok(Listening { addr, stopped, thread: Some(thread) })
}

/// Answer one connection's requests until it closes.
fn connection(app: &impl App, conn: TcpStream, stop: &AtomicBool) -> io::Result<()> {
    conn.set_read_timeout(Some(IDLE))?;
    conn.set_write_timeout(Some(IDLE))?;
    conn.set_nodelay(true)?;
    let from = conn.peer_addr()?.ip().to_canonical();
    let mut w = conn.try_clone()?;
    let mut r = BufReader::new(conn);
    loop {
        let head = match http::read(&mut r)? {
            Ok(Some(head)) => head,
            Ok(None) => return Ok(()),
            Err(bad) => return Answer::refusal(bad.status(), bad.status().1).send(&mut w, true, false),
        };
        // Kept open since before the app was stopped: no longer answered.
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let (closes, bare) = (head.closes(), head.method == "HEAD");
        let mut req = Request::new(head, from, &mut r);
        let answer = if req.head.is_foreign() { Answer::refusal(Status::FORBIDDEN, "This request is from another site.") } else { app.answer(&mut req)? };
        let close = !req.finish()? || closes || stop.load(Ordering::SeqCst);
        answer.send(&mut w, close, bare)?;
        if close {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests;
