use super::*;
use crate::catalog::Service;
use crate::chs::{property, Scope};
use crate::genesis::{self, Genesis, Join, Wire};
use crate::net::hub::Hub;
use crate::prefix::profile::NETWORK;
use crate::prefix::Prefix;
use crate::xns::client::clearinghouse::{ask_others, find_clearinghouses, Remote};
use std::time::Instant;

const PASSWORD: &str = "secret";

fn prefix(tag: &str) -> Prefix {
    let d = std::env::temp_dir().join(format!("drongo-peers-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Prefix::open(&d).unwrap()
}

/// A NetHub no server hosts, so that any of them can go.
pub(in crate::server) fn hub() -> Arc<Hub> {
    Hub::serve("127.0.0.1:0", None).unwrap()
}

/// The network's first server, set up as anyone sets one up.
pub(in crate::server) fn first(tag: &str, hub: &Hub, name: &str, runs: &[Service]) -> Arc<Server> {
    first_on(1050, tag, hub, name, runs)
}

fn first_on(network: u32, tag: &str, hub: &Hub, name: &str, runs: &[Service]) -> Arc<Server> {
    let p = prefix(tag);
    let admin = genesis::Admin { name: "Blue".into(), password: PASSWORD.into(), description: "Administrator".into() };
    genesis::run(&p, &Genesis { network, adapter: None, server: name.into(), description: "The first".into(), admin, file_service: "Files".into() }).unwrap();
    p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
    p.set(NETWORK, "NetHub Address", &hub.addr.to_string()).unwrap();
    start(p, runs)
}

fn start(p: Prefix, runs: &[Service]) -> Arc<Server> {
    for s in runs {
        p.set_active(*s, true).unwrap();
    }
    Server::start(p).unwrap()
}

fn on(hub: &Hub) -> Wire {
    Wire::NetHub(hub.addr.to_string())
}

fn asked(hub: &Hub, name: &str, admin: &str) -> Join {
    Join { wire: on(hub), server: name.into(), description: "Another".into(), admin: admin.into(), password: PASSWORD.into() }
}

/// Another server, which joins them.
fn another(tag: &str, hub: &Hub, name: &str, admin: &str, runs: &[Service]) -> Arc<Server> {
    let p = prefix(tag);
    let network = genesis::find(&on(hub)).unwrap();
    assert_eq!(network.network, 1050, "the network says its number");
    genesis::join(&p, &asked(hub, name, admin), &network).unwrap();
    start(p, runs)
}

/// Wait for what the servers have yet to tell each other.
pub(in crate::server) fn soon(what: &str, is: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(in crate::server) fn name(s: &str) -> Name {
    Name::parse(s, &Name::default())
}

#[test]
fn one_domains_clearinghouse_files_and_boot_service_run_on_three_servers() {
    let hub = hub();
    let chs = first("split-chs", &hub, "Directory:PARC:Xerox", &[Service::Clearinghouse]);
    let file = another("split-file", &hub, "Files:PARC:Xerox", "Blue", &[Service::File]);
    let boot = another("split-boot", &hub, "Booter:PARC:Xerox", "Blue", &[Service::Boot]);
    let (volume, user) = (name("Cedar:PARC:Xerox"), name("Tom Sawyer:PARC:Xerox"));
    file.fs.create(&volume.to_string()).unwrap();
    file.fs.set_state(&volume.to_string(), crate::volumes::State::Online).unwrap();
    file.refresh_services();
    soon("the volume is known at the Clearinghouse", || chs.chs.retrieve_item(&volume, property::FILE_SERVICE).is_ok());
    crate::xns::add_user(&chs.chs, &user, "becky1", Some(&volume), "").unwrap();
    for s in [&file, &boot] {
        soon("a user added at the Clearinghouse can log on at the others", || s.logon("Tom Sawyer", "becky1").is_ok());
        assert_eq!(s.chs.servers().len(), 3);
        assert!(s.logon("Blue", PASSWORD).unwrap().admin);
    }
    // Clients are only ever answered by the one that runs it.
    let found = find_clearinghouses(&boot.client);
    assert_eq!(found.iter().map(|a| a.host).collect::<Vec<_>>(), [chs.processor()]);
    let r = Remote::open(&chs.client, file.courier_address(), None).and_then(|mut r| r.known(&user));
    assert!(matches!(r, Err(crate::xns::client::Error::Protocol("call rejected"))), "the File server leaves the Clearinghouse to the other");
    let known = chs.chs.properties(&name("Files:PARC:Xerox")).unwrap().1;
    assert!(!known.contains(&property::CLEARINGHOUSE_SERVICE) && known.contains(&property::SERVER));
}

#[test]
fn a_server_that_only_changes_its_services_is_not_called_down() {
    let hub = hub();
    let a = first("steady-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = another("steady-b", &hub, "Two:PARC:Xerox", "Blue", &[Service::File]);
    let said = |what: &str| -> bool { a.prefix.config.lock().query_row("SELECT count(*) FROM log WHERE message LIKE ?1", [format!("{what}%")], |r| r.get::<_, i64>(0)).unwrap() > 0 };
    soon("it is up", || said("Two:PARC:Xerox is up."));
    b.enable_service(Service::Boot).unwrap();
    let late = name("Late:PARC:Xerox");
    crate::xns::add_user(&b.chs, &late, "later1", None, "").unwrap();
    soon("its changes still come", || a.logon("Late", "later1").is_ok());
    assert!(!said("Two:PARC:Xerox is down"));
}

#[test]
fn clients_asking_a_server_about_another_servers_domain_are_sent_there() {
    let hub = hub();
    let parc = first("two-parc", &hub, "Phylum:PARC:Xerox", &[Service::Clearinghouse]);
    let ksp = another("two-ksp", &hub, "Fuji:KSP:Fuji Xerox", "Blue:PARC:Xerox", &[Service::Clearinghouse]);
    let user = name("Hanako:KSP:Fuji Xerox");
    crate::xns::add_user(&ksp.chs, &user, "sakura", None, "").unwrap();
    soon("each logs on the other's users", || parc.logon("Hanako:KSP:Fuji Xerox", "sakura").is_ok());
    assert!(!parc.logon("Hanako:KSP:Fuji Xerox", "sakura").unwrap().admin);
    assert!(ksp.logon("Blue:PARC:Xerox", PASSWORD).unwrap().admin, "who let the server in administers its new domain");
    // Groups and access lists name people of the other domain.
    let group = name("Everyone:PARC:Xerox");
    crate::xns::add_group(&parc.chs, &group, "").unwrap();
    parc.chs.add_member(&group, property::MEMBERS, &user).unwrap();
    parc.chs.set_acl(&Scope::Domain("Xerox".into(), "PARC".into()), crate::chs::AccessList::Administrators, &group, true).unwrap();
    assert!(parc.logon("Hanako:KSP:Fuji Xerox", "sakura").unwrap().admin);
    soon("the Clearinghouse of a domain is known at the other", || {
        let (a, b) = (parc.chs.keepers("Fuji Xerox", "KSP"), ksp.chs.keepers("Xerox", "PARC"));
        a == Some(vec![name("Fuji:CHServers:CHServers")]) && b == Some(vec![name("Phylum:CHServers:CHServers")]) && parc.chs.servers().iter().all(|m| m.clearinghouse)
    });
    let mut r = Remote::open(&ksp.client, parc.courier_address(), None).unwrap();
    assert_eq!(r.domains_served().unwrap(), [("Xerox".to_string(), "PARC".to_string())]);
    assert!(matches!(r.known(&user), Ok(crate::xns::client::clearinghouse::Answer::Other)));
    assert_eq!(r.elsewhere().unwrap().iter().map(|a| a.host).collect::<Vec<_>>(), [ksp.processor()]);
    // As a client follows it.
    let found = ask_others(&parc.client, None, |c| c.ok()?.named_item(&user, property::USER).ok()?);
    assert_eq!(found.map(|(n, _)| n), Some(user));
}

#[test]
fn a_domain_two_servers_keep_goes_on_when_one_is_down_and_is_put_right_when_it_is_back() {
    let hub = hub();
    let a = first("copies-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = another("copies-b", &hub, "Two:PARC:Xerox", "Blue", &[Service::Clearinghouse]);
    b.chs.add_keeper("Xerox", "PARC", &b.full_name()).unwrap();
    soon("both keep it", || a.chs.keepers("Xerox", "PARC").is_some_and(|k| k.len() == 2));
    let (before, during) = (name("Before:PARC:Xerox"), name("During:PARC:Xerox"));
    crate::xns::add_user(&a.chs, &before, "first1", None, "").unwrap();
    soon("a change at one reaches the other", || b.logon("Before", "first1").is_ok());
    soon("each knows the other is up", || [&a, &b].iter().all(|s| s.chs.servers().iter().all(|m| s.clearinghouse_of(m) == Reach::Up)));

    let root = a.prefix.root.clone();
    a.shut_down();
    drop(a);
    // A workstation finds the one that is left, which answers for the domain.
    let ws = genesis::find(&on(&hub)).unwrap();
    assert_eq!(ws.servers.iter().map(|a| a.host).collect::<Vec<_>>(), [b.processor()]);
    let mut r = Remote::open(&b.client, b.courier_address(), None);
    if let Ok(r) = &mut r {
        assert!(matches!(r.known(&before), Ok(crate::xns::client::clearinghouse::Answer::Known(_))));
    }
    b.chs.delete_object(&before).unwrap();
    crate::xns::add_user(&b.chs, &during, "second", None, "").unwrap();
    let a = Server::start(Prefix::open(&root).unwrap()).unwrap();
    soon("what changed while it was down is taken up", || a.logon("During", "second").is_ok() && a.logon("Before", "first1").is_err());
}

#[test]
fn a_server_joins_only_with_an_administrators_password_and_a_name_of_its_own() {
    let hub = hub();
    let a = first("refused", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    crate::xns::add_user(&a.chs, &name("Tom:PARC:Xerox"), PASSWORD, None, "").unwrap();
    let network = genesis::find(&on(&hub)).unwrap();
    let p = prefix("refused-new");
    let why = |j: Join| genesis::join(&p, &j, &network).unwrap_err().reason;
    assert_eq!(why(Join { password: "wrong1".into(), ..asked(&hub, "Two:PARC:Xerox", "Blue") }), "Invalid name and password.");
    assert_eq!(why(asked(&hub, "Two:PARC:Xerox", "Nobody")), "Invalid name and password.");
    assert_eq!(why(asked(&hub, "Two:PARC:Xerox", "Tom")), "Tom:PARC:Xerox is not an administrator of PARC:Xerox.");
    assert_eq!(why(asked(&hub, "One:OSBU North:Xerox", "Blue:PARC:Xerox")), "The server name One is already used by One:PARC:Xerox.");
    assert!(!genesis::done(&p), "a refused server is still new");
    assert_eq!(a.chs.servers().len(), 1);
    assert_eq!(genesis::find(&Wire::NetHub("127.0.0.1:1".into())).unwrap_err().field, "hub");
}

#[test]
fn a_server_that_joins_with_a_new_domain_is_its_clearinghouse_and_one_that_shares_a_domain_is_not() {
    let hub = hub();
    let _a = first("keeper-a", &hub, "One:PARC:Xerox", &[]);
    let shares = another("keeper-b", &hub, "Two:PARC:Xerox", "Blue", &[]);
    assert_eq!(shares.prefix.active(), [Service::Manager]);
    let keeps = another("keeper-c", &hub, "Fuji:KSP:Fuji Xerox", "Blue:PARC:Xerox", &[]);
    assert_eq!(keeps.prefix.active(), [Service::Clearinghouse, Service::Manager]);
}

#[test]
fn a_server_already_set_up_joins_a_network_and_brings_its_domain() {
    let hub = hub();
    let a = first("late-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = first("late-b", &hub, "Two:OSBU North:Xerox", &[Service::Clearinghouse]);
    let blue = name("Blue:PARC:Xerox");
    assert!(!b.chs.check_password(&blue, PASSWORD));
    join(&b, Admin { name: &blue, password: PASSWORD }).unwrap();
    assert!(b.chs.check_password(&blue, PASSWORD));
    soon("each has the other's domain", || a.chs.check_password(&name("Blue:OSBU North:Xerox"), PASSWORD));
    soon("each is known to keep its own", || a.chs.keepers("Xerox", "OSBU North").is_some_and(|k| k == [name("Two:CHServers:CHServers")]) && b.chs.keepers("Xerox", "PARC").is_some_and(|k| k == [name("One:CHServers:CHServers")]));
    let e = join(&b, Admin { name: &blue, password: PASSWORD }).unwrap_err();
    assert_eq!(e.to_string(), "This server is already on a network with others.");
    // Its entry deleted, it is out of the network.
    a.chs.delete_object(&b.full_name()).unwrap();
    assert_eq!(a.chs.servers().len(), 1);
    crate::xns::add_user(&a.chs, &name("Late:PARC:Xerox"), "later1", None, "").unwrap();
    std::thread::sleep(Duration::from_secs(3));
    assert!(!b.chs.check_password(&name("Late:PARC:Xerox"), "later1"));
}

#[test]
fn a_domain_is_copied_to_a_server_and_taken_off_it_at_the_executive() {
    let hub = hub();
    let a = first("copy-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = another("copy-b", &hub, "Two:PARC:Xerox", "Blue", &[Service::Clearinghouse]);
    let at = |s: &Arc<Server>, keys: &str| crate::exec::tests::run(s, &format!("Logon\rBlue\r{PASSWORD}\rEnable\rClearinghouse Service\r{keys}"));
    soon("both run a Clearinghouse", || [&a, &b].iter().all(|s| s.chs.servers().iter().all(|m| s.clearinghouse_of(m) == Reach::Up)));
    soon("the first one's domain is known as its own", || b.chs.keepers("Xerox", "PARC").is_some());
    let out = at(&b, "Show Status\rAdd Domain\rPARC:Xerox\ry\rShow Domain\rPARC\r");
    assert!(out.contains("Domains served:\nCHS!"), "{out}");
    assert!(out.contains("Copying Domain PARC:Xerox to this CHS.  Confirm? (Y/N):  y\nDone.\n"), "{out}");
    assert!(out.contains("Served by CHSs:\n        One (UP)\n        Two (UP)\n"), "{out}");
    soon("the first one hears of the copy", || a.chs.keepers("Xerox", "PARC").is_some_and(|k| k.len() == 2));
    let out = at(&a, "Delete Domain\rPARC:Xerox\ry\ry\r");
    assert!(out.contains("Warning:  There is only one other copy of Domain PARC:Xerox\n"), "{out}");
    soon("only the second keeps it", || b.chs.keepers("Xerox", "PARC") == Some(vec![name("Two:CHServers:CHServers")]));
    assert!(b.logon("Blue", PASSWORD).is_ok(), "and what was in it is there");
}

#[test]
fn mail_goes_from_server_to_server_and_to_a_second_mailbox_while_the_first_server_is_down() {
    use crate::mail::registration::{give, record};
    use crate::mail::routing::{Recipient, Report};
    use crate::xns::mail::{forward, routing};
    let hub = hub();
    let a = first("mail-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse, Service::Mail]);
    let b = another("mail-b", &hub, "Two:KSP:Fuji Xerox", "Blue:PARC:Xerox", &[Service::Mail]);
    let (ann, bob) = (name("Ann:PARC:Xerox"), name("Bob:KSP:Fuji Xerox"));
    soon("the first server knows the domain the second brought", || a.chs.domain_exists("Fuji Xerox", "KSP"));
    for user in [&ann, &bob] {
        crate::xns::add_user(&a.chs, user, "secret", None, "").unwrap();
    }
    soon("the other server knows them", || b.chs.check_password(&bob, "secret"));
    give(&a.mail, &a.chs, &a.full_name(), &ann).unwrap();
    give(&b.mail, &b.chs, &b.full_name(), &bob).unwrap();
    record(&b.mail, &b.chs, &bob, &[b.full_name(), a.full_name()]).unwrap();
    let servers = |s: &Server, user| crate::mail::registration::servers_of(&s.chs, user);
    soon("the first server knows where Bob's mailboxes are", || servers(&a, &bob).len() == 2 && servers(&b, &ann).len() == 1);
    let post = |s: &Server, from: &Name, to: &Name| {
        let router = routing::Router { store: &s.mail, db: &s.chs, here: &s.full_name(), network: Some(&s.client) };
        let mail = routing::Mail { originator: Some(from), return_to: Some(from), contents_type: 4, optional: &[], parts: &[(5, b"\0\x02Hi".to_vec().into())] };
        router.post(mail, &[Recipient { name: to.clone(), id: 1, report: Report::NonDelivery }]).unwrap();
    };
    let arrives = |from: &Arc<Server>, at: &Arc<Server>, user: &Name, n: usize| {
        // Hours pass for what waits for another try, but never the days
        // after which mail is given up.
        let (now, end) = (std::cell::Cell::new(crate::store::now_unix()), crate::store::now_unix() + 24 * 3600);
        soon(&format!("{n} messages for {user} at {}", at.name()), || {
            now.set((now.get() + 300).min(end));
            forward::send_due(from, now.get());
            routing::retry_pending(from, now.get());
            at.mail.deliveries(&user.to_string()).unwrap().len() == n
        });
    };
    post(&a, &ann, &bob);
    arrives(&a, &b, &bob, 1);
    post(&b, &bob, &ann);
    arrives(&b, &a, &ann, 1);
    assert!(a.mail.deliveries(&bob.to_string()).unwrap().is_empty(), "the second mailbox waits for the first to be down");
    b.shut_down();
    drop(b);
    post(&a, &ann, &bob);
    arrives(&a, &a, &bob, 1);
}

#[test]
fn a_user_of_one_domain_uses_a_drawer_on_the_other_domains_server_as_a_group_allows() {
    use crate::volumes::rights;
    use crate::xns::authentication::Conversation;
    use crate::xns::client::filing::{Filing, Identity};
    let hub = hub();
    let a = first("files-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = another("files-b", &hub, "Two:KSP:Fuji Xerox", "Blue:PARC:Xerox", &[Service::Clearinghouse, Service::File]);
    let (volume, ann, group) = (name("Aqua:KSP:Fuji Xerox"), name("Ann:PARC:Xerox"), name("Readers:PARC:Xerox"));
    b.fs.create(&volume.to_string()).unwrap();
    b.fs.set_state(&volume.to_string(), crate::volumes::State::Online).unwrap();
    b.fs.add_drawer(&volume.to_string(), "Reports", "Blue:PARC:Xerox", 0).unwrap();
    b.fs.set_access(&volume.to_string(), "Reports", &group.to_string(), rights::READ).unwrap();
    b.refresh_services();
    crate::xns::add_user(&a.chs, &ann, "secret", None, "").unwrap();
    crate::xns::add_group(&a.chs, &group, "").unwrap();
    soon("the Clearinghouse of the first knows the volume, and the second the group", || a.chs.retrieve_item(&volume, property::FILE_SERVICE).is_ok() && b.chs.lookup(&group).is_ok() && b.chs.lookup(&ann).is_ok());
    let logon = || {
        let (found, at) = crate::xns::client::clearinghouse::locate(&a.client, &a.chs, &volume, None).unwrap();
        // Ann's credentials for the volume, from her own Authentication Service.
        let ticket = Conversation::own(&a.chs, &ann, &found, at.host, 0).unwrap();
        Filing::logon(&a.client, at, &found, Identity::Strong(Box::new(ticket))).unwrap()
    };
    let mut f = logon();
    let refused = f.open("Reports").and_then(|d| f.list(d, &[]));
    assert!(refused.is_err(), "nobody gave Ann access: {refused:?}");
    f.logoff();
    a.chs.add_member(&group, property::MEMBERS, &ann).unwrap();
    soon("a group changed at one lets its members in at the other", || {
        let mut f = logon();
        let got = f.open("Reports").and_then(|d| f.list(d, &[]));
        f.logoff();
        got.is_ok()
    });
}

/// As a workstation goes about it: the alias's entry gives the volume's own
/// name and where it is, and the volume is logged on to by that name.
#[test]
fn a_volume_is_found_by_its_alias_and_logged_on_to_from_another_server() {
    use crate::xns::authentication::Conversation;
    use crate::xns::client::clearinghouse::locate;
    use crate::xns::client::filing::{Filing, Identity};
    let hub = hub();
    let a = first("alias-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = another("alias-b", &hub, "Two:PARC:Xerox", "Blue", &[Service::File]);
    let (aqua, alias, blue) = (name("Aqua:PARC:Xerox"), name("Installation Server:PARC:Xerox"), name("Blue:PARC:Xerox"));
    for v in ["Aqua:PARC:Xerox", "Teal:PARC:Xerox"] {
        b.fs.create(v).unwrap();
        b.fs.set_state(v, crate::volumes::State::Online).unwrap();
        b.fs.add_drawer(v, &format!("On {}", &v[..4]), "Blue:PARC:Xerox", 0).unwrap();
    }
    b.refresh_services();
    soon("the Clearinghouse has the volume", || a.chs.retrieve_item(&aqua, property::FILE_SERVICE).is_ok());
    assert!(locate(&b.client, &b.chs, &alias, None).is_none());
    a.chs.create_alias(&alias, &aqua).unwrap();

    let (found, at) = locate(&b.client, &b.chs, &alias, None).unwrap();
    assert_eq!((found.to_string().as_str(), at.host), ("Aqua:PARC:Xerox", b.processor()));
    let ticket = Conversation::own(&a.chs, &blue, &found, at.host, 0).unwrap();
    let mut f = Filing::logon(&a.client, at, &found, Identity::Strong(Box::new(ticket))).unwrap();
    assert!(f.open("On Aqua").is_ok() && f.open("On Teal").is_err(), "the volume the alias is of, not the other");
    f.logoff();

    a.chs.delete_alias(&alias).unwrap();
    soon("a deleted alias finds nothing", || locate(&b.client, &b.chs, &alias, None).is_none());
}

#[test]
fn a_document_is_printed_on_another_servers_printer_by_its_name() {
    let hub = hub();
    let a = first("print-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse, Service::Print]);
    let b = another("print-b", &hub, "Two:KSP:Fuji Xerox", "Blue:PARC:Xerox", &[Service::Print]);
    let printer = name("Kiku:KSP:Fuji Xerox");
    b.add_printer(&printer.to_string(), "").unwrap();
    b.refresh_services();
    b.spool.set_printing(&printer.to_string(), &crate::print::spooler::Switch::Stopped { by: "Test".into(), reason: "Test".into() }).unwrap();
    soon("the printer is known at the Clearinghouse", || a.chs.retrieve_item(&printer, property::PRINT_SERVICE).is_ok());
    let (_, at) = crate::xns::client::clearinghouse::locate(&a.client, &a.chs, &printer, None).unwrap();
    a.add_printer("Aspen:PARC:Xerox", "").unwrap();
    let id = a.spool.submit("Aspen:PARC:Xerox", b"Interpress/Xerox/3.0 ", "Memo", "Blue", 1).unwrap();
    let memo = a.spool.document(id).unwrap().unwrap();
    crate::xns::client::printing::print(&a.client, at, &mut b"Interpress/Xerox/3.0 ".to_vec().into(), &memo).unwrap();
    assert_eq!(b.spool.documents(&printer.to_string(), false).unwrap().len(), 1);
}

#[test]
fn two_servers_on_two_networks_joined_by_a_circuit_share_logon_files_and_mail() {
    use crate::irs::{Circuit, State};
    use crate::mail::routing::{Recipient, Report};
    use crate::xns::authentication::Conversation;
    use crate::xns::client::filing::{Filing, Identity};
    use crate::xns::mail::routing;
    let (here, there) = (hub(), hub());
    let runs = [Service::Clearinghouse, Service::File, Service::Mail, Service::InternetworkRouting];
    let a = first_on(1050, "circuit-a", &here, "One:PARC:Xerox", &runs);
    let b = first_on(2060, "circuit-b", &there, "Two:OSBU North:Xerox", &runs);
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let line = |s: &Server, line: String| {
        let id = s.irs.put(&Circuit { description: "Line".into(), line, ..Circuit::default() }).unwrap();
        s.irs.start(&s.irs.circuit(id).unwrap().unwrap()).unwrap();
        id
    };
    let (answering, calling) = (line(&b, format!(":{port}")), line(&a, format!("127.0.0.1:{port}")));
    let reached = || a.irs.routes().len() == 1 && b.irs.routes().len() == 1;
    soon("each knows the way to the other's network", reached);

    let (blue, ann, bob) = (name("Blue:PARC:Xerox"), name("Ann:PARC:Xerox"), name("Bob:OSBU North:Xerox"));
    join(&b, Admin { name: &blue, password: PASSWORD }).unwrap();
    crate::xns::add_user(&a.chs, &ann, "secret", None, "").unwrap();
    crate::xns::add_user(&b.chs, &bob, "secret", None, "").unwrap();
    soon("users of either log on at both", || a.chs.check_password(&bob, "secret") && b.chs.check_password(&ann, "secret"));

    let volume = name("Aqua:OSBU North:Xerox");
    b.fs.create(&volume.to_string()).unwrap();
    b.fs.set_state(&volume.to_string(), crate::volumes::State::Online).unwrap();
    b.fs.add_drawer(&volume.to_string(), "Reports", &ann.to_string(), 0).unwrap();
    b.refresh_services();
    soon("the volume is known across the circuit", || a.chs.retrieve_item(&volume, property::FILE_SERVICE).is_ok());
    let opens = || {
        let (found, at) = crate::xns::client::clearinghouse::locate(&a.client, &a.chs, &volume, None)?;
        let ticket = Conversation::own(&a.chs, &ann, &found, at.host, 0)?;
        let mut f = Filing::logon(&a.client, at, &found, Identity::Strong(Box::new(ticket))).ok()?;
        let got = f.open("Reports").and_then(|d| f.list(d, &[]));
        f.logoff();
        got.ok()
    };
    assert!(opens().is_some(), "a drawer opens across the circuit");

    for (s, user) in [(&a, &ann), (&b, &bob)] {
        crate::mail::registration::give(&s.mail, &s.chs, &s.full_name(), user).unwrap();
    }
    soon("where Bob's mailbox is, is known", || crate::mail::registration::servers_of(&a.chs, &bob).len() == 1);
    let router = routing::Router { store: &a.mail, db: &a.chs, here: &a.full_name(), network: Some(&a.client) };
    router.post(routing::Mail { originator: Some(&ann), return_to: Some(&ann), contents_type: 4, optional: &[], parts: &[(5, b"\0\x02Hi".to_vec().into())] }, &[Recipient { name: bob.clone(), id: 1, report: Report::NonDelivery }]).unwrap();
    soon("a message arrives across the circuit", || {
        crate::xns::mail::forward::send_due(&a, crate::store::now_unix() + 300);
        b.mail.deliveries(&bob.to_string()).unwrap().len() == 1
    });

    a.irs.stop(calling);
    soon("the line is down", || !matches!(b.irs.state(answering), State::Up { .. }));
    a.chs.set_password(&ann, "changed").unwrap();
    a.irs.start(&a.irs.circuit(calling).unwrap().unwrap()).unwrap();
    soon("the line is up again", reached);
    soon("what changed meanwhile is taken up", || b.chs.check_password(&ann, "changed"));
}

#[test]
fn a_server_joins_a_system_only_xeroxs_servers_are_in_with_the_password_of_who_administers_it() {
    let hub = hub();
    // What it answers one of its kind is all that is asked of it here.
    let real = first("only-xerox", &hub, "Real:PARC:Xerox", &[Service::Clearinghouse]);
    real.chs.admit_xerox(true).unwrap();
    let ada = name("Ada:PARC:Xerox");
    crate::xns::add_user(&real.chs, &ada, "engine", None, "").unwrap();
    let new = first("joins-xerox", &hub, "Solo:West:Acme", &[Service::Clearinghouse]);
    crate::xns::add_user(&new.chs, &name("Wes:West:Acme"), "saddle", None, "").unwrap();
    let places = find_clearinghouses(&new.client);
    let enter = |me: &Member, brings: &[(String, String)], admin: &str, password: &str| enter_xeroxs(&new.client, &new.chs, &places, me, brings, Admin { name: &name(admin), password }, Clock(0));
    let me = new.member().unwrap();
    let brings = [("Acme".to_string(), "West".to_string())];
    let why = |r: Result<Name, Refused>| r.unwrap_err().to_string();
    assert_eq!(why(enter(&me, &brings, "Blue:PARC:Xerox", "wrong")), "Invalid name and password.");
    assert_eq!(why(enter(&me, &brings, "Ada:PARC:Xerox", "engine")), "Ada:PARC:Xerox is not an administrator of PARC:Xerox.");
    assert_eq!(why(enter(&me, &[("Xerox".into(), "PARC".into())], "Blue:PARC:Xerox", PASSWORD)), "Domain PARC:Xerox is already on that network.");
    let taken = Member { name: name("Real:West:Acme"), ..me.clone() };
    assert_eq!(why(enter(&taken, &brings, "Blue:PARC:Xerox", PASSWORD)), "Real:CHServers:CHServers is already registered in the Clearinghouse.");
    assert!(new.logon("Ada:PARC:Xerox", "engine").is_err() && new.logon("Wes", "saddle").is_ok(), "one not let in is as it was");

    assert_eq!(enter(&me, &brings, "Blue:PARC:Xerox", PASSWORD).unwrap(), name("Real:CHServers:CHServers"));
    new.refresh_services();
    assert!(new.logon("Ada:PARC:Xerox", "engine").is_ok(), "all that system knows is known at once");
    soon("its own users are known to the others", || real.logon("Wes:West:Acme", "saddle").is_ok());
    assert_eq!(real.chs.keepers("Acme", "West"), Some(vec![name("Solo:CHServers:CHServers")]));
    let at = real.chs.retrieve_item(&name("Solo:CHServers:CHServers"), property::ADDRESS_LIST).unwrap().1;
    assert_eq!(crate::xns::client::clearinghouse::read_addresses(&at)[0].host, new.processor());
    new.chs.add_keeper("Xerox", "PARC", &new.full_name()).unwrap();
    // The other is asked again as soon as something changed at the one that asks.
    new.chs.set_password(&ada, "difference").unwrap();
    crate::xns::add_user(&real.chs, &name("Late:PARC:Xerox"), "later1", None, "").unwrap();
    soon("a change there comes here", || new.logon("Late:PARC:Xerox", "later1").is_ok());
    soon("a change here goes there", || real.logon("Ada", "difference").is_ok());
}

#[test]
fn a_new_server_goes_by_the_clock_of_the_network_it_joins() {
    let hub = hub();
    let p = prefix("clock-old");
    let admin = genesis::Admin { name: "Blue".into(), password: PASSWORD.into(), description: String::new() };
    genesis::run(&p, &Genesis { network: 1050, adapter: None, server: "Then:PARC:Xerox".into(), description: String::new(), admin, file_service: "Files".into() }).unwrap();
    p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
    p.set(NETWORK, "NetHub Address", &hub.addr.to_string()).unwrap();
    p.set("Time Service", "Clock Offset", "-29y").unwrap();
    let _then = start(p, &[Service::Clearinghouse, Service::Time]);
    let new = another("clock-new", &hub, "Now:PARC:Xerox", "Blue", &[]);
    assert_eq!(new.profile("Time Service", "Clock Offset"), "-29y");
}
