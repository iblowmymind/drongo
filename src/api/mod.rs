//! The Manager Service: the management API, JSON-RPC 2.0 over HTTP
//! (`POST /rpc`), for the Drongo Manager and other management tools, and
//! the web Manager's page.  Each of its addresses answers the same.
//!
//! `POST /logon` {name, password} opens a session, kept as a cookie, for a
//! user of the Clearinghouse who has a part in running the server
//! (`Server::management_scope`); `POST /logoff` ends it.  What a session
//! may call depends on the user's scope at that moment, so taking someone
//! off a list takes effect at once.  Calls that change anything are
//! written to the server log under the user's name.
//!
//! A page can only call the server it is from.  For another Drongo it
//! names that one's address with `X-Drongo-Server`, and an
//! administrator's request is passed on; the session there is kept here.

pub mod caller;
pub mod methods;
pub mod setup;
pub mod terminal;

use crate::server::Server;
use crate::web::http::{Answer, Request, Status};
use crate::web::sessions::{credentials, Guesses, Session, Sessions, IDLE_HEADER, MAX_LOGON};
use crate::web::door::Door;
use crate::web::{call, page, Answers, App};
use caller::{Caller, Person, Scope, Who};
use methods::Fault;
use serde_json::{json, Value};
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, PoisonError, Weak};
use std::time::Duration;

/// The most calls in one batch.
const MAX_BATCH: usize = 64;
/// The largest request body: a call carrying a file of the largest size
/// the API takes, in base64, and its other parameters.
pub(crate) const MAX_BODY: usize = methods::MAX_PAYLOAD.div_ceil(3) * 4 + 64 * 1024;
/// The cookie of a management session.
pub const COOKIE: &str = "drongo-manager";
/// How long a log on lasts after the person last used it.
const KEEP: Duration = Duration::from_secs(12 * 60 * 60);
/// The header that names another server.
const SERVER_HEADER: &str = "x-drongo-server";
/// How long another server has to answer: as long as storing files takes.
const ELSEWHERE: Duration = Duration::from_secs(600);

/// Who is logged on to the management API.
pub struct Management {
    sessions: Sessions<Person>,
    guesses: Guesses,
    pub(crate) door: Door,
}

impl Default for Management {
    fn default() -> Management {
        Management { sessions: Sessions::new(COOKIE, KEEP), guesses: Guesses::default(), door: Door::default() }
    }
}

struct Api {
    server: Arc<Server>,
}

/// What the server's door has.  It doesn't keep the server.
struct Behind(Weak<Server>);

impl App for Behind {
    fn answer(&self, req: &mut Request) -> io::Result<Answer> {
        let server = self.0.upgrade().ok_or(io::ErrorKind::ConnectionAborted)?;
        Api { server }.answer(req)
    }
}

/// What the Manager Service answers with.
pub(crate) fn app(server: &Arc<Server>) -> Arc<dyn Answers> {
    Arc::new(Behind(Arc::downgrade(server)))
}

/// Where the Manager Service of `server` is reached, once it runs.
pub fn reached(server: &Server) -> Result<SocketAddr, String> {
    let all = server.management.door.reached();
    match all.iter().find_map(|r| r.at.as_ref().ok()) {
        Some(at) => Ok(*at),
        None => Err(all.into_iter().find_map(|r| r.at.err()).unwrap_or_else(|| "it is stopped".into())),
    }
}

/// A session for the program that runs `server`, as what `COOKIE` holds.
pub fn session(server: &Server, program: &str, scope: Scope) -> io::Result<String> {
    server.management.sessions.open_for_program(Person::new(Who::Program(program.into(), scope)), program)
}

impl Api {
    fn answer(&self, req: &mut Request) -> io::Result<Answer> {
        let path = req.head.path.split('?').next().unwrap_or_default().to_string();
        Ok(match (req.head.method.as_str(), path.as_str()) {
            ("POST", "/logon") => match req.whole(MAX_LOGON)? {
                Ok(body) => self.log_on(req, &body),
                Err(bad) => Answer::refusal(bad.status(), bad.status().1),
            },
            ("POST", "/logoff") => self.log_off(req),
            ("POST", "/rpc") => {
                // Before the body is read: nobody else may send a large one.
                let Some((session, caller)) = self.caller(req) else { return Ok(self.nobody()) };
                match req.whole(MAX_BODY)? {
                    Ok(body) => self.call(req, &session, &caller, &body),
                    Err(bad) => Answer::json(bad.status(), &error(Value::Null, &Fault::new(methods::INVALID_REQUEST, bad.status().1))),
                }
            }
            ("GET" | "HEAD", _) => self.server.management.sessions.renewed(&req.head, page::manager(&req.head)),
            (_, "/rpc" | "/logon" | "/logoff") => Answer::refusal(Status::NOT_ALLOWED, "Method not allowed."),
            _ => Answer::refusal(Status::NOT_FOUND, "Not found."),
        })
    }
}

impl Api {
    /// The answer to a call from nobody who is logged on.
    fn nobody(&self) -> Answer {
        Answer::json(Status::UNAUTHORIZED, &json!({"server": self.server.name(), "message": "Nobody is logged on."}))
    }

    /// Whose request it is, and what they may do now.  The session of a
    /// user who has no part in running the server any more, or another
    /// password, ends.
    fn caller(&self, req: &Request) -> Option<(Arc<Session<Person>>, Caller)> {
        let sessions = &self.server.management.sessions;
        let session = sessions.of(&req.head)?;
        match caller(&self.server, &session) {
            Some(c) => Some((session, c)),
            None => {
                sessions.end(session.id);
                None
            }
        }
    }

    fn log_on(&self, req: &Request, body: &[u8]) -> Answer {
        if let Some(address) = req.head.header(SERVER_HEADER) {
            return match self.caller(req) {
                Some((session, c)) => self.elsewhere(req, &session, &c, address, "/logon", body),
                None => self.nobody(),
            };
        }
        let guesses = &self.server.management.guesses;
        if let Some(answer) = guesses.refusal(req.from) {
            return answer;
        }
        let user = credentials(body).ok_or("Invalid name and password.").and_then(|(name, password)| self.server.logon(&name, &password));
        let user = match user {
            Ok(u) => crate::chs::Name::parse(&u.name, &crate::chs::Name::default()),
            Err(why) => {
                guesses.wrong(req.from);
                // What was typed is not told: it may be a password.
                self.server.log_failure("Management", &format!("Log on from {} refused: {why}", req.from));
                return Answer::refusal(Status::UNAUTHORIZED, why);
            }
        };
        guesses.right(req.from);
        if self.server.management_scope(&user).is_none() {
            self.server.log_failure("Management", &format!("{user} is not permitted to manage this server ({}).", req.from));
            return Answer::refusal(Status::FORBIDDEN, &format!("{user} is not an administrator of this server."));
        }
        // In place of the session there was.
        if let Some(old) = self.server.management.sessions.of(&req.head) {
            self.server.management.sessions.end(old.id);
        }
        let name = user.to_string();
        let keys = self.server.chs.keys(&user);
        match self.server.management.sessions.open(Person::new(Who::User(user, keys)), req.from.to_string()) {
            Ok(secret) => {
                self.server.log("Management", &format!("{name} logged on ({}).", req.from));
                Answer::json(Status::OK, &json!({ "name": name })).with("Set-Cookie", self.server.management.sessions.set_cookie(&req.head, &secret))
            }
            Err(e) => Answer::refusal(Status::UNAVAILABLE, &e.to_string()),
        }
    }

    fn log_off(&self, req: &Request) -> Answer {
        let sessions = &self.server.management.sessions;
        let Some(session) = sessions.of(&req.head) else { return Answer::empty(Status::NO_CONTENT) };
        if let (Some(address), Some(c)) = (req.head.header(SERVER_HEADER), caller(&self.server, &session)) {
            let answer = self.elsewhere(req, &session, &c, address, "/logoff", b"{}");
            session.person.elsewhere.lock().unwrap_or_else(PoisonError::into_inner).remove(address);
            return answer;
        }
        sessions.end(session.id);
        Answer::empty(Status::NO_CONTENT).with("Set-Cookie", sessions.clear_cookie())
    }

    fn call(&self, req: &Request, session: &Session<Person>, caller: &Caller, body: &[u8]) -> Answer {
        if let Some(address) = req.head.header(SERVER_HEADER) {
            return self.elsewhere(req, session, caller, address, "/rpc", body);
        }
        match rpc(&self.server, caller, body) {
            Some(answer) => Answer::new(Status::OK, "application/json", answer.into_bytes()).with("Cache-Control", "no-store"),
            None => Answer::empty(Status::NO_CONTENT),
        }
    }

    /// Pass a request on to the server at `address`, and its answer back,
    /// but for the session there, which stays with the one here.
    fn elsewhere(&self, req: &Request, session: &Session<Person>, caller: &Caller, address: &str, path: &str, body: &[u8]) -> Answer {
        if caller.scope < Scope::Admin {
            return Answer::refusal(Status::FORBIDDEN, "Only an administrator of this server can reach another one through it.");
        }
        let kept = || session.person.elsewhere.lock().unwrap_or_else(PoisonError::into_inner);
        let cookie = kept().get(address).map(|c| format!("{COOKIE}={c}"));
        let mut headers = vec![(IDLE_HEADER, req.head.header(IDLE_HEADER).unwrap_or("0"))];
        headers.extend(cookie.as_deref().map(|c| ("Cookie", c)));
        match call::Connection::default().post(address, path, &headers, body, ELSEWHERE) {
            Ok(a) => {
                match a.cookie(COOKIE) {
                    Some("") => drop(kept().remove(address)),
                    Some(c) => drop(kept().insert(address.to_string(), c.to_string())),
                    None => {}
                }
                Answer::new(Status(a.status, "Passed On"), "application/json", a.body).with("Cache-Control", "no-store")
            }
            Err(p) => Answer::refusal(Status::BAD_GATEWAY, &p.to_string()),
        }
    }
}

/// Who a session is now; None for a user who has no part in running the
/// server any more, or another password.
fn caller(server: &Server, s: &Session<Person>) -> Option<Caller> {
    let (name, scope) = match &s.person.who {
        Who::User(n, keys) if server.chs.keys(n) == *keys => (n.to_string(), server.management_scope(n)?),
        Who::User(..) => return None,
        Who::Program(name, scope) => (name.clone(), *scope),
    };
    Some(Caller { name, scope, session: s.id })
}

fn error(id: Value, f: &Fault) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": f.code, "message": f.message}})
}

/// Answer a JSON-RPC body: one call or a batch.  None when every call
/// was a notification.
pub fn rpc(server: &Arc<Server>, caller: &Caller, body: &[u8]) -> Option<String> {
    calls(body, |method, params| methods::dispatch(server, caller, method, params))
}

/// The same with `run` to answer each call.
pub(crate) fn calls(body: &[u8], run: impl Fn(&str, &Value) -> Result<Value, Fault>) -> Option<String> {
    let v: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return Some(error(Value::Null, &Fault::new(methods::PARSE_ERROR, e.to_string())).to_string()),
    };
    match v {
        Value::Array(calls) => {
            if calls.is_empty() || calls.len() > MAX_BATCH {
                return Some(error(Value::Null, &Fault::new(methods::INVALID_REQUEST, format!("a batch holds 1 to {MAX_BATCH} calls"))).to_string());
            }
            let answers: Vec<Value> = calls.iter().filter_map(|c| one(c, &run)).collect();
            (!answers.is_empty()).then(|| Value::Array(answers).to_string())
        }
        call => one(&call, &run).map(|a| a.to_string()),
    }
}

/// Answer one call; None for a notification (no id).
fn one(call: &Value, run: impl Fn(&str, &Value) -> Result<Value, Fault>) -> Option<Value> {
    let id = call.get("id").cloned();
    let fault = |f: Fault| error(id.clone().unwrap_or(Value::Null), &f);
    let (Some("2.0"), Some(method)) = (call.get("jsonrpc").and_then(Value::as_str), call.get("method").and_then(Value::as_str)) else {
        return Some(fault(Fault::new(methods::INVALID_REQUEST, "a call has \"jsonrpc\": \"2.0\" and a \"method\"")));
    };
    let r = run(method, call.get("params").unwrap_or(&Value::Null));
    let answer = match r {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id.clone().unwrap_or(Value::Null), "result": result}),
        Err(f) => fault(f),
    };
    id.map(|_| answer)
}

#[cfg(test)]
mod tests;
