//! The manager against a real Drongo server in this process: every part
//! a poll reads parses, changes land, and the alarms follow.  These catch
//! the manager and the API drifting apart.

// Rust 1.100's clippy counts an integration test's helpers as test code
// (allow-unwrap-in-tests) and 1.97's does not, so an expectation would go
// unfulfilled on one of them.
#![allow(clippy::unwrap_used, reason = "a test fails by panicking, its helpers included")]

mod common;

use drongo::api::caller::Scope;
use drongo::prefix::Prefix;
use drongo::server::Server;
use drongo_manager::alarms::{self, Rules};
use drongo_manager::client::{Client, Endpoint, Error, FaultKind};
use drongo_manager::fleet::{Allowed, Connection, Link, LogOn};
use drongo_manager::model::{self, RunState};
use drongo_manager::ui::pages::genesis::{Place, State};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Send the setup page's form.
fn set_up(client: &mut Client, form: &State) -> Result<Value, Error> {
    let (method, params) = form.request(form.place.unwrap());
    client.call(method, params)
}

fn server(tag: &str, scope: Scope) -> (Arc<Server>, Endpoint) {
    let (s, address, session) = common::server(tag, scope);
    (s, Endpoint::with_session(address, session))
}

fn log_on(client: &mut Client, name: &str, password: &str) {
    drongo_manager::host::now(client.log_on(name, password)).unwrap();
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let t = Instant::now();
    while !ok() {
        assert!(t.elapsed() < Duration::from_secs(15), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn answer(c: &Connection, id: u64) -> Result<Value, Error> {
    let mut got = None;
    wait_for("an answer", || {
        got = c.answer(id);
        got.is_some()
    });
    got.unwrap()
}

fn open(ep: Endpoint) -> Connection {
    let c = Connection::open("A".into(), ep, Duration::from_secs(60), Arc::new(|| {}));
    wait_for("the first poll", || c.snapshot().is_some() || c.link() != Link::Connecting);
    c
}

#[test]
fn every_part_of_a_poll_parses_from_a_real_server() {
    let (_s, ep) = server("poll", Scope::Admin);
    let c = open(ep);
    assert_eq!(c.link(), Link::Online);
    let snap = c.snapshot().unwrap();
    assert!(snap.problems.is_empty(), "parts that did not parse: {:?}", snap.problems);
    assert_eq!(snap.whoami.as_ref().map(|w| w.scope), Some(model::Scope::Admin));
    let parts = [
        ("printers", snap.printers.is_some()),
        ("volumes", snap.volumes.is_some()),
        ("databases", snap.databases.is_some()),
        ("mailboxes", snap.mailboxes.is_some()),
        ("ports", snap.ports.is_some()),
        ("hosts", snap.hosts.is_some()),
        ("circuits", snap.circuits.is_some()),
        ("routes", snap.routes.is_some()),
        ("boot", snap.boot.is_some()),
        ("executives", snap.executives.is_some()),
        ("domains", snap.domains.is_some()),
    ];
    for (name, there) in parts {
        assert!(there, "{name}: a part an administrator may read is missing");
    }
    assert!(snap.services.iter().any(|s| s.acronym == "IRS"));
    assert!(!c.log().is_empty(), "the poll brings the server log");
}

#[test]
fn the_reads_the_pages_make_parse_too() {
    let (_s, ep) = server("reads", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    model::parse::<Vec<model::ProfileEntry>>("profile.get", call(&mut c, "profile.get", json!({}))).unwrap();
    model::parse::<Vec<model::WebClient>>("webClient.sessions", call(&mut c, "webClient.sessions", json!({}))).unwrap();
    model::parse::<Vec<model::LoggedOn>>("sessions.list", call(&mut c, "sessions.list", json!({}))).unwrap();
    model::parse::<model::BootFiles>("boot.files", call(&mut c, "boot.files", json!({}))).unwrap();
    model::parse::<Vec<model::MethodInfo>>("system.methods", call(&mut c, "system.methods", json!({}))).unwrap();
    assert_eq!(model::parse::<Option<model::TcpEntry>>("ecs.tcp", call(&mut c, "ecs.tcp", json!({}))).unwrap(), None);
    model::parse::<Vec<model::HostFamily>>("ecs.hosts", call(&mut c, "ecs.hosts", json!({}))).unwrap();
    call(&mut c, "services.stop", json!({"service": "ECS"}));
    call(&mut c, "ecs.port.put", json!({"port": {"name": "Vax", "line": 2, "host": "vax:23", "protocol": "Telnet", "terminalType": "VT220"}}));
    let ports = model::parse::<Vec<model::Port>>("ecs.ports", call(&mut c, "ecs.ports", json!({}))).unwrap();
    assert_eq!(ports.iter().map(|p| (p.protocol.as_str(), p.terminal_type.as_str())).collect::<Vec<_>>(), [("Telnet", "VT220")]);
    let names = model::parse::<Vec<String>>("chs.objects", call(&mut c, "chs.objects", json!({"pattern": "*"}))).unwrap();
    let name = names.first().expect("the server's own object").clone();
    model::parse::<model::ChObject>("chs.object", call(&mut c, "chs.object", json!({"name": name}))).unwrap();
    let printers = model::parse::<Vec<model::Printer>>("print.printers", call(&mut c, "print.printers", json!({}))).unwrap();
    let printer = printers.first().expect("a printer").name.clone();
    model::parse::<Vec<model::Job>>("print.jobs", call(&mut c, "print.jobs", json!({"printer": printer, "done": true}))).unwrap();
}

#[test]
fn a_user_added_from_the_manager_is_in_the_clearinghouse_with_a_password() {
    let (_s, ep) = server("user", Scope::Admin);
    let mut c = Client::new(ep);
    c.call("chs.user.add", json!({"name": "Alice Ames", "password": "secret", "description": "Alice Ames"})).unwrap();
    let names = model::parse::<Vec<String>>("chs.objects", c.call("chs.objects", json!({"pattern": "Alice*", "property": 10003})).unwrap()).unwrap();
    let alice = names.iter().find(|n| n.starts_with("Alice Ames:")).expect("Alice is a user").clone();
    let o = model::parse::<model::ChObject>("chs.object", c.call("chs.object", json!({"name": alice})).unwrap()).unwrap();
    assert!(o.password);
    assert!(o.properties.iter().any(|p| p.number() == 10003));
}

#[test]
fn clearinghouse_objects_added_by_kind_read_back_with_description_home_and_groups() {
    let (_s, ep) = server("kinds", Scope::Admin);
    let mut c = Client::new(ep);
    c.call("chs.user.add", json!({"name": "Alice Ames", "password": "secret", "description": "", "aliases": ["AA"]})).unwrap();
    c.call("chs.group.add", json!({"name": "Staff", "description": "Everyone"})).unwrap();
    c.call("chs.workstation.add", json!({"name": "Lab", "description": "6085"})).unwrap();
    let all = model::parse::<Vec<String>>("chs.workarounds", c.call("chs.workarounds", json!({})).unwrap()).unwrap();
    c.call("chs.workstation.set", json!({"name": "Lab", "processor": "00-00-00-00-50-7D", "workarounds": all, "clockOffset": "-28y"})).unwrap();
    let w = model::parse::<model::Workstation>("chs.workstation", c.call("chs.workstation", json!({"name": "Lab"})).unwrap()).unwrap();
    assert_eq!((w.processor.as_deref(), w.clock_offset.as_deref(), w.workarounds), (Some("00-00-00-00-50-7D"), Some("-28y"), all));
    let lab = model::parse::<model::ChObject>("chs.object", c.call("chs.object", json!({"name": "Lab"})).unwrap()).unwrap();
    assert_eq!(lab.kind.as_deref(), Some("Workstation"), "the page shows them for this kind");
    c.call("chs.member.add", json!({"name": "Staff", "property": 3, "member": "AA"})).unwrap();
    c.call("chs.description.set", json!({"name": "Alice Ames", "description": "Accounts"})).unwrap();
    c.call("chs.home.set", json!({"name": "Alice Ames", "fileService": "Disk"})).unwrap();
    let o = model::parse::<model::ChObject>("chs.object", c.call("chs.object", json!({"name": "Alice Ames"})).unwrap()).unwrap();
    assert_eq!((o.kind.as_deref(), o.description.as_deref()), (Some("User"), Some("Accounts")));
    assert!(o.home.as_deref().is_some_and(|h| h.starts_with("Disk:")), "{o:?}");
    assert!(o.member_of.iter().any(|g| g.starts_with("Staff:")) && o.aliases.iter().any(|a| a.starts_with("AA:")), "{o:?}");
    let g = model::parse::<model::ChObject>("chs.object", c.call("chs.object", json!({"name": "Staff"})).unwrap()).unwrap();
    assert_eq!((g.kind.as_deref(), g.description.as_deref()), (Some("Group"), Some("Everyone")));
}

#[test]
fn a_service_turned_off_is_not_run_raises_no_alarm_and_turns_back_on() {
    let (_s, ep) = server("toggle", Scope::Admin);
    let mut c = open(ep);
    assert_eq!(c.can("services.disable"), Allowed::Yes);
    let id = c.change("A change", "services.disable", json!({"service": "IRS"}));
    answer(&c, id).unwrap();
    wait_for("IRS off", || c.snapshot().and_then(|s| s.service("IRS").cloned()).is_some_and(|s| !s.active && s.state == RunState::NotRun));
    let snap = c.snapshot().unwrap();
    assert!(alarms::conditions(&c.link(), Some(&snap), &Rules::default()).is_empty(), "a service turned off on purpose is not an alarm");
    assert_eq!(c.activity().len(), 1, "the change is in Activity");
    let id = c.change("A change", "services.enable", json!({"service": "IRS"}));
    answer(&c, id).unwrap();
    wait_for("IRS started again", || c.snapshot().and_then(|s| s.service("IRS").cloned()).is_some_and(|s| s.active && s.state == RunState::Started));
}

#[test]
fn a_stopped_active_service_raises_a_major_alarm() {
    let (_s, ep) = server("alarm", Scope::Operate);
    let mut c = open(ep);
    let id = c.change("A change", "services.stop", json!({"service": "MS"}));
    answer(&c, id).unwrap();
    wait_for("Mail stopped", || c.snapshot().and_then(|s| s.service("MS").cloned()).is_some_and(|s| s.state == RunState::Stopped));
    let snap = c.snapshot().unwrap();
    let cond = alarms::conditions(&c.link(), Some(&snap), &Rules::default());
    assert!(cond.iter().any(|x| x.key == "service:MS" && x.severity == alarms::Severity::Major), "{cond:?}");
}

#[test]
fn a_viewer_knows_what_they_may_not_do_before_trying() {
    let (_s, ep) = server("scope", Scope::Read);
    let mut c = open(ep);
    assert_eq!(c.can("services.stop"), Allowed::Scope(model::Scope::Operate));
    assert_eq!(c.can("profile.set"), Allowed::Scope(model::Scope::Admin));
    assert_eq!(c.can("no.such.method"), Allowed::Missing);
    let id = c.change("A change", "services.stop", json!({"service": "MS"}));
    assert!(matches!(answer(&c, id), Err(Error::Fault(f)) if f.kind == FaultKind::Forbidden));
    assert!(c.activity().first().is_some_and(|a| a.outcome.is_err()), "a refused change is logged as refused");
}

#[test]
fn a_server_nobody_is_logged_on_to_and_a_dead_one_are_told_apart() {
    let (s, ep) = server("link", Scope::Admin);
    Client::new(ep.clone()).call("chs.user.add", json!({"name": "Alice Ames", "password": "secret"})).unwrap();
    s.prefix.set(drongo::prefix::profile::SERVER, "Management Viewers", "Alice Ames").unwrap();
    // While nobody administers the domain, everyone does.
    Client::new(ep.clone()).call("chs.user.add", json!({"name": "Blue", "password": "secret"})).unwrap();
    let blue = drongo::chs::Name::parse("Blue", &s.chs.default);
    let domain = drongo::chs::Scope::Domain(blue.organization.clone(), blue.domain.clone());
    s.chs.set_acl(&domain, drongo::chs::AccessList::Administrators, &blue, true).unwrap();

    let c = open(Endpoint::new(ep.address));
    assert_eq!(c.link(), Link::LoggedOff("Drongo:Drongo:Xerox".into()));
    c.log_on("Alice Ames", "wrong");
    wait_for("the refusal", || c.log_on_state() == LogOn::Refused("Invalid name and password.".into()));
    c.log_on("Alice Ames", "secret");
    wait_for("the log on", || c.link() == Link::Online && c.snapshot().is_some());
    assert_eq!(c.snapshot().unwrap().whoami.as_ref().map(|w| w.scope), Some(model::Scope::Read));
    c.log_off();
    wait_for("the log off", || matches!(c.link(), Link::LoggedOff(_)));
    assert!(c.snapshot().is_none(), "what was read is forgotten");
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let c = open(Endpoint::new(dead));
    assert!(matches!(c.link(), Link::Unreachable(_)));
}

#[test]
fn a_printer_s_settings_files_and_documents_are_read_and_changed_as_its_page_does() {
    let (_s, ep) = server("printer", Scope::Admin);
    let c = &mut Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    let dover = |c: &mut Client| {
        let all = model::parse::<Vec<model::Printer>>("print.printers", c.call("print.printers", json!({})).unwrap()).unwrap();
        all.into_iter().find(|p| p.name.starts_with("Dover")).unwrap()
    };
    call(c, "print.printer.add", json!({"name": "Dover"}));
    let was = dover(c);
    assert!(was.sizes.contains(&"A4".to_string()) && was.families.contains(&"Classic".to_string()), "{was:?}");
    let now = model::PrinterSettings {
        paper: "A4".into(),
        papers: vec!["Legal".into(), "100x215.9".into()],
        plex: model::Plex::Tumble,
        substitution: "Classic".into(),
        banner: model::Banner::Copy,
        banner_detail: model::Detail::Terse,
        banner_paper: "Letter".into(),
        error_page: model::ErrorPage::Terse,
        error_paper: "Legal".into(),
        on_run: model::OnRun::Wait,
        ..was.settings.clone()
    };
    let mut params = now.changes(&was.settings);
    params.insert("name".into(), "Dover".into());
    call(c, "print.printer.set", params.into());
    assert_eq!(dover(c).settings, now);
    call(c, "print.printer.set", json!({"name": "Dover", "power": "low", "printing": "stopNow", "reason": ""}));
    assert_eq!(dover(c).power, model::Power::Low);
    call(c, "print.printer.diagnostic", json!({"name": "Dover"}));
    call(c, "print.printer.directory", json!({"name": "Dover", "path": "", "user": "", "password": ""}));
    let r = call(c, "print.printer.target", json!({"name": "Dover", "target": ""}));
    assert!(model::parse::<model::TargetAnswer>("print.printer.target", r).unwrap().reached);
    let data = drongo_manager::base64::encode(b"Interpress/Xerox/3.0 ");
    call(c, "print.file.add", json!({"printer": "Dover", "folder": "TP", "name": "Lines.ip", "data": data}));
    call(c, "print.testPattern", json!({"printer": "Dover", "name": "Lines", "copies": 1}));
    let picture = call(c, "print.file.preview", json!({"printer": "Dover", "folder": "TP", "name": "Solid Areas", "page": 1}));
    let picture = model::parse::<model::Picture>("print.file.preview", picture).unwrap();
    assert_eq!((picture.page, picture.pages), (1, 1));
    assert!(drongo_manager::base64::decode(&picture.png).unwrap().starts_with(b"\x89PNG"));
    call(c, "print.file.delete", json!({"printer": "Dover", "folder": "TP", "name": "Lines"}));
    model::parse::<model::PrintStatistics>("print.statistics", call(c, "print.statistics", json!({"printer": "Dover"}))).unwrap();
    call(c, "print.statistics.reset", json!({"printer": "Dover"}));
    call(c, "print.cancel", json!({"printer": "Dover"}));
    call(c, "print.job.delete", json!({"printer": "Dover"}));
    for (m, p) in [("print.job.priority", json!({"id": 9999, "priority": model::Priority::SaHigh})), ("print.job.release", json!({"id": 9999, "password": "x"}))] {
        assert!(matches!(c.call(m, p), Err(Error::Fault(f)) if f.message == "No document 9999."), "{m}");
    }
}

#[test]
fn the_api_2_reads_parse_and_its_changes_take_the_managers_parameters() {
    let (_s, ep) = server("api2", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    let v = model::parse::<model::Version>("system.version", call(&mut c, "system.version", json!({}))).unwrap();
    assert_eq!(v.api, model::API_VERSION, "the manager is written for the server's API");
    model::parse::<Vec<model::Session>>("server.sessions", call(&mut c, "server.sessions", json!({}))).unwrap();
    let m = drongo_manager::fleet::flatten_metrics(&call(&mut c, "server.metrics", json!({})));
    assert!(m.contains_key("boot.bootSent"), "{m:?}");

    // Clearinghouse domains.
    call(&mut c, "chs.domain.add", json!({"domain": "Sales:Xerox"}));
    let domains = model::parse::<Vec<model::Domain>>("chs.domains", call(&mut c, "chs.domains", json!({}))).unwrap();
    assert!(domains.iter().any(|d| d.domain == "Sales"));
    call(&mut c, "chs.domain.delete", json!({"domain": "Sales:Xerox"}));

    // Drawers: rename, owner and limit, access by name, files.
    let volumes = model::parse::<Vec<model::Volume>>("fs.volumes", call(&mut c, "fs.volumes", json!({}))).unwrap();
    let vol = volumes.first().expect("a volume").name.clone();
    call(&mut c, "fs.drawer.add", json!({"volume": vol, "name": "Plans", "owner": "Alice Ames", "pageLimit": 0}));
    call(&mut c, "fs.drawer.set", json!({"volume": vol, "drawer": "Plans", "name": "Designs", "owner": "Alice Ames", "pageLimit": 500}));
    call(&mut c, "chs.user.add", json!({"name": "Bob Burns", "password": "pw", "description": ""}));
    call(&mut c, "fs.drawer.access.set", json!({"volume": vol, "drawer": "Designs", "member": "Bob Burns", "rights": model::Rights(1 | 8).list()}));
    let drawers = model::parse::<Vec<model::DrawerLine>>("fs.drawers", call(&mut c, "fs.drawers", json!({"volume": vol}))).unwrap();
    assert!(drawers.iter().any(|d| d.name == "Designs" && d.entries > 0), "{drawers:?}");
    let d = model::parse::<model::Drawer>("fs.drawer", call(&mut c, "fs.drawer", json!({"volume": vol, "drawer": "Designs"}))).unwrap();
    assert_eq!(d.page_limit, 500);
    assert!(d.access.iter().any(|a| a.member.starts_with("Bob Burns") && a.rights == model::Rights(1 | 8)), "{:?}", d.access);
    let found = model::parse::<model::Entries>("fs.access", call(&mut c, "fs.access", json!({"member": "Bob", "everyone": false, "volume": "", "offset": 0, "limit": 200, "rights": 8}))).unwrap();
    assert!(found.entries.iter().any(|e| e.drawer == "Designs" && e.member.starts_with("Bob Burns")), "{found:?}");
    let reach = model::parse::<model::Reach>("chs.reach", call(&mut c, "chs.reach", json!({"name": "Bob Burns"}))).unwrap();
    assert!(reach.drawers.iter().any(|d| d.drawer == "Designs" && !d.owner), "{reach:?}");
    let page = model::parse::<model::SearchPage>("chs.search", call(&mut c, "chs.search", json!({"text": "Burns", "organization": "", "domain": "", "kinds": ["User"], "order": "name", "descending": false, "offset": 0, "limit": 200}))).unwrap();
    assert_eq!((page.total, page.objects.len()), (1, 1), "{page:?}");
    let top = model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": ""}))).unwrap();
    assert!(top.iter().any(|f| f.name == "Designs" && f.is_directory));
    model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": "Designs"}))).unwrap();

    // Printers and fonts.
    call(&mut c, "print.printer.add", json!({"name": "Dover"}));
    let font = drongo_manager::base64::encode(b"not a font");
    let refused = c.call("print.file.add", json!({"printer": "Dover", "folder": "FNT", "name": "Test.ipfont", "data": font}));
    assert!(matches!(&refused, Err(Error::Fault(f)) if f.message == "Please check if the file is a font file."), "the file reached the server and was read: {refused:?}");
    model::parse::<Vec<model::PrintFile>>("print.files", call(&mut c, "print.files", json!({"printer": "Dover", "folder": "FNT"}))).unwrap();
    call(&mut c, "print.printer.delete", json!({"name": "Dover"}));

    // Boot files are files of the File Service, mapped to numbers.
    call(&mut c, "fs.file.put", json!({"volume": vol, "path": "Designs", "name": "Test.boot", "format": "raw", "data": drongo_manager::base64::encode(&[1, 2, 3, 4])}));
    let path = format!("[{}]<Designs>Test.boot", vol.split(':').next().unwrap_or(&vol));
    let number = drongo_manager::ui::kit::parse_boot_number("25200004040B").unwrap();
    call(&mut c, "boot.number.set", json!({"hardware": "Dove", "type": "Boot", "number": number, "file": path}));
    let files = model::parse::<model::BootFiles>("boot.files", call(&mut c, "boot.files", json!({}))).unwrap();
    let e = files.profile.iter().find(|e| e.name == path).expect("the number given");
    assert_eq!((e.number, e.hardware.as_str(), e.kind.as_str(), e.here, e.size), (0xAA00_0820, "Dove", "Boot", true, Some(4)));
    call(&mut c, "boot.numbers.add", json!({"mappings": [{"hardware": "Alto", "type": "Boot", "number": 8, "file": path}]}));
    let plain = c.call("boot.number.set", json!({"hardware": "Dove", "type": "Boot", "number": number, "file": "Test.boot"}));
    assert!(plain.is_err(), "a name that is no File Service path is refused: {plain:?}");
    // Remove from Mapping takes the number out, as the page sends it.
    call(&mut c, "boot.number.delete", json!({"number": e.number, "xns": e.xns}));
    call(&mut c, "boot.number.delete", json!({"number": 8, "xns": false}));
    let files = model::parse::<model::BootFiles>("boot.files", call(&mut c, "boot.files", json!({}))).unwrap();
    assert!(!files.profile.iter().any(|e| e.name == path));

    // A backup to an archive here, what it holds, a schedule and a
    // restore, as the Backup & Restore tab asks for them.
    let backups = |c: &mut Client| loop {
        let l = model::parse::<model::Backups>("fs.backup.list", call(c, "fs.backup.list", json!({}))).unwrap();
        if l.running.is_empty() {
            break l;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let archive = std::env::temp_dir().join(format!("drongo-manager-backup-{}.tar.gz", std::process::id())).to_string_lossy().into_owned();
    let _ = std::fs::remove_file(&archive);
    call(&mut c, "fs.backup.start", json!({"volume": vol, "drawer": "Designs", "path": archive, "full": true}));
    let made = backups(&mut c).increments.pop().unwrap();
    assert!(made.complete && made.full && made.here && made.to == archive && made.drawer == "Designs", "{made:?}");
    let held = model::parse::<model::BackupContents>("fs.backup.inspect", call(&mut c, "fs.backup.inspect", json!({"path": archive}))).unwrap();
    assert_eq!((held.drawers.as_slice(), held.files, held.before), (&["Designs".to_string()][..], made.files, 0));
    call(&mut c, "fs.file.delete", json!({"volume": vol, "path": "Designs/Test.boot"}));
    call(&mut c, "fs.restore", json!({"path": archive, "volume": vol, "container": "Designs", "existing": "newer"}));
    let l = backups(&mut c);
    assert_eq!(l.restored.map(|r| (r.files, r.problem)), Some((1, None)));
    call(&mut c, "fs.backup.schedule.set", json!({"volume": vol, "drawer": "", "path": archive, "hours": 24, "cycle": 7, "start": "2:00", "stop": ""}));
    call(&mut c, "fs.backup.schedule.set", json!({"volume": vol, "drawer": "", "automatic": false}));
    let job = backups(&mut c).jobs.pop().unwrap();
    assert!(!job.automatic && job.path.as_ref() == Some(&archive) && job.start == "2:00", "{job:?}");
    call(&mut c, "fs.backup.schedule.delete", json!({"volume": vol, "drawer": ""}));
    call(&mut c, "fs.backup.increment.delete", json!({"id": made.id}));
    assert!(!std::path::Path::new(&archive).exists());

    // A preset's files on the volume chosen, and the preset added.
    let presets = model::parse::<Vec<model::BootPreset>>("boot.presets", call(&mut c, "boot.presets", json!({}))).unwrap();
    let preset = json!({"id": presets.iter().find(|p| p.machine == "8010" && p.needs_volume).unwrap().id, "place": vol});
    let files = model::parse::<Vec<model::PresetFile>>("boot.preset.files", call(&mut c, "boot.preset.files", preset.clone())).unwrap();
    assert!(files.iter().all(|f| !f.entry.here && f.from.is_some() && f.replaced().is_none()), "{files:?}");
    call(&mut c, "boot.preset.add", preset);
    let added = model::parse::<model::BootFiles>("boot.files", call(&mut c, "boot.files", json!({}))).unwrap();
    assert!(files.iter().all(|f| added.profile.iter().any(|e| e.name == f.entry.name)));

    // A profile's plain names are looked for on the volume given.
    let profile = json!({"text": "Key: DLion Boot 25200007000 Nowhere.boot\nKey: DLion Germ 25200007030 <Boot>DLion.germ\n", "place": vol});
    let offered = model::parse::<model::ProfileFiles>("boot.profile.files", call(&mut c, "boot.profile.files", profile.clone())).unwrap();
    assert_eq!((offered.files.len(), offered.files[0].entry.name.as_str(), offered.problems.len()), (2, "Nowhere.boot", 0));
    call(&mut c, "boot.profile.add", profile);

    // Mailboxes, for registered users only.
    call(&mut c, "chs.user.add", json!({"name": "Alice Ames", "password": "secret"}));
    call(&mut c, "mail.mailbox.add", json!({"name": "Alice Ames"}));
    let o = model::parse::<model::ChObject>("chs.object", call(&mut c, "chs.object", json!({"name": "Alice Ames"}))).unwrap();
    assert!(o.properties.iter().any(|p| p.number() == 31), "a user with a mailbox is still shown, with its mailboxes item");
    let boxes = model::parse::<Vec<model::Mailbox>>("mail.mailboxes", call(&mut c, "mail.mailboxes", json!({}))).unwrap();
    let name = boxes.first().expect("a mailbox").name.clone();
    model::parse::<Vec<model::Envelope>>("mail.messages", call(&mut c, "mail.messages", json!({"mailbox": name}))).unwrap();
}

#[test]
fn a_new_prefix_is_set_up_from_the_manager_which_reaches_the_server_when_it_starts_on_the_same_address() {
    let d = std::env::temp_dir().join(format!("drongo-manager-live-genesis-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set(drongo::prefix::profile::MANAGER, "Addresses", "127.0.0.1:0").unwrap();
    drop(p);
    let setup = drongo::api::setup::serve(&d).unwrap();
    let address = setup.addr.to_string();
    let mut client = Client::new(Endpoint::new(address.clone()));
    log_on(&mut client, drongo::api::setup::USER, &setup.password);
    let c = open(client.endpoint().clone());
    assert_eq!(c.link(), Link::NotSetUp, "an empty prefix is shown as not set up, not as unreachable");

    // The network number is read by the server as the user types it.
    let n = client.call("genesis.parseNetwork", json!({"text": "1-34"})).unwrap();
    assert_eq!((&n["network"], &n["text"]), (&json!(134), &json!("0-134")), "dashes are dropped, as Services 11.2 does");

    // A refused field is named, so the form can mark it.
    let mut form = State::default();
    for (field, value) in [
        (&mut form.network, "0"),
        (&mut form.server, "Drongo"),
        (&mut form.domain, "Engineering"),
        (&mut form.organization, "Xerox"),
        (&mut form.admin, "Alice Ames"),
        (&mut form.password, "secret"),
        (&mut form.again, "secret"),
        (&mut form.file_service, "Drongo"),
    ] {
        *field = value.into();
    }
    form.place = Some(Place::First);
    let refused = set_up(&mut client, &form);
    assert!(matches!(&refused, Err(Error::Fault(f)) if f.field.as_deref() == Some("network")), "{refused:?}");

    form.network = "1-34".into();
    let g = model::parse::<model::Genesis>("genesis.run", set_up(&mut client, &form).unwrap()).unwrap();
    assert_eq!((g.server.as_str(), g.network), ("Drongo:Engineering:Xerox", 134));
    drop(setup);
    c.refresh();
    wait_for("the setup listener to be gone", || matches!(c.link(), Link::Unreachable(_)));

    // The server starts on the same address, and the temporary user's
    // session is not one of its own.
    let p = Prefix::open(&d).unwrap();
    p.set(drongo::prefix::profile::MANAGER, "Addresses", &address).unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set(drongo::prefix::profile::SERVER, "Executive Address", "127.0.0.1:0").unwrap();
    let _s = Server::start(p).unwrap();
    wait_for("the manager to reach the started server", || matches!(c.link(), Link::LoggedOff(_)));
    c.log_on("Alice Ames", "secret");
    wait_for("the administrator's log on", || c.link() == Link::Online && c.snapshot().is_some_and(|s| s.whoami.is_some()));
    let snap = c.snapshot().unwrap();
    assert_eq!(snap.info.name, "Drongo:Engineering:Xerox");
    assert_eq!(snap.whoami.as_ref().map(|w| w.scope), Some(model::Scope::Admin));
    assert!(snap.volumes.iter().flatten().next().is_none(), "genesis makes no volume: the administrator creates them");
}

#[test]
fn files_go_in_and_out_plain_and_as_pcfa_with_their_attributes() {
    use drongo_manager::base64;
    use drongo_manager::ui::pages::browse::Attributes;
    let (_s, ep) = server("files", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    call(&mut c, "fs.volume.create", json!({"name": "Files"}));
    let vol = model::parse::<Vec<model::Volume>>("fs.volumes", call(&mut c, "fs.volumes", json!({}))).unwrap().into_iter().find(|v| v.name.starts_with("Files")).unwrap().name;
    call(&mut c, "fs.volume.state", json!({"name": vol, "state": "Online"}));
    call(&mut c, "fs.drawer.add", json!({"volume": vol, "name": "Plans", "owner": "Alice Ames", "pageLimit": 0}));
    call(&mut c, "fs.folder.add", json!({"volume": vol, "path": "Plans", "name": "Old"}));

    // A plain file in, as the Import dialog sends it.
    let text = b"Interpress is a page description language.".to_vec();
    let stored = model::parse::<model::Stored>("fs.file.put", call(&mut c, "fs.file.put", json!({"volume": vol, "path": "Plans", "format": "raw", "data": base64::encode(&text), "name": "Notes", "type": 2}))).unwrap();
    assert_eq!((stored.name.as_str(), stored.version), ("Notes", 1));
    let list = model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": "Plans"}))).unwrap();
    let notes = list.iter().find(|e| e.name == "Notes").expect("the file is listed").clone();
    assert_eq!((notes.file_type, notes.size), (Some(2), Some(text.len() as u64)));
    assert!(list.iter().any(|e| e.name == "Old" && e.is_directory));

    // Out plain: the same bytes.
    let got = model::parse::<model::FileData>("fs.file.get", call(&mut c, "fs.file.get", json!({"volume": vol, "path": "Plans/Notes", "format": "raw"}))).unwrap();
    assert_eq!(base64::decode(&got.data), Some(text.clone()));

    // Attributes, as the dialog sends them.
    let mut a = Attributes::new(vec!["Plans".into(), notes.path_name()], &notes);
    a.name = "Notes on Interpress".into();
    a.modified_on = drongo_manager::ui::kit::stamp(1_000_000_000);
    call(&mut c, "fs.file.attributes.set", a.params(&vol).unwrap().unwrap());
    let list = model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": "Plans"}))).unwrap();
    let renamed = list.iter().find(|e| e.name == "Notes on Interpress").expect("renamed");
    assert_eq!(renamed.modified_on, Some(1_000_000_000));

    // Out as PCFA and back in elsewhere: name, type and contents survive.
    let pcfa = model::parse::<model::FileData>("fs.file.get", call(&mut c, "fs.file.get", json!({"volume": vol, "path": "Plans/Notes on Interpress", "format": "pcfa"}))).unwrap();
    assert_eq!(pcfa.file_name(), "Notes on Interpress.VP");
    let bytes = base64::decode(&pcfa.data).unwrap();
    assert_eq!(model::FileFormat::sniff(&bytes), model::FileFormat::Pcfa, "the export is a PC File Access file");
    call(&mut c, "fs.file.put", json!({"volume": vol, "path": "Plans/Old", "format": "pcfa", "data": pcfa.data}));
    let old = model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": "Plans/Old"}))).unwrap();
    let copy = old.iter().find(|e| e.name == "Notes on Interpress").expect("the PCFA file keeps its name");
    assert_eq!((copy.file_type, copy.size, copy.modified_on), (Some(2), Some(text.len() as u64), Some(1_000_000_000)));

    // A folder goes out whole as PCFA.
    let folder = model::parse::<model::FileData>("fs.file.get", call(&mut c, "fs.file.get", json!({"volume": vol, "path": "Plans/Old", "format": "pcfa"}))).unwrap();
    assert_eq!(model::FileFormat::sniff(&base64::decode(&folder.data).unwrap()), model::FileFormat::Pcfa);

    // A plain file sent as PCFA is refused in words.
    let refused = c.call("fs.file.put", json!({"volume": vol, "path": "Plans", "format": "pcfa", "data": base64::encode(b"hello")}));
    assert!(matches!(&refused, Err(Error::Fault(_))), "{refused:?}");

    call(&mut c, "fs.file.delete", json!({"volume": vol, "path": "Plans/Old"}));
    let list = model::parse::<Vec<model::FileEntry>>("fs.browse", call(&mut c, "fs.browse", json!({"volume": vol, "path": "Plans"}))).unwrap();
    assert!(!list.iter().any(|e| e.name == "Old"), "the folder went with its contents");
}

#[test]
fn an_executive_question_is_answered_in_the_executive_the_manager_keeps_open() {
    use drongo_manager::ui::pages::executive::Screen;
    let (_s, ep) = server("exec", Scope::Admin);
    let mut c = open(ep);
    assert_eq!(c.can("executive.open"), Allowed::Yes);
    let mut screen = Screen::default();
    let v = { let q = c.ask("executive.open", json!({})); answer(&c, q).unwrap() };
    let id = v["id"].as_u64().unwrap();
    screen.put(v["output"].as_str().unwrap());
    // The page's own calls: keys as typed, then what came back.
    for keys in ["start trace\r", "2\r"] {
        let v = { let q = c.ask("executive.send", json!({"id": id, "keys": keys, "wait": 100})); answer(&c, q).unwrap() };
        screen.put(v["output"].as_str().unwrap());
    }
    let mut text = screen.text();
    wait_for("the prompt again", || {
        let v = { let q = c.ask("executive.read", json!({"id": id, "wait": 0})); answer(&c, q).unwrap() };
        screen.put(v["output"].as_str().unwrap());
        text = screen.text();
        text.ends_with('!')
    });
    assert!(text.contains("Enter choice number:  2\nStarting EXEC ... done."), "{text}");
    assert!(!text.contains(" ?"), "the answer was not taken as a command: {text}");
}

/// Fonts sent as Add Folder sends them: every file of a folder,
/// one call each.  With DRONGO_GVX_FONTS naming GlobalView's
/// InterpressPrinterFonts folder (the GVX CD's), all of them install.
#[test]
fn a_folder_of_fonts_installs_one_file_after_another_with_one_summary() {
    use drongo_manager::ui::kit::{Batch, Job};
    let (_s, ep) = server("fonts", Scope::Admin);
    let mut c = open(ep);
    let dir = match std::env::var_os("DRONGO_GVX_FONTS") {
        Some(d) => std::path::PathBuf::from(d),
        None => {
            let d = std::env::temp_dir().join(format!("drongo-manager-fonts-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("Standard")).unwrap();
            std::fs::write(d.join("Standard").join("Xerox.XC1:e1:e1.Modern.ip"), b"Interpress/Xerox/3.0 BEGIN {} END").unwrap();
            std::fs::write(d.join("Standard").join("Notes.txt"), b"not a font").unwrap();
            d
        }
    };
    let mut files = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if !p.ends_with("YMTRANS.TBL") {
                files.push(p);
            }
        }
    }
    let wrong = files.iter().filter(|p| p.ends_with("Notes.txt")).count();
    let jobs = files.iter().map(|f| Job { label: drongo_manager::ui::kit::file_name(f), method: "print.file.add", params: json!({"printer": "Drongo:Drongo:Xerox", "folder": "FNT", "name": drongo_manager::ui::kit::file_name(f)}), file: Some(f.clone()), parts: false }).collect();
    let mut b = Batch::new("Installing fonts", jobs);
    let t = Instant::now();
    while !b.pump(&mut c) {
        assert!(t.elapsed() < Duration::from_secs(300), "timed out installing fonts");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(b.succeeded(), files.len() - wrong);
    let q = c.ask("print.files", json!({"printer": "Drongo:Drongo:Xerox", "folder": "FNT"}));
    let fonts = model::parse::<Vec<model::PrintFile>>("print.files", answer(&c, q).unwrap()).unwrap();
    assert_eq!(fonts.len(), files.len() - wrong);
}

#[test]
fn a_disc_of_screen_fonts_goes_to_the_server_in_parts_and_arrives_whole() {
    use drongo_manager::ui::kit::{Batch, Job};
    let (_s, ep) = server("screen-fonts", Scope::Admin);
    let mut c = open(ep);
    let disc = std::env::temp_dir().join(format!("drongo-manager-disc-{}", std::process::id()));
    // More than one call takes, and nothing on it.
    std::fs::write(&disc, vec![0; 17 << 20]).unwrap();
    let job = Job { label: "disc".into(), method: "webClient.font.add", params: json!({}), file: Some(disc.clone()), parts: true };
    let mut b = Batch::new("Adding screen fonts", vec![job]);
    let t = Instant::now();
    while !b.pump(&mut c) {
        assert!(t.elapsed() < Duration::from_secs(120), "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::remove_file(disc).unwrap();
    let said = c.activity().iter().filter_map(|a| a.outcome.clone().err()).collect::<Vec<_>>();
    assert_eq!((b.succeeded(), said.len()), (0, 1), "one change, not one for each part");
    assert!(said[0].contains("There are no screen fonts or icons in it."), "it was looked through whole: {said:?}");
}

#[test]
fn the_server_monitor_terminal_and_librarian_pages_reads_parse_and_their_changes_land() {
    let (s, ep) = server("svc-a", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    call(&mut c, "chs.user.add", json!({"name": "Alice Ames", "password": "secret"}));

    // The Server Monitor, watching this server itself.
    let added = model::parse::<model::Monitoring>("sms.server.add", call(&mut c, "sms.server.add", json!({"name": "Drongo", "rate": 30}))).unwrap();
    assert_eq!(added.warning, None);
    call(&mut c, "sms.server.rate", json!({"name": "Drongo:Drongo:Xerox", "rate": 15}));
    call(&mut c, "sms.notification.add", json!({"server": "Drongo:Drongo:Xerox", "user": "Alice Ames", "workstation": ""}));
    let servers = model::parse::<Vec<model::Monitored>>("sms.servers", call(&mut c, "sms.servers", json!({}))).unwrap();
    let w = servers.first().expect("the monitored server");
    assert_eq!((w.name.as_str(), w.rate, w.health), ("Drongo:Drongo:Xerox", 15, model::Health::Unknown));
    assert_eq!(w.notifications.first().map(|n| n.user.as_str()), Some("Alice Ames:Drongo:Xerox"));
    let esr = model::parse::<Vec<model::EsrEntity>>("esr.recipients", call(&mut c, "esr.recipients", json!({}))).unwrap();
    assert!(esr.iter().any(|e| e.recipients.iter().any(|r| r.server == "Drongo:Drongo:Xerox")), "{esr:?}");
    call(&mut c, "sms.notification.remove", json!({"server": "Drongo:Drongo:Xerox", "user": "Alice Ames:Drongo:Xerox"}));
    model::parse::<model::Monitoring>("sms.server.remove", call(&mut c, "sms.server.remove", json!({"name": "Drongo:Drongo:Xerox"}))).unwrap();

    // The Interactive Terminal Service.
    call(&mut c, "its.resources.set", json!({"users": 4, "pages": 300}));
    let t = model::parse::<model::Terminal>("its.status", call(&mut c, "its.status", json!({}))).unwrap();
    assert_eq!((t.max_users, t.pages_per_user, t.users_limit, t.pages_limit), (4, 300, 8, 10_000));
    call(&mut c, "its.rename", json!({"name": "Terminals", "description": "Lab terminals"}));
    let t = model::parse::<model::Terminal>("its.status", call(&mut c, "its.status", json!({}))).unwrap();
    assert_eq!((t.name.as_str(), t.renamed), ("Terminals:Drongo:Xerox", true));

    // The Librarian.
    call(&mut c, "librarian.database.create", json!({"name": "Sources"}));
    call(&mut c, "librarian.database.set", json!({"name": "Sources", "readers": "*", "writers": "Staff", "authentication": "strong", "backupPath": "", "versions": 3}));
    call(&mut c, "librarian.database.register", json!({"name": "Sources"}));
    let dbs = model::parse::<Vec<model::LibDatabase>>("librarian.databases", call(&mut c, "librarian.databases", json!({}))).unwrap();
    let d = dbs.first().expect("the database");
    assert_eq!((d.writers.as_str(), d.authentication.as_str(), d.registered), ("Staff:Drongo:Xerox", "strong", true));
    s.librarian.create_libject("Sources", "Defs.mesa", b"", "Alice Ames:Drongo:Xerox").unwrap();
    let l = model::parse::<model::Libjects>("librarian.libjects", call(&mut c, "librarian.libjects", json!({"database": "Sources", "limit": 200}))).unwrap();
    assert_eq!(l.libjects.first().and_then(|l| l.checked_out_by.as_deref()), Some("Alice Ames:Drongo:Xerox"));
    call(&mut c, "librarian.libject.checkin", json!({"database": "Sources", "name": "Defs.mesa"}));
    let b = model::parse::<Vec<model::LibBackup>>("librarian.backup", call(&mut c, "librarian.backup", json!({}))).unwrap();
    assert!(b.is_empty(), "no database has a backup path");
    call(&mut c, "services.stop", json!({"service": "LS"}));
    call(&mut c, "librarian.database.destroy", json!({"name": "Sources"}));
}

#[test]
fn a_volumes_menu_sets_its_state_and_its_aliases_name_it_in_the_clearinghouse() {
    let (s, ep) = server("volume-menu", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    let volume = |c: &mut Client| model::parse::<Vec<model::Volume>>("fs.volumes", call(c, "fs.volumes", json!({}))).unwrap().into_iter().find(|v| v.name == "Cyan:Drongo:Xerox").unwrap();
    call(&mut c, "fs.volume.create", json!({"name": "Cyan"}));
    let v = volume(&mut c);
    assert_eq!((v.state, v.description), (model::VolumeState::Open, None), "one that was never online has no entry an alias could be of");
    assert!(c.call("chs.alias.add", json!({"alias": "Installation Server:Drongo:Xerox", "name": v.name})).is_err());

    for state in [model::VolumeState::Closed, model::VolumeState::Open, model::VolumeState::Online] {
        call(&mut c, "fs.volume.state", json!({"name": v.name, "state": state.api()}));
        assert_eq!(volume(&mut c).state, state);
    }
    assert!(volume(&mut c).description.is_some());
    call(&mut c, "chs.alias.add", json!({"alias": "Installation Server:Drongo:Xerox", "name": v.name}));
    let entry = |c: &mut Client| model::parse::<model::ChObject>("chs.object", call(c, "chs.object", json!({"name": v.name}))).unwrap();
    let o = entry(&mut c);
    assert_eq!((o.kind.as_deref(), o.aliases), (Some("File Service"), vec!["Installation Server:Drongo:Xerox".to_string()]));

    // Who is connected is told by the volume's name, and offline ends it.
    s.filing_activity.opened(1, "Ann Ames:Drongo:Xerox".into(), v.name.clone());
    let sessions = |c: &mut Client| model::parse::<Vec<model::Session>>("server.sessions", call(c, "server.sessions", json!({}))).unwrap();
    let open = sessions(&mut c);
    assert_eq!(open.iter().map(|x| (x.service.as_str(), x.user.as_deref(), x.peer.as_deref())).collect::<Vec<_>>(), [("File Service", Some("Ann Ames:Drongo:Xerox"), Some("Cyan:Drongo:Xerox"))]);
    call(&mut c, "fs.volume.state", json!({"name": v.name, "state": "Open"}));
    assert!(sessions(&mut c).is_empty());

    // It keeps its aliases while it is offline.
    assert_eq!(entry(&mut c).aliases.len(), 1);
    call(&mut c, "chs.alias.delete", json!({"alias": "Installation Server:Drongo:Xerox"}));
    assert!(entry(&mut c).aliases.is_empty());
}

#[test]
fn the_remote_batch_gateway_monitoring_and_adobe_pages_reads_parse_and_their_changes_take_the_pages_parameters() {
    let (s, ep) = server("svc-b", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));

    // Remote Batch: the port as the page's dialog sends it.
    call(&mut c, "rbs.port.put", json!({"port": {"name": "Line A", "description": "", "duplex": "full", "speed": "9600 bps", "autodialer": false, "autostart": false, "address": "127.0.0.1:3780"}}));
    let st = model::parse::<model::RbsStatus>("rbs.status", call(&mut c, "rbs.status", json!({}))).unwrap();
    assert_eq!(st.port.map(|p| (p.name, p.speed)), Some(("Line A".to_string(), "9600 bps".to_string())));
    model::parse::<Vec<model::RbsPartner>>("rbs.partners", call(&mut c, "rbs.partners", json!({}))).unwrap();
    let stats = model::parse::<model::RbsStatistics>("rbs.statistics", call(&mut c, "rbs.statistics", json!({"sinceReset": true}))).unwrap();
    assert!(stats.counts.contains_key("jobsSent") && stats.text.starts_with("REMOTE BATCH SERVICE STATISTICS"));
    call(&mut c, "rbs.port.delete", json!({}));

    // 850/860 Gateway.
    call(&mut c, "gws.config.put", json!({"clerk": "Mail Clerk", "duplex": "half", "speed": "1200 bps", "address": "127.0.0.1:8600"}));
    let g = model::parse::<model::GwsStatus>("gws.status", call(&mut c, "gws.status", json!({}))).unwrap();
    assert_eq!(g.config.map(|x| (x.clerk, x.duplex)), Some(("Mail Clerk:Drongo:Xerox".to_string(), "half".to_string())));
    assert_eq!(g.statistics.len(), 32);

    // Comms Monitoring: the profile as the page's dialog sends it, then a log.
    let profile = json!({"protocol": "rs232c", "level": "pathLuPu", "statistics": false, "line": 0, "bytes": 80, "entries": 150, "format": "ascii", "logName": "Wire", "comment": "", "remote": null});
    call(&mut c, "cms.profile.set", json!({"profile": profile}));
    call(&mut c, "cms.logging.start", json!({}));
    let m = model::parse::<model::CmsStatus>("cms.status", call(&mut c, "cms.status", json!({}))).unwrap();
    assert_eq!((m.profile.bytes, m.profile.log_name.as_str(), m.active.map(|a| a.logging)), (80, "Wire", Some(true)));
    let log = model::parse::<model::CmsLog>("cms.log", call(&mut c, "cms.log", json!({"log": 1, "format": "hex"}))).unwrap();
    assert!(log.text.contains("RS232C monitor log of"), "{}", log.text);
    call(&mut c, "cms.logging.stop", json!({}));

    // Adobe: a system, changed and queued as the page asks.
    let d = drongo::adobe::parse_description("[SystemParams]\nSystemName: \"Bugs:Drongo:Xerox\"\nHost: \"Drongo:Drongo:Xerox\"\nDirectory: \"Bugs\"\nVersion: 1\nNumberOfFields: 2\n\n[Number]\nType: ARid\n\n[Title]\nType: BoundedString\nMaxLength: 60\n").unwrap();
    assert!(s.adobe.put(&d).unwrap());
    call(&mut c, "adobe.system.set", json!({"name": "Bugs:Drongo:Xerox", "host": "Drongo:Drongo:Xerox", "directory": "Bugs", "nextSubmit": 12, "start": "23:00"}));
    call(&mut c, "adobe.system.update", json!({"name": "Bugs:Drongo:Xerox", "first": 1, "last": 5}));
    call(&mut c, "adobe.system.register", json!({"name": "Bugs"}));
    let a = model::parse::<model::AdobeSystems>("adobe.systems", call(&mut c, "adobe.systems", json!({}))).unwrap();
    let x = a.systems.first().expect("the system");
    assert_eq!((x.next_submit, x.start.as_deref(), x.updates.as_str(), x.registered), (12, Some("23:00:00"), "1 - 5", true));
    assert_eq!(x.fields.get(1).map(|f| (f.kind.as_str(), f.max_length)), Some(("bounded", Some(60))));
    model::parse::<model::Text>("adobe.system.description", call(&mut c, "adobe.system.description", json!({"name": "Bugs:Drongo:Xerox"}))).unwrap();
}

#[test]
fn the_pc_file_services_page_reads_parse_and_its_changes_take_the_pages_parameters() {
    let (s, ep) = server("pcfs", Scope::Admin);
    let mut c = Client::new(ep);
    let call = |c: &mut Client, m: &str, p: Value| c.call(m, p).unwrap_or_else(|e| panic!("{m}: {e}"));
    let volume = s.fs.online().into_iter().next().unwrap();
    s.fs.add_drawer(&volume, "Tom", "", 0).unwrap();

    call(&mut c, "pcfs.set", json!({"name": "PCS", "sessionLimit": 15}));
    call(&mut c, "pcfs.share.add", json!({"volume": volume, "pathname": "Tom", "name": "", "rights": "writeCreate", "password": "secret"}));
    call(&mut c, "pcfs.share.change", json!({"name": "TOM", "rights": "readWriteCreate"}));
    s.pcfs.start(&s).unwrap();
    let st = model::parse::<model::PcfsStatus>("pcfs.status", call(&mut c, "pcfs.status", json!({}))).unwrap();
    assert_eq!((st.name.as_deref(), st.session_limit), (Some("PCS"), Some(15)));
    let share = st.shares.first().expect("the net share");
    assert_eq!((share.name.as_str(), share.rights, share.password), ("TOM", model::PcRights::ReadWriteCreate, true));
    assert_eq!(st.statistics.map(|x| x.operations.len()), Some(7));
    call(&mut c, "pcfs.statistics.reset", json!({}));
    call(&mut c, "pcfs.share.remove", json!({"name": "TOM"}));
}

#[test]
fn a_damaged_database_raises_an_alarm_and_its_last_good_copy_is_asked_for_from_there() {
    let (s, ep) = server("databases", Scope::Admin);
    s.maintain_databases().unwrap().backup.unwrap();
    // Bigger than what is read to use it, and spoiled at the end.
    let file = s.prefix.path("sms/config.db");
    drongo::prefix::Db::open(&file, "").unwrap().lock().execute_batch("CREATE TABLE filler AS SELECT zeroblob(400000) AS x; PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    let mut b = std::fs::read(&file).unwrap();
    let end = b.len() - 4096;
    b[end..].fill(0x55);
    std::fs::write(&file, b).unwrap();
    assert_eq!(s.maintain_databases().unwrap().damaged.len(), 1);
    let c = open(ep);
    let alarm = |after: &str| {
        c.refresh();
        let mut found = None;
        wait_for(after, || {
            let snap = c.snapshot();
            let all = alarms::conditions(&c.link(), snap.as_deref(), &Rules::default());
            found = all.into_iter().find(|a| a.source == "Server Monitor Service" && a.text.contains(after)).map(|a| (a.severity, a.restorable(snap.as_deref().unwrap()).map(|d| d.path.clone())));
            found.is_some()
        });
        found.unwrap()
    };
    assert_eq!(alarm("Last good copy"), (alarms::Severity::Critical, Some("sms/config.db".into())));
    drongo::maintenance::request(&s.prefix.root, "sms/config.db", 1).unwrap();
    assert_eq!(alarm("Restart the server"), (alarms::Severity::Critical, None));
}
