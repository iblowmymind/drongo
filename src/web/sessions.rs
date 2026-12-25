//! Who is logged on to an app, by the cookie its browser keeps, in memory
//! only: a server that starts again asks everyone to log on.

use super::http::{Answer, Head, Status};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The most sessions at once: the one unused longest makes room.
const MAX_SESSIONS: usize = 256;

/// For how many seconds the person has done nothing, as a page that asks
/// by itself says with each request.
pub const IDLE_HEADER: &str = "x-drongo-idle";

/// How long a session does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lasts {
    /// Until the person has not touched it for this long, whether its page
    /// is closed or open and asks by itself (`IDLE_HEADER`).
    WhileUsed(Duration),
    /// Until it is ended, or the same program opens another.
    UntilEnded,
}

/// One log on.
pub struct Session<P> {
    pub id: u64,
    /// Who it is, and whatever else the app keeps for them.
    pub person: P,
    /// The computer it is from.
    pub from: String,
    /// Unix seconds.
    pub since: i64,
    /// When the person last did something with it.
    used: Mutex<Instant>,
    lasts: Lasts,
}

impl<P> Session<P> {
    /// How long ago it was last used.
    pub fn unused(&self) -> Duration {
        lock(&self.used).elapsed()
    }

    fn lapsed(&self) -> bool {
        match self.lasts {
            Lasts::WhileUsed(keep) => self.unused() >= keep,
            Lasts::UntilEnded => false,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An app's sessions, found by the hash of what the cookie holds.
pub struct Sessions<P> {
    cookie: &'static str,
    /// How long an unused one is kept.
    keep: Duration,
    open: Mutex<Open<P>>,
}

struct Open<P> {
    last: u64,
    by: HashMap<[u8; 32], Arc<Session<P>>>,
}

fn hash(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

impl<P> Sessions<P> {
    /// With a cookie name no other app has, each kept for `keep` after the
    /// person last used it.
    pub fn new(cookie: &'static str, keep: Duration) -> Sessions<P> {
        Sessions { cookie, keep, open: Mutex::new(Open { last: 0, by: HashMap::new() }) }
    }

    /// Open a session, and what its cookie holds.
    pub fn open(&self, person: P, from: String) -> io::Result<String> {
        self.add(person, from, Lasts::WhileUsed(self.keep))
    }

    /// Open one for the program that runs the server, in place of its last.
    pub fn open_for_program(&self, person: P, program: &str) -> io::Result<String> {
        lock(&self.open).by.retain(|_, s| s.lasts != Lasts::UntilEnded || s.from != program);
        self.add(person, program.into(), Lasts::UntilEnded)
    }

    fn add(&self, person: P, from: String, lasts: Lasts) -> io::Result<String> {
        let secret: String = crate::prefix::secret::random::<32>()?.iter().map(|b| format!("{b:02x}")).collect();
        let mut open = lock(&self.open);
        open.by.retain(|_, s| !s.lapsed());
        if open.by.len() >= MAX_SESSIONS {
            let oldest = open.by.iter().max_by_key(|(_, s)| s.unused()).map(|(k, _)| *k);
            oldest.and_then(|k| open.by.remove(&k));
        }
        open.last += 1;
        let session = Session { id: open.last, person, from, since: crate::store::now_unix(), used: Mutex::new(Instant::now()), lasts };
        open.by.insert(hash(&secret), Arc::new(session));
        Ok(secret)
    }

    /// The `Set-Cookie` that keeps a session, for the browser that sent
    /// `head`, also when it is closed in between.
    pub fn set_cookie(&self, head: &Head, secret: &str) -> String {
        format!("{}={secret}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}", self.cookie, self.keep.as_secs(), if head.is_encrypted() { "; Secure" } else { "" })
    }

    /// The answer to a request for a page's file, which keeps the cookie of
    /// who is logged on for as long again.
    pub fn renewed(&self, head: &Head, page: Answer) -> Answer {
        match head.cookie(self.cookie) {
            Some(secret) if head.path == "/" && self.of(head).is_some() => page.with("Set-Cookie", self.set_cookie(head, secret)),
            _ => page,
        }
    }

    /// The one that takes it away.
    pub fn clear_cookie(&self) -> String {
        format!("{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0", self.cookie)
    }

    /// The session a request is of, which it keeps in use.
    pub fn of(&self, head: &Head) -> Option<Arc<Session<P>>> {
        let key = hash(head.cookie(self.cookie)?);
        let mut open = lock(&self.open);
        let s = open.by.get(&key)?.clone();
        if s.lapsed() {
            open.by.remove(&key);
            return None;
        }
        let idle = head.header(IDLE_HEADER).and_then(|v| v.parse().ok()).map_or(Duration::ZERO, Duration::from_secs);
        // Another page of the same browser may have been touched later.
        if let Some(touched) = Instant::now().checked_sub(idle) {
            let mut used = lock(&s.used);
            *used = touched.max(*used);
        }
        Some(s)
    }

    /// End a session; false when there is none by that id.
    pub fn end(&self, id: u64) -> bool {
        let mut open = lock(&self.open);
        let before = open.by.len();
        open.by.retain(|_, s| s.id != id);
        open.by.len() < before
    }

    /// End every one.
    pub fn end_all(&self) {
        lock(&self.open).by.clear();
    }

    /// Everyone logged on, oldest first.
    pub fn list(&self) -> Vec<Arc<Session<P>>> {
        let mut all: Vec<_> = lock(&self.open).by.values().filter(|s| !s.lapsed()).cloned().collect();
        all.sort_by_key(|s| s.id);
        all
    }
}

/// The largest log on.
pub const MAX_LOGON: usize = 4 * 1024;

/// The name and password a log on is with: `{"name": .., "password": ..}`.
pub fn credentials(body: &[u8]) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let text = |k: &str| v.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
    Some((text("name")?, text("password")?))
}

/// How many wrong passwords in a row cost nothing.
const FREE: u32 = 3;
/// The longest a computer that keeps guessing has to wait.
const LONGEST: Duration = Duration::from_secs(60);
/// The most computers remembered for guessing.
const MAX_GUESSERS: usize = 4096;

/// Wrong passwords, by the computer they come from: after a few, each one
/// more doubles the wait before the next is looked at.
#[derive(Default)]
pub struct Guesses(Mutex<HashMap<IpAddr, Guesser>>);

struct Guesser {
    wrong: u32,
    last: Instant,
}

impl Guesser {
    fn wait(&self) -> Duration {
        let wait = match self.wrong.checked_sub(FREE) {
            Some(over) => Duration::from_secs(1 << over.min(6)).min(LONGEST),
            None => Duration::ZERO,
        };
        wait.saturating_sub(self.last.elapsed())
    }
}

impl Guesses {
    /// How long until a password from there is looked at; None for now.
    pub fn wait(&self, from: IpAddr) -> Option<Duration> {
        lock(&self.0).get(&from).map(Guesser::wait).filter(|w| !w.is_zero())
    }

    /// The answer to a log on from there, if it has to wait.
    pub fn refusal(&self, from: IpAddr) -> Option<Answer> {
        let wait = self.wait(from)?.as_secs() + 1;
        Some(Answer::refusal(Status::TOO_MANY, &format!("Too many wrong passwords. Try again in {wait} seconds.")).with("Retry-After", wait.to_string()))
    }

    pub fn wrong(&self, from: IpAddr) {
        let mut all = lock(&self.0);
        if all.len() >= MAX_GUESSERS {
            all.retain(|_, g| g.last.elapsed() < LONGEST);
        }
        if all.len() < MAX_GUESSERS || all.contains_key(&from) {
            let g = all.entry(from).or_insert(Guesser { wrong: 0, last: Instant::now() });
            g.wrong += 1;
            g.last = Instant::now();
        }
    }

    pub fn right(&self, from: IpAddr) {
        lock(&self.0).remove(&from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked_with(secret: &str) -> Head {
        Head { method: "GET".into(), path: "/".into(), headers: vec![("cookie".into(), format!("app={secret}"))], length: 0 }
    }

    const KEEP: Duration = Duration::from_secs(60);

    fn untouched_for(sessions: &Sessions<&str>, d: Duration) {
        for s in sessions.list() {
            *lock(&s.used) = Instant::now().checked_sub(d).expect("up that long");
        }
    }

    #[test]
    fn a_persons_session_lapses_unused_and_the_running_programs_lasts_until_its_next() {
        let sessions = Sessions::new("app", KEEP);
        let (person, program) = (sessions.open("Ada", "127.0.0.1".into()).unwrap(), sessions.open_for_program("admin", "Dunnock").unwrap());
        untouched_for(&sessions, KEEP);
        assert!(sessions.of(&asked_with(&person)).is_none());
        assert!(sessions.of(&asked_with(&program)).is_some());
        let next = sessions.open_for_program("admin", "Dunnock").unwrap();
        assert!(sessions.of(&asked_with(&program)).is_none(), "one for each program");
        assert!(sessions.of(&asked_with(&next)).is_some());
    }

    #[test]
    fn a_page_left_open_does_not_keep_a_session_and_loading_it_again_does() {
        let sessions = Sessions::new("app", KEEP);
        let secret = sessions.open("Ada", "127.0.0.1".into()).unwrap();
        untouched_for(&sessions, KEEP / 2);
        let mut asks_by_itself = asked_with(&secret);
        asks_by_itself.headers.push((IDLE_HEADER.into(), "30".into()));
        assert!(sessions.of(&asks_by_itself).is_some_and(|s| s.unused() >= KEEP / 2));
        let again = sessions.renewed(&asked_with(&secret), Answer::empty(Status::OK));
        assert!(again.headers.iter().any(|(k, v)| *k == "Set-Cookie" && v.contains(&secret) && v.contains("Max-Age=60")));
        assert!(sessions.list()[0].unused() < KEEP / 2);
        sessions.end(1);
        let after = sessions.renewed(&asked_with(&secret), Answer::empty(Status::OK));
        assert!(after.headers.iter().all(|(k, _)| *k != "Set-Cookie"), "ended for good");
    }
}
