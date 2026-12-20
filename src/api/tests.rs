use super::tokens::{self, Scope};
use super::*;
use crate::prefix::Prefix;
use std::io::{Read, Write};

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-api-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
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
fn clearinghouse_objects_are_added_by_kind_and_read_back_as_descriptions_homes_and_groups() {
    let s = server("chskinds");
    let admin = token(&s, "Admin", Scope::Admin);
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

#[test]
fn the_manager_reads_version_metrics_sessions_and_tails_the_log_by_id() {
    let s = server("metrics");
    let read = token(&s, "Monitor", Scope::Read);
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
    let admin = token(&s, "Admin", Scope::Admin);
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

#[test]
fn files_are_fetched_stored_renamed_and_deleted_as_they_are_or_as_pc_file_access_files() {
    use crate::api::methods::more::{base64, unbase64};
    let s = server("files");
    let admin = token(&s, "Admin", Scope::Admin);
    let reader = token(&s, "Viewer", Scope::Read);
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
    assert_eq!((&r["items"], r.get("notKept")), (&json!(2), None), "{r}");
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

    // Read tokens only read; what is not a PC File Access file is refused.
    assert_eq!(call(&s, &reader, "fs.file.delete", json!({"volume": "Vol", "path": "Ada/Plans"}))["error"]["code"], methods::FORBIDDEN);
    let r = call(&s, &admin, "fs.file.put", json!({"volume": "Vol", "path": "Ada", "format": "pcfa", "data": base64(b"not interop")}));
    assert_eq!(r["error"]["message"], "This is not a PC File Access file.", "{r}");
    let r = call(&s, &reader, "fs.file.get", json!({"volume": "Vol", "path": "Ada/Plans"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "a folder only goes out as a PC File Access file: {r}");
}

#[test]
fn printers_fonts_boot_files_and_mail_are_managed_with_base64_payloads() {
    let s = server("payloads");
    let admin = token(&s, "Admin", Scope::Admin);
    let r = call(&s, &admin, "print.printer.add", json!({"name": "Laser"}));
    assert!(r.get("error").is_none(), "{r}");
    let r = call(&s, &admin, "print.font.install", json!({"printer": "Laser", "name": "Junk", "data": methods::base64(b"not a font")}));
    assert_eq!(r["error"]["message"], "Please check if the file is a font file.", "{r}");
    let r = call(&s, &admin, "print.font.install", json!({"printer": "Laser", "name": "Junk", "data": "***"}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    assert_eq!(call(&s, &admin, "print.fonts", json!({"printer": "Laser"}))["result"], json!([]));
    let r = call(&s, &admin, "print.document.pdf", json!({"id": 999}));
    assert_eq!(r["error"]["message"], "No document 999.");
    assert!(call(&s, &admin, "print.printer.delete", json!({"name": "Laser"})).get("error").is_none());
    assert!(s.spool.printer("Laser:Drongo:Xerox").unwrap().is_none());

    let r = call(&s, &admin, "boot.file.put", json!({"name": "Test.boot", "data": methods::base64(b"germ")}));
    assert!(r.get("error").is_none(), "{r}");
    let files = call(&s, &admin, "boot.files", Value::Null);
    assert!(files["result"]["files"].as_array().unwrap().iter().any(|f| f["name"] == "Test.boot" && f["length"] == 4), "{files}");
    assert!(call(&s, &admin, "boot.file.delete", json!({"name": "Test.boot"})).get("error").is_none());
    assert_eq!(call(&s, &admin, "boot.file.delete", json!({"name": "Test.boot"}))["error"]["message"], "No boot file Test.boot.");

    s.mail.add_mailbox("Ada:Drongo:Xerox").unwrap();
    s.mail.post("Babbage:Drongo:Xerox", 0, &[], &[(1, b"hello".to_vec())], &["Ada:Drongo:Xerox".to_string()]).unwrap();
    let m = call(&s, &admin, "mail.messages", json!({"mailbox": "Ada"}));
    assert_eq!((&m["result"][0]["originator"], &m["result"][0]["bytes"]), (&json!("Babbage:Drongo:Xerox"), &json!(5)), "{m}");
}

/// GlobalView shows a user's Inbasket only when MailTransport GetLocations
/// finds the mailboxes property (31) in the user's entry; a mailbox added
/// here must be recorded there as the Executive's Add Mailbox records it.
#[test]
fn a_mailbox_added_by_the_api_is_recorded_in_the_users_clearinghouse_entry() {
    use crate::chs::{property, Name};
    let s = server("mailbox-ch");
    let admin = token(&s, "Admin", Scope::Admin);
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
    let admin = token(&s, "Admin", Scope::Admin);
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
fn an_open_executive_hides_a_typed_password_and_belongs_to_its_token() {
    let s = server("exec-hidden");
    let admin = token(&s, "Admin", Scope::Admin);
    let other = token(&s, "Other", Scope::Admin);
    let id = call(&s, &admin, "executive.open", json!({}))["result"]["id"].as_u64().unwrap();
    let r = call(&s, &other, "executive.send", json!({"id": id, "keys": "list services\r"}));
    assert!(r["error"].is_object(), "another token cannot type into it: {r}");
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
    let addr = serve(&s).unwrap();
    let secret = tokens::create(&s.prefix.config, "Big", Scope::Admin).unwrap();
    let data = vec![0x5a_u8; 3 << 20];
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "boot.file.put", "params": {"name": "Big.boot", "data": methods::base64(&data)}}).to_string();
    let mut c = TcpStream::connect(addr).unwrap();
    write!(c, "POST /rpc HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {secret}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    assert!(out.starts_with("HTTP/1.1 200 OK") && out.contains("\"result\":null"), "{}", &out[..out.len().min(300)]);
    assert_eq!(s.boot.find("Big.boot").map(|p| std::fs::metadata(p).unwrap().len()), Some(3 << 20));
}

#[test]
fn an_imported_boot_profile_joins_the_servers_and_says_which_files_are_missing() {
    let s = server("boot-import");
    let admin = token(&s, "Admin", Scope::Admin);
    let mine = call(&s, &admin, "boot.number.set", json!({"hardware": "Dove", "type": "Boot", "number": 0xAA00_0800_u64, "file": "Mine.boot"}));
    assert_eq!(mine["result"], Value::Null, "{mine}");
    call(&s, &admin, "boot.file.put", json!({"name": "Dove.germ", "data": methods::base64(b"germ")}));
    let text = "[Boot Service]\n-- 6085\nKey: Dove Germ 25200004030 Dove.germ\nKey: Dove Boot 25200004040 SimpleNetExecDove.boot\nKey: Nonsense\n";
    let r = call(&s, &admin, "boot.profile.import", json!({"text": text, "from": "BootService.profile"}));
    assert_eq!(r["result"]["entries"], 2, "{r}");
    assert_eq!(r["result"]["missing"], json!(["SimpleNetExecDove.boot"]));
    assert_eq!(r["result"]["problems"].as_array().unwrap().len(), 1, "the bad line is reported");
    let files = call(&s, &admin, "boot.files", Value::Null);
    let profile = files["result"]["profile"].as_array().unwrap();
    let find = |n: &str| profile.iter().find(|e| e["name"] == n).cloned().unwrap_or(Value::Null);
    assert_eq!(find("Mine.boot")["number"], 0xAA00_0800_u64, "the server's own entry stays: {files}");
    assert_eq!(find("Dove.germ")["type"], "Germ");
    assert_eq!(find("Dove.germ")["here"], true);
    assert_eq!(find("SimpleNetExecDove.boot")["here"], false);
    let bad = call(&s, &admin, "boot.number.set", json!({"hardware": "Toaster", "type": "Boot", "number": 1, "file": "X.boot"}));
    assert!(bad["error"]["message"].as_str().unwrap().contains("hardware"), "{bad}");
}

#[test]
fn fonts_install_wrapped_in_nsinterop_or_raw_under_the_name_their_file_gives() {
    let s = server("fonts");
    let admin = token(&s, "Admin", Scope::Admin);
    call(&s, &admin, "print.printer.add", json!({"name": "Laser"}));
    // A printer font as GlobalView's InterpressPrinterFonts carry it: NS
    // type 4298, wrapped, named inside the wrapper.
    let mut raster = vec![0x10, 0x0c, 0x00, 0x01, 5];
    raster.extend_from_slice(b"ELITE");
    let wrapped = crate::pcfa::write(&crate::pcfa::Item { name: b"Xerox.XC1-1-1.Elite.Printwheel".to_vec(), file_type: 4298, data: raster.clone(), ..Default::default() }, 3_000_000_000);
    let r = call(&s, &admin, "print.font.install", json!({"printer": "Laser", "name": "Xerox.XC1:e1:e1.Elite.Printwheel", "data": methods::base64(&wrapped)}));
    assert_eq!(r["result"]["name"], "Xerox.XC1-1-1.Elite.Printwheel", "{r}");
    // A raw Interpress master: its PC file name gives its name.
    let master = b"Interpress/Xerox/3.0 BEGIN {} END";
    let r = call(&s, &admin, "print.font.install", json!({"printer": "Laser", "name": "Xerox.XC1:e3:e3.Modern.ip", "data": methods::base64(master)}));
    assert_eq!(r["result"]["name"], "Xerox.XC1-3-3.Modern", "{r}");
    // A wrapped file of another type is not a font.
    let doc = crate::pcfa::write(&crate::pcfa::Item { name: b"Memo".to_vec(), file_type: 2, data: raster, ..Default::default() }, 3_000_000_000);
    let r = call(&s, &admin, "print.font.install", json!({"printer": "Laser", "name": "Memo", "data": methods::base64(&doc)}));
    assert_eq!(r["error"]["message"], "Please check if the file is a font file.", "{r}");
    let fonts = call(&s, &admin, "print.fonts", json!({"printer": "Laser"}));
    let names: Vec<&str> = fonts["result"].as_array().unwrap().iter().filter_map(|f| f["name"].as_str()).collect();
    assert_eq!(names, ["Xerox/XC1-1-1/Elite/Printwheel", "Xerox/XC1-3-3/Modern"], "{fonts}");
}

/// Rule: server.stop is the Executive's Stop Server: admin only, refused
/// where what runs the server stops it, else the server is asked to stop.
#[test]
fn server_stop_stops_the_server_as_stop_server_does() {
    let s = server("stop");
    let operate = token(&s, "Operator", Scope::Operate);
    let admin = token(&s, "Admin", Scope::Admin);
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
    let admin = token(&s, "Admin", Scope::Admin);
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
    let admin = token(&s, "Admin", Scope::Admin);
    let read = token(&s, "Watcher", Scope::Read);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    assert_eq!(ok(call(&s, &read, "sms.servers", Value::Null)), json!([]));
    let r = call(&s, &read, "sms.server.add", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["code"], methods::FORBIDDEN, "{r}");
    let r = call(&s, &admin, "sms.server.add", json!({"name": "Drongo", "rate": 0}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    // Monitoring itself, the server registers with its own ESR.
    let added = ok(call(&s, &admin, "sms.server.add", json!({"name": "Drongo", "rate": 10})));
    assert_eq!(added, json!({"name": "Drongo:Drongo:Xerox", "warning": null}));
    let r = call(&s, &admin, "sms.server.add", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["message"], "\"Drongo:Drongo:Xerox\" is already being monitored by this Server Monitor.", "{r}");
    let esr = ok(call(&s, &read, "esr.recipients", Value::Null));
    assert_eq!(esr[0]["entity"], 2, "{esr}");
    assert_eq!(esr[0]["recipients"][0]["server"], "Drongo:Drongo:Xerox", "{esr}");
    ok(call(&s, &admin, "sms.server.rate", json!({"name": "Drongo", "rate": 30})));
    ok(call(&s, &admin, "sms.notification.add", json!({"server": "Drongo", "user": "Ann Admin", "workstation": "Daybreak"})));
    let list = ok(call(&s, &read, "sms.servers", Value::Null));
    let w = &list[0];
    assert_eq!((w["name"].as_str(), w["rate"].as_u64(), w["health"].as_str()), (Some("Drongo:Drongo:Xerox"), Some(30), Some("unknown")), "{list}");
    assert_eq!(w["notifications"], json!([{"user": "Ann Admin:Drongo:Xerox", "workstation": "Daybreak"}]));
    let r = call(&s, &admin, "sms.notification.remove", json!({"server": "Drongo", "user": "Bob"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    ok(call(&s, &admin, "sms.notification.remove", json!({"server": "Drongo", "user": "Ann Admin"})));
    assert!(s.sms.notifications("Drongo:Drongo:Xerox").unwrap().is_empty());
    // Verify is offered only while the Server Monitor is started.
    ok(call(&s, &admin, "services.stop", json!({"service": "SMS"})));
    let r = call(&s, &admin, "sms.server.verify", json!({"name": "Drongo"}));
    assert_eq!(r["error"]["message"], "Server Monitor Service is not started.", "{r}");
    let r = call(&s, &admin, "sms.server.remove", json!({"name": "Lark"}));
    assert_eq!(r["error"]["message"], "\"Lark:Drongo:Xerox\" is not being monitored by this Server Monitor.", "{r}");
    assert_eq!(ok(call(&s, &admin, "sms.server.remove", json!({"name": "Drongo"}))), json!({"warning": null}));
    assert!(s.sms.servers().unwrap().is_empty());
    assert!(s.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn the_interactive_terminal_services_resources_and_name_are_set_through_the_api() {
    let s = server("its");
    let admin = token(&s, "Admin", Scope::Admin);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let st = ok(call(&s, &admin, "its.status", Value::Null));
    assert_eq!((st["name"].as_str(), st["maxUsers"].as_u64(), st["pagesPerUser"].as_u64(), st["renamed"].as_bool()), (Some("Drongo:Drongo:Xerox"), Some(8), Some(200), Some(false)), "{st}");
    assert_eq!(st["sessions"], json!([]));
    let r = call(&s, &admin, "its.resources.set", json!({"users": 9, "pages": 100}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    let r = call(&s, &admin, "its.resources.set", json!({"users": 3, "pages": 1251}));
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
    let admin = token(&s, "Admin", Scope::Admin);
    let operate = token(&s, "Operator", Scope::Operate);
    let ok = |r: Value| {
        assert!(r.get("error").is_none(), "{r}");
        r["result"].clone()
    };
    let r = call(&s, &admin, "librarian.database.create", json!({"name": "Mesa-Sources"}));
    assert_eq!(r["error"]["message"], "Illegal database name.  Special characters not allowed.", "{r}");
    ok(call(&s, &admin, "librarian.database.create", json!({"name": "Sources"})));
    let r = call(&s, &admin, "librarian.database.create", json!({"name": "sources"}));
    assert_eq!(r["error"]["code"], methods::REFUSED, "{r}");
    let d = ok(call(&s, &admin, "librarian.database.set", json!({"name": "Sources", "readers": "Engineers", "writers": "*", "authentication": "strong", "backupPath": "(Drongo)Backups", "versions": 5})));
    assert_eq!((d["readers"].as_str(), d["writers"].as_str(), d["authentication"].as_str(), d["backupPath"].as_str(), d["versions"].as_u64()), (Some("Engineers:Drongo:Xerox"), Some("*"), Some("strong"), Some("(Drongo)Backups"), Some(5)), "{d}");
    let r = call(&s, &admin, "librarian.database.set", json!({"name": "Sources", "versions": 100}));
    assert_eq!(r["error"]["code"], methods::INVALID_PARAMS, "{r}");
    assert_eq!(ok(call(&s, &admin, "librarian.database.register", json!({"name": "Sources"}))), "Sources:Drongo:Xerox");
    let all = ok(call(&s, &operate, "librarian.databases", Value::Null));
    assert_eq!(all[0]["registered"], true, "{all}");
    ok(call(&s, &admin, "librarian.database.unregister", json!({"name": "Sources"})));
    assert!(s.chs.distinguished(&crate::chs::Name::new("Sources", "Drongo", "Xerox")).is_none());

    s.librarian.put_libject("Sources", "Alpha.mesa", b"a").unwrap();
    s.librarian.put_libject("Sources", "Beta.mesa", b"b").unwrap();
    s.librarian.check_out("Sources", "Beta.mesa", "Ann Admin:Drongo:Xerox").unwrap();
    let l = ok(call(&s, &operate, "librarian.libjects", json!({"database": "Sources", "limit": 1})));
    assert_eq!(l, json!({"libjects": [{"name": "Alpha.mesa", "checkedOutBy": null}], "more": true}));
    let l = ok(call(&s, &operate, "librarian.libjects", json!({"database": "Sources", "after": "Alpha.mesa"})));
    assert_eq!(l, json!({"libjects": [{"name": "Beta.mesa", "checkedOutBy": "Ann Admin:Drongo:Xerox"}], "more": false}));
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
