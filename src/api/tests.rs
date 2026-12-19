use super::tokens::{self, Scope};
use super::*;
use crate::prefix::Prefix;
use std::io::{Read, Write};

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-api-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set(crate::prefix::profile::SERVER, "Management Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn token(s: &Server, name: &str, scope: Scope) -> tokens::Token {
    let secret = tokens::create(&s.prefix.config, name, scope).unwrap();
    tokens::check(&s.prefix.config, &secret).unwrap()
}

fn call(s: &Arc<Server>, t: &tokens::Token, method: &str, params: Value) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string();
    serde_json::from_str(&rpc(s, t, body.as_bytes()).unwrap()).unwrap()
}

#[test]
fn a_token_is_known_by_its_secret_alone_and_the_prefix_keeps_only_its_hash() {
    let s = server("tokens");
    let db = &s.prefix.config;
    let secret = tokens::create(db, "Monitor", Scope::Read).unwrap();
    assert!(secret.starts_with(tokens::PREFIX) && secret.len() == tokens::PREFIX.len() + 64);
    let t = tokens::check(db, &secret).unwrap();
    assert_eq!((t.name.as_str(), t.scope), ("Monitor", Scope::Read));
    let last = if secret.ends_with('0') { '1' } else { '0' };
    assert_eq!(tokens::check(db, &format!("{}{last}", &secret[..secret.len() - 1])), None, "a secret one digit off is nobody's");
    assert_eq!(tokens::create(db, "Monitor", Scope::Admin), Err(tokens::Refusal::Exists));
    assert_eq!(tokens::create(db, " ", Scope::Admin), Err(tokens::Refusal::BadName));
    let stored: Vec<u8> = db.lock().query_row("SELECT hash FROM api_tokens WHERE name = 'Monitor'", [], |r| r.get(0)).unwrap();
    assert_eq!(stored.len(), 32);
    assert!(!String::from_utf8_lossy(&stored).contains(&secret[tokens::PREFIX.len()..]));
    assert_eq!(tokens::list(db).len(), 1);
    assert!(tokens::delete(db, "Monitor"));
    assert_eq!(tokens::check(db, &secret), None, "a deleted token opens nothing");
}

#[test]
fn a_token_calls_only_what_its_scope_allows_and_changes_are_logged_under_its_name() {
    let s = server("scope");
    let read = token(&s, "Watcher", Scope::Read);
    let admin = token(&s, "Operator", Scope::Admin);
    let r = call(&s, &read, "services.stop", json!({"service": "Clearinghouse Service"}));
    assert_eq!(r["error"]["code"], methods::FORBIDDEN, "{r}");
    let list = call(&s, &read, "services.list", Value::Null);
    let ch = list["result"].as_array().unwrap().iter().find(|v| v["acronym"] == "CHS").unwrap().clone();
    assert_eq!(ch["state"], "started");

    let r = call(&s, &admin, "services.stop", json!({"service": "chs"}));
    assert_eq!(r["result"], Value::Null, "{r}");
    assert_eq!(s.state(crate::catalog::Service::Clearinghouse), Some(crate::server::Run::Stopped));
    let r = call(&s, &admin, "services.stop", json!({"service": "chs"}));
    assert_eq!(r["error"]["message"], "Clearinghouse Service is already stopped.");
    let log = call(&s, &read, "server.log", json!({"limit": 5}));
    assert!(log["result"].as_array().unwrap().iter().any(|l| l["source"] == "Management" && l["message"] == "Operator called services.stop (done)"), "{log}");
}

#[test]
fn profile_changes_are_checked_as_change_profile_checks_them() {
    let s = server("profile");
    let admin = token(&s, "Admin", Scope::Admin);
    let r = call(&s, &admin, "profile.set", json!({"section": "Server", "entry": "Network Number", "value": "seven"}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    let r = call(&s, &admin, "profile.set", json!({"section": "server", "entry": "network number", "value": "0-257"}));
    assert_eq!(r["result"]["value"], "257", "{r}");
    assert_eq!(s.network_number(), 257);
    let got = call(&s, &admin, "profile.get", json!({"section": "Server"}));
    let e = got["result"].as_array().unwrap().iter().find(|e| e["entry"] == "Network Number").unwrap().clone();
    assert_eq!((e["value"].as_str(), e["kind"]["type"].as_str()), (Some("257"), Some("number")));
}

#[test]
fn clearinghouse_objects_are_made_read_and_given_passwords_through_the_api() {
    let s = server("chs");
    let admin = token(&s, "Admin", Scope::Admin);
    let r = call(&s, &admin, "chs.user.add", json!({"name": "Ada Lovelace", "password": "engine"}));
    assert_eq!(r["result"], "Ada Lovelace:Drongo:Xerox", "{r}");
    assert!(s.logon("Ada Lovelace", "engine").is_ok());
    call(&s, &admin, "chs.password.set", json!({"name": "Ada Lovelace", "password": "analytical"}));
    assert!(s.logon("Ada Lovelace", "analytical").is_ok() && s.logon("Ada Lovelace", "engine").is_err());
    let o = call(&s, &admin, "chs.object", json!({"name": "Ada Lovelace"}));
    assert_eq!(o["result"]["password"], true, "{o}");
    let r = call(&s, &admin, "chs.member.add", json!({"name": "Engineers", "property": 3, "member": "Ada Lovelace"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "no object Engineers yet: {r}");
    call(&s, &admin, "chs.create", json!({"name": "Engineers"}));
    let r = call(&s, &admin, "chs.member.add", json!({"name": "Engineers", "property": 3, "member": "Ada Lovelace"}));
    assert!(r.get("error").is_none(), "{r}");
    let o = call(&s, &admin, "chs.object", json!({"name": "Engineers"}));
    assert_eq!(o["result"]["properties"][0]["members"][0], "Ada Lovelace:Drongo:Xerox", "{o}");
}

#[test]
fn ports_are_added_through_the_api_only_while_the_communication_service_is_stopped() {
    let s = server("ecs");
    let admin = token(&s, "Admin", Scope::Admin);
    let port = json!({"name": "Vax", "description": "The VAX", "line": 2, "speed": "19200 bps", "host": "127.0.0.1:23"});
    if s.state(crate::catalog::Service::ExternalCommunication).is_none() {
        s.run_service(crate::catalog::Service::ExternalCommunication).unwrap();
    }
    let _ = s.start_service(crate::catalog::Service::ExternalCommunication);
    let r = call(&s, &admin, "ecs.port.put", json!({"port": port}));
    assert_eq!(r["error"]["message"], "Can't change configuration data file while External Communication Service is running.", "{r}");
    s.stop_service(crate::catalog::Service::ExternalCommunication).unwrap();
    let r = call(&s, &admin, "ecs.port.put", json!({"port": port}));
    assert_eq!(r["result"]["speed"], "19200 bps", "{r}");
    assert_eq!(r["result"]["dataBits"], "eight", "unset fields take Add RS232C Port's defaults");
    let p = s.ecs.port("Vax:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.line, p.host.as_str()), (2, "127.0.0.1:23"));
    assert!(s.chs.retrieve_item(&crate::chs::Name::new("Vax", "Drongo", "Xerox"), crate::chs::property::RS232C_DATA).is_ok());
    let r = call(&s, &admin, "ecs.port.put", json!({"port": {"name": "Other", "line": 2}}));
    assert_eq!(r["error"]["message"], "Port 2 is already in use.");
}

#[test]
fn executive_commands_run_through_the_api_as_an_enabled_administrator() {
    let s = server("exec");
    let admin = token(&s, "Admin", Scope::Admin);
    let r = call(&s, &admin, "executive.run", json!({"input": "list services\n"}));
    let out = r["result"]["output"].as_str().unwrap();
    assert!(out.starts_with('!'), "an enabled prompt: {out}");
    assert!(out.contains("Clearinghouse Service: Drongo:Drongo:Xerox Status: Started"), "{out}");
}

#[test]
fn batches_answer_each_call_and_notifications_are_not_answered() {
    let s = server("batch");
    let t = token(&s, "Reader", Scope::Read);
    let body = json!([
        {"jsonrpc": "2.0", "id": 1, "method": "system.whoami"},
        {"jsonrpc": "2.0", "method": "server.info"},
        {"jsonrpc": "2.0", "id": 2, "method": "no.such"},
        {"id": 3}
    ])
    .to_string();
    let v: Value = serde_json::from_str(&rpc(&s, &t, body.as_bytes()).unwrap()).unwrap();
    let a = v.as_array().unwrap();
    assert_eq!(a.len(), 3, "{v}");
    assert_eq!(a[0]["result"]["scope"], "read");
    assert_eq!(a[1]["error"]["code"], methods::NO_METHOD);
    assert_eq!(a[2]["error"]["code"], methods::INVALID_REQUEST);
    assert_eq!(rpc(&s, &t, br#"{"jsonrpc": "2.0", "method": "server.info"}"#), None);
    let v: Value = serde_json::from_str(&rpc(&s, &t, b"{not json").unwrap()).unwrap();
    assert_eq!(v["error"]["code"], methods::PARSE_ERROR);
}

#[test]
fn the_api_over_http_turns_away_callers_without_a_token() {
    let s = server("http");
    let addr = serve(&s).unwrap();
    let secret = tokens::create(&s.prefix.config, "Http", Scope::Read).unwrap();
    let ask = |auth: &str| {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"server.info"}"#;
        let mut c = TcpStream::connect(addr).unwrap();
        write!(c, "POST /rpc HTTP/1.1\r\nHost: x\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        out
    };
    let refused = ask("");
    assert!(refused.starts_with("HTTP/1.1 401 "), "{refused}");
    assert!(refused.contains("WWW-Authenticate: Bearer"));
    let wrong = ask("Authorization: Bearer drongo-0000\r\n");
    assert!(wrong.starts_with("HTTP/1.1 401 "), "{wrong}");
    let ok = ask(&format!("Authorization: Bearer {secret}\r\n"));
    assert!(ok.starts_with("HTTP/1.1 200 OK"), "{ok}");
    assert!(ok.contains("\"name\":\"Drongo:Drongo:Xerox\""), "{ok}");
}

#[test]
fn http_requests_are_read_within_their_bounds_whatever_arrives() {
    let read = |b: &[u8]| http::read(&mut io::BufReader::new(b)).map_err(|e| e.kind());
    let r = read(b"POST /rpc HTTP/1.1\r\nAuthorization: Bearer abc\r\nContent-Length: 2\r\n\r\n{}").unwrap().unwrap().unwrap();
    assert_eq!((r.method.as_str(), r.path.as_str(), r.body.as_slice(), r.bearer()), ("POST", "/rpc", b"{}".as_slice(), Some("abc")));
    assert_eq!(read(b"").unwrap(), Ok(None));
    let huge = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(http::MAX_HEAD));
    assert_eq!(read(huge.as_bytes()).unwrap(), Err(http::Bad::HeadTooLarge));
    assert_eq!(read(b"POST /rpc HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").unwrap(), Err(http::Bad::BodyTooLarge));
    assert_eq!(read(b"POST /rpc HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap(), Err(http::Bad::LengthRequired));
    assert_eq!(read(b"GARBAGE\r\n\r\n").unwrap(), Err(http::Bad::Malformed));
    // Whatever arrives, the reader answers without panicking.
    let alphabet = b"GETPOST /rpc HTTP/1.1\r\n:Content-Length 0123456789\xff";
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..2000 {
        let n = (seed % 200) as usize;
        let mut b = Vec::with_capacity(n);
        for _ in 0..n {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            b.push(alphabet[(seed % alphabet.len() as u64) as usize]);
        }
        let _ = read(&b);
    }
}

#[test]
fn add_management_token_at_the_executive_shows_a_secret_that_then_opens_the_api() {
    let s = server("exec-token");
    let admin = token(&s, "Admin", Scope::Admin);
    let r = call(&s, &admin, "executive.run", json!({"input": "add management token\nWatcher\n1\nlist management tokens\n"}));
    let out = r["result"]["output"].as_str().unwrap();
    assert!(out.contains("Done.  Management token Watcher has been added."), "{out}");
    let secret = out.split("Secret: ").nth(1).and_then(|r| r.split_whitespace().next()).unwrap();
    let t = tokens::check(&s.prefix.config, secret).expect("the secret shown is the token's");
    assert_eq!((t.name.as_str(), t.scope), ("Watcher", Scope::Read));
    assert!(out.contains("Watcher                 read"), "{out}");
}

#[test]
fn a_disabled_service_is_not_run_and_off_the_active_list_until_enabled() {
    let s = server("disable");
    let admin = token(&s, "Admin", Scope::Admin);
    let irs = crate::catalog::Service::InternetworkRouting;
    let r = call(&s, &admin, "services.disable", json!({"service": "Internetwork Routing Service"}));
    assert_eq!(r["result"], Value::Null, "{r}");
    assert_eq!(s.state(irs), None);
    assert!(!s.prefix.active().contains(&irs));
    let list = call(&s, &admin, "services.list", Value::Null);
    let row = list["result"].as_array().unwrap().iter().find(|v| v["acronym"] == "IRS").unwrap().clone();
    assert_eq!((row["active"].clone(), row["state"].clone()), (json!(false), json!("not run")));
    let r = call(&s, &admin, "services.enable", json!({"service": "irs"}));
    assert_eq!(r["result"], Value::Null, "{r}");
    assert_eq!(s.state(irs), Some(crate::server::Run::Started));
    assert!(s.prefix.active().contains(&irs));
}
