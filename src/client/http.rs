//! What the Web Service answers: the web client's page, and its calls as JSON-RPC 2.0 (`POST /rpc`, `api`).
//!
//! `POST /logon` {name, password} opens a session, kept as a cookie, for
//! any user of the Clearinghouse; `POST /logoff` ends it.  Before that only
//! the log on page's own calls are answered: "appearance" and "picture".

use super::api::{self, OPEN};
use super::Client;
use crate::api::methods::Fault;
use crate::api::{calls, MAX_BODY};
use crate::chs::{Keys, Name};
use crate::server::Server;
use crate::web::http::{Answer, Request, Status};
use crate::web::sessions::{credentials, Guesses, Session, Sessions, MAX_LOGON};
use crate::web::{page, Answers, App};
use serde_json::{json, Value};
use std::io;
use std::sync::{Arc, Weak};
use std::time::Duration;

/// The cookie of a client's session.
pub const COOKIE: &str = "drongo-client";
/// How long a log on lasts after the person last used it.
const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// The largest body from nobody who is logged on.
const MAX_OPEN: usize = 4 * 1024;

/// Who is logged on to the web client, each with the password they gave.
pub struct Clients(Sessions<(Name, Keys)>);

impl Default for Clients {
    fn default() -> Clients {
        Clients(Sessions::new(COOKIE, KEEP))
    }
}

impl Clients {
    /// Everyone logged on, oldest first.
    pub fn list(&self, server: &Server) -> Vec<Arc<Session<(Name, Keys)>>> {
        self.0.list().into_iter().filter(|s| still(server, &s.person)).collect()
    }

    /// Log one off; false when there is none by that id.
    pub fn end(&self, id: u64) -> bool {
        self.0.end(id)
    }

    /// Log everyone off, as the service stops.
    pub fn end_all(&self) {
        self.0.end_all();
    }
}

/// Whether the Clearinghouse still has the user, with the same password.
fn still(server: &Server, (name, keys): &(Name, Keys)) -> bool {
    server.chs.distinguished(name).is_some_and(|n| n.same(name)) && server.chs.keys(name) == *keys
}

struct People {
    server: Arc<Server>,
    guesses: Arc<Guesses>,
}

/// What the server's door has.  It doesn't keep the server.
struct Behind {
    server: Weak<Server>,
    guesses: Arc<Guesses>,
}

impl App for Behind {
    fn answer(&self, req: &mut Request) -> io::Result<Answer> {
        let server = self.server.upgrade().ok_or(io::ErrorKind::ConnectionAborted)?;
        People { server, guesses: self.guesses.clone() }.answer(req)
    }
}

/// What the Web Service serves.
pub fn app(server: &Arc<Server>) -> Arc<dyn Answers> {
    Arc::new(Behind { server: Arc::downgrade(server), guesses: Arc::default() })
}

impl People {
    fn sessions(&self) -> &Sessions<(Name, Keys)> {
        &self.server.clients.0
    }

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
            ("GET" | "HEAD", _) => self.sessions().renewed(&req.head, page::client(&req.head)),
            (_, "/rpc" | "/logon" | "/logoff") => Answer::refusal(Status::NOT_ALLOWED, "Method not allowed."),
            _ => Answer::refusal(Status::NOT_FOUND, "Not found."),
        })
    }
}

impl People {
    /// Who a request is from; the session of a user the Clearinghouse no
    /// longer has, or has another password for, ends.
    fn client(&self, req: &Request) -> Option<Client> {
        let session = self.sessions().of(&req.head)?;
        if still(&self.server, &session.person) {
            return Some(Client::new(self.server.clone(), session.person.0.clone()));
        }
        self.sessions().end(session.id);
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
        if let Some(old) = self.sessions().of(&req.head) {
            self.sessions().end(old.id);
        }
        let name = user.to_string();
        let keys = self.server.chs.keys(&user);
        match self.sessions().open((user, keys), req.from.to_string()) {
            Ok(secret) => {
                self.server.log("Client", &format!("{name} logged on ({}).", req.from));
                Answer::json(Status::OK, &json!({ "name": name })).with("Set-Cookie", self.sessions().set_cookie(&req.head, &secret))
            }
            Err(e) => Answer::refusal(Status::UNAVAILABLE, &e.to_string()),
        }
    }

    fn log_off(&self, req: &Request) -> Answer {
        if let Some(session) = self.sessions().of(&req.head) {
            self.sessions().end(session.id);
        }
        Answer::empty(Status::NO_CONTENT).with("Set-Cookie", self.sessions().clear_cookie())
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
    use crate::catalog::Service;
    use crate::web;
    use std::net::SocketAddr;
    use crate::web::call::Connection;

    /// Where a server started for tests has its Web Service.
    fn reached(s: &Server) -> SocketAddr {
        let (_, places) = s.addresses(Service::Web).remove(0);
        places[0].at.clone().unwrap().unwrap()
    }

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
        let at = reached(&s);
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
    fn an_administrator_sees_who_is_logged_on_and_logs_one_off() {
        use crate::api::{caller::{Caller, Scope}, methods};
        let s = server("http-list");
        let at = reached(&s);
        let on = |name: &str| post(at, "", "/logon", &json!({"name": name, "password": "secret"})).cookie(COOKIE).unwrap().to_string();
        let (tom, huck) = (on("Tom"), on("Huck"));
        let as_scope = |scope, method: &str, params: Value| methods::dispatch(&s, &Caller { name: "Admin".into(), scope, session: 0 }, method, &params);
        let list = as_scope(Scope::Read, "webClient.sessions", Value::Null).unwrap();
        assert_eq!((list[0]["user"].as_str(), list[1]["user"].as_str(), list[1]["from"].as_str()), (Some("Tom:Drongo:Xerox"), Some("Huck:Drongo:Xerox"), Some("127.0.0.1")), "{list}");
        let one = json!({"id": list[0]["id"]});
        assert!(as_scope(Scope::Operate, "webClient.session.end", one.clone()).is_err());
        assert_eq!(as_scope(Scope::Admin, "webClient.session.end", one.clone()).unwrap(), json!({"name": "Tom:Drongo:Xerox"}));
        assert!(as_scope(Scope::Admin, "webClient.session.end", one).is_err());
        assert_eq!((call(at, &tom, "me").0, call(at, &huck, "me").0), (401, 200));
        // Nor is one listed who can't go on.
        s.chs.set_password(&Name::new("Huck", "Drongo", "Xerox"), "another").unwrap();
        assert_eq!(as_scope(Scope::Read, "webClient.sessions", Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn the_session_of_a_user_who_was_deleted_or_got_another_password_ends() {
        let s = server("http-gone");
        let at = reached(&s);
        let cookie = post(at, "", "/logon", &json!({"name": "Huck", "password": "secret"})).cookie(COOKIE).unwrap().to_string();
        let huck = Name::new("Huck", "Drongo", "Xerox");
        assert_eq!(call(at, &cookie, "me").0, 200);
        s.chs.set_password(&huck, "another").unwrap();
        assert_eq!(call(at, &cookie, "me").0, 401);
        let cookie = post(at, "", "/logon", &json!({"name": "Huck", "password": "another"})).cookie(COOKIE).unwrap().to_string();
        assert_eq!(call(at, &cookie, "me").0, 200);
        s.chs.delete_object(&huck).unwrap();
        assert_eq!(call(at, &cookie, "me").0, 401);
    }
}
