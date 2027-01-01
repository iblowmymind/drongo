use super::*;
use crate::prefix::Prefix;
use crate::print::settings::Model;
use crate::web::call::Connection;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-api-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    for (section, entry) in crate::prefix::profile::LISTENS {
        p.set(section, entry, "127.0.0.1:0").unwrap();
    }
    Server::start(p).unwrap()
}

fn caller(name: &str, scope: Scope) -> Caller {
    Caller { name: name.into(), scope, session: 0 }
}

fn call(s: &Arc<Server>, c: &Caller, method: &str, params: Value) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string();
    serde_json::from_str(&rpc(s, c, body.as_bytes()).unwrap()).unwrap()
}

#[test]
fn the_manager_service_moves_and_stops_under_whoever_asks_and_they_stay_logged_on() {
    let s = server("moves");
    user(&s, "Ada Byron", true);
    let first = reached(&s).unwrap();
    let mut c = Client::new(first);
    assert_eq!(c.log_on("Ada Byron", "engine").0, 200);
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let (status, moved) = c.call("services.addresses.set", json!({"service": "MGR", "addresses": [free.to_string()]}));
    assert_eq!((status, &moved["result"][0]["addresses"][0]["at"]), (200, &json!(free.to_string())), "{moved}");
    assert!(std::net::TcpStream::connect(first).is_err());
    c.at = free;
    assert_eq!(c.call("services.stop", json!({"service": "MGR"})).0, 200, "the same session, and its request is answered");
    assert!(std::net::TcpStream::connect(free).is_err() && reached(&s).is_err());
    s.start_service(crate::catalog::Service::Manager).unwrap();
    assert_eq!((reached(&s), c.call("system.info", Value::Null).0), (Ok(free), 200));
}

#[test]
fn a_server_held_at_the_interrupt_is_told_to_proceed_by_the_manager() {
    let d = std::env::temp_dir().join(format!("drongo-api-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let s = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    let mut c = Client { cookie: Some(session(&s, "Manager", Scope::Admin).unwrap()), ..Client::new(reached(&s).unwrap()) };
    let ran = c.call("executive.run", json!({"input": "proceed\n"}));
    assert!(!s.held() && s.contexts().len() > 1, "{ran:?}");
}

#[test]
fn a_server_nobody_keeps_ends_though_its_services_are_reached() {
    let s = server("ends");
    let (at, web) = (reached(&s).unwrap(), s.addresses(crate::catalog::Service::Web));
    assert!(matches!(&web[0].1[0].at, Some(Ok(_))), "{web:?}");
    drop(s);
    let gone = |at: SocketAddr| (0..100).any(|_| { std::thread::sleep(Duration::from_millis(50)); std::net::TcpStream::connect(at).is_err() });
    assert!(gone(at));
}

/// The result, or the refusal.
fn answered(v: Value) -> Result<Value, Value> {
    v.get("result").cloned().ok_or_else(|| v["error"].clone())
}

/// A browser, or a Manager: it keeps the cookie it is given.
struct Client {
    at: SocketAddr,
    cookie: Option<String>,
    to: Option<SocketAddr>,
}

impl Client {
    fn new(at: SocketAddr) -> Client {
        Client { at, cookie: None, to: None }
    }

    fn post(&mut self, path: &str, body: &str) -> (u16, Value) {
        let cookie = self.cookie.as_ref().map(|c| format!("other=1; {COOKIE}={c}"));
        let to = self.to.map(|a| a.to_string());
        let mut headers: Vec<(&str, &str)> = cookie.iter().map(|c| ("Cookie", c.as_str())).collect();
        headers.extend(to.as_deref().map(|a| ("X-Drongo-Server", a)));
        let a = Connection::default().post(&self.at.to_string(), path, &headers, body.as_bytes(), Duration::from_secs(20)).unwrap();
        if let Some(c) = a.cookie(COOKIE) {
            self.cookie = (!c.is_empty()).then(|| c.to_string());
        }
        (a.status, serde_json::from_slice(&a.body).unwrap_or(Value::Null))
    }

    fn log_on(&mut self, name: &str, password: &str) -> (u16, Value) {
        self.post("/logon", &json!({"name": name, "password": password}).to_string())
    }

    fn call(&mut self, method: &str, params: Value) -> (u16, Value) {
        self.post("/rpc", &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    }
}

/// A user, and whether they administer the server's domain.
fn user(s: &Server, name: &str, admin: bool) -> crate::chs::Name {
    let who = crate::chs::Name::parse(name, &s.chs.default);
    crate::xns::add_user(&s.chs, &who, "engine", None, "").unwrap();
    if admin {
        let scope = crate::chs::Scope::Domain(who.organization.clone(), who.domain.clone());
        s.chs.set_acl(&scope, crate::chs::AccessList::Administrators, &who, true).unwrap();
    }
    who
}

#[test]
fn a_caller_calls_only_what_their_scope_allows_and_changes_are_logged_under_their_name() {
    let s = server("scope");
    let read = caller("Watcher", Scope::Read);
    let admin = caller("Operator", Scope::Admin);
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
    assert!(log["result"].as_array().unwrap().iter().any(|l| l["source"] == "Management" && l["message"] == "Operator stopped Clearinghouse Service."), "{log}");
    let lines = log["result"].as_array().unwrap().iter().filter(|l| l["message"].as_str().unwrap().contains("Clearinghouse Service")).count();
    assert_eq!(lines, 2, "one for the stop and one for the refusal: {log}");
}

#[test]
fn the_web_service_is_moved_and_stopped_while_the_server_runs_and_stays_where_it_was_if_it_cannot_move() {
    let s = server("api-web-service");
    let ok = |m: &str, p: Value| answered(call(&s, &caller("Ada", Scope::Admin), m, p));
    let set = |all: &[&str]| ok("services.addresses.set", json!({"service": "WS", "addresses": all}));
    let free = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let answers = |a: &str| std::net::TcpStream::connect(a).is_ok();
    let (a, b) = (free(), free());
    let both = set(&[&a, &b]).unwrap();
    assert_eq!(both, json!([{"entry": "Addresses", "addresses": [{"address": a, "at": a, "error": null}, {"address": b, "at": b, "error": null}]}]));
    assert!(answers(&a) && answers(&b));
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    assert!(set(&[&taken.local_addr().unwrap().to_string()]).is_err());
    assert_eq!(ok("services.addresses", json!({"service": "Web Service"})).unwrap(), both);
    assert!(answers(&a) && answers(&b));
    ok("services.stop", json!({"service": "WS"})).unwrap();
    assert!(!answers(&a) && !answers(&b));
    assert_eq!(set(&[&b]).unwrap()[0]["addresses"], json!([{"address": b, "at": null, "error": null}]), "kept for its next start");
    ok("services.start", json!({"service": "WS"})).unwrap();
    assert!(!answers(&a) && answers(&b));
    // The Services Executive and the configuration page change the same entry.
    ok("profile.set", json!({"section": "Web Service", "entry": "Addresses", "value": a})).unwrap();
    assert!(answers(&a) && !answers(&b));
    assert!(ok("services.addresses.set", json!({"service": "FS", "addresses": [a]})).is_err());
    assert!(answered(call(&s, &caller("Ada", Scope::Operate), "services.addresses.set", json!({"service": "WS", "addresses": [a]}))).is_err());
}

#[test]
fn the_interactive_terminal_service_moves_while_it_runs_and_whoever_is_on_stays_on() {
    use std::io::{Read, Write};
    let s = server("api-its-moves");
    let ok = |m: &str, p: Value| answered(call(&s, &caller("Ada", Scope::Admin), m, p));
    let set = |all: &[&str]| ok("services.addresses.set", json!({"service": "ITS", "addresses": all}));
    let free = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    // Whether the Interactive Terminal Service is there: a parallel test may
    // take an address that was let go, so something else answering is not it.
    let answers = |a: &str| match std::net::TcpStream::connect(a) {
        Ok(mut t) => {
            t.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
            // The greeting comes after the terminal's option negotiation.
            let (mut said, mut some) = (String::new(), [0; 512]);
            while !said.contains("Interactive Terminal Service") {
                match t.read(&mut some) {
                    Ok(n) if n > 0 => said.push_str(&String::from_utf8_lossy(&some[..n])),
                    _ => break,
                }
            }
            said.contains("Interactive Terminal Service")
        }
        Err(_) => false,
    };
    // What the terminal is told, until it has been told `what`.
    let hears = |t: &mut std::net::TcpStream, what: &str| {
        t.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        let (mut said, mut some) = (String::new(), [0; 512]);
        while !said.contains(what) {
            let n = t.read(&mut some).unwrap_or(0);
            assert!(n > 0, "{what}: {said:?}");
            said.push_str(&String::from_utf8_lossy(&some[..n]));
        }
    };
    let (a, b) = (free(), free());
    set(&[&a]).unwrap();
    let mut on = std::net::TcpStream::connect(&a).unwrap();
    hears(&mut on, "Interactive Terminal Service");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    assert!(set(&[&taken.local_addr().unwrap().to_string()]).is_err());
    assert!(answers(&a), "it stays where it was if it cannot move");
    set(&[&b]).unwrap();
    assert!(!answers(&a) && answers(&b));
    on.write_all(b"logon\r").unwrap();
    hears(&mut on, "Your name please");
    ok("services.stop", json!({"service": "ITS"})).unwrap();
    assert!(!answers(&b), "a stopped service is reached nowhere");
    ok("services.start", json!({"service": "ITS"})).unwrap();
    assert!(answers(&b));
}

#[test]
fn where_another_service_has_the_manager_services_address_the_manager_service_gets_it() {
    let d = std::env::temp_dir().join(format!("drongo-api-one-address-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let one = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    for (section, entry) in crate::prefix::profile::LISTENS {
        p.set(section, entry, &one).unwrap();
    }
    p.set_active(crate::catalog::Service::InteractiveTerminal, true).unwrap();
    let s = Server::start(p).unwrap();
    assert_eq!(super::reached(&s).map(|a| a.to_string()), Ok(one));
    let its = s.addresses(crate::catalog::Service::InteractiveTerminal);
    assert!(its[0].1[0].at.as_ref().is_some_and(Result::is_err), "{its:?}");
}

#[test]
fn the_web_clients_name_colors_and_logo_are_set_and_go_back_to_the_servers_own() {
    let s = server("api-web-look");
    let ok = |m: &str, p: Value| answered(call(&s, &caller("Ada", Scope::Admin), m, p));
    let v = ok("webClient.appearance.set", json!({"name": "Quillfeather", "theme": "teal"})).unwrap();
    assert_eq!((v["name"].as_str(), v["theme"].as_str()), (Some("Quillfeather"), Some("teal")));
    assert!(ok("webClient.appearance.set", json!({"theme": "tartan"})).is_err());
    assert!(ok("webClient.picture.set", json!({"which": "logo", "data": "PHN2Zz4="})).is_err(), "an SVG file could run something");
    let data = methods::base64(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x02\0\0\0");
    assert!(ok("webClient.picture.set", json!({"which": "logo", "data": data})).unwrap()["logo"].is_string());
    assert_eq!(ok("webClient.picture", json!({"which": "logo"})).unwrap()["data"], json!(data));
    assert!(ok("webClient.picture.set", json!({"which": "logo", "data": null})).unwrap()["logo"].is_null());
    assert_eq!(ok("webClient.appearance.set", json!({})).unwrap()["theme"], "default");
}

#[test]
fn a_screen_font_tells_which_script_it_is_for_and_is_deleted_alone() {
    let s = server("api-web-fonts");
    let ok = |m: &str, p: Value| answered(call(&s, &caller("Ada", Scope::Admin), m, p)).unwrap();
    // Classic of 12 points with one character set, of widths alone.
    let font = |set: u16| {
        let (font, sets) = (14, set + 1);
        let mut words = vec![0; usize::from(font + 12 + 2 * sets)];
        (words[2], words[3], words[12]) = (0xFFFF, 1, font);
        words[usize::from(font + 3)] = sets;
        words[usize::from(font + 12 + 2 * set)] = 12 + 2 * sets + 5;
        words.extend([0, 12 << 8 | 0x40, 0x4000, 0, 0]);
        words.extend([0, 0, 0x2FF, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        words.extend([300; 256]);
        words[10] = words.len() as u16 - font;
        words.into_iter().flat_map(u16::to_be_bytes).collect::<Vec<u8>>()
    };
    let scripts = || ok("webClient.fonts", json!({}))["installed"].as_array().unwrap().iter().map(|f| (f["name"].as_str().unwrap().to_string(), f["families"][0].clone(), f["script"].clone())).collect::<Vec<_>>();
    ok("webClient.font.add", json!({"data": methods::base64(&[font(0), font(0x24), font(0x30)].concat())}));
    let row = |name: &str, script: &str| (name.to_string(), json!("Classic"), json!(script));
    assert_eq!(scripts(), [row("Classic Kana Widths", "Kana"), row("Classic Kanji Widths", "Kanji"), row("Classic Widths", "Latin")]);
    ok("webClient.font.delete", json!({"name": "Classic Kanji Widths"}));
    assert_eq!(scripts(), [row("Classic Kana Widths", "Kana"), row("Classic Widths", "Latin")]);
}

#[test]
fn profile_changes_are_checked_as_change_profile_checks_them() {
    let s = server("profile");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "profile.set", json!({"section": "Server", "entry": "Network Number", "value": "seven"}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    let r = call(&s, &admin, "profile.set", json!({"section": "server", "entry": "network number", "value": "0-257"}));
    assert_eq!(r["result"]["value"], "257", "{r}");
    assert_eq!(s.network_number(), 257);
    let got = call(&s, &admin, "profile.get", json!({"section": "Server"}));
    let e = got["result"].as_array().unwrap().iter().find(|e| e["entry"] == "Network Number").unwrap().clone();
    assert_eq!((e["value"].as_str(), e["kind"]["type"].as_str()), (Some("257"), Some("network")));
}

#[test]
fn clearinghouse_objects_are_made_read_and_given_passwords_through_the_api() {
    let s = server("chs");
    let admin = caller("Admin", Scope::Admin);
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
fn a_workstation_has_a_processor_number_and_workarounds() {
    let s = server("workstation");
    let admin = caller("Admin", Scope::Admin);
    let get = || call(&s, &admin, "chs.workstation", json!({"name": "Dolphin"}))["result"].clone();
    call(&s, &admin, "chs.workstation.add", json!({"name": "Dolphin", "description": "Lab 1100"}));
    assert_eq!(get(), json!({"processor": null, "workarounds": [], "clockOffset": null}));
    let set = |v: Value| call(&s, &admin, "chs.workstation.set", v);
    assert!(set(json!({"name": "Dolphin", "workarounds": ["Hide Clearinghouse"]})).get("error").is_some(), "nothing says which machine");
    let r = set(json!({"name": "Dolphin", "processor": "00-00-00-00-50-7D", "workarounds": ["Hide Clearinghouse"]}));
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(get(), json!({"processor": "00-00-00-00-50-7D", "workarounds": ["Hide Clearinghouse"], "clockOffset": null}));
    assert!(set(json!({"name": "Dolphin", "workarounds": ["Fly"]})).get("error").is_some());
    set(json!({"name": "Dolphin", "workarounds": []}));
    assert_eq!(get(), json!({"processor": "00-00-00-00-50-7D", "workarounds": [], "clockOffset": null}));
    call(&s, &admin, "chs.user.add", json!({"name": "Ada", "password": "engine"}));
    assert!(set(json!({"name": "Ada", "processor": "1"})).get("error").is_some(), "only a workstation has them");
}

#[test]
fn a_workstations_clock_offset_is_kept_only_while_its_workaround_is_on() {
    let s = server("workstationclock");
    let admin = caller("Admin", Scope::Admin);
    let get = || call(&s, &admin, "chs.workstation", json!({"name": "Star"}))["result"].clone();
    call(&s, &admin, "chs.workstation.add", json!({"name": "Star", "description": "", "processor": "00-00-AA-00-15-2D"}));
    let set = |v: Value| call(&s, &admin, "chs.workstation.set", v);
    let on = json!(["Clock Offset"]);
    assert!(set(json!({"name": "Star", "workarounds": on})).get("error").is_some(), "by how much?");
    for wrong in ["later", "-9999y", ""] {
        assert!(set(json!({"name": "Star", "workarounds": on, "clockOffset": wrong})).get("error").is_some(), "{wrong}");
    }
    assert_eq!(get()["workarounds"], json!([]), "nothing was changed");
    let r = set(json!({"name": "Star", "workarounds": on, "clockOffset": "-28y +3d"}));
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(get(), json!({"processor": "00-00-AA-00-15-2D", "workarounds": ["Clock Offset"], "clockOffset": "-28y +3d"}));
    set(json!({"name": "Star", "workarounds": []}));
    assert_eq!(get()["clockOffset"], Value::Null);
}

#[test]
fn a_workstation_is_added_with_its_processor_number_and_a_wrong_number_adds_nothing() {
    let s = server("workstationadd");
    let admin = caller("Admin", Scope::Admin);
    let add = |name: &str, processor: &str| call(&s, &admin, "chs.workstation.add", json!({"name": name, "description": "Lab 6085", "processor": processor}));
    let r = add("Marten", "2-852-132-141");
    assert_eq!(r["result"], "Marten:Drongo:Xerox", "{r}");
    assert_eq!(call(&s, &admin, "chs.workstation", json!({"name": "Marten"}))["result"], json!({"processor": "00-00-AA-00-15-2D", "workarounds": [], "clockOffset": null}));
    assert_eq!(add("Stoat", "the lab's")["error"]["code"], methods::INVALID_PARAMS);
    assert!(call(&s, &admin, "chs.object", json!({"name": "Stoat"})).get("error").is_some(), "nothing was added");
    assert!(add("Stoat", "")["error"].is_null(), "the number may be left blank");
    assert_eq!(call(&s, &admin, "chs.workstation", json!({"name": "Stoat"}))["result"]["processor"], Value::Null);
}

/// The Manager's API Console shows the descriptions to the person using it.
#[test]
fn a_methods_description_says_what_it_does_without_naming_other_methods() {
    for m in methods::METHODS {
        for other in methods::METHODS {
            assert!(!m.summary.contains(other.name), "{}: {}", m.name, m.summary);
        }
    }
}

#[test]
fn clearinghouse_objects_are_added_by_kind_and_read_back_as_descriptions_homes_and_groups() {
    let s = server("chskinds");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| assert!(r.get("error").is_none(), "{r}");
    ok(call(&s, &admin, "chs.user.add", json!({"name": "Ada Lovelace", "password": "engine", "description": "Analyst", "aliases": ["Ada"]})));
    ok(call(&s, &admin, "chs.group.add", json!({"name": "Engineers", "description": "Engine builders"})));
    ok(call(&s, &admin, "chs.workstation.add", json!({"name": "Daybreak", "description": "Lab 6085"})));
    ok(call(&s, &admin, "chs.printService.add", json!({"name": "Dover", "description": "9700", "network": "1-34", "processor": "2-852-002-500"})));
    ok(call(&s, &admin, "chs.member.add", json!({"name": "Engineers", "property": 3, "member": "Ada"})));
    ok(call(&s, &admin, "chs.home.set", json!({"name": "Ada Lovelace", "fileService": "Disk"})));
    ok(call(&s, &admin, "chs.description.set", json!({"name": "Ada", "description": "Countess"})));
    let o = &call(&s, &admin, "chs.object", json!({"name": "Ada"}))["result"];
    assert_eq!((o["kind"].as_str(), o["description"].as_str(), o["home"].as_str()), (Some("User"), Some("Countess"), Some("Disk:Drongo:Xerox")), "{o}");
    assert_eq!(o["memberOf"], json!(["Engineers:Drongo:Xerox"]), "{o}");
    assert_eq!(o["aliases"], json!(["Ada:Drongo:Xerox"]), "{o}");
    ok(call(&s, &admin, "chs.home.set", json!({"name": "Ada Lovelace", "fileService": ""})));
    assert!(call(&s, &admin, "chs.object", json!({"name": "Ada"}))["result"]["home"].is_null());
    for (name, kind, description) in [("Engineers", "Group", "Engine builders"), ("Daybreak", "Workstation", "Lab 6085"), ("Dover", "Print Service", "9700")] {
        let o = &call(&s, &admin, "chs.object", json!({"name": name}))["result"];
        assert_eq!((o["kind"].as_str(), o["description"].as_str()), (Some(kind), Some(description)), "{o}");
    }
    let r = call(&s, &admin, "chs.printService.add", json!({"name": "Dover", "network": "1", "processor": "1"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
}

#[test]
fn ports_are_added_and_changed_through_the_api_while_the_communication_service_runs() {
    let s = server("ecs");
    let admin = caller("Admin", Scope::Admin);
    let port = json!({"name": "Vax", "description": "The VAX", "line": 2, "speed": "19200 bps", "host": "127.0.0.1:23"});
    if s.state(crate::catalog::Service::ExternalCommunication).is_none() {
        s.run_service(crate::catalog::Service::ExternalCommunication).unwrap();
    }
    let _ = s.start_service(crate::catalog::Service::ExternalCommunication);
    let r = call(&s, &admin, "ecs.port.put", json!({"port": port}));
    assert_eq!(r["result"]["speed"], "19200 bps", "{r}");
    assert_eq!(r["result"]["dataBits"], "eight", "unset fields take Add RS232C Port's defaults");
    let p = s.ecs.port("Vax:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.line, p.host.as_str()), (2, "127.0.0.1:23"));
    let entry = || s.chs.retrieve_item(&crate::chs::Name::new("Vax", "Drongo", "Xerox"), crate::chs::property::RS232C_DATA).unwrap().1;
    let entered = entry();
    let r = call(&s, &admin, "ecs.port.put", json!({"port": {"name": "Other", "line": 2}}));
    assert_eq!(r["error"]["message"], "Port 2 is already in use.");

    // How it talks to its host: Automatic unless said, kept when not said
    // again, and no part of the port's Clearinghouse entry.
    let change = |port: serde_json::Value| call(&s, &admin, "ecs.port.put", json!({"was": "Vax", "port": port}));
    assert_eq!((p.protocol, p.terminal_type.as_str()), (crate::ecs::Protocol::Automatic, ""));
    let r = change(json!({"protocol": "Telnet", "terminalType": " DEC-VT220 "}));
    assert_eq!((r["result"]["protocol"].as_str(), r["result"]["terminalType"].as_str()), (Some("Telnet"), Some("DEC-VT220")), "{r}");
    let r = change(json!({"description": "A VAX"}));
    assert_eq!((r["result"]["protocol"].as_str(), r["result"]["terminalType"].as_str()), (Some("Telnet"), Some("DEC-VT220")), "{r}");
    assert_eq!(entry(), entered);
    assert_eq!(change(json!({"protocol": "Rlogin"}))["error"]["message"], "\"protocol\" is one of: Automatic, Raw TCP, Telnet, SSH");
    assert_eq!(change(json!({"terminalType": "VT 220"}))["error"]["message"], "\"terminalType\" is up to 40 ASCII characters, with no spaces");
}

#[test]
fn the_tcp_ip_services_entry_is_set_and_deleted_through_the_api() {
    let s = server("ecs-tcp");
    let admin = caller("Admin", Scope::Admin);
    let _ = s.stop_service(crate::catalog::Service::ExternalCommunication);
    assert_eq!(call(&s, &admin, "ecs.tcp", json!({}))["result"], json!(null));
    let set = json!({"name": "Internet:Drongo:Xerox", "description": "TCP hosts"});
    assert_eq!(call(&s, &admin, "ecs.tcp.put", json!({"name": "Internet", "description": "TCP hosts"}))["result"], set);
    assert_eq!(call(&s, &admin, "ecs.tcp", json!({}))["result"], set);
    let found = call(&s, &admin, "chs.search", json!({"text": "Internet"}));
    let kinds = found["result"]["objects"].as_array().unwrap();
    assert!(kinds.iter().any(|i| i["name"] == "Internet:Drongo:Xerox" && i["kind"] == "TCP-IP Service"), "{found}");
    call(&s, &admin, "ecs.tcp.delete", json!({}));
    assert_eq!(call(&s, &admin, "ecs.tcp", json!({}))["result"], json!(null));
}

#[test]
fn ibm_3270_hosts_and_emulation_follow_the_ecs_service_state() {
    let s = server("ecs-hosts");
    let admin = caller("Admin", Scope::Admin);
    if s.state(crate::catalog::Service::ExternalCommunication).is_none() {
        s.run_service(crate::catalog::Service::ExternalCommunication).unwrap();
    }
    let _ = s.start_service(crate::catalog::Service::ExternalCommunication);

    // One-step create with createPort: "BSC" works even while ECS is running.
    let r = call(
        &s,
        &admin,
        "ecs.host.put",
        json!({"host": {"name": "VM370", "description": "Mainframe", "createPort": "BSC", "address": "127.0.0.1:3270", "controllers": [{"address": 1, "buffer": 256, "ports": 8, "language": "English (US)"}]}}),
    );
    assert_eq!(r["result"]["name"], "VM370:Drongo:Xerox", "{r}");
    assert_eq!(r["result"]["port"], "VM370Port:Drongo:Xerox", "{r}");
    assert_eq!(r["result"]["default"], true, "{r}");
    let chs_name = crate::chs::Name::new("VM370", "Drongo", "Xerox");
    assert!(s.chs.retrieve_item(&chs_name, crate::chs::property::IBM3270_HOST).is_ok());
    assert!(s.chs.retrieve_item(&chs_name, crate::chs::property::IBM3270_HOST_DATA).is_ok());
    assert!(s.chs.retrieve_item(&chs_name, crate::chs::property::IBM3270_HOST_BACK).is_ok());
    assert!(s.chs.retrieve_item(&chs_name, crate::chs::property::ADDRESS_LIST).is_ok());

    // A second host sharing the same backing port works live and can be made default.
    let r2 = call(
        &s,
        &admin,
        "ecs.host.put",
        json!({"host": {"name": "MVS", "port": "VM370Port", "address": "127.0.0.1:3271", "controllers": [{"address": 2, "buffer": 256, "ports": 4, "language": "English (US)"}]}}),
    );
    assert_eq!(r2["result"]["name"], "MVS:Drongo:Xerox", "{r2}");
    let r3 = call(&s, &admin, "ecs.host.default", json!({"port": "VM370Port", "host": "MVS"}));
    assert_eq!(r3["result"]["default"], true, "{r3}");

    // emulating reflects ECS service state directly.
    let hosts = call(&s, &admin, "ecs.hosts", json!({}));
    assert_eq!(hosts["result"][0]["emulating"], true, "{hosts}");
    s.stop_service(crate::catalog::Service::ExternalCommunication).unwrap();
    let hosts = call(&s, &admin, "ecs.hosts", json!({}));
    assert_eq!(hosts["result"][0]["emulating"], false, "{hosts}");

    // Deleting removes both DB entry and Clearinghouse object.
    assert_eq!(call(&s, &admin, "ecs.host.delete", json!({"name": "MVS"}))["result"], json!(null));
    assert!(s.ecs.any_host("MVS:Drongo:Xerox").unwrap().is_none());
    assert!(s.chs.lookup(&crate::chs::Name::new("MVS", "Drongo", "Xerox")).is_err());
}

#[test]
fn executive_commands_run_through_the_api_as_an_enabled_administrator() {
    let s = server("exec");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "executive.run", json!({"input": "list services\n"}));
    let out = r["result"]["output"].as_str().unwrap();
    assert!(out.starts_with('!'), "an enabled prompt: {out}");
    assert!(out.contains("Clearinghouse Service: Drongo Status: Started"), "{out}");
}

#[test]
fn an_echo_test_typed_through_the_api_ends_at_its_break_or_after_the_last_key() {
    let s = server("exec-echo");
    let admin = caller("Admin", Scope::Admin);
    let test = "test\necho\n\n1.0AA00007BH.\n\n\n\n\n\n";
    let run = |input: String| call(&s, &admin, "executive.run", json!({ "input": input }))["result"]["output"].as_str().unwrap().to_string();
    let broken_off = run(format!("{test}xx\u{3}"));
    assert!(broken_off.contains("Echo test is started. Press Break key to stop.\n\nFinal Results\n"), "{broken_off}");
    let left = run(test.into());
    assert!(left.contains("Echo test is started."), "{left}");
    assert!(!left.contains("Final Results"), "its user has gone: {left}");
}

#[test]
fn batches_answer_each_call_and_notifications_are_not_answered() {
    let s = server("batch");
    let t = caller("Reader", Scope::Read);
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
fn an_administrator_logs_on_with_name_and_password_and_nobody_else_gets_in() {
    let s = server("logon");
    user(&s, "Ada", true);
    user(&s, "Bob", false);
    let at = reached(&s).unwrap();
    let mut c = Client::new(at);
    assert_eq!(c.call("server.info", Value::Null), (401, json!({"server": "Drongo:Drongo:Xerox", "message": "Nobody is logged on."})));
    let (status, wrong) = c.log_on("Ada", "wrong");
    assert_eq!(status, 401);
    assert_eq!(c.log_on("Nobody", "engine"), (401, wrong), "which of the two was wrong is not told");
    let (status, why) = c.log_on("Bob", "engine");
    assert_eq!((status, why["message"].as_str()), (403, Some("Bob:Drongo:Xerox is not an administrator of this server.")));
    assert_eq!((c.post("/logon", "{}").0, c.cookie.as_ref()), (401, None));
    assert_eq!(c.log_on("ada", "engine"), (200, json!({"name": "Ada:Drongo:Xerox"})));
    let (_, r) = c.call("system.whoami", Value::Null);
    assert_eq!((&r["result"]["name"], &r["result"]["scope"]), (&json!("Ada:Drongo:Xerox"), &json!("admin")), "{r}");
    let mut again = Client { cookie: c.cookie.clone(), ..Client::new(at) };
    assert_eq!(c.post("/logoff", "{}").0, 204);
    assert_eq!((c.cookie.as_ref(), again.call("server.info", Value::Null).0), (None, 401), "the cookie opens nothing any more");
    let log = call(&s, &caller("Reader", Scope::Read), "server.log", json!({"limit": 100})).to_string();
    assert!(log.contains("Ada:Drongo:Xerox logged on (127.0.0.1).") && !log.contains("engine") && !log.contains("Nobody"), "{log}");
}

#[test]
fn a_computer_that_guesses_passwords_waits_even_for_the_right_one() {
    let s = server("guesses");
    user(&s, "Ada", true);
    let mut c = Client::new(reached(&s).unwrap());
    for _ in 0..4 {
        c.log_on("Ada", "wrong");
    }
    assert_eq!(c.log_on("Ada", "engine").0, 429);
}

#[test]
fn taking_someone_off_the_list_ends_what_they_may_do_at_once() {
    let s = server("revoked");
    let ada = user(&s, "Ada", true);
    // Without any administrator everyone may do everything, as in genesis.
    user(&s, "Cay", true);
    user(&s, "Bob", false);
    let mut c = Client::new(reached(&s).unwrap());
    c.log_on("Ada", "engine");
    assert_eq!(c.call("server.info", Value::Null).0, 200);
    let scope = crate::chs::Scope::Domain(ada.organization.clone(), ada.domain.clone());
    s.chs.set_acl(&scope, crate::chs::AccessList::Administrators, &ada, false).unwrap();
    assert_eq!(c.call("server.info", Value::Null).0, 401);
    s.prefix.set(crate::prefix::profile::SERVER, "Management Viewers", "Bob").unwrap();
    assert_eq!(c.log_on("Bob", "engine").0, 200);
    assert_eq!(c.call("system.whoami", Value::Null).1["result"]["scope"], "read");
    s.prefix.set(crate::prefix::profile::SERVER, "Management Operators", "Bob").unwrap();
    assert_eq!(c.call("system.whoami", Value::Null).1["result"]["scope"], "operate");
}

#[test]
fn an_administrator_sees_who_is_logged_on_and_logs_them_off() {
    let s = server("sessions");
    user(&s, "Ada", true);
    let at = reached(&s).unwrap();
    let (mut here, mut there) = (Client::new(at), Client { cookie: Some(session(&s, "Dunnock", Scope::Admin).unwrap()), ..Client::new(at) });
    here.log_on("Ada", "engine");
    let (_, r) = here.call("sessions.list", Value::Null);
    let all: Vec<(&str, bool)> = r["result"].as_array().unwrap().iter().map(|l| (l["name"].as_str().unwrap(), l["current"].as_bool().unwrap())).collect();
    assert_eq!(all, [("Dunnock", false), ("Ada:Drongo:Xerox", true)]);
    assert_eq!(there.call("server.info", Value::Null).0, 200);
    let id = r["result"][0]["id"].clone();
    assert_eq!(here.call("sessions.end", json!({ "id": id })).1["result"], json!({"name": "Dunnock"}));
    let log = answered(call(&s, &caller("Ada", Scope::Admin), "server.log", json!({"limit": 1}))).unwrap();
    assert_eq!(log[0]["message"], "Ada:Drongo:Xerox logged off Dunnock.", "{log}");
    assert_eq!(there.call("server.info", Value::Null).0, 401);
}

#[test]
fn a_page_reaches_another_server_through_its_own_and_logs_on_there() {
    let (home, far) = (server("home"), server("far"));
    user(&home, "Ada", true);
    user(&home, "Vic", false);
    user(&far, "Bea", true);
    home.prefix.set(crate::prefix::profile::SERVER, "Management Viewers", "Vic").unwrap();
    let mut c = Client { to: Some(reached(&far).unwrap()), ..Client::new(reached(&home).unwrap()) };
    assert_eq!(c.log_on("Bea", "engine").0, 401, "not before the page's own server knows who it is");
    let to = c.to.take();
    c.log_on("Ada", "engine");
    let mine = c.cookie.clone();
    c.to = to;
    assert_eq!(c.call("system.whoami", Value::Null).0, 401);
    assert_eq!(c.log_on("Bea", "engine"), (200, json!({"name": "Bea:Drongo:Xerox"})));
    assert_eq!(c.cookie, mine, "the session there stays here");
    assert_eq!(c.call("system.whoami", Value::Null).1["result"]["name"], "Bea:Drongo:Xerox");
    c.post("/logoff", "{}");
    assert_eq!(c.call("system.whoami", Value::Null).0, 401);
    c.to = None;
    assert_eq!(c.call("system.whoami", Value::Null).1["result"]["name"], "Ada:Drongo:Xerox");
    c.log_on("Vic", "engine");
    c.to = to;
    assert_eq!(c.log_on("Bea", "engine").0, 403, "only an administrator reaches out");
}

#[test]
fn a_disabled_service_is_not_run_and_off_the_active_list_until_enabled() {
    let s = server("disable");
    let admin = caller("Admin", Scope::Admin);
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

#[test]
fn the_manager_reads_version_metrics_sessions_and_tails_the_log_by_id() {
    let s = server("metrics");
    let read = caller("Monitor", Scope::Read);
    let v = call(&s, &read, "system.version", Value::Null);
    assert_eq!(v["result"]["api"], methods::API_VERSION, "{v}");
    assert_eq!(v["result"]["drongo"], env!("CARGO_PKG_VERSION"));
    let m = call(&s, &read, "server.metrics", Value::Null);
    for service in ["clearinghouse", "authentication", "file", "mail", "print", "boot", "ecs", "irs"] {
        assert!(m["result"][service].is_object(), "{service} missing: {m}");
    }
    assert_eq!(call(&s, &read, "server.sessions", Value::Null)["result"], json!([]));
    let last = call(&s, &read, "server.log", json!({"limit": 1}))["result"][0]["id"].as_u64().unwrap();
    s.log("Test", "a line after the tail");
    let tail = call(&s, &read, "server.log", json!({"after": last}));
    let lines = tail["result"].as_array().unwrap();
    assert_eq!(lines.len(), 1, "{tail}");
    assert_eq!(lines[0]["message"], "a line after the tail");
}

#[test]
fn domains_drawers_and_volumes_are_changed_and_browsed_through_the_api() {
    let s = server("fsapi");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| assert!(r.get("error").is_none(), "{r}");
    ok(call(&s, &admin, "chs.domain.add", json!({"domain": "Lab:Xerox"})));
    assert!(s.chs.domain_exists("Xerox", "Lab"));
    ok(call(&s, &admin, "chs.create", json!({"name": "Printer:Lab:Xerox"})));
    let d = call(&s, &admin, "chs.objects", json!({"pattern": "*:Lab:Xerox", "detail": true}));
    assert_eq!(d["result"][0]["name"], "Printer:Lab:Xerox", "{d}");
    assert!(d["result"][0]["properties"].is_array());
    ok(call(&s, &admin, "chs.domain.delete", json!({"domain": "Lab:Xerox"})));
    assert!(!s.chs.domain_exists("Xerox", "Lab"));

    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    ok(call(&s, &admin, "fs.volume.state", json!({"name": "Vol", "state": "open"})));
    ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"})));
    ok(call(&s, &admin, "fs.drawer.set", json!({"volume": "Vol", "drawer": "Ada", "name": "Lovelace", "pageLimit": 500})));
    ok(call(&s, &admin, "fs.drawer.access.set", json!({"volume": "Vol", "drawer": "Lovelace", "member": "Babbage", "rights": ["read", "add"]})));
    let d = s.fs.drawer("Vol:Drongo:Xerox", "Lovelace").unwrap().unwrap();
    assert_eq!(d.page_limit, 500);
    assert!(d.access.iter().any(|(who, r)| who == "Babbage:Drongo:Xerox" && *r == crate::volumes::rights::READ | crate::volumes::rights::ADD), "{:?}", d.access);
    let r = call(&s, &admin, "fs.drawer.access.set", json!({"volume": "Vol", "drawer": "Lovelace", "member": "Babbage", "rights": ["fly"]}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS);

    std::fs::write(s.fs.drawer_dir("Vol:Drongo:Xerox", "Lovelace").join("Notes"), b"engine").unwrap();
    let b = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Lovelace"}));
    let files = b["result"].as_array().unwrap();
    assert_eq!((files.len(), &files[0]["name"], &files[0]["size"]), (1, &json!("Notes"), &json!(6)), "{b}");
    let top = call(&s, &admin, "fs.browse", json!({"volume": "Vol"}));
    assert!(top["result"].as_array().unwrap().iter().any(|d| d["name"] == "Lovelace"), "{top}");

    let r = call(&s, &admin, "fs.volume.delete", json!({"name": "Vol"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "a volume with drawers needs force: {r}");
    ok(call(&s, &admin, "fs.volume.delete", json!({"name": "Vol", "force": true})));
    assert!(s.fs.volume("Vol:Drongo:Xerox").unwrap().is_none());
}

/// The drawer Xerox's Star upgrade instructions have sites make.
#[test]
fn the_star_samples_drawer_is_used_through_the_api_and_no_drawer_its_name_would_match_is_touched() {
    use crate::api::methods::more::base64;
    let s = server("star-samples");
    let admin = caller("Admin", Scope::Admin);
    let ok = |method: &str, params: Value| answered(call(&s, &admin, method, params)).unwrap();
    ok("fs.volume.create", json!({"name": "Vol"}));
    let neighbours = ["STAR Samples", "XSTAR Samples"];
    for name in neighbours {
        ok("fs.drawer.add", json!({"volume": "Vol", "name": name, "owner": "Ada"}));
        ok("fs.file.put", json!({"volume": "Vol", "path": name, "name": "Memo", "data": base64(b"theirs"), "type": 2}));
    }
    let before: Vec<_> = neighbours.iter().map(|n| s.fs.drawer("Vol:Drongo:Xerox", n).unwrap()).collect();
    // Where there is none of the name yet, no other drawer stands in for it.
    for (method, params) in [
        ("fs.drawer", json!({"volume": "Vol", "drawer": "*STAR Samples"})),
        ("fs.browse", json!({"volume": "Vol", "path": "*STAR Samples"})),
        ("fs.drawer.set", json!({"volume": "Vol", "drawer": "*STAR Samples", "owner": "Eve"})),
        ("fs.drawer.access.set", json!({"volume": "Vol", "drawer": "*STAR Samples", "member": "Eve", "rights": ["read"]})),
        ("fs.file.delete", json!({"volume": "Vol", "path": "*STAR Samples/Memo"})),
    ] {
        assert_eq!(call(&s, &admin, method, params)["error"]["code"], methods::REFUSED, "{method}");
    }
    ok("fs.drawer.delete", json!({"volume": "Vol", "name": "*STAR Samples"}));

    ok("fs.drawer.add", json!({"volume": "Vol", "name": "*STAR Samples", "owner": "Ada"}));
    assert_eq!(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "*Star samples", "owner": "Ada"}))["error"]["code"], methods::REFUSED);
    assert_eq!(ok("fs.drawer", json!({"volume": "Vol", "drawer": "*STAR Samples"}))["name"], "*STAR Samples");
    for method in ["fs.drawers", "fs.browse"] {
        assert!(ok(method, json!({"volume": "Vol"})).as_array().unwrap().iter().any(|d| d["name"] == "*STAR Samples"), "{method}");
    }
    ok("fs.folder.add", json!({"volume": "Vol", "path": "*STAR Samples", "name": "Forms"}));
    ok("fs.file.put", json!({"volume": "Vol", "path": "*STAR Samples/Forms", "name": "Memo", "data": base64(b"ours"), "type": 2}));
    assert_eq!(ok("fs.file.get", json!({"volume": "Vol", "path": "*STAR Samples/Forms/Memo"}))["data"], base64(b"ours"));
    ok("fs.file.move", json!({"volume": "Vol", "path": "*STAR Samples/Forms/Memo", "toPath": "*STAR Samples"}));
    assert_eq!(ok("fs.browse", json!({"volume": "Vol", "path": "*STAR Samples"})).as_array().unwrap().len(), 2);
    ok("fs.drawer.access.set", json!({"volume": "Vol", "drawer": "*STAR Samples", "member": "Babbage", "rights": ["read"]}));
    ok("fs.drawer.set", json!({"volume": "Vol", "drawer": "*STAR Samples", "name": "Star*Samples", "owner": "Eve", "pageLimit": 90}));
    ok("fs.drawer.set", json!({"volume": "Vol", "drawer": "Star*Samples", "name": "*STAR Samples"}));
    let d = s.fs.drawer("Vol:Drongo:Xerox", "*STAR Samples").unwrap().unwrap();
    assert_eq!((d.owner.as_str(), d.page_limit, d.access.len()), ("Eve:Drongo:Xerox", 90, 2));
    ok("fs.file.delete", json!({"volume": "Vol", "path": "*STAR Samples/Memo"}));
    ok("fs.drawer.delete", json!({"volume": "Vol", "name": "*STAR Samples"}));
    assert_eq!(s.fs.drawer("Vol:Drongo:Xerox", "*STAR Samples").unwrap(), None);

    assert_eq!(neighbours.iter().map(|n| s.fs.drawer("Vol:Drongo:Xerox", n).unwrap()).collect::<Vec<_>>(), before);
    for name in neighbours {
        assert_eq!(ok("fs.file.get", json!({"volume": "Vol", "path": format!("{name}/Memo")}))["data"], base64(b"theirs"));
    }
}

#[test]
fn a_book_is_looked_at_as_the_pages_of_all_it_holds_in_its_own_order() {
    use crate::api::methods::more::base64;
    let s = server("book-preview");
    let admin = caller("Admin", Scope::Admin);
    let ask = |method: &str, params: Value| call(&s, &admin, method, params);
    ask("fs.volume.create", json!({"name": "Vol"}));
    ask("fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    ask("fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Guide"}));
    let put = |name: &str, file_type: u32, data: &[u8]| ask("fs.file.put", json!({"volume": "Vol", "path": "Ada/Guide", "name": name, "data": base64(data), "type": file_type}));
    put("Two", xerox_documents::CANVAS, crate::preview::CANVAS_OF_TWO);
    put("Notes", 2, b"not a page");
    put("Two", xerox_documents::CANVAS, crate::preview::CANVAS_OF_TWO);
    put("Zebra", crate::preview::INTERPRESS, &crate::print::pages::test_pattern("Alignment Grid").unwrap());
    let book = json!({"volume": "Vol", "path": "Ada/Guide"});
    assert_eq!(ask("fs.file.preview", book.clone())["error"]["message"], "There is no preview of this kind of file.", "a folder");
    ask("fs.file.attributes.set", json!({"volume": "Vol", "path": "Ada/Guide", "type": 4534}));
    let shown = ask("fs.file.preview", book);
    assert_eq!(shown["result"]["pages"], json!([[2, 1], [612, 792]]), "the newest Two and Zebra: {shown}");
    let page = |page: usize| ask("fs.preview.page", json!({"id": shown["result"]["id"], "page": page}));
    assert_eq!((&page(1)["result"]["page"], &page(2)["result"]["page"], &page(2)["result"]["pages"]), (&json!(1), &json!(2), &json!(2)));
    assert_ne!(page(1)["result"]["png"], page(2)["result"]["png"]);
    assert_eq!(page(3)["error"]["message"], "There is no such page.");
    let said = ask("fs.preview.text", json!({"id": shown["result"]["id"], "page": 2}));
    assert_eq!((&said["result"]["pages"], &said["result"]["texts"][0][0]["text"]), (&json!([[2.0, 1.0], [612.0, 792.0]]), &json!("Alignment Grid")), "{said}");
}

#[test]
fn a_stack_of_cards_is_looked_at_as_the_cards_of_its_newer_file() {
    use crate::api::methods::more::base64;
    let s = server("stack-preview");
    let admin = caller("Admin", Scope::Admin);
    let ask = |method: &str, params: Value| call(&s, &admin, method, params);
    ask("fs.volume.create", json!({"name": "Vol"}));
    ask("fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    ask("fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Stack"}));
    ask("fs.file.attributes.set", json!({"volume": "Vol", "path": "Ada/Stack", "type": xerox_documents::STACK}));
    let put = |name: &str, (file_type, data): (u32, Vec<u8>), made: u32| {
        ask("fs.file.put", json!({"volume": "Vol", "path": "Ada/Stack", "name": name, "data": base64(&data), "type": file_type}));
        ask("fs.file.attributes.set", json!({"volume": "Vol", "path": format!("Ada/Stack/{name}"), "createdOn": made}));
    };
    let look = || ask("fs.file.preview", json!({"volume": "Vol", "path": "Ada/Stack"}));
    assert!(look()["error"].is_object(), "no cards yet");
    put("a", crate::preview::cards(2), 800_000_000);
    put("b", crate::preview::cards(3), 700_000_000);
    let shown = look();
    assert_eq!(shown["result"]["pages"].as_array().map(Vec::len), Some(2), "{shown}");
    let page = ask("fs.preview.page", json!({"id": shown["result"]["id"], "page": 2}));
    assert_eq!((&page["result"]["page"], &page["result"]["pages"]), (&json!(2), &json!(2)), "{page}");
}

#[test]
fn a_file_of_a_volume_or_one_that_is_sent_is_opened_to_look_at() {
    use crate::api::methods::more::{base64, unbase64};
    let s = server("previews");
    let admin = caller("Admin", Scope::Admin);
    let reader = caller("Viewer", Scope::Read);
    let ask = |method: &str, params: Value| call(&s, &reader, method, params);
    let refused = |r: Value| r["error"]["message"].as_str().unwrap_or_else(|| panic!("{r}")).to_string();
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Notes", "data": base64(b"one\rtwo"), "type": 2}));
    call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Plans"}));

    let text = ask("fs.file.preview", json!({"volume": "Vol", "path": "Ada/Notes"}));
    assert_eq!(text["result"]["text"], "one\ntwo", "{text}");
    assert_eq!(refused(ask("fs.preview.page", json!({"id": text["result"]["id"], "page": 1}))), "There is no such page.");
    assert_eq!(refused(ask("fs.file.preview", json!({"volume": "Vol", "path": "Ada/Plans"}))), "There is no preview of this kind of file.");

    // A record file's views are in the Base View beside them.
    let put = |name: &str, file_type: u32| call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada/Plans", "name": name, "data": "", "type": file_type}));
    put("Sorted", xerox_documents::VIEW);
    let view = || refused(ask("fs.file.preview", json!({"volume": "Vol", "path": "Ada/Plans/Sorted"})));
    assert_eq!(view(), "The record file has no Base View.");
    put("Base View", xerox_documents::BASE_VIEW);
    assert_eq!(view(), "The file is damaged.", "it has no number");

    let png = crate::print::spooler::picture(3, 2, |_, _| [255; 3]);
    let sent = ask("fs.file.preview", json!({"data": base64(&png)}));
    assert_eq!(sent["result"]["picture"], json!([3, 2]), "{sent}");
    let page = ask("fs.preview.page", json!({"id": sent["result"]["id"], "page": 1}));
    assert_eq!(unbase64(page["result"]["png"].as_str().unwrap()).unwrap(), png);

    // A document of the Xerox 860, as it files it.
    let page = b"\x900`@\xFD1@LAT\xFD3H\xFD4XJ@K@@@\xFD8@p@pHP@@@@\xFD9@@@@\xFB\xFC\xFB\xFC\xFD\x90Dear Becky,\x97";
    let sent = ask("fs.file.preview", json!({"data": base64(page), "type": 5120}));
    let text = ask("fs.preview.text", json!({"id": sent["result"]["id"], "page": 1}));
    assert_eq!(text["result"]["texts"][0][0]["text"], "Dear Becky,", "{text}");

    assert_eq!(refused(ask("fs.file.preview", json!({"data": base64(&[0, 1, 2]), "type": 4353}))), "The file is damaged.");
    assert!(refused(ask("fs.preview.page", json!({"id": "x", "page": 1}))).contains("Open it again"));
}

#[test]
fn files_are_fetched_stored_renamed_and_deleted_as_they_are_or_as_pc_file_access_files() {
    use crate::api::methods::more::{base64, unbase64};
    let s = server("files");
    let admin = caller("Admin", Scope::Admin);
    let reader = caller("Viewer", Scope::Read);
    let ok = |r: Value| -> Value {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"})));
    let browse = |path: &str| ok(call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": path})));

    // A plain file, then a second version of it.
    let r = ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Notes: draft", "data": base64(b"engine"), "type": 2})));
    assert_eq!((&r["name"], &r["version"]), (&json!("Notes: draft"), &json!(1)), "{r}");
    let r = ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Notes: draft", "data": base64(b"analytical engine")})));
    assert_eq!(r["version"], 2, "{r}");
    let got = ok(call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Notes: draft"})));
    assert_eq!(unbase64(got["data"].as_str().unwrap()).unwrap(), b"analytical engine");
    let first = ok(call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Notes: draft!1"})));
    assert_eq!(unbase64(first["data"].as_str().unwrap()).unwrap(), b"engine");
    let listed = browse("Ada");
    let v1 = listed.as_array().unwrap().iter().find(|f| f["version"] == 1).unwrap().clone();
    assert_eq!((&v1["type"], &v1["createdBy"]), (&json!(2), &json!("Drongo:Drongo:Xerox")), "files stored from the manager are the server's: {listed}");

    // A folder with a file in it goes out as a PC File Access file and
    // comes back whole under another name.
    ok(call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Plans"})));
    ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada/Plans", "name": "Mill", "data": base64(&[7u8; 1500])})));
    let pc = ok(call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Plans", "format": "pcfa"})));
    let bytes = unbase64(pc["data"].as_str().unwrap()).unwrap();
    let item = crate::pcfa::parse(&bytes).unwrap();
    assert!(item.is_dir && item.children.len() == 1 && item.children[0].data == [7u8; 1500], "{item:?}");
    let r = ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "format": "pcfa", "name": "Plans copy", "data": pc["data"]})));
    assert_eq!(r["items"], json!(2), "{r}");
    let copy = browse("Ada/Plans copy");
    assert_eq!((&copy[0]["name"], &copy[0]["size"]), (&json!("Mill"), &json!(1500)), "{copy}");

    // Attributes: a new name and times; a name taken by the same version is refused.
    ok(call(&s, &admin, "fs.file.attributes.set", json!({"volume": "Vol", "path": "Ada/Plans copy/Mill", "name": "Store", "type": 4353, "createdOn": 0, "modifiedOn": 86400})));
    let f = browse("Ada/Plans copy")[0].clone();
    assert_eq!((&f["name"], &f["type"], &f["createdOn"], &f["modifiedOn"]), (&json!("Store"), &json!(4353), &json!(0), &json!(86400)), "{f}");
    ok(call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada/Plans copy", "name": "Barrel"})));
    let r = call(&s, &admin, "fs.file.attributes.set", json!({"volume": "Vol", "path": "Ada/Plans copy/Barrel", "name": "store"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");

    // Deleting a folder takes what is in it; the drawer itself is not deleted here.
    ok(call(&s, &admin, "fs.file.delete", json!({"volume": "Vol", "path": "Ada/Plans copy"})));
    assert!(browse("Ada").as_array().unwrap().iter().all(|f| f["name"] != "Plans copy"));
    assert_eq!(call(&s, &admin, "fs.file.delete", json!({"volume": "Vol", "path": "Ada"}))["error"]["code"], methods::REFUSED);

    // Explicit version on fs.file.put (for !1..!n imports) and duplicate refusal.
    let v5 = ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "VerTest.txt", "data": base64(b"v5"), "version": 5})));
    assert_eq!(v5["version"], 5, "{v5}");
    let v3 = ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "VerTest.txt", "data": base64(b"v3"), "version": 3})));
    assert_eq!(v3["version"], 3, "{v3}");
    assert_eq!(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "VerTest.txt", "data": base64(b"dup"), "version": 5}))["error"]["code"], methods::REFUSED);

    // Moving files and folders within a drawer and guarding against self-move.
    ok(call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Dest"})));
    let mv = ok(call(&s, &admin, "fs.file.move", json!({"volume": "Vol", "path": "Ada/VerTest.txt!5", "toPath": "Ada/Dest"})));
    assert_eq!((&mv["name"], &mv["version"]), (&json!("VerTest.txt"), &json!(5)), "{mv}");
    assert!(browse("Ada/Dest").as_array().unwrap().iter().any(|f| f["name"] == "VerTest.txt" && f["version"] == 5));
    assert!(browse("Ada").as_array().unwrap().iter().all(|f| !(f["name"] == "VerTest.txt" && f["version"] == 5)));
    assert_eq!(call(&s, &admin, "fs.file.move", json!({"volume": "Vol", "path": "Ada/Dest", "toPath": "Ada/Dest"}))["error"]["code"], methods::REFUSED);
    assert_eq!(call(&s, &reader, "fs.file.move", json!({"volume": "Vol", "path": "Ada/VerTest.txt!3", "toPath": "Ada/Dest"}))["error"]["code"], methods::FORBIDDEN);
    // Moving a version that already exists bumps to max + 1.
    ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada/Dest", "name": "VerTest.txt", "data": base64(b"other3"), "version": 3})));
    let mv2 = ok(call(&s, &admin, "fs.file.move", json!({"volume": "Vol", "path": "Ada/VerTest.txt!3", "toPath": "Ada/Dest"})));
    assert_eq!(mv2["version"], 6, "{mv2}");
    // A moved folder keeps its contents, its file ID and its dates, in
    // another drawer too, as Filing's Move does.
    let drawer = json!({"volume": "Vol", "name": "Bea", "owner": "Babbage"});
    assert!(call(&s, &admin, "fs.drawer.add", drawer).get("error").is_none());
    let find = |list: Value, name: &str| list.as_array().unwrap().iter().find(|f| f["name"] == name).cloned().unwrap_or_default();
    let id = |drawer: &str| {
        use crate::xns::filing::tree::{Node, Tree};
        let t = Tree::new(vec![crate::store::Share { server: String::new(), volume: drawer.into(), dir: s.fs.drawer_dir("Vol:Drongo:Xerox", drawer) }]);
        t.file_id(&Node::In { share: 0, rel: "Dest".into() })
    };
    let (before, its_id) = (find(browse("Ada"), "Dest"), id("Ada"));
    ok(call(&s, &admin, "fs.file.move", json!({"volume": "Vol", "path": "Ada/Dest", "toPath": "Bea"})));
    let after = find(browse("Bea"), "Dest");
    assert_eq!((id("Bea"), &after["modifiedOn"]), (its_id, &before["modifiedOn"]), "{after}");
    assert_eq!(browse("Bea/Dest").as_array().unwrap().len(), 3);
    assert!(browse("Ada").as_array().unwrap().iter().all(|f| f["name"] != "Dest"));
    ok(call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Bea/Dest", "name": "Inner"})));
    let r = call(&s, &admin, "fs.file.move", json!({"volume": "Vol", "path": "Bea/Dest", "toPath": "Bea/Dest/Inner"}));
    assert_eq!(r["error"]["message"], "A folder cannot be moved into itself.");

    // Viewers only read; what is not a PC File Access file is refused.
    assert_eq!(call(&s, &reader, "fs.file.delete", json!({"volume": "Vol", "path": "Ada/Plans"}))["error"]["code"], methods::FORBIDDEN);
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "format": "pcfa", "data": base64(b"not interop")}));
    assert_eq!(r["error"]["message"], "This is not a PC File Access file.", "{r}");
    let r = call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Plans"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "a folder only goes out as a PC File Access file: {r}");
}

#[test]
fn printers_fonts_boot_files_and_mail_are_managed_with_base64_payloads() {
    let s = server("payloads");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "print.printer.add", json!({"name": "Laser"}));
    assert!(r.get("error").is_none(), "{r}");
    let r = call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Junk", "data": methods::base64(b"not a font")}));
    assert_eq!(r["error"]["message"], "Please check if the file is a font file.", "{r}");
    let r = call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Junk", "data": "***"}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    assert_eq!(call(&s, &admin, "print.files", json!({"printer": "Laser", "folder": "FNT"}))["result"], json!([]));
    let r = call(&s, &admin, "print.document.pdf", json!({"id": 999}));
    assert_eq!(r["error"]["message"], "No document 999.");
    assert!(call(&s, &admin, "print.printer.delete", json!({"name": "Laser"})).get("error").is_none());
    assert!(s.spool.printer("Laser:Drongo:Xerox").unwrap().is_none());

    call(&s, &admin, "fs.volume.create", json!({"name": "Cyan"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Cyan", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Cyan", "name": "Top", "owner": "Drongo"}));
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Cyan", "path": "Top", "name": "AltoMesaDorado.eb", "data": methods::base64(b"boot")}));
    assert!(r.get("error").is_none(), "{r}");
    let r = call(&s, &admin, "boot.number.set", json!({"hardware": "Dorado", "type": "Boot", "number": 0o10010, "file": "[Cyan]<Top>AltoMesaDorado.eb"}));
    assert!(r.get("error").is_none(), "{r}");
    let files = call(&s, &admin, "boot.files", Value::Null);
    let entry = files["result"]["profile"].as_array().unwrap().iter().find(|e| e["name"] == "[Cyan]<Top>AltoMesaDorado.eb").unwrap();
    assert_eq!((&entry["here"], &entry["size"]), (&json!(true), &json!(4)), "{entry}");
    assert_eq!(call(&s, &admin, "boot.file.put", json!({"name": "Old.boot", "data": ""}))["error"]["code"], methods::NO_METHOD);

    s.mail.add_mailbox("Ada:Drongo:Xerox").unwrap();
    s.mail.post("Babbage:Drongo:Xerox", 0, &[], &[(1, b"hello".to_vec().into())], &["Ada:Drongo:Xerox".into()]).unwrap();
    let m = call(&s, &admin, "mail.messages", json!({"mailbox": "Ada"}));
    assert_eq!((&m["result"][0]["originator"], &m["result"][0]["bytes"]), (&json!("Babbage:Drongo:Xerox"), &json!(5)), "{m}");
}

#[test]
fn internet_accounts_are_an_administrators_and_one_that_does_not_answer_is_not_linked() {
    let s = server("internet");
    let admin = caller("Admin", Scope::Admin);
    s.mail.add_mailbox("Ada:Drongo:Xerox").unwrap();
    let account = |more: Value| {
        let mut p = json!({"mailbox": "Ada", "address": "ada@example.com", "password": "secret"});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        p
    };
    assert_eq!(call(&s, &admin, "mail.internet", Value::Null)["result"], json!({"allowed": false, "accounts": [], "waiting": 0}));
    let r = call(&s, &admin, "mail.internet.link", account(json!({"read": "127.0.0.1:1", "send": "127.0.0.1:1"})));
    assert_eq!(r["error"]["message"], "Internet mail is not turned on.", "{r}");
    let r = call(&s, &caller("Eve", Scope::Read), "mail.internet.allow", json!({"allowed": true}));
    assert!(r.get("error").is_some() && !s.mail.internet_allowed(), "{r}");
    assert!(call(&s, &admin, "mail.internet.allow", json!({"allowed": true})).get("error").is_none());
    let r = call(&s, &admin, "mail.internet.link", account(json!({})));
    assert_eq!(r["error"]["message"], "Give the servers of that provider.", "{r}");
    // Nothing listens at port 1 of this computer.
    let r = call(&s, &admin, "mail.internet.link", account(json!({"read": "127.0.0.1:1", "send": "127.0.0.1:1"})));
    assert!(r.get("error").is_some() && !r.to_string().contains("secret"), "{r}");
    assert_eq!(call(&s, &admin, "mail.internet", Value::Null)["result"], json!({"allowed": true, "accounts": [], "waiting": 0}));
    let r = call(&s, &admin, "mail.internet.unlink", json!({"mailbox": "Ada"}));
    assert_eq!(r["error"]["message"], "Ada:Drongo:Xerox has no linked account.", "{r}");
}

/// The Manager asks for these again and again while a page is open: the
/// log once had a line for each time ("Whether internet mail is allowed,
/// the linked accounts, and how many recipients wait").
#[test]
fn looking_at_a_page_of_the_manager_logs_nothing_and_a_change_logs_one_line() {
    let s = server("quiet");
    let admin = caller("Ada:Drongo:Xerox", Scope::Admin);
    let last = || answered(call(&s, &admin, "server.log", json!({"limit": 1}))).unwrap()[0]["id"].as_i64().unwrap();
    let from = last();
    for method in methods::METHODS.iter().filter(|m| matches!(m.told, methods::told::Told::Nothing) && !m.name.starts_with("executive.")) {
        call(&s, &admin, method.name, Value::Null);
    }
    assert_eq!(last(), from, "{}", call(&s, &admin, "server.log", json!({"after": from})));
    call(&s, &admin, "mail.internet.allow", json!({"allowed": true}));
    let lines = answered(call(&s, &admin, "server.log", json!({"after": from}))).unwrap();
    let lines: Vec<&str> = lines.as_array().unwrap().iter().map(|l| l["message"].as_str().unwrap()).collect();
    assert_eq!(lines, ["Ada:Drongo:Xerox turned internet mail on."]);
}

/// GlobalView shows a user's Inbasket only when MailTransport GetLocations
/// finds the mailboxes property (31) in the user's entry; a mailbox added
/// here must be recorded there as the Executive's Add Mailbox records it.
#[test]
fn a_mailbox_added_by_the_api_is_recorded_in_the_users_clearinghouse_entry() {
    use crate::chs::{property, Name};
    let s = server("mailbox-ch");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "mail.mailbox.add", json!({"name": "Nobody"}));
    assert_eq!(r["error"]["message"], "Nobody:Drongo:Xerox is not registered.", "{r}");
    assert!(!s.mail.has_mailbox("Nobody:Drongo:Xerox"));

    let ada = Name::new("Ada Lovelace", "Drongo", "Xerox");
    crate::xns::add_user(&s.chs, &ada, "pw", None, "").unwrap();
    let r = call(&s, &admin, "mail.mailbox.add", json!({"name": "ada lovelace"}));
    assert_eq!(r["result"], "Ada Lovelace:Drongo:Xerox", "{r}");
    assert!(s.mail.has_mailbox("Ada Lovelace:Drongo:Xerox"));
    let (_, item) = s.chs.retrieve_item(&ada, property::MAILBOXES).expect("the mailbox is in the user's entry");
    let mut w = crate::xns::courier::Writer::default();
    w.word(1);
    Name::parse(&s.name(), &Name::default()).write(&mut w);
    let tail: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
    assert_eq!(&item[2..], &tail[..], "time, then this server as the one mail service");
    let r = call(&s, &admin, "mail.mailbox.add", json!({"name": "Ada Lovelace"}));
    assert_eq!(r["error"]["message"], "Ada Lovelace:Drongo:Xerox already has a mailbox.", "{r}");

    let bob = Name::new("Bob", "Drongo", "Xerox");
    crate::xns::add_user(&s.chs, &bob, "pw", None, "").unwrap();
    s.mail.add_mailbox("Bob:Drongo:Xerox").unwrap();
    let r = call(&s, &admin, "mail.mailbox.add", json!({"name": "Bob"}));
    assert_eq!(r["result"], "Bob:Drongo:Xerox", "a mailbox with no entry gets one: {r}");
    assert!(s.chs.retrieve_item(&bob, property::MAILBOXES).is_ok());

    let r = call(&s, &admin, "mail.mailbox.delete", json!({"name": "Ada Lovelace"}));
    assert!(r.get("error").is_none(), "{r}");
    assert!(!s.mail.has_mailbox("Ada Lovelace:Drongo:Xerox"));
    assert!(s.chs.retrieve_item(&ada, property::MAILBOXES).is_err(), "the entry no longer names a mailbox");
}

#[test]
fn an_open_executive_takes_answers_to_a_commands_questions_in_later_calls() {
    let s = server("exec-open");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "executive.open", json!({}));
    let id = r["result"]["id"].as_u64().unwrap();
    assert_eq!(r["result"]["output"], json!("!"), "an enabled prompt");
    let r = call(&s, &admin, "executive.send", json!({"id": id, "keys": "start trace\r"}));
    let out = r["result"]["output"].as_str().unwrap();
    assert!(out.contains("Enter choice number:"), "the question waits for its answer: {out}");
    let r = call(&s, &admin, "executive.send", json!({"id": id, "keys": "2\r"}));
    let out = r["result"]["output"].as_str().unwrap();
    assert!(out.contains("2\n"), "the answer is echoed by the Executive: {out:?}");
    assert!(!out.contains(" ?"), "the answer is not taken as a command: {out}");
    assert!(out.ends_with('!'), "back at the prompt: {out}");
    assert_eq!(r["result"]["open"], json!(true));
    call(&s, &admin, "executive.close", json!({"id": id}));
    let r = call(&s, &admin, "executive.read", json!({"id": id}));
    assert!(r["error"]["message"].as_str().unwrap().contains("no such Executive"), "{r}");
}

#[test]
fn an_open_executive_hides_a_typed_password_and_belongs_to_who_opened_it() {
    let s = server("exec-hidden");
    let admin = caller("Admin", Scope::Admin);
    let other = caller("Other", Scope::Admin);
    let id = call(&s, &admin, "executive.open", json!({}))["result"]["id"].as_u64().unwrap();
    let r = call(&s, &other, "executive.send", json!({"id": id, "keys": "list services\r"}));
    assert!(r["error"].is_object(), "nobody else can type into it: {r}");
    call(&s, &admin, "executive.send", json!({"id": id, "keys": "logoff\r"}));
    let r = call(&s, &admin, "executive.send", json!({"id": id, "keys": "logon\rSomeone\rsecret\r"}));
    let mut out = r["result"]["output"].as_str().unwrap().to_string();
    // A busy machine may answer after the call returns: read the rest.
    for _ in 0..50 {
        if out.contains("Password:  ******") {
            break;
        }
        out.push_str(call(&s, &admin, "executive.read", json!({"id": id, "wait": 100}))["result"]["output"].as_str().unwrap_or(""));
    }
    assert!(out.contains("Password:  ******"), "stars for the password: {out}");
    assert!(!out.contains("secret"), "{out}");
}

#[test]
fn a_file_of_several_megabytes_goes_over_http_as_the_payload_limit_allows() {
    let s = server("http-big");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "BigVol"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "BigVol", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "BigVol", "name": "Boot", "owner": "Drongo"}));
    let addr = reached(&s).unwrap();
    let data = vec![0x5a_u8; 3 << 20];
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "fs.file.put", "params": {"volume": "BigVol", "path": "Boot", "name": "Big.boot", "data": methods::base64(&data)}}).to_string();
    let mut c = Client { cookie: Some(session(&s, "Big", Scope::Admin).unwrap()), ..Client::new(addr) };
    let (status, r) = c.post("/rpc", &body);
    assert_eq!((status, &r["result"]["name"]), (200, &json!("Big.boot")));
}

#[test]
fn boot_mappings_require_file_service_paths_and_report_presence() {
    let s = server("boot-import");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Cyan"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Cyan", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Cyan", "name": "Boot", "owner": "Drongo"}));
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Cyan", "path": "Boot", "name": "Dove.germ", "data": methods::base64(b"germ")}));
    assert!(r.get("error").is_none(), "{r}");

    let plain = call(&s, &admin, "boot.number.set", json!({"hardware": "Dove", "type": "Boot", "number": 0xAA00_0800_u64, "file": "Mine.boot"}));
    assert_eq!(plain["error"]["code"], methods::INVALID_PARAMS, "{plain}");

    let mine = call(&s, &admin, "boot.number.set", json!({"hardware": "Dove", "type": "Boot", "number": 0xAA00_0800_u64, "file": "[Cyan]<Boot>Mine.boot"}));
    assert_eq!(mine["result"], Value::Null, "{mine}");
    let germ = call(&s, &admin, "boot.number.set", json!({"hardware": "Dove", "type": "Germ", "number": 0xAA00_0818_u64, "file": "[Cyan]<Boot>Dove.germ"}));
    assert_eq!(germ["result"], Value::Null, "{germ}");

    let files = call(&s, &admin, "boot.files", Value::Null);
    let profile = files["result"]["profile"].as_array().unwrap();
    let find = |n: &str| profile.iter().find(|e| e["name"] == n).cloned().unwrap_or(Value::Null);
    assert_eq!(find("[Cyan]<Boot>Mine.boot")["number"], 0xAA00_0800_u64, "{files}");
    assert_eq!(find("[Cyan]<Boot>Mine.boot")["here"], false);
    assert_eq!(find("[Cyan]<Boot>Dove.germ")["type"], "Germ");
    assert_eq!(find("[Cyan]<Boot>Dove.germ")["here"], true);
    assert_eq!(find("[Cyan]<Boot>Dove.germ")["size"], 4);

    // Several at once go in together or not at all.
    let two = |number: u64, file: &str| json!({"mappings": [{"hardware": "Alto", "type": "Boot", "number": 8, "file": "[Cyan]<Boot>A.boot"}, {"hardware": "Alto", "type": "Boot", "number": number, "file": file}]});
    assert!(call(&s, &admin, "boot.numbers.add", two(8, "[Cyan]<Boot>B.boot"))["error"].is_object());
    assert!(call(&s, &admin, "boot.numbers.add", two(9, "B.boot"))["error"].is_object());
    assert!(!call(&s, &admin, "boot.files", Value::Null).to_string().contains("A.boot"));
    assert_eq!(call(&s, &admin, "boot.numbers.add", two(9, "[Cyan]<Boot>B.boot"))["result"], Value::Null);
    let both = call(&s, &admin, "boot.files", Value::Null).to_string();
    assert!(both.contains("A.boot") && both.contains("B.boot"), "{both}");

    let bad = call(&s, &admin, "boot.number.set", json!({"hardware": "Toaster", "type": "Boot", "number": 1, "file": "[Cyan]<Boot>X.boot"}));
    assert!(bad["error"]["message"].as_str().unwrap().contains("hardware"), "{bad}");
    // Its number changed, an entry moves; a refused change leaves it.
    let mine = json!({"hardware": "Dove", "type": "Boot", "number": 0xAA00_0801_u64, "file": "[Cyan]<Boot>Mine--1.boot", "replaces": {"number": 0xAA00_0800_u64, "xns": true}});
    assert!(call(&s, &admin, "boot.number.set", mine)["error"].is_object());
    let mine = json!({"hardware": "Dove", "type": "Boot", "number": 0xAA00_0801_u64, "file": "[Cyan]<Boot>Mine.boot", "replaces": {"number": 0xAA00_0800_u64, "xns": true}});
    assert_eq!(call(&s, &admin, "boot.number.set", mine)["result"], Value::Null);
    let files = call(&s, &admin, "boot.files", Value::Null);
    let numbers: Vec<_> = files["result"]["profile"].as_array().unwrap().iter().filter(|e| e["name"] == "[Cyan]<Boot>Mine.boot").map(|e| e["number"].clone()).collect();
    assert_eq!(numbers, [json!(0xAA00_0801_u64)], "{files}");
    let r = call(&s, &admin, "boot.number.delete", json!({"number": 0xAA00_0801_u64}));
    assert_eq!(r["result"], Value::Null, "{r}");
    let files = call(&s, &admin, "boot.files", Value::Null);
    let names: Vec<&str> = files["result"]["profile"].as_array().unwrap().iter().filter_map(|e| e["name"].as_str()).collect();
    assert!(!names.contains(&"[Cyan]<Boot>Mine.boot") && names.contains(&"[Cyan]<Boot>Dove.germ"), "{files}");
    let again = call(&s, &admin, "boot.number.delete", json!({"number": 0xAA00_0800_u64}));
    assert!(again["error"].is_object(), "{again}");
}

#[test]
fn a_boot_preset_shows_which_files_are_missing_and_maps_them_all_to_the_volume_chosen() {
    let s = server("boot-preset");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Cyan"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Cyan", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Cyan", "name": "Murray", "owner": "Drongo"}));
    call(&s, &admin, "fs.file.put", json!({"volume": "Cyan", "path": "Murray", "name": "NetExec.boot", "data": methods::base64(b"net")}));
    call(&s, &admin, "boot.number.set", json!({"hardware": "Alto", "type": "Boot", "number": 8, "file": "[Cyan]<Murray>Old.boot"}));
    let presets = call(&s, &admin, "boot.presets", Value::Null);
    let mesa = presets["result"].as_array().unwrap().iter().find(|p| p["id"] == "alto-mesa").unwrap();
    assert_eq!((mesa["machine"].as_str(), mesa["needsVolume"].as_bool()), (Some("Alto"), Some(false)));

    let files = call(&s, &admin, "boot.preset.files", json!({"id": "alto-mesa", "place": "[Cyan]"}));
    let f = files["result"].as_array().unwrap();
    assert_eq!((f[0]["name"].as_str(), f[0]["here"].as_bool(), f[0]["now"].as_str()), (Some("[Cyan]<Murray>NetExec.boot"), Some(true), Some("[Cyan]<Murray>Old.boot")), "{files}");
    assert_eq!((f[1]["here"].as_bool(), f[1]["now"].as_str(), f[1]["from"]["place"].as_str()), (Some(false), None, Some("PARC archive, [IO]<Murray>")), "{files}");
    let own = call(&s, &admin, "boot.preset.files", json!({"id": "alto-mesa"}));
    assert_eq!(own["result"][0]["name"], "[IO]<Murray>NetExec.boot");
    let none = call(&s, &admin, "boot.preset.add", json!({"id": "8010-netexec"}));
    assert_eq!(none["error"]["code"], methods::INVALID_PARAMS, "{none}");

    let r = call(&s, &admin, "boot.preset.add", json!({"id": "alto-mesa", "place": "[Cyan]"}));
    assert_eq!(r["result"]["mappings"], 2, "{r}");
    let names: Vec<String> = call(&s, &admin, "boot.files", Value::Null)["result"]["profile"].as_array().unwrap().iter().filter_map(|e| Some(e["name"].as_str()?.to_string())).collect();
    assert_eq!(names, ["[Cyan]<Murray>NetExec.boot", "[Cyan]<Murray>MesaNetExec.boot"]);
}

/// A MANIFEST.tsv in a drawer once took the drawer away from the File
/// Service: nothing in it was listed and nothing more could be stored.
#[test]
fn a_manifest_stored_in_a_drawer_leaves_its_files_listed_and_takes_more() {
    let s = server("drawer-manifest");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| {
        assert!(r["error"].is_null(), "{r}");
        r["result"].clone()
    };
    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"})));
    for name in ["Before", "MANIFEST.tsv", "After"] {
        ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": name, "data": methods::base64(b"x")})));
    }
    let listed = ok(call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"})));
    for name in ["Before", "MANIFEST.tsv", "After"] {
        assert!(listed.to_string().contains(&format!("\"{name}\"")), "{name}: {listed}");
    }
}

/// Rule: a place names a folder at any depth. Files are taken from it by
/// name, from a folder below it when only that has them, and the Boot
/// Service sends them from there.
#[test]
fn boot_files_are_taken_from_the_folder_typed_and_a_wrong_folder_is_said_to_be_wrong() {
    let s = server("boot-folder");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Cyan"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Cyan", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Cyan", "name": "Boot Files", "owner": "Drongo"}));
    for (path, name) in [("Boot Files", "New"), ("Boot Files/New", "Alto"), ("Boot Files/New/Alto", "Old")] {
        let r = call(&s, &admin, "fs.folder.add", json!({"volume": "Cyan", "path": path, "name": name}));
        assert!(r["error"].is_null(), "{r}");
    }
    let put = |path: &str, name: &str| call(&s, &admin, "fs.file.put", json!({"volume": "Cyan", "path": path, "name": name, "data": methods::base64(name.as_bytes())}));
    put("Boot Files/New/Alto", "NetExec.boot");
    put("Boot Files/New/Alto/Old", "NetExec.boot");
    put("Boot Files/New/Alto/Old", "MesaNetExec.boot");

    let ask = |place: &str| call(&s, &admin, "boot.preset.files", json!({"id": "alto-mesa", "place": place}));
    let names = |r: &Value| -> Vec<(String, bool)> { r["result"].as_array().unwrap_or_else(|| panic!("{r}")).iter().map(|f| (f["name"].as_str().unwrap().to_string(), f["here"] == true)).collect() };
    let alto = "[Cyan]<Boot Files>New>Alto>";
    let found = [(format!("{alto}NetExec.boot"), true), (format!("{alto}Old>MesaNetExec.boot"), true)];
    assert_eq!(names(&ask("[Cyan]<Boot Files>New>Alto>")), found);
    assert_eq!(names(&ask("[cyan]<boot files>new>alto")).iter().map(|f| f.1).collect::<Vec<_>>(), [true, true], "in any case, the last > left out");
    put("Boot Files", "NetExec.boot");
    assert_eq!(names(&ask("[Cyan]<Boot Files>"))[0].0, "[Cyan]<Boot Files>NetExec.boot", "the folder's own file comes first");

    for (place, why) in [("[Cyan]<Boot Files>Nowhere>", "No folder Nowhere."), ("[Cyan]<Nowhere>", "No file drawer Nowhere."), ("[Nowhere]<Boot Files>", "No volume Nowhere."), ("[Cyan]Boot Files", "Type a folder as [Volume]<Drawer>Folder>."), ("[Cyan]<Boot Files>..>", "Type a folder as [Volume]<Drawer>Folder>.")] {
        assert_eq!(ask(place)["error"]["message"], why, "{place}");
    }

    let added = call(&s, &admin, "boot.preset.add", json!({"id": "alto-mesa", "place": alto}));
    assert_eq!(added["result"]["mappings"], 2, "{added}");
    let text = "Key: DLion Germ 25200000030 mesanetexec.boot\n";
    let added = call(&s, &admin, "boot.profile.add", json!({"text": text, "place": "[Cyan]<Boot Files>New>"}));
    assert_eq!(added["result"]["mappings"], 1, "{added}");
    let r = call(&s, &admin, "boot.number.set", json!({"hardware": "Alto", "type": "Boot", "number": 9, "file": format!("{alto}Old>NetExec.boot")}));
    assert!(r["error"].is_null(), "{r}");
    let store = crate::store::FileStore::new(s.fs.shares());
    let files = s.boot.files();
    assert_eq!(files.len(), 4);
    for f in &files {
        assert!(crate::BootFile::resolve(&f.file, &store).is_some_and(|p| p.is_file()), "the Boot Service can read {}", f.file);
    }
}

/// Rule: a Services boot server's profile names plain files. On a volume
/// each is the file of that name in whichever drawer has it.
#[test]
fn a_boot_profile_of_plain_names_is_mapped_to_the_files_on_the_volume_chosen() {
    let s = server("boot-profile");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Cyan"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Cyan", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Cyan", "name": "Startup Files", "owner": "Drongo"}));
    call(&s, &admin, "fs.file.put", json!({"volume": "Cyan", "path": "Startup Files", "name": "DLion.germ", "data": methods::base64(b"germ")}));
    let text = "[Boot Service]\r-- the germ\rKey: DLion Germ 25200000030 dlion.germ\rKey: DLion Boot 25200000040 Missing.boot\rKey: Dove Boot 25200004040 [Old]<Dove>Net.boot\rKey: Star Boot 1 x\r";

    let offered = call(&s, &admin, "boot.profile.files", json!({"text": text, "place": "Cyan"}))["result"].clone();
    let files: Vec<(&str, bool)> = offered["files"].as_array().unwrap().iter().filter_map(|f| Some((f["name"].as_str()?, f["here"].as_bool()?))).collect();
    assert_eq!(files, [("[Cyan]<Startup Files>DLion.germ", true), ("Missing.boot", false), ("[Cyan]<Dove>Net.boot", false)], "{offered}");
    assert_eq!(offered["problems"].as_array().map(Vec::len), Some(1), "the line with no such machine: {offered}");

    let added = call(&s, &admin, "boot.profile.add", json!({"text": text, "place": "Cyan"}));
    assert_eq!(added["result"]["mappings"], 2, "{added}");
    let names: Vec<String> = call(&s, &admin, "boot.files", Value::Null)["result"]["profile"].as_array().unwrap().iter().filter_map(|e| Some(e["name"].as_str()?.to_string())).collect();
    assert_eq!(names, ["[Cyan]<Startup Files>DLion.germ", "[Cyan]<Dove>Net.boot"], "a mapping is always a path");
    let none = call(&s, &admin, "boot.profile.add", json!({"text": "Key: DLion Boot 1 Missing.boot"}));
    assert!(none["error"]["message"].as_str().is_some_and(|m| m.contains("on the File Service")), "{none}");
}

#[test]
fn fonts_install_wrapped_in_nsinterop_or_raw_under_the_name_their_file_gives() {
    let s = server("fonts");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "print.printer.add", json!({"name": "Laser"}));
    // A printer font as GlobalView's InterpressPrinterFonts carry it: NS
    // type 4298, wrapped, named inside the wrapper.
    let mut raster = vec![0x10, 0x0c, 0x00, 0x01, 5];
    raster.extend_from_slice(b"ELITE");
    let wrapped = crate::pcfa::write(&crate::pcfa::Item { name: b"Xerox.XC1-1-1.Elite.Printwheel".to_vec(), file_type: 4298, data: raster.clone(), ..Default::default() }, 3_000_000_000);
    let r = call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Xerox.XC1:e1:e1.Elite.Printwheel", "data": methods::base64(&wrapped)}));
    assert_eq!(r["result"]["name"], "Xerox.XC1-1-1.Elite.Printwheel", "{r}");
    // A raw Interpress master: its PC file name gives its name.
    let master = b"Interpress/Xerox/3.0 BEGIN {} END";
    let r = call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Xerox.XC1:e3:e3.Modern.ip", "data": methods::base64(master)}));
    assert_eq!(r["result"]["name"], "Xerox.XC1-3-3.Modern", "{r}");
    // A wrapped file of another type is not a font.
    let doc = crate::pcfa::write(&crate::pcfa::Item { name: b"Memo".to_vec(), file_type: 2, data: raster, ..Default::default() }, 3_000_000_000);
    let r = call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Memo", "data": methods::base64(&doc)}));
    assert_eq!(r["error"]["message"], "Please check if the file is a font file.", "{r}");
    let fonts = call(&s, &admin, "print.files", json!({"printer": "Laser", "folder": "FNT"}));
    let names: Vec<&str> = fonts["result"].as_array().unwrap().iter().filter_map(|f| f["name"].as_str()).collect();
    assert_eq!(names, ["Xerox.XC1-1-1.Elite.Printwheel", "Xerox.XC1-3-3.Modern"], "{fonts}");
    // A font put in with its characters encrypted says so, and no longer
    // once a plain one takes its place.
    let encrypted = || {
        let fonts = call(&s, &admin, "print.files", json!({"printer": "Laser", "folder": "FNT"}));
        fonts["result"].as_array().unwrap().iter().filter(|f| f["encrypted"] == true).filter_map(|f| f["name"].as_str().map(str::to_string)).collect::<Vec<_>>()
    };
    assert!(encrypted().is_empty());
    let add = |data: &[u8]| call(&s, &admin, "print.file.add", json!({"printer": "Laser", "folder": "FNT", "name": "Xerox.XC1:e3:e3.Modern.ip", "data": methods::base64(data)}));
    add(b"Interpress/Xerox/3.0 \xce\x0bXerox/LCE\x01\x02");
    assert_eq!(encrypted(), ["Xerox.XC1-3-3.Modern"]);
    add(master);
    assert!(encrypted().is_empty());
}

/// Rule: server.stop is the Executive's Stop Server: admin only, refused
/// where what runs the server stops it, else the server is asked to stop.
#[test]
fn server_stop_stops_the_server_as_stop_server_does() {
    let s = server("stop");
    let operate = caller("Operator", Scope::Operate);
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &operate, "server.stop", Value::Null);
    assert_eq!(r["error"]["code"], methods::FORBIDDEN, "{r}");
    let r = call(&s, &admin, "server.stop", Value::Null);
    assert!(r["error"]["message"].as_str().unwrap_or("").contains("stopped from the program that runs it"), "{r}");
    assert!(!s.stop_requested());
    s.allow_stop();
    let r = call(&s, &admin, "server.stop", Value::Null);
    assert_eq!(r["result"], Value::Null, "{r}");
    assert!(s.stop_requested());
}

/// Rule: a printer's banner page (Set Banner) is read and set through the
/// API as copy, set or none.
#[test]
fn a_printers_banner_page_is_read_and_set_through_the_api() {
    let s = server("banner");
    let admin = caller("Admin", Scope::Admin);
    s.spool.add_printer("Laser:Drongo:Xerox").unwrap();
    let banner = |s: &Arc<Server>| call(s, &admin, "print.printers", Value::Null)["result"].as_array().unwrap().iter().find(|p| p["name"] == "Laser:Drongo:Xerox").unwrap()["banner"].clone();
    assert_eq!(banner(&s), "set", "a new printer bans every set of copies");
    let r = call(&s, &admin, "print.printer.set", json!({"name": "Laser:Drongo:Xerox", "banner": "none"}));
    assert_eq!(r["result"], Value::Null, "{r}");
    assert_eq!(banner(&s), "none");
    let r = call(&s, &admin, "print.printer.set", json!({"name": "Laser:Drongo:Xerox", "banner": "sometimes"}));
    assert!(r["error"].is_object(), "{r}");
}

#[test]
fn monitored_servers_and_their_users_are_managed_through_the_api_as_at_the_executive() {
    let s = server("sms");
    for object in ["Ann Admin", "John Smith"] {
        s.chs.create_object(&crate::chs::Name::new(object, "Drongo", "Xerox")).unwrap();
    }
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    assert_eq!(ok(call(&s, &read, "sms.servers", Value::Null)), json!([]));
    let r = call(&s, &read, "sms.server.add", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["code"], methods::FORBIDDEN, "{r}");
    let r = call(&s, &admin, "sms.server.add", json!({"name": "Drongo", "rate": 14}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    // Monitoring itself, the server registers with its own ESR.
    let added = ok(call(&s, &admin, "sms.server.add", json!({"name": "Drongo", "rate": 20})));
    assert_eq!(added, json!({"name": "Drongo:Drongo:Xerox", "warning": null}));
    let r = call(&s, &admin, "sms.server.add", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["message"], "\"Drongo:Drongo:Xerox\" is already being monitored by this Server Monitor.", "{r}");
    let esr = ok(call(&s, &read, "esr.recipients", Value::Null));
    assert_eq!(esr[0]["entity"], 2, "{esr}");
    assert_eq!(esr[0]["recipients"][0]["server"], "Drongo:Drongo:Xerox", "{esr}");
    ok(call(&s, &admin, "sms.server.rate", json!({"name": "Drongo", "rate": 30})));
    ok(call(&s, &admin, "sms.notification.add", json!({"server": "Drongo", "user": "Ann Admin", "workstation": "Drongo"})));
    let r = call(&s, &admin, "sms.notification.add", json!({"server": "Drongo", "user": "Nobody"}));
    assert_eq!(r["error"]["message"], "Cannot find \"Nobody\" in the Clearinghouse.", "{r}");
    let r = call(&s, &admin, "sms.notification.add", json!({"server": "Drongo", "user": "John Smith", "workstation": "Daybreak"}));
    assert_eq!(r["error"]["message"], "Cannot find \"Daybreak\" in the Clearinghouse.", "{r}");
    let list = ok(call(&s, &read, "sms.servers", Value::Null));
    let w = &list[0];
    assert_eq!((w["name"].as_str(), w["rate"].as_u64(), w["health"].as_str()), (Some("Drongo:Drongo:Xerox"), Some(30), Some("unknown")), "{list}");
    assert_eq!(w["notifications"], json!([{"user": "Ann Admin:Drongo:Xerox", "workstation": "Drongo:Drongo:Xerox"}]));
    let r = call(&s, &admin, "sms.notification.remove", json!({"server": "Drongo", "user": "Bob"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    ok(call(&s, &admin, "sms.notification.remove", json!({"server": "Drongo", "user": "Ann Admin"})));
    assert!(s.sms.notifications("Drongo:Drongo:Xerox").unwrap().is_empty());
    // Verify is offered only while the Server Monitor is started.
    ok(call(&s, &admin, "services.stop", json!({"service": "SMS"})));
    let r = call(&s, &admin, "sms.server.verify", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["message"], "Server Monitor Service is not started.", "{r}");
    let r = call(&s, &admin, "sms.server.remove", json!({"name": "Lark"}));
    assert_eq!(r["error"]["message"], "\"Lark\" is not being monitored by this Server Monitor.", "{r}");
    assert_eq!(ok(call(&s, &admin, "sms.server.remove", json!({"name": "Drongo"}))), json!({"warning": null}));
    assert!(s.sms.servers().unwrap().is_empty());
    assert!(s.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn the_interactive_terminal_services_resources_and_name_are_set_through_the_api() {
    let s = server("its");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let st = ok(call(&s, &admin, "its.status", Value::Null));
    assert_eq!((st["name"].as_str(), st["maxUsers"].as_u64(), st["pagesPerUser"].as_u64(), st["renamed"].as_bool()), (Some("Drongo:Drongo:Xerox"), Some(8), Some(200), Some(false)), "{st}");
    assert_eq!(st["sessions"], json!([]));
    let r = call(&s, &admin, "its.resources.set", json!({"users": 9, "pages": 100}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    let r = call(&s, &admin, "its.resources.set", json!({"users": 3, "pages": 3334}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    ok(call(&s, &admin, "its.resources.set", json!({"users": 3, "pages": 500})));
    assert_eq!(s.its.resources(), (3, 500));
    assert_eq!(s.state(crate::catalog::Service::InteractiveTerminal), Some(crate::server::Run::Started));
    let r = ok(call(&s, &admin, "its.rename", json!({"name": "Terminals", "description": "Dial-up terminals"})));
    assert_eq!(r, json!({"name": "Terminals:Drongo:Xerox", "created": true}));
    let st = ok(call(&s, &admin, "its.status", Value::Null));
    assert_eq!((st["name"].as_str(), st["description"].as_str(), st["renamed"].as_bool()), (Some("Terminals:Drongo:Xerox"), Some("Dial-up terminals"), Some(true)), "{st}");
    assert!(s.chs.distinguished(&crate::chs::Name::new("Terminals", "Drongo", "Xerox")).is_some());
    ok(call(&s, &admin, "services.stop", json!({"service": "ITS"})));
    let r = call(&s, &admin, "its.rename", json!({"name": "Other"}));
    assert_eq!(r["error"]["message"], "Interactive Terminal Service is not started.", "{r}");
}

#[test]
fn librarian_databases_are_made_set_registered_and_destroyed_through_the_api() {
    let s = server("librarian");
    let admin = caller("Admin", Scope::Admin);
    let operate = caller("Operator", Scope::Operate);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let r = call(&s, &admin, "librarian.database.create", json!({"name": "Mesa:Sources"}));
    assert_eq!(r["error"]["message"], "Illegal database name.  Special characters not allowed.", "{r}");
    ok(call(&s, &admin, "librarian.database.create", json!({"name": "Sources"})));
    let r = call(&s, &admin, "librarian.database.create", json!({"name": "sources"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    let d = ok(call(&s, &admin, "librarian.database.set", json!({"name": "Sources", "readers": "Engineers", "writers": "*", "authentication": "strong", "backupPath": "(Drongo)Backups", "versions": 5})));
    assert_eq!((d["readers"].as_str(), d["writers"].as_str(), d["authentication"].as_str(), d["backupPath"].as_str(), d["versions"].as_u64()), (Some("Engineers:Drongo:Xerox"), Some("*"), Some("strong"), Some("(Drongo)Backups/"), Some(5)), "{d}");
    let r = call(&s, &admin, "librarian.database.set", json!({"name": "Sources", "versions": 101}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    assert_eq!(ok(call(&s, &admin, "librarian.database.register", json!({"name": "Sources"}))), "Sources:Drongo:Xerox");
    let all = ok(call(&s, &operate, "librarian.databases", Value::Null));
    assert_eq!(all[0]["registered"], true, "{all}");
    ok(call(&s, &admin, "librarian.database.unregister", json!({"name": "Sources"})));
    assert!(s.chs.distinguished(&crate::chs::Name::new("Sources", "Drongo", "Xerox")).is_none());

    s.librarian.create_libject("Sources", "Alpha.mesa", b"", "Ann Admin:Drongo:Xerox").unwrap();
    s.librarian.set_properties("Sources", "Alpha.mesa", b"", None).unwrap();
    s.librarian.create_libject("Sources", "Beta.mesa", b"", "Ann Admin:Drongo:Xerox").unwrap();
    let alpha = json!({"name": "Alpha.mesa", "checkedOutBy": null, "changed": null});
    let beta = json!({"name": "Beta.mesa", "checkedOutBy": "Ann Admin:Drongo:Xerox", "changed": null});
    let list = |params: Value| ok(call(&s, &operate, "librarian.libjects", params));
    assert_eq!(list(json!({"database": "Sources", "limit": 1})), json!({"libjects": [&alpha], "total": 2}));
    assert_eq!(list(json!({"database": "Sources", "offset": 1})), json!({"libjects": [&beta], "total": 2}));
    assert_eq!(list(json!({"database": "Sources", "match": "ALPHA"})), json!({"libjects": [&alpha], "total": 1}));
    assert_eq!(list(json!({"database": "Sources", "match": "ann admin"})), json!({"libjects": [&beta], "total": 1}));
    assert_eq!(list(json!({"database": "Sources", "checkedOut": true})), json!({"libjects": [&beta], "total": 1}));
    assert_eq!(ok(call(&s, &operate, "librarian.databases", Value::Null))[0]["checkedOut"], 1);
    let r = call(&s, &operate, "librarian.libject.checkin", json!({"database": "Sources", "name": "Alpha.mesa"}));
    assert_eq!(r["error"]["message"], "Not checked out.", "{r}");
    ok(call(&s, &operate, "librarian.libject.checkin", json!({"database": "Sources", "name": "beta.mesa"})));
    assert_eq!(s.librarian.libject("Sources", "Beta.mesa").unwrap().unwrap().checked_out_by, None);
    let r = call(&s, &operate, "librarian.database.destroy", json!({"name": "Sources"}));
    assert_eq!(r["error"]["code"], methods::FORBIDDEN, "{r}");

    // Destroy Database is offered only while the Librarian is stopped.
    assert_eq!(s.state(crate::catalog::Service::Librarian), Some(crate::server::Run::Started));
    let r = call(&s, &admin, "librarian.database.destroy", json!({"name": "Sources"}));
    assert_eq!(r["error"]["message"], "Stop the Librarian Service first.", "{r}");
    ok(call(&s, &admin, "services.stop", json!({"service": "LS"})));
    ok(call(&s, &admin, "librarian.database.destroy", json!({"name": "Sources"})));
    assert_eq!(ok(call(&s, &admin, "librarian.databases", Value::Null)), json!([]));
    let r = call(&s, &operate, "librarian.libjects", json!({"database": "Sources"}));
    assert_eq!(r["error"]["message"], "No such database.", "{r}");
}

/// A call that was not refused.
fn done(r: Value) {
    assert!(r.get("error").is_none(), "{r}");
}

#[test]
fn the_remote_batch_services_port_partners_interpretation_and_statistics_are_managed_while_it_is_started() {
    use crate::catalog::Service;
    let s = server("rbs");
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let operate = caller("Operator", Scope::Operate);
    let port = json!({"port": {"name": "Line A", "duplex": "half", "speed": "4800 bps", "autostart": true, "address": "127.0.0.1:3780"}});
    s.stop_service(Service::RemoteBatch).unwrap();
    let r = call(&s, &admin, "rbs.port.put", port.clone());
    assert_eq!(r["error"]["message"], "Remote Batch Service is not started.", "{r}");
    s.start_service(Service::RemoteBatch).unwrap();

    // The 850/860 Gateway holds the local port: an autostarted port is refused, as Add Port refuses it.
    s.gws.set_config(Some(&crate::gws::Config { clerk: "Clerk:Drongo:Xerox".into(), address: "127.0.0.1:8600".into(), ..Default::default() })).unwrap();
    let r = call(&s, &admin, "rbs.port.put", port.clone());
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    s.gws.set_config(None).unwrap();
    let r = call(&s, &admin, "rbs.port.put", port);
    assert_eq!(r["result"]["speed"], "4800 bps", "{r}");
    let r = call(&s, &admin, "rbs.port.put", json!({"port": {"address": "nowhere"}}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    let st = call(&s, &read, "rbs.status", json!({}));
    assert_eq!((st["result"]["port"]["name"].as_str(), st["result"]["port"]["duplex"].as_str()), (Some("Line A"), Some("half")), "{st}");

    // Partners, the SIGNON statement shown to administrators only.
    let p = crate::rbs::Partner { name: "MVS".into(), file_service: "FS:Drongo:Xerox".into(), submission: "Jobs".into(), output: "Output".into(), signon: Some(("/*SIGNON REMOTE1".into(), "/*SIGNOFF".into())), ..Default::default() };
    s.rbs.put_partner(None, &p).unwrap();
    let a = call(&s, &admin, "rbs.partners", json!({}));
    assert_eq!(a["result"][0]["signon"], "/*SIGNON REMOTE1", "{a}");
    let r = call(&s, &read, "rbs.partners", json!({}));
    assert_eq!((r["result"][0]["signon"].as_bool(), r["result"][0]["signoff"].as_str()), (Some(true), Some("/*SIGNOFF")), "{r}");
    assert_eq!(r["result"][0]["device"], "3780");

    let r = call(&s, &admin, "rbs.interpretation.set", json!({"interpretation": {"default": "wp", "dcn": {"print": "dp", "punch": "xns"}, "etx": true}}));
    assert_eq!(r["result"]["default"], "wp", "{r}");
    assert_eq!(s.rbs.interpretation().map(|i| (i.default, i.dcn, i.etx)), Some((crate::rbs::Interp::Wp, Some((crate::rbs::Interp::Dp, crate::rbs::Interp::Xns)), true)));
    let r = call(&s, &admin, "rbs.interpretation.set", json!({"interpretation": {"default": "pdf"}}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");

    s.rbs.stats().counts.jobs_sent = 3;
    let r = call(&s, &read, "rbs.statistics", json!({}));
    assert_eq!(r["result"]["counts"]["jobsSent"], 3, "{r}");
    assert!(r["result"]["text"].as_str().unwrap().starts_with("REMOTE BATCH SERVICE STATISTICS\n"), "{r}");
    assert_eq!(call(&s, &read, "rbs.statistics.reset", json!({}))["error"]["code"], methods::FORBIDDEN);
    done(call(&s, &operate, "rbs.statistics.reset", json!({})));
    let r = call(&s, &read, "rbs.statistics", json!({"sinceReset": true}));
    assert_eq!(r["result"]["counts"]["jobsSent"], 0, "the reset counts from now: {r}");

    let r = call(&s, &admin, "rbs.partner.delete", json!({"name": "Nobody"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    done(call(&s, &admin, "rbs.partner.delete", json!({"name": "mvs"})));
    assert!(s.rbs.partners().is_empty());
    done(call(&s, &admin, "rbs.port.delete", json!({})));
    assert!(s.rbs.port().is_none());
    assert_eq!(call(&s, &admin, "rbs.port.delete", json!({}))["error"]["code"], methods::REFUSED, "no port to delete");
}

#[test]
fn the_gateways_configuration_is_added_changed_and_deleted_and_its_line_and_statistics_read() {
    use crate::catalog::Service;
    let s = server("gws");
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let put = json!({"clerk": "Mail Clerk", "speed": "1200 bps", "address": "127.0.0.1:8600"});
    s.stop_service(Service::Gateway).unwrap();
    assert_eq!(call(&s, &admin, "gws.config.put", put.clone())["error"]["message"], "850/860 Gateway Service is not started.");
    s.start_service(Service::Gateway).unwrap();

    // A Remote Batch port holds the line: Add Configuration is refused.
    s.rbs.set_port(Some(&crate::rbs::Port { name: "Line A".into(), address: "127.0.0.1:3780".into(), ..Default::default() })).unwrap();
    let r = call(&s, &admin, "gws.config.put", put.clone());
    assert_eq!(r["error"]["message"], "There is already an active entry assigned to this RS-232C port.", "{r}");
    s.rbs.set_port(None).unwrap();
    let r = call(&s, &admin, "gws.config.put", put);
    assert_eq!((r["result"]["clerk"].as_str(), r["result"]["speed"].as_str()), (Some("Mail Clerk:Drongo:Xerox"), Some("1200 bps")), "{r}");
    // Change Configuration: what is not given stays.
    let r = call(&s, &admin, "gws.config.put", json!({"duplex": "half"}));
    assert_eq!((r["result"]["duplex"].as_str(), r["result"]["address"].as_str()), (Some("half"), Some("127.0.0.1:8600")), "{r}");
    assert_eq!(call(&s, &admin, "gws.config.put", json!({"speed": "110 bps"}))["error"]["code"], methods::INVALID_PARAMS);

    s.gws.stats().invalid_polls = 2;
    let st = call(&s, &read, "gws.status", json!({}));
    assert_eq!(st["result"]["line"], "idle", "{st}");
    let stats = st["result"]["statistics"].as_array().unwrap();
    assert_eq!(stats.len(), 32);
    assert!(stats.iter().any(|x| x["name"] == "invalidPolls" && x["value"] == 2), "{st}");
    assert_eq!(call(&s, &read, "gws.config.delete", json!({}))["error"]["code"], methods::FORBIDDEN);
    done(call(&s, &admin, "gws.config.delete", json!({})));
    assert!(s.gws.config().is_none());
}

#[test]
fn net_shares_are_added_changed_and_removed_and_their_passwords_never_told() {
    use crate::catalog::Service;
    let s = server("pcfs");
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let volume = s.fs.online()[0].clone();
    s.fs.add_drawer(&volume, "Accounts", "", 0).unwrap();
    s.stop_service(Service::PcFile).unwrap();
    s.start_service(Service::PcFile).unwrap();
    assert_eq!(call(&s, &read, "pcfs.status", json!({}))["result"]["running"], false, "it has no name yet");
    assert_eq!(call(&s, &admin, "pcfs.set", json!({"name": "PCS"}))["error"]["message"], "Remote session limit not found or invalid.");
    assert_eq!(call(&s, &admin, "pcfs.set", json!({"sessionLimit": 21}))["error"]["code"], methods::INVALID_PARAMS);
    let r = call(&s, &admin, "pcfs.set", json!({"sessionLimit": 20}));
    assert_eq!((r["result"]["name"].as_str(), r["result"]["running"].as_bool()), (Some("PCS"), Some(true)), "{r}");

    let share = json!({"volume": volume, "pathname": "Accounts", "password": "secret", "rights": "readWrite"});
    assert_eq!(call(&s, &read, "pcfs.share.add", share.clone())["error"]["code"], methods::FORBIDDEN);
    assert_eq!(call(&s, &admin, "pcfs.share.add", share.clone())["result"]["name"], "ACCOUNTS");
    assert_eq!(call(&s, &admin, "pcfs.share.add", share)["error"]["message"], "The network name is already in use.");
    assert_eq!(call(&s, &admin, "pcfs.share.add", json!({"volume": volume, "pathname": "None"}))["error"]["message"], "The directory does not exist.");
    let st = call(&s, &read, "pcfs.status", json!({}));
    assert_eq!((st["result"]["shares"][0]["rights"].as_str(), st["result"]["shares"][0]["password"].as_bool()), (Some("readWrite"), Some(true)), "{st}");
    assert!(!st.to_string().contains("secret"), "{st}");

    done(call(&s, &admin, "pcfs.share.change", json!({"name": "accounts", "rights": "read"})));
    let now = s.pcfs.shares.named("ACCOUNTS").unwrap();
    assert_eq!((now.password.as_str(), now.rights), ("secret", crate::pcfs::Rights::Read), "what is not given stays");
    assert_eq!(call(&s, &admin, "pcfs.file.close", json!({"volume": volume, "pathname": "Accounts"}))["error"]["message"], "The file is not open.");
    done(call(&s, &admin, "pcfs.statistics.reset", json!({})));
    done(call(&s, &admin, "pcfs.share.remove", json!({"name": "ACCOUNTS"})));
    assert!(s.pcfs.shares.list().unwrap().is_empty());
}

#[test]
fn the_monitoring_profile_is_set_logging_started_and_stopped_and_a_working_log_read() {
    use crate::catalog::Service;
    let s = server("cms");
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let operate = caller("Operator", Scope::Operate);
    s.stop_service(Service::CommunicationsMonitoring).unwrap();
    assert_eq!(call(&s, &operate, "cms.logging.start", json!({}))["error"]["message"], "Communications Monitoring Service is not started.");
    s.start_service(Service::CommunicationsMonitoring).unwrap();

    let st = call(&s, &read, "cms.status", json!({}));
    assert!(st["result"]["ports"].as_array().unwrap().iter().any(|p| p["line"] == 0), "the local port can be watched: {st}");
    assert_eq!(st["result"]["active"], Value::Null, "{st}");
    assert_eq!(call(&s, &admin, "cms.profile.set", json!({"profile": {"bytes": 10}}))["error"]["code"], methods::INVALID_PARAMS);
    assert_eq!(call(&s, &admin, "cms.profile.set", json!({"profile": {"line": 99}}))["error"]["message"], "Illegal line number specified.");
    let r = call(&s, &admin, "cms.profile.set", json!({"profile": {"bytes": 50, "format": "ascii", "comment": "Line test", "remote": {"dir": "(FS:Drongo:Xerox)Logs", "maxLogs": 5}}}));
    assert_eq!((r["result"]["bytes"].as_u64(), r["result"]["format"].as_str(), r["result"]["remote"]["every"].as_u64()), (Some(50), Some("ascii"), Some(1)), "{r}");
    assert_eq!(r["result"]["setBy"], "Admin");

    let r = call(&s, &operate, "cms.logging.start", json!({}));
    assert_eq!(r["result"]["log"], 1, "{r}");
    s.cms.capture(crate::cms::LOCAL_LINE, crate::cms::Dir::Get, b"HELLO");
    let st = call(&s, &read, "cms.status", json!({}));
    assert_eq!((st["result"]["active"]["log"].as_u64(), st["result"]["active"]["logging"].as_bool()), (Some(1), Some(true)), "{st}");
    let log = call(&s, &read, "cms.log", json!({"log": 1}));
    assert!(log["result"]["text"].as_str().unwrap().contains("<HELLO>"), "{log}");
    let log = call(&s, &read, "cms.log", json!({"log": 1, "format": "hex"}));
    assert!(log["result"]["text"].as_str().unwrap().contains("<48454C4C4F>"), "{log}");
    assert_eq!(call(&s, &read, "cms.status", json!({}))["result"]["active"]["logging"], true, "reading a log does not stop logging");
    done(call(&s, &operate, "cms.logging.stop", json!({})));
    assert_eq!(s.cms.active(), Some((0, false)));

    // Logging stops when the profile changes; SNA can't be logged here.
    call(&s, &admin, "cms.profile.set", json!({"profile": {"protocol": "sna"}}));
    assert_eq!(s.cms.profile().format, crate::cms::Format::Hex, "SNA logs are shown in HEX");
    let r = call(&s, &operate, "cms.logging.start", json!({}));
    assert_eq!(r["error"]["message"], "SNA software not loaded. Logging NOT started.", "{r}");
}

#[test]
fn adobe_systems_are_listed_changed_registered_queued_for_update_and_destroyed_only_while_stopped() {
    use crate::catalog::Service;
    let s = server("adobe");
    let admin = caller("Admin", Scope::Admin);
    let read = caller("Watcher", Scope::Read);
    let operate = caller("Operator", Scope::Operate);
    let d = crate::adobe::parse_description(&crate::adobe::tests::PERSONNEL.replace("Personnel Records:Domain:Organization", "Personnel Records:Drongo:Xerox")).unwrap();
    assert!(s.adobe.put(&d).unwrap());
    let name = d.name.clone();
    assert_eq!(name, "Personnel Records", "kept without domain and organization");

    let r = call(&s, &read, "adobe.systems", json!({}));
    let x = r["result"]["systems"][0].clone();
    assert_eq!((x["name"].as_str(), x["version"].as_u64(), x["registered"].as_bool()), (Some(name.as_str()), Some(1), Some(false)), "{r}");
    assert_eq!(x["fields"][0]["type"], "arId", "{x}");
    assert_eq!(r["result"]["clients"], 0);

    let r = call(&s, &admin, "adobe.system.set", json!({"name": name, "host": "FS2:Drongo:Xerox", "directory": "ARs", "nextSubmit": 40, "start": "23:00:00", "stop": "4:00:00"}));
    assert_eq!((r["result"]["version"].as_u64(), r["result"]["nextSubmit"].as_u64(), r["result"]["start"].as_str()), (Some(2), Some(40), Some("23:00:00")), "a new location is a new version: {r}");
    assert_eq!(call(&s, &admin, "adobe.system.set", json!({"name": name, "host": "FS2:Drongo:Xerox"}))["error"]["message"], "no directory entered.");
    assert_eq!(call(&s, &admin, "adobe.system.set", json!({"name": name, "start": "25:00"}))["error"]["message"], "Invalid Time Entered!");

    done(call(&s, &admin, "adobe.system.register", json!({"name": name})));
    assert!(s.adobe.system(&name).unwrap().registered);
    assert!(s.chs.retrieve_item(&crate::chs::Name::new(&name, "Drongo", "Xerox"), crate::chs::property::ADOBE_DATABASE).is_ok());

    let r = call(&s, &operate, "adobe.system.update", json!({"name": name, "first": 4, "last": 24}));
    assert_eq!(r["result"]["updates"], "4 - 24", "{r}");
    assert_eq!(call(&s, &operate, "adobe.system.update", json!({"name": name, "first": 9, "last": 2}))["error"]["message"], "number entered is incorrect");
    let r = call(&s, &read, "adobe.system.description", json!({"name": name}));
    assert!(r["result"]["text"].as_str().unwrap().starts_with("[SystemParams]\nSystemName: \"Personnel Records"), "{r}");

    done(call(&s, &admin, "adobe.system.unregister", json!({"name": name})));
    assert!(!s.adobe.system(&name).unwrap().registered);
    assert_eq!(call(&s, &admin, "adobe.system.destroy", json!({"name": name}))["error"]["message"], "Stop the Adobe Service first.");
    s.stop_service(Service::Adobe).unwrap();
    assert_eq!(call(&s, &admin, "adobe.system.set", json!({"name": name, "nextSubmit": 2}))["error"]["message"], "Adobe Service is not started.");
    done(call(&s, &admin, "adobe.system.destroy", json!({"name": name})));
    assert!(s.adobe.systems().is_empty());
}

#[test]
fn a_volume_is_backed_up_to_archives_on_the_server_and_restored_through_the_api() {
    use super::methods::base64;
    let s = server("backups");
    let admin = caller("Admin", Scope::Admin);
    let reader = caller("Reader", Scope::Read);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let refusal = |r: Value| r["error"]["message"].as_str().unwrap_or_default().to_string();
    let to = std::env::temp_dir().join(format!("drongo-api-archives-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(&to).unwrap();
    let at = |n: &str| to.join(n).to_string_lossy().into_owned();
    let settled = || {
        for _ in 0..1000 {
            let l = ok(call(&s, &reader, "fs.backup.list", Value::Null));
            if l["running"].as_array().unwrap().is_empty() {
                return l;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("it did not end")
    };
    let put = |name: &str| ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": name, "data": base64(name.as_bytes()), "type": 2})));
    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    ok(call(&s, &admin, "fs.volume.state", json!({"name": "Vol", "state": "online"})));
    ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"})));
    put("Notes");

    assert!(refusal(call(&s, &admin, "fs.backup.start", json!({"volume": "Vol", "path": "vol.tar.gz", "full": true}))).contains("whole path"));
    assert!(call(&s, &reader, "fs.backup.start", json!({"volume": "Vol", "path": at("1.tar.gz"), "full": true}))["error"]["code"] == methods::FORBIDDEN);
    ok(call(&s, &admin, "fs.backup.start", json!({"volume": "Vol", "path": at("1.tar.gz"), "full": true})));
    settled();
    put("Mill");
    ok(call(&s, &admin, "fs.backup.start", json!({"volume": "Vol", "path": at("2.tar.gz"), "full": false})));
    let l = settled();
    assert_eq!((&l["increments"][0]["full"], &l["increments"][1]["full"], &l["increments"][1]["complete"]), (&json!(true), &json!(false), &json!(true)), "{l}");

    // The later one brings the one it builds on with it.
    let seen = ok(call(&s, &reader, "fs.backup.inspect", json!({"path": at("2.tar.gz")})));
    assert_eq!((&seen["drawers"], &seen["before"], &seen["missing"]), (&json!(["Ada", "Desktops"]), &json!(1), &json!([])), "{seen}");
    ok(call(&s, &admin, "fs.drawer.delete", json!({"volume": "Vol", "name": "Ada"})));
    ok(call(&s, &admin, "fs.restore", json!({"path": at("2.tar.gz"), "volume": "Vol", "existing": "newer"})));
    let l = settled();
    assert_eq!((&l["restored"]["files"], &l["restored"]["problem"]), (&json!(2), &Value::Null), "{l}");
    let got = ok(call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Notes"})));
    assert_eq!(got["data"], base64(b"Notes"));
    assert!(refusal(call(&s, &admin, "fs.restore", json!({"path": at("none.tar.gz"), "volume": "Vol", "existing": "newer"}))).contains("no backup"));

    let set = |v: Value| call(&s, &admin, "fs.backup.schedule.set", v);
    assert!(refusal(set(json!({"volume": "Vol", "drawer": "Ada", "path": at("a-{date}.tar.gz"), "hours": 24}))).contains("cycle"));
    ok(set(json!({"volume": "Vol", "drawer": "Ada", "path": at("a-{date}.tar.gz"), "cycle": 7, "hours": 24, "start": "2:00", "automatic": false})));
    assert!(refusal(set(json!({"volume": "Vol", "drawer": "Ada", "start": "25:00"}))).contains("hh:mm"));
    let job = settled()["jobs"][0].clone();
    assert_eq!((&job["drawer"], &job["start"], &job["automatic"]), (&json!("Ada"), &json!("2:00"), &json!(false)), "{job}");
    ok(call(&s, &admin, "fs.backup.schedule.run", json!({"volume": "Vol", "drawer": "Ada"})));
    let l = settled();
    let last = &l["increments"][2];
    assert!(last["drawer"] == "Ada" && last["complete"] == true && !last["to"].as_str().unwrap().contains("{date}"), "{l}");
    ok(call(&s, &admin, "fs.backup.increment.delete", json!({"id": last["id"]})));
    assert!(!std::path::Path::new(last["to"].as_str().unwrap()).exists());
    ok(call(&s, &admin, "fs.backup.schedule.delete", json!({"volume": "Vol", "drawer": "Ada"})));
    assert!(refusal(call(&s, &admin, "fs.backup.stop", json!({"volume": "Vol"}))).contains("not running"));
    let _ = std::fs::remove_dir_all(&to);
}

#[test]
fn a_station_is_told_by_its_registered_name_or_its_pup_address_and_what_it_last_booted() {
    use crate::boot_service::requests::{Asker, Outcome};
    let s = server("stationnames");
    let reader = caller("Reader", Scope::Read);
    let dove = [2, 0x60, 0x8c, 1, 2, 3];
    let w = crate::chs::Name::new("Marten", "Drongo", "Xerox");
    crate::xns::add_workstation(&s.chs, &w, "").unwrap();
    s.chs.set_item(&w, crate::chs::property::ADDRESS_LIST, &crate::xns::address_item(crate::xns::idp::Addr { net: [0, 0, 0, 1], host: dove, socket: 0 })).unwrap();
    s.boot.stats.requests.note(Asker::Pup { net: 5, host: 0o146 }, false, 0o3425, None, Outcome::NoMapping);
    let mut xns = s.attach("6085", dove).unwrap();
    let mut alto = s.attach("Alto", [0, 0, 0xaa, 1, 2, 0o146]).unwrap();
    let silent = s.attach("Silent", [2, 0, 0, 0, 0, 9]).unwrap();
    let mut frame = vec![0xff; 6];
    frame.extend(dove);
    frame.extend([6, 0]);
    frame.resize(60, 0);
    xns.send(&frame);
    alto.send(&crate::encapsulate_ether3(0o146, &[0o146, 0o1000]));
    let station = |peer: &str| {
        let v = call(&s, &reader, "server.stations", json!({}));
        v["result"].as_array().unwrap().iter().find(|x| x["peer"] == peer).unwrap().clone()
    };
    let by = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while station("6085")["protocol"].is_null() || station("Alto")["protocol"].is_null() {
        assert!(std::time::Instant::now() < by, "the hub never heard them");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (x, a) = (station("6085"), station("Alto"));
    assert_eq!((&x["protocol"], &x["name"], &x["boot"]), (&json!("XNS"), &json!("Marten:Drongo:Xerox"), &Value::Null));
    assert_eq!((&x["processor"], &a["processor"]), (&json!("02-60-8C-01-02-03"), &Value::Null), "a Pup host has only its address");
    assert_eq!((&a["protocol"], &a["address"]), (&json!("Pup"), &json!(format!("{:o}#146#", s.pup_network()))));
    assert_eq!(a["boot"]["result"], "noMapping");
    assert_eq!(station("Silent")["protocol"], Value::Null);
    drop(silent);
}

#[test]
fn boot_requests_say_who_asked_for_which_file_and_what_became_of_it() {
    use crate::boot_service::requests::{Asker, Outcome};
    let s = server("bootrequests");
    let reader = caller("Reader", Scope::Read);
    let dove = [2, 0x60, 0x8c, 1, 2, 3];
    let w = crate::chs::Name::new("Marten", "Drongo", "Xerox");
    crate::xns::add_workstation(&s.chs, &w, "").unwrap();
    s.chs.set_item(&w, crate::chs::property::ADDRESS_LIST, &crate::xns::address_item(crate::xns::idp::Addr { net: [0, 0, 0, 1], host: dove, socket: 0 })).unwrap();
    let r = &s.boot.stats.requests;
    r.note(Asker::Xns(dove), true, 0xAA00_0800, Some("[Slate]<Boot>EtherInitialDove.db"), Outcome::Sent);
    r.note(Asker::Pup { net: 5, host: 0o146 }, false, 0o3425, None, Outcome::NoMapping);
    r.note(Asker::Pup { net: 5, host: 0o146 }, false, 0o3425, None, Outcome::NoMapping);
    let v = call(&s, &reader, "boot.requests", json!({}));
    let v = v["result"].as_array().unwrap();
    assert_eq!((v.len(), &v[0]["from"], &v[0]["count"], &v[0]["result"]), (2, &json!("5#146#"), &json!(2), &json!("noMapping")));
    assert_eq!((&v[1]["name"], &v[1]["result"]), (&json!("Marten:Drongo:Xerox"), &json!("sent")));
    assert_eq!(v[1]["from"], "02-60-8C-01-02-03", "as server.stations gives the machine's number");
    let one = call(&s, &reader, "boot.requests", json!({"number": 0o3425, "xns": false}));
    assert_eq!(one["result"].as_array().unwrap().len(), 1, "{one}");
}

#[test]
fn the_long_lists_are_searched_and_counted_on_the_server() {
    use crate::chs::Name;
    let s = server("longlists");
    let reader = caller("Reader", Scope::Read);
    let admin = caller("Admin", Scope::Admin);
    let ok = |method: &str, params: Value| {
        let v = call(&s, &admin, method, params);
        assert!(v["error"].is_null(), "{method}: {v}");
        v["result"].clone()
    };
    ok("chs.domain.add", json!({"domain": "Quarry:Xerox"}));
    for n in ["Ada:Drongo:Xerox", "Ada:Quarry:Xerox", "Ben:Quarry:Xerox"] {
        ok("chs.user.add", json!({"name": n, "password": "p"}));
    }
    ok("chs.group.add", json!({"name": "Masons:Quarry:Xerox", "description": "Stone"}));
    ok("chs.member.add", json!({"name": "Masons:Quarry:Xerox", "property": crate::chs::property::MEMBERS, "member": "Ada:Quarry:Xerox"}));
    ok("fs.volume.create", json!({"name": "Slate:Quarry:Xerox"}));
    for (d, owner) in [("Plans", "Ada:Quarry:Xerox"), ("Orders", "Ben:Quarry:Xerox")] {
        ok("fs.drawer.add", json!({"volume": "Slate:Quarry:Xerox", "name": d, "owner": owner, "pageLimit": 4}));
    }
    ok("fs.drawer.access.set", json!({"volume": "Slate:Quarry:Xerox", "drawer": "Orders", "member": "Masons:Quarry:Xerox", "rights": ["read"]}));
    std::fs::write(s.fs.drawer_dir("Slate:Quarry:Xerox", "Plans").join("x"), [0; 1500]).unwrap();
    let read = |method: &str, params: Value| call(&s, &reader, method, params)["result"].clone();

    let found = read("chs.search", json!({"text": "ada", "kinds": ["User"]}));
    assert_eq!((&found["total"], &found["objects"][1]["name"], &found["objects"][1]["drawersOwned"]), (&json!(2), &json!("Ada:Quarry:Xerox"), &json!(1)), "{found}");
    let quarry = read("chs.search", json!({"domain": "Quarry", "limit": 1}));
    assert_eq!(quarry["objects"].as_array().map(Vec::len), Some(1));
    assert!(quarry["kinds"].as_array().unwrap().contains(&json!({"kind": "User", "count": 2})), "{quarry}");
    assert!(read("chs.domains", json!({})).as_array().unwrap().iter().any(|d| d["domain"] == "Quarry" && d["objects"].as_u64() >= Some(3)));

    // The Clearinghouse's own objects are in neither count.
    let everything = read("chs.search", json!({}));
    let held: u64 = read("chs.domains", json!({})).as_array().unwrap().iter().filter_map(|d| d["objects"].as_u64()).sum();
    assert_eq!(everything["total"].as_u64(), Some(held), "{everything}");
    assert!(read("chs.search", json!({"organization": "CHServers"}))["total"].as_u64() > Some(0));

    let reach = read("chs.reach", json!({"name": "Ada:Quarry:Xerox"}));
    assert_eq!(reach["groups"], json!([{"group": "Masons:Quarry:Xerox", "through": "Ada:Quarry:Xerox"}]));
    let orders = reach["drawers"].as_array().unwrap().iter().find(|d| d["drawer"] == "Orders").unwrap();
    assert_eq!((&orders["rights"], &orders["through"], &orders["owner"]), (&json!(1), &json!(["Masons:Quarry:Xerox"]), &json!(false)), "{reach}");
    // What chs.reach says is what the File Service allows.
    let who = Name::new("Ada", "Quarry", "Xerox");
    assert!(s.chs.is_member(&Name::new("Masons", "Quarry", "Xerox"), crate::chs::property::MEMBERS, crate::chs::property::MEMBERS, &who).unwrap().0);

    let v = read("fs.volumes", json!({}));
    let slate = v.as_array().unwrap().iter().find(|v| v["name"] == "Slate:Quarry:Xerox").unwrap();
    assert_eq!((&slate["drawers"], &slate["filling"]), (&json!(3), &json!([{"name": "Plans", "pages": 3, "pageLimit": 4}])), "{v}");
    let drawers = read("fs.drawers", json!({"volume": "Slate:Quarry:Xerox"}));
    assert_eq!((drawers.as_array().map(Vec::len), &drawers[0]["everyone"]), (Some(3), &json!(25)), "Desktops: everyone may read, add and remove");
    let one = read("fs.drawer", json!({"volume": "Slate:Quarry:Xerox", "drawer": "orders"}));
    assert_eq!(one["access"].as_array().map(Vec::len), Some(2), "{one}");
    let open = read("fs.access", json!({"everyone": true, "rights": 8}));
    assert_eq!((&open["total"], &open["entries"][0]["drawer"]), (&json!(2), &json!("Desktops")), "each volume has one");
}

#[test]
fn a_log_line_that_says_something_failed_is_marked() {
    let s = server("logfailures");
    let admin = caller("Admin", Scope::Admin);
    let from = call(&s, &admin, "server.log", json!({"limit": 1}))["result"][0]["id"].as_i64().unwrap_or(0);
    call(&s, &admin, "chs.domain.add", json!({"domain": "Quarry:Xerox"}));
    call(&s, &admin, "chs.domain.add", json!({"domain": "Quarry:Xerox"}));
    let lines = call(&s, &admin, "server.log", json!({"after": from}));
    let marks: Vec<bool> = lines["result"].as_array().unwrap().iter().filter(|l| l["source"] == "Management").map(|l| l["failed"].as_bool().unwrap()).collect();
    assert_eq!(marks, [false, true], "the second is refused: {lines}");
}

/// Rule: what a printer can be set to is checked before anything is
/// changed, and every setting reads back as it was given.
#[test]
fn a_printer_s_settings_files_and_jobs_are_managed_through_the_api() {
    let s = server("printersettings");
    let admin = caller("Admin", Scope::Admin);
    s.spool.add_printer("Laser:Drongo:Xerox").unwrap();
    s.spool.set_model("Laser:Drongo:Xerox", Model::Laser4045).unwrap();
    let ask = |method: &str, mut p: Value, key: &str| {
        p[key] = json!("Laser:Drongo:Xerox");
        call(&s, &admin, method, p)
    };
    let set = json!({"paper": "A4", "papers": ["Legal", "100x215.9"], "bannerDetail": "terse", "bannerPaper": "Letter", "errorPage": "none", "plex": "tumble", "onRun": "wait", "power": "low"});
    let r = ask("print.printer.set", set.clone(), "name");
    assert_eq!(r["result"], Value::Null, "{r}");
    let shown = || call(&s, &admin, "print.printers", Value::Null)["result"].as_array().unwrap().iter().find(|p| p["name"] == "Laser:Drongo:Xerox").unwrap().clone();
    for (k, v) in set.as_object().unwrap() {
        assert_eq!(shown()[k], *v, "{k}");
    }
    let r = ask("print.printer.set", json!({"plex": "simplex", "paper": "A0"}), "name");
    assert!(r["error"].is_object() && shown()["plex"] == "tumble", "{r}");
    let master = methods::base64(b"Interpress/Xerox/3.0 ");
    assert_eq!(ask("print.file.add", json!({"folder": "FRM", "name": "Invoice.ip", "data": master}), "printer")["result"]["name"], "Invoice");
    assert_eq!(ask("print.files", json!({"folder": "FRM"}), "printer")["result"][0]["name"], "Invoice");
    assert_eq!(ask("print.file.delete", json!({"folder": "FRM", "name": "invoice"}), "printer")["result"], Value::Null);
    assert!(ask("print.file.delete", json!({"folder": "FRM", "name": "Invoice"}), "printer")["error"].is_object());
    assert_eq!(ask("print.statistics", json!({}), "printer")["result"]["counts"][6]["name"], "Pages printed");
    s.spool.set_printing("Laser:Drongo:Xerox", &crate::print::spooler::Switch::Stopped { by: "Tom".into(), reason: String::new() }).unwrap();
    let id = s.spool.submit("Laser:Drongo:Xerox", b"Interpress/Xerox/3.0 ", "Memo", "Tom", 1).unwrap();
    assert_eq!(call(&s, &admin, "print.job.priority", json!({"id": id, "priority": "SAHigh"}))["result"], Value::Null);
    assert_eq!(ask("print.jobs", json!({}), "printer")["result"][0]["priority"], "SAHigh");
    assert!(call(&s, &admin, "print.job.delete", json!({"id": id}))["error"].is_object(), "still in the queue");
    s.spool.submit("Laser:Drongo:Xerox", b"Interpress/Xerox/3.0 ", "Letter", "Tom", 1).unwrap();
    let listed = |done: bool| ask("print.jobs", json!({"done": done}), "printer")["result"].as_array().unwrap().iter().filter(|d| d["status"] == "Canceled").count();
    assert_eq!((ask("print.cancel", json!({}), "printer")["result"].clone(), listed(true)), (Value::Null, 2));
    assert_eq!((ask("print.job.delete", json!({}), "printer")["result"].clone(), listed(true)), (Value::Null, 0));
    assert_eq!(ask("print.printer.diagnostic", json!({}), "name")["result"], Value::Null);
}

/// Every printer has an entry of its own, not only the first by name, and a
/// refused name is told to the caller.
#[test]
fn every_printer_added_is_registered_as_a_print_service_and_a_deleted_one_is_not() {
    let s = server("printer-entries");
    let admin = caller("Admin", Scope::Admin);
    let registered = |s: &Arc<Server>, object: &str| s.chs.retrieve_item(&crate::chs::Name::new(object, "Drongo", "Xerox"), crate::chs::property::PRINT_SERVICE).is_ok();
    for name in ["Laser", "Willow"] {
        let r = call(&s, &admin, "print.printer.add", json!({"name": name}));
        assert!(r.get("error").is_none(), "{r}");
        assert!(registered(&s, name), "{name} is not in the Clearinghouse");
    }
    assert!(call(&s, &admin, "print.printer.delete", json!({"name": "Laser"})).get("error").is_none());
    assert!(!registered(&s, "Laser") && registered(&s, "Willow"));

    // With the Print Service stopped too, as a File Service volume is.
    s.stop_service(crate::catalog::Service::Print).unwrap();
    assert!(call(&s, &admin, "print.printer.add", json!({"name": "Laser"})).get("error").is_none());
    assert!(registered(&s, "Laser"));

    // Each is a true color one, and its entry says it has color, until it
    // is made a 4045.
    let color = |s: &Arc<Server>| s.chs.retrieve_item(&crate::chs::Name::new("Laser", "Drongo", "Xerox"), crate::chs::property::PRINT_SERVICE_EXTENDED_SUPPORT).is_ok();
    let model = |s: &Arc<Server>| s.spool.printer("Laser:Drongo:Xerox").unwrap().unwrap().model;
    assert_eq!((model(&s), color(&s)), (Model::TrueColor, true));
    assert!(call(&s, &admin, "print.printer.set", json!({"name": "Laser", "model": "4045"})).get("error").is_none());
    assert_eq!((model(&s), color(&s)), (Model::Laser4045, false));

    // A user's name is not taken over, and the caller is told.
    crate::xns::add_user(&s.chs, &crate::chs::Name::new("Ada", "Drongo", "Xerox"), "secret", None, "Ada").unwrap();
    let r = call(&s, &admin, "print.printer.add", json!({"name": "Ada"}));
    assert_eq!(r["error"]["message"], "Ada:Drongo:Xerox: Clearinghouse entry appears to be in use.", "{r}");
    assert!(s.spool.printer("Ada:Drongo:Xerox").unwrap().is_none() && !registered(&s, "Ada"));
}

#[test]
fn a_database_is_put_back_through_the_api_by_an_administrator_only() {
    let s = server("databases");
    let (operate, admin) = (caller("Operator", Scope::Operate), caller("Admin", Scope::Admin));
    s.maintain_databases().unwrap().backup.unwrap();
    assert_eq!(call(&s, &operate, "databases.status", Value::Null)["result"], json!({"damaged": [], "unsaved": null, "mended": []}));
    let chs = json!({"database": "chs/config.db"});
    assert!(call(&s, &operate, "databases.restore", chs.clone())["error"].is_object());
    assert!(call(&s, &admin, "databases.restore", json!({"database": "../x"}))["error"].is_object());
    assert_eq!(call(&s, &admin, "databases.restore", chs)["result"], Value::Null);
    assert_eq!(crate::maintenance::requested(&s.prefix.root).unwrap().items[0].database.title, "Clearinghouse Service");
}

/// The Manager sends a folder's files on several connections at once: each
/// arrives whole with its type, folders made meanwhile take their files,
/// and one name stored from every side is that many versions.
#[test]
fn files_stored_in_one_folder_at_once_all_arrive_whole_with_their_properties() {
    use crate::api::methods::more::base64;
    const SENDERS: usize = 8;
    const EACH: usize = 12;
    let s = server("at-once");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| -> Value {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"})));
    let refused: Vec<Value> = std::thread::scope(|scope| {
        let senders: Vec<_> = (0..SENDERS)
            .map(|n| {
                let (s, admin) = (&s, &admin);
                scope.spawn(move || {
                    let mut answers = Vec::new();
                    let folder = format!("Folder {n}");
                    answers.push(call(s, admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": folder})));
                    for k in 0..EACH {
                        let name = format!("File {n}-{k}");
                        let put = |path: &str, name: &str| call(s, admin, "fs.file.put", json!({"volume": "Vol", "path": path, "name": name, "type": 4353, "data": base64(name.as_bytes())}));
                        answers.push(put("Ada", &name));
                        answers.push(put(&format!("Ada/{folder}"), &name));
                    }
                    answers.push(call(s, admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Same", "type": 4353, "data": base64(b"same")})));
                    answers
                })
            })
            .collect();
        senders.into_iter().flat_map(|t| t.join().unwrap()).filter(|r| r.get("error").is_some()).collect()
    });
    let top = ok(call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"})));
    let files: Vec<&Value> = top.as_array().unwrap().iter().filter(|f| f["isDirectory"] == false).collect();
    let empty = files.iter().filter(|f| f["size"] == 0).count();
    let untyped = files.iter().filter(|f| f["type"] != 4353).count();
    let mut same: Vec<u64> = files.iter().filter(|f| f["name"] == "Same").map(|f| f["version"].as_u64().unwrap()).collect();
    same.sort_unstable();
    assert_eq!((refused.len(), empty, untyped, files.len()), (0, 0, 0, SENDERS * (EACH + 1)), "refused, empty, untyped, stored: {refused:?}");
    assert_eq!(same, (1..=SENDERS as u64).collect::<Vec<_>>());
    for n in 0..SENDERS {
        let inside = ok(call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": format!("Ada/Folder {n}")})));
        assert_eq!(inside.as_array().unwrap().iter().filter(|f| f["size"] != 0 && f["type"] == 4353).count(), EACH);
    }
}

/// A copied file keeps the dates it had on the computer, whatever the
/// server's Clock Offset is, and the answer says how much was stored.
#[test]
fn a_stored_file_keeps_the_dates_it_came_with_under_a_clock_offset() {
    use crate::api::methods::more::base64;
    let s = server("dates");
    let admin = caller("Admin", Scope::Admin);
    s.prefix.set(crate::prefix::profile::TIME, "Clock Offset", "3h").unwrap();
    assert_eq!(s.clock_offset(), 10_800);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let (created, modified) = (446_000_000, 447_000_000);
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Old", "data": base64(b"1984"), "createdOn": created, "modifiedOn": modified}));
    assert_eq!(r["result"]["size"], 4, "{r}");
    std::fs::write(s.fs.drawer_dir("Vol:Drongo:Xerox", "Ada").join("Host"), b"now").unwrap();
    call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "New", "data": base64(b"now")}));
    let all = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"}))["result"].clone();
    let dates = |name: &str| all.as_array().unwrap().iter().find(|f| f["name"] == name).map(|f| (f["createdOn"].as_i64().unwrap(), f["modifiedOn"].as_i64().unwrap())).unwrap();
    assert_eq!(dates("Old"), (created, modified));
    let now = crate::store::now_unix();
    for name in ["Host", "New"] {
        assert!((dates(name).1 - now).abs() < 60, "{name}: both are of now, whoever wrote them");
    }
    let got = call(&s, &admin, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Old"}));
    assert_eq!((got["result"]["createdOn"].as_i64(), got["result"]["modifiedOn"].as_i64()), (Some(created), Some(modified)));
}

/// A file from an archive was written by someone this network never had.
#[test]
fn a_stored_file_keeps_who_wrote_it_and_a_name_too_long_is_refused() {
    let s = server("author");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.volume.state", json!({"name": "Vol", "state": "Online"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let put = |by: &str| call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "DLion.germ", "data": methods::base64(b"germ"), "createdBy": by}));
    assert!(put("Atkinson.pa")["error"].is_null());
    let f = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"}))["result"][0].clone();
    assert_eq!((&f["createdBy"], &f["modifiedBy"]), (&json!("Atkinson.pa::"), &json!("Atkinson.pa::")), "{f}");
    let request = crate::store::Request::parse(None, "<Ada>DLion.germ", None, None).unwrap();
    assert_eq!(crate::store::FileStore::new(s.fs.shares()).lookup(None, &request)[0].author, "Atkinson.pa", "and Pup file servers say so too");
    for by in ["", &"x".repeat(200)] {
        assert_eq!(put(by)["error"]["code"], methods::INVALID_PARAMS, "{by}");
    }
}

/// What cannot be stored leaves nothing: no empty file, no attributes.
/// And an attributes file that cannot be read is not written over.
#[cfg(unix)]
#[test]
fn a_refused_store_leaves_no_file_and_the_other_attributes_as_they_were() {
    use crate::api::methods::more::base64;
    let s = server("refused-store");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let dir = s.fs.drawer_dir("Vol:Drongo:Xerox", "Ada");
    // Something that is no file where the attributes are.
    std::fs::create_dir(dir.join(".xns-attributes")).unwrap();
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Memo", "data": base64(b"text")}));
    assert!(r["error"].is_object(), "{r}");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, [".xns-attributes"]);
}

#[test]
fn a_files_version_is_changed_through_the_api_but_never_to_one_that_is_taken() {
    use crate::api::methods::more::base64;
    let s = server("set-version");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    for text in ["one", "two"] {
        call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Memo", "data": base64(text.as_bytes()), "modifiedOn": 447_000_000}));
    }
    call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Plan", "data": base64(b"plan")}));
    let set = |path: &str, what: Value| {
        let mut p = json!({"volume": "Vol", "path": path});
        p.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
        call(&s, &admin, "fs.file.attributes.set", p)["error"]["message"].as_str().map(str::to_string)
    };
    assert_eq!(set("Ada/Memo!1", json!({"version": 2})).as_deref(), Some("Memo, version 2, already exists in that folder."));
    assert_eq!(set("Ada/Plan!1", json!({"name": "memo"})).as_deref(), Some("memo, version 1, already exists in that folder."));
    for bad in [0, 65535] {
        assert_eq!(set("Ada/Memo!1", json!({"version": bad})).as_deref(), Some("\"version\" must be 1 to 65534"));
    }
    assert_eq!((set("Ada/Memo!1", json!({"version": 7, "type": 2})), set("Ada/Plan!1", json!({"name": "memo", "version": 1}))), (None, None));
    let all = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"}))["result"].clone();
    let files: Vec<_> = all.as_array().unwrap().iter().map(|f| (f["name"].as_str().unwrap(), f["version"].as_u64().unwrap(), f["type"].as_u64().unwrap())).collect();
    assert_eq!(files, [("Memo", 2, 0), ("Memo", 7, 2), ("memo", 1, 0)]);
    assert_eq!(all[1]["modifiedOn"], 447_000_000, "its last change is still its own");
}

#[test]
fn a_plain_path_is_the_newest_version_and_a_key_the_very_file_it_is_of() {
    use crate::api::methods::more::base64;
    let s = server("newest-version");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    for text in ["one", "two"] {
        call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "name": "Memo", "data": base64(text.as_bytes())}));
    }
    // As a file of the host's own is: the first version has the plain name.
    let dir = s.fs.drawer_dir("Vol:Drongo:Xerox", "Ada");
    std::fs::rename(dir.join("Memo!1"), dir.join("Memo")).unwrap();
    let list = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": "Ada"}))["result"].clone();
    let key = |version: u64| list.as_array().unwrap().iter().find(|f| f["version"] == version).unwrap()["key"].clone();
    assert_eq!(key(1), "Memo");
    let version = |path: Value| call(&s, &admin, "fs.file.get", json!({"volume": "Vol", "path": path}))["result"]["version"].clone();
    assert_eq!([version(json!("Ada/Memo")), version(json!("Ada/Memo!1")), version(json!("Ada/Memo!2"))], [json!(2), json!(1), json!(2)]);
    assert_eq!([version(json!(["Ada", key(1)])), version(json!(["Ada", key(2)]))], [json!(1), json!(2)]);
}

#[test]
fn a_file_or_folder_copied_on_the_server_keeps_every_attribute_and_the_original() {
    use crate::api::methods::more::base64;
    use crate::xns::filing::tree::parse_sidecar;
    let s = server("copy");
    let admin = caller("Admin", Scope::Admin);
    let ok = |r: Value| -> Value {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    ok(call(&s, &admin, "fs.volume.create", json!({"name": "Vol"})));
    for d in ["Ada", "Bea"] {
        ok(call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": d, "owner": "Ada"})));
    }
    ok(call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": "Plans"})));
    ok(call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada/Plans", "name": "Mill", "version": 4, "type": 4353, "createdOn": 446_000_000, "modifiedOn": 447_000_000, "data": base64(b"mill")})));
    // An attribute the API does not know, as ViewPoint keeps.
    let side = |d: &str| s.fs.drawer_dir("Vol:Drongo:Xerox", d).join("Plans/.xns-attributes");
    let text = std::fs::read_to_string(side("Ada")).unwrap();
    std::fs::write(side("Ada"), format!("{}\tattr.4938=0001ffff\n", text.trim_end())).unwrap();
    let copy = || call(&s, &admin, "fs.file.copy", json!({"volume": "Vol", "path": "Ada/Plans", "toPath": "Bea"}));
    assert_eq!(ok(copy()), json!({"key": "Plans", "name": "Plans", "version": 1}));
    let line = |d: &str| parse_sidecar(&std::fs::read_to_string(side(d)).unwrap())["Mill!4"].clone();
    let (was, is) = (line("Ada"), line("Bea"));
    assert_eq!(is.extra.get(&4938), Some(&vec![1, 0xffff]));
    assert_ne!(is.id, was.id, "a copy is another file");
    assert_eq!(crate::xns::filing::tree::Meta { id: was.id, ..is }, was);
    assert_eq!(ok(copy())["version"], 2);
    assert!(call(&s, &admin, "fs.file.copy", json!({"volume": "Vol", "path": "Ada/Plans", "toPath": "Ada/Plans"}))["error"].is_object(), "not into itself");
}

/// A file split over floppies: until its last part is in, only the
/// manager's file browser sees it.
#[test]
fn a_file_from_several_floppies_is_seen_by_the_manager_alone_until_every_part_is_in() {
    use crate::api::methods::more::base64;
    use crate::floppy::tests::{cut, pages, part, serialized, BINARY, SERIALIZED};
    use crate::floppy::parts::Parts;
    let s = server("floppy-parts");
    let admin = caller("Admin", Scope::Admin);
    let reader = caller("Reader", Scope::Read);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let dir = s.fs.drawer_dir("Vol:Drongo:Xerox", "Ada");
    let all = pages(1500);
    let of = |from: u32, to: u32, total: u32| part("Big", &BINARY, from, &all[from as usize..to as usize], total, total * 512 - 100);
    let put = |p: &Parts| call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "format": "parts", "data": base64(&p.encode())}));
    let browse = |incomplete: bool| call(&s, &reader, "fs.browse", json!({"volume": "Vol", "path": "Ada", "incomplete": incomplete}))["result"].clone();

    assert_eq!(put(&of(1000, 1500, 1500))["result"], json!({"name": "Big", "incomplete": 1}), "the last part first");
    assert_eq!(put(&of(0, 500, 3001))["result"], json!({"name": "Big", "incomplete": 1}));
    let row = browse(true)[0].clone();
    assert_eq!((&row["name"], &row["type"], &row["size"]), (&json!("Big"), &json!(4353), &json!(1000 * 512)));
    assert_eq!(row["incomplete"], json!({"number": 1, "runs": [[0, 499], [1000, 1499]], "pages": 1500, "lastPart": true}));
    // What everything else goes by: the shared listing, Pup, a backup and
    // the scavenger, all of which pass over these names.
    assert_eq!(browse(false), json!([]));
    assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| crate::xns::filing::tree::is_clutter(&e.file_name().to_string_lossy())));
    assert!(!crate::xns::filing::tree::is_empty(&dir), "but the drawer is not empty");

    let mut other = of(500, 1000, 1500);
    other.held.insert(499, vec![1; 512]);
    let r = put(&other);
    assert_eq!(r["error"]["message"], "The incomplete Big in that folder is another edition of the file.");
    let got = call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada", "incomplete": 1}));
    let kept = Parts::decode(&methods::unbase64(got["result"]["data"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(kept.runs(), [(0, 499), (1000, 1499)], "a refused part changes nothing");

    let r = put(&of(500, 1000, 3001));
    assert_eq!((&r["result"]["version"], &r["result"]["size"]), (&json!(1), &json!(1500 * 512 - 100)), "{r}");
    let row = browse(true);
    assert_eq!(row.as_array().map(Vec::len), Some(1), "{row}");
    assert_eq!((&row[0]["name"], &row[0]["type"], &row[0]["incomplete"]), (&json!("Big"), &json!(4353), &Value::Null));
    assert_eq!(row, browse(false));
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n.starts_with(".incomplete")).collect();
    assert_eq!(left, Vec::<String>::new());

    // One can be deleted; another part starts anew.
    put(&of(0, 500, 3001));
    assert!(call(&s, &admin, "fs.file.delete", json!({"volume": "Vol", "path": "Ada", "incomplete": 1})).get("error").is_none());
    assert_eq!(browse(true).as_array().map(Vec::len), Some(1));
    assert!(call(&s, &admin, "fs.file.delete", json!({"volume": "Vol", "path": "Ada", "incomplete": 1}))["error"].is_object());

    // ViewPoint's come out as they went in, with what is inside them.
    let bytes = serialized();
    let cuts = cut(&bytes);
    let whole = part("Big", &SERIALIZED, 0, &cuts, cuts.len() as u32, bytes.len() as u32);
    assert_eq!(put(&whole)["result"], json!({"key": "Big!2", "name": "Big", "version": 2, "items": 2, "size": 0}));
    let inside = call(&s, &reader, "fs.browse", json!({"volume": "Vol", "path": "Ada/Big"}))["result"].clone();
    assert_eq!((&inside[0]["name"], &inside[0]["size"], &inside[0]["type"]), (&json!("Letter"), &json!(1501), &json!(4353)));
    let share = crate::store::Share { server: String::new(), volume: String::new(), dir: dir.clone() };
    let tree = crate::xns::filing::tree::Tree::new(vec![share]);
    let top = tree.children(&crate::xns::filing::tree::Node::In { share: 0, rel: std::path::PathBuf::new() });
    let folder = top.iter().find(|c| c.is_dir).unwrap();
    assert_eq!((folder.meta.created_on, folder.meta.modified_on), (Some(whole.file.created), Some(whole.written)));
    assert_eq!(folder.meta.extra.get(&4400), Some(&vec![1, 2, 3]), "an application's own attribute");
    // Parts that do not fit together make nothing.
    let short = part("Big", &SERIALIZED, 0, &cuts, cuts.len() as u32, bytes.len() as u32 - 2);
    assert_eq!(put(&short)["error"]["message"], "The parts of Big do not fit together; one is of another edition of the file.");
}

/// Lisp and Smalltalk wrote `<XAVIER>FTP.BOOT;3`; Star doesn't say when a
/// file was changed.
#[test]
fn a_file_from_a_floppy_is_stored_as_the_version_its_name_ends_in() {
    use crate::api::methods::more::base64;
    use crate::floppy::parts::Parts;
    use crate::floppy::tests::{cut, pages, part, serialized, BINARY, SERIALIZED};
    let s = server("floppy-versions");
    let admin = caller("Admin", Scope::Admin);
    let ask = |method: &str, p: Value| call(&s, &admin, method, p);
    ask("fs.volume.create", json!({"name": "Vol"}));
    ask("fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let put = |p: &Parts| ask("fs.file.put", json!({"volume": "Vol", "path": "Ada", "format": "parts", "data": base64(&p.encode())}));
    let all = pages(4);
    let of = |name: &str, from: usize, to: usize| part(name, &BINARY, from as u32, &all[from..to], 4, 2000);
    assert_eq!(put(&of("<XAVIER>FTP.BOOT;3", 0, 4))["result"], json!({"key": "FTP.BOOT!3", "name": "FTP.BOOT", "version": 3, "items": 1, "size": 2000}));
    assert_eq!(put(&of("FTP.BOOT;3", 0, 4))["error"]["message"], "A file of that name and version is already there.");
    // One in two parts keeps its version until it is whole.
    assert_eq!(put(&of("FTP.BOOT;1", 0, 2))["result"], json!({"name": "FTP.BOOT", "incomplete": 1}));
    let row = ask("fs.browse", json!({"volume": "Vol", "path": "Ada", "incomplete": true}))["result"].as_array().unwrap().iter().find(|r| r["incomplete"].is_object()).unwrap().clone();
    assert_eq!((&row["name"], &row["version"]), (&json!("FTP.BOOT"), &json!(1)));
    assert_eq!(put(&of("FTP.BOOT;1", 2, 4))["result"]["key"], "FTP.BOOT!1");

    let bytes = serialized();
    let cuts = cut(&bytes);
    let star = Parts { written: 0, ..part("Big", &SERIALIZED, 0, &cuts, cuts.len() as u32, bytes.len() as u32) };
    put(&star);
    let rows = ask("fs.browse", json!({"volume": "Vol", "path": "Ada"}))["result"].clone();
    let big = rows.as_array().unwrap().iter().find(|r| r["name"] == "Big").unwrap();
    assert!(big["modifiedOn"].as_i64().is_some_and(|t| t > 1_600_000_000), "changed now, not in 1901: {big}");
}

#[test]
fn a_folder_asked_for_again_is_the_one_there_or_a_new_one() {
    let s = server("folder-reuse");
    let admin = caller("Admin", Scope::Admin);
    let ask = |method: &str, p: Value| call(&s, &admin, method, p);
    ask("fs.volume.create", json!({"name": "Vol"}));
    ask("fs.drawer.add", json!({"volume": "Vol", "name": "Ada", "owner": "Ada"}));
    let add = |name: &str, reuse: bool| ask("fs.folder.add", json!({"volume": "Vol", "path": "Ada", "name": name, "reuse": reuse}))["result"].clone();
    let first = add("XAVIER", true);
    assert_eq!((&first["name"], &first["version"]), (&json!("XAVIER"), &json!(1)));
    assert_eq!(add("Xavier", true), first);
    assert_eq!(add("XAVIER", false)["version"], 2);
    assert_eq!(add("XAVIER", true)["version"], 2);
}

#[test]
fn ssh_port_keeps_key_sealed_and_never_leaks_it_over_the_api() {
    let s = server("api-ssh-port");
    let admin = caller("Admin", Scope::Admin);
    let valid_key = crate::ecs::ssh::test_ed25519_pem();
    let bad_key = call(&s, &admin, "ecs.port.put", json!({"port": {"name": "Bad", "line": 4, "host": "h:22", "protocol": "SSH", "sshKey": "not a key"}}));
    assert!(bad_key["error"].is_object(), "invalid key must be rejected: {bad_key}");

    let created = call(&s, &admin, "ecs.port.put", json!({"port": {"name": "Bastion", "line": 4, "host": "bastion.local", "protocol": "SSH", "terminalType": "vt220", "sshUser": "alice", "sshKey": valid_key}}));
    assert!(created.get("error").is_none(), "{created}");
    assert_eq!(created["result"]["protocol"], "SSH");
    assert_eq!(created["result"]["sshUser"], "alice");
    assert_eq!(created["result"]["sshKeyState"], "kept");
    assert!(created["result"].get("sshKey").is_none(), "sshKey must never be exposed");

    let listed = call(&s, &admin, "ecs.ports", json!({}))["result"][0].clone();
    assert_eq!(listed["sshKeyState"], "kept");
    assert!(listed.get("sshKey").is_none());

    // Editing without sshKey keeps the stored key.
    let edited = call(&s, &admin, "ecs.port.put", json!({"was": "Bastion:Drongo:Xerox", "port": {"name": "Bastion", "line": 4, "host": "bastion.local:2222", "protocol": "SSH", "sshUser": "bob"}}));
    assert!(edited.get("error").is_none(), "{edited}");
    assert_eq!(edited["result"]["sshUser"], "bob");
    assert_eq!(edited["result"]["sshKeyState"], "kept");
    assert_eq!(s.ecs.port("Bastion:Drongo:Xerox").unwrap().unwrap().ssh_key, crate::ecs::ssh::PrivateKey::Pem(valid_key));

    // Passing sshKey: "" clears the stored key.
    let cleared = call(&s, &admin, "ecs.port.put", json!({"was": "Bastion:Drongo:Xerox", "port": {"name": "Bastion", "line": 4, "protocol": "SSH", "sshKey": ""}}));
    assert!(cleared.get("error").is_none(), "{cleared}");
    assert_eq!(cleared["result"]["sshKeyState"], "none");
    assert!(s.ecs.port("Bastion:Drongo:Xerox").unwrap().unwrap().ssh_key == crate::ecs::ssh::PrivateKey::None);
}

#[test]
fn odd_filenames_with_slashes_asterisks_and_xccs_icons_round_trip_intact() {
    let s = server("api-odd-names");
    let admin = caller("Admin", Scope::Admin);
    call(&s, &admin, "fs.volume.create", json!({"name": "Vol"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Art", "owner": "Admin"}));
    call(&s, &admin, "fs.drawer.add", json!({"volume": "Vol", "name": "Copy", "owner": "Admin"}));

    let folder_name = "12/19 *Quick* %2A Notes";
    let made = call(&s, &admin, "fs.folder.add", json!({"volume": "Vol", "path": ["Art"], "name": folder_name}));
    assert!(made.get("error").is_none(), "{made}");
    let folder_key = made["result"]["key"].as_str().unwrap().to_string();

    // Store a PCFA file whose raw name uses XCCS stars (0x217A) and type 4353 (Document).
    let raw_name = b"\xff!zz\xff\x00XPI 1\xff!zz".to_vec();
    let item = crate::pcfa::Item {
        name: raw_name.clone(),
        file_type: 4353,
        data: b"quickart-doc".to_vec(),
        ..Default::default()
    };
    let pcfa_bytes = crate::pcfa::write(&item, s.file_time());
    let put = call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": ["Art", &folder_key], "format": "pcfa", "data": methods::base64(&pcfa_bytes)}));
    assert!(put.get("error").is_none(), "{put}");
    let file_key = put["result"]["key"].as_str().unwrap().to_string();
    assert_eq!(put["result"]["name"], "★★XPI 1★★");

    // Browse the folder containing `/` using array path.
    let listed = call(&s, &admin, "fs.browse", json!({"volume": "Vol", "path": ["Art", &folder_key]}))["result"].clone();
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
    assert_eq!(listed[0]["key"], file_key);
    assert_eq!(listed[0]["name"], "★★XPI 1★★");
    assert_eq!(listed[0]["type"], 4353);

    // Fetch back as PCFA and confirm exact raw bytes and filetype preserved.
    let got = call(&s, &admin, "fs.file.get", json!({"volume": "Vol", "path": ["Art", &folder_key, &file_key], "format": "pcfa"}));
    assert!(got.get("error").is_none(), "{got}");
    let parsed = crate::pcfa::parse(&methods::unbase64(got["result"]["data"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(parsed.name, raw_name);
    assert_eq!(parsed.file_type, 4353);
    assert_eq!(parsed.data, b"quickart-doc");

    // Changing only the file type keeps raw XCCS name untouched.
    let set = call(&s, &admin, "fs.file.attributes.set", json!({"volume": "Vol", "path": ["Art", &folder_key, &file_key], "type": 2}));
    assert!(set.get("error").is_none(), "{set}");
    let got2 = call(&s, &admin, "fs.file.get", json!({"volume": "Vol", "path": ["Art", &folder_key, &file_key], "format": "pcfa"}));
    let parsed2 = crate::pcfa::parse(&methods::unbase64(got2["result"]["data"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(parsed2.name, raw_name);
    assert_eq!(parsed2.file_type, 2);

    // Copy and delete using array paths + keys.
    let copied = call(&s, &admin, "fs.file.copy", json!({"volume": "Vol", "path": ["Art", &folder_key, &file_key], "toPath": ["Copy"]}));
    assert!(copied.get("error").is_none(), "{copied}");
    let copied_key = copied["result"]["key"].as_str().unwrap().to_string();
    let del = call(&s, &admin, "fs.file.delete", json!({"volume": "Vol", "path": ["Copy", &copied_key]}));
    assert!(del.get("error").is_none(), "{del}");
}

/// Loopback addresses nobody listens at.
fn free_addresses<const N: usize>() -> [String; N] {
    let held: [std::net::TcpListener; N] = std::array::from_fn(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    held.map(|l| l.local_addr().unwrap().to_string())
}

/// Whether the Greeter answers at an address.
fn greets(at: &str) -> bool {
    let Ok(mut c) = std::net::TcpStream::connect(at) else { return false };
    c.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    matches!(std::io::Read::read(&mut c, &mut [0; 1]), Ok(1))
}

#[test]
fn a_dial_in_port_added_changed_or_deleted_leaves_the_others_answering() {
    let s = server("api-dial-in");
    let admin = caller("Admin", Scope::Admin);
    let [a, b, moved] = free_addresses();
    let put = |name: &str, line: u16, at: &str, was: Value| {
        let r = call(&s, &admin, "ecs.port.put", json!({"was": was, "port": {"name": name, "line": line, "use": "Asynchronous Dial-in", "dialIn": at}}));
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let port = put("A", 1, &a, Value::Null);
    assert_eq!((&port["dialIn"], &port["dialInError"]), (&json!(a), &Value::Null));
    assert!(greets(&a), "a port for dial-in alone answers at once");
    put("B", 2, &b, Value::Null);
    assert!(greets(&a) && greets(&b));
    put("B", 2, &moved, json!("B"));
    assert!(greets(&a) && greets(&moved) && !greets(&b));
    // An address somebody has is told of.
    let port = put("C", 3, &a, Value::Null);
    assert!(port["dialInError"].is_string(), "{port}");
    call(&s, &admin, "ecs.port.delete", json!({"name": "B"}));
    assert!(greets(&a) && !greets(&moved));
    // It is had once it is free.
    call(&s, &admin, "ecs.port.delete", json!({"name": "A"}));
    assert!(greets(&a));
    assert_eq!(call(&s, &admin, "ecs.ports", json!({}))["result"][0]["dialInError"], Value::Null);
    s.stop_service(crate::catalog::Service::ExternalCommunication).unwrap();
    assert!(!greets(&a));
}

#[test]
fn a_port_or_host_takes_no_name_that_is_somebody_elses_and_takes_nobody_with_it() {
    let s = server("api-ecs-names");
    let admin = caller("Admin", Scope::Admin);
    let ann = user(&s, "Ann", false);
    for (method, params) in [
        ("ecs.port.put", json!({"port": {"name": "Ann", "line": 1}})),
        ("ecs.host.put", json!({"host": {"name": "Ann", "createPort": "SNA"}})),
    ] {
        let r = call(&s, &admin, method, params);
        assert!(r["error"]["message"].as_str().unwrap().contains("appropriated"), "{r}");
    }
    assert_eq!(s.ecs.ports().unwrap(), [], "nothing is left of what was refused");
    // One that already had a user's name, and goes, leaves the user.
    s.put_port(None, &crate::ecs::Port { name: ann.to_string(), line: 1, ..Default::default() }).unwrap().unwrap();
    call(&s, &admin, "ecs.port.delete", json!({"name": "Ann"}));
    let (_, properties) = s.chs.properties(&ann).unwrap();
    assert!(properties.contains(&crate::chs::property::USER) && !properties.contains(&crate::chs::property::RS232C_PORT));
}

#[test]
fn a_host_refused_for_its_controllers_leaves_no_port_made_for_it() {
    let s = server("api-ecs-orphan");
    let admin = caller("Admin", Scope::Admin);
    let r = call(&s, &admin, "ecs.host.put", json!({"host": {"name": "MVS", "createPort": "BSC", "controllers": [{"address": 200}]}}));
    assert!(r["error"].is_object(), "{r}");
    assert_eq!(s.ecs.ports().unwrap(), []);
    let r = call(&s, &admin, "ecs.host.put", json!({"host": {"name": "MVS", "createPort": "BSC", "controllers": [{"address": 20}]}}));
    assert_eq!(r["result"]["port"], "MVSPort:Drongo:Xerox", "{r}");
    assert_eq!(s.ecs.ports().unwrap().len(), 1);
}

#[test]
fn a_port_that_leaves_ssh_keeps_no_user_or_key_and_its_hosts_key_is_forgotten_on_request() {
    let s = server("api-ssh-leave");
    let admin = caller("Admin", Scope::Admin);
    let put = |port: Value, was: Value| call(&s, &admin, "ecs.port.put", json!({"was": was, "port": port}))["result"].clone();
    put(json!({"name": "Vax", "line": 1, "host": "vax", "protocol": "SSH", "sshUser": "ann", "sshKey": crate::ecs::ssh::test_ed25519_pem()}), Value::Null);
    s.ecs.learn_host_key("vax", &crate::ecs::known::HostKey { key: "ssh-ed25519 AAAA".into(), fingerprint: "SHA256:1".into() }).unwrap();
    assert_eq!(call(&s, &admin, "ecs.ports", json!({}))["result"][0]["sshHostKey"], "SHA256:1");
    assert_eq!(call(&s, &admin, "ecs.port.hostKey.forget", json!({"name": "Vax"}))["result"]["sshHostKey"], Value::Null);
    let p = put(json!({"protocol": "Telnet"}), json!("Vax"));
    assert_eq!((&p["sshUser"], &p["sshKeyState"]), (&json!(""), &json!("none")));
}
