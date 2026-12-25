//! The client's address (the profile's Web Client Address): its page, and
//! its calls as JSON-RPC 2.0 (`POST /rpc`, `api`).
//!
//! `POST /logon` {name, password} opens a session, kept as a cookie, for
//! any user of the Clearinghouse; `POST /logoff` ends it.  Before that only
//! the log on page's own calls are answered: "appearance" and "picture".

use super::api::{self, OPEN};
use super::Client;
use crate::api::methods::Fault;
use crate::api::{calls, MAX_BODY};
use crate::chs::Name;
use crate::prefix::profile::SERVER;
use crate::server::Server;
use crate::web::http::{Answer, Request, Status};
use crate::web::sessions::{credentials, Guesses, Sessions, MAX_LOGON};
use crate::web::{self, page, App, Listening};
use serde_json::{json, Value};
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, PoisonError};

/// The cookie of a client's session.
pub const COOKIE: &str = "drongo-client";
/// The largest body from nobody who is logged on.
const MAX_OPEN: usize = 4 * 1024;

struct People {
    server: Arc<Server>,
    sessions: Sessions<Name>,
    guesses: Guesses,
}

/// Where the client is reached, which an administrator can close, open and
/// move while the server runs.  Everyone is logged off by it.
#[derive(Default)]
pub struct Door(Mutex<Option<Listening>>);

impl Door {
    /// Serve the client at the profile's Web Client Address, and no longer
    /// where it was; nowhere if it is off.
    pub fn open(server: &Arc<Server>) -> io::Result<Option<SocketAddr>> {
        let mut door = server.web_door.0.lock().unwrap_or_else(PoisonError::into_inner);
        *door = None;
        if !server.web.on() {
            return Ok(None);
        }
        let l = TcpListener::bind(server.profile(SERVER, "Web Client Address"))?;
        let people = People { server: server.clone(), sessions: Sessions::new(COOKIE), guesses: Guesses::default() };
        let listening = web::serve("client", l, Arc::new(people))?;
        let at = listening.addr;
        *door = Some(listening);
        Ok(Some(at))
    }

    pub fn at(&self) -> Option<SocketAddr> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|l| l.addr)
    }
}

impl App for People {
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
                let client = self.client(req);
                match req.whole(if client.is_some() { MAX_BODY } else { MAX_OPEN })? {
                    Ok(body) => self.call(client.as_ref(), &body),
                    Err(bad) => Answer::refusal(bad.status(), bad.status().1),
                }
            }
            ("GET" | "HEAD", _) => page::client(&req.head),
            (_, "/rpc" | "/logon" | "/logoff") => Answer::refusal(Status::NOT_ALLOWED, "Method not allowed."),
            _ => Answer::refusal(Status::NOT_FOUND, "Not found."),
        })
    }
}

impl People {
    /// Who a request is from; the session of a user the Clearinghouse no
    /// longer has ends.
    fn client(&self, req: &Request) -> Option<Client> {
        let session = self.sessions.of(&req.head)?;
        if self.server.chs.distinguished(&session.person).is_some_and(|n| n.same(&session.person)) {
            return Some(Client::new(self.server.clone(), session.person.clone()));
        }
        self.sessions.end(session.id);
        None
    }

    fn call(&self, client: Option<&Client>, body: &[u8]) -> Answer {
        if client.is_none() && !asks_only_open(body) {
            return Answer::json(Status::UNAUTHORIZED, &json!({"message": "Nobody is logged on."}));
        }
        let run = |method: &str, params: &Value| -> Result<Value, Fault> {
            match (OPEN.contains(&method), client) {
                (false, Some(c)) => api::dispatch(c, method, params),
                (true, _) | (_, None) => api::open(&self.server, method, params),
            }
        };
        match calls(body, run) {
            Some(answer) => Answer::new(Status::OK, "application/json", answer.into_bytes()).with("Cache-Control", "no-store"),
            None => Answer::empty(Status::NO_CONTENT),
        }
    }

    fn log_on(&self, req: &Request, body: &[u8]) -> Answer {
        if let Some(answer) = self.guesses.refusal(req.from) {
            return answer;
        }
        let user = match credentials(body).ok_or("Invalid name and password.").and_then(|(name, password)| self.server.logon(&name, &password)) {
            Ok(u) => Name::parse(&u.name, &Name::default()),
            Err(why) => {
                self.guesses.wrong(req.from);
                // What was typed is not told: it may be a password.
                self.server.log_failure("Client", &format!("Log on from {} refused: {why}", req.from));
                return Answer::refusal(Status::UNAUTHORIZED, why);
            }
        };
        self.guesses.right(req.from);
        // In place of the session there was.
        if let Some(old) = self.sessions.of(&req.head) {
            self.sessions.end(old.id);
        }
        let name = user.to_string();
        match self.sessions.open(user, req.from.to_string()) {
            Ok(secret) => {
                self.server.log("Client", &format!("{name} logged on ({}).", req.from));
                Answer::json(Status::OK, &json!({ "name": name })).with("Set-Cookie", self.sessions.set_cookie(&req.head, &secret))
            }
            Err(e) => Answer::refusal(Status::UNAVAILABLE, &e.to_string()),
        }
    }

    fn log_off(&self, req: &Request) -> Answer {
        if let Some(session) = self.sessions.of(&req.head) {
            self.sessions.end(session.id);
        }
        Answer::empty(Status::NO_CONTENT).with("Set-Cookie", self.sessions.clear_cookie())
    }
}

/// Whether a body is one call the log on page makes.
fn asks_only_open(body: &[u8]) -> bool {
    let call: Option<Value> = serde_json::from_slice(body).ok();
    call.as_ref().and_then(|c| c.get("method")).and_then(Value::as_str).is_some_and(|m| OPEN.contains(&m))
}

#[cfg(test)]
mod tests {
    use super::super::tests::server;
    use super::*;
    use crate::web::call::Connection;

    fn post(at: SocketAddr, cookie: &str, path: &str, body: &Value) -> web::call::Answer {
        let cookie = format!("{COOKIE}={cookie}");
        Connection::default().post(&at.to_string(), path, &[("Cookie", &cookie)], body.to_string().as_bytes(), std::time::Duration::from_secs(10)).unwrap()
    }

    fn call(at: SocketAddr, cookie: &str, method: &str) -> (u16, Value) {
        let r = post(at, cookie, "/rpc", &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {}}));
        (r.status, serde_json::from_slice(&r.body).unwrap_or_default())
    }

    #[test]
    fn nothing_but_the_log_on_page_is_answered_before_the_log_on_and_after_the_log_off() {
        let s = server("http");
        s.prefix.set(SERVER, "Web Client Address", "127.0.0.1:0").unwrap();
        let at = Door::open(&s).unwrap().unwrap();
        assert_eq!(call(at, "", "appearance").1["result"]["theme"], "default");
        assert_eq!(call(at, "", "files.volumes").0, 401);
        assert_eq!(post(at, "", "/rpc", &json!([{"jsonrpc": "2.0", "id": 1, "method": "me"}])).status, 401);
        let wrong = post(at, "", "/logon", &json!({"name": "Tom", "password": "Secret!"}));
        assert_eq!((wrong.status, wrong.cookie(COOKIE)), (401, None));
        let r = post(at, "", "/logon", &json!({"name": "tom", "password": "secret"}));
        let cookie = r.cookie(COOKIE).unwrap().to_string();
        assert_eq!(call(at, &cookie, "me").1["result"]["name"], "Tom");
        assert_eq!(call(at, &cookie, "chs.user.add").1["error"]["code"], crate::api::methods::NO_METHOD);
        assert_eq!(post(at, &cookie, "/logoff", &Value::Null).status, 204);
        assert_eq!(call(at, &cookie, "me").0, 401);
    }

    #[test]
    fn the_session_of_a_user_who_was_deleted_ends() {
        let s = server("http-gone");
        s.prefix.set(SERVER, "Web Client Address", "127.0.0.1:0").unwrap();
        let at = Door::open(&s).unwrap().unwrap();
        let cookie = post(at, "", "/logon", &json!({"name": "Huck", "password": "secret"})).cookie(COOKIE).unwrap().to_string();
        assert_eq!(call(at, &cookie, "me").0, 200);
        s.chs.delete_object(&Name::new("Huck", "Drongo", "Xerox")).unwrap();
        assert_eq!(call(at, &cookie, "me").0, 401);
    }
}
