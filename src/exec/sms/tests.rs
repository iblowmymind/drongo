use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-sms-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    srv.chs.create_object(&crate::chs::Name::new("Ann Admin", "Drongo", "Xerox")).unwrap();
    srv
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn a_server_is_added_with_the_users_told_of_it_listed_and_removed() {
    let srv = server("add");
    let out = run(&srv, "server monitor\radd monitored server\rNowhere\r\rAnn Admin\rn\r\ry\rDrongo\r20\rAnn Admin\ry\rDrongo\ry\rNobody\rn\r\r\rlist monitored servers\r");
    assert!(out.contains("Cannot find \"Nowhere\" in the Clearinghouse."), "{out}");
    assert!(out.contains("Cannot find \"Nobody\" in the Clearinghouse."), "{out}");
    assert!(!out.contains("register failed"), "{out}");
    let here = srv.courier_address();
    let place = format!("Drongo:Drongo:Xerox (Net 0-001,  Processor {})", crate::exec::format::processor(here.host));
    assert!(out.contains(&format!("{place} *\n")), "a star says it is registered with: {out}");
    // Monitoring itself, the server registered with its own ESR.
    let mine = srv.esr.recipients(2).unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!((mine[0].server_name.to_string(), mine[0].address), ("Drongo:Drongo:Xerox".to_string(), here));
    let out = run(&srv, "server monitor\rlist remote server's event recipients\rDrongo\r");
    assert!(out.contains(&format!("{place}\nTotal SMS Event Recipients: 1")), "{out}");
    let out = run(&srv, "server monitor\rshow server monitor configuration\rlist user notifications\rDrongo\r");
    assert!(out.contains(&format!("[{place}] *\n        Sampling rate (in minutes): 20\n        User's name: Ann Admin:Drongo:Xerox\n        Workstation address: {place}\n")), "{out}");
    assert!(out.contains("\nAnn Admin:Drongo:Xerox\n"), "{out}");
    let out = run(&srv, "server monitor\rremove user notification\rDrongo\rAnn Admin\ry\ry\rlist user notifications\rDrongo\r");
    assert!(out.contains("No user notification."), "{out}");
    let out = run(&srv, "server monitor\rremove monitored server\rDrongo\ry\ry\rlist monitored servers\r");
    assert!(out.contains("This Server Monitor does not have a configuration of servers to monitor."), "{out}");
    assert!(srv.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn a_server_none_of_whose_users_are_known_is_not_added() {
    let srv = server("no-users");
    let out = run(&srv, "server monitor\radd monitored server\rDrongo\r\rNobody\rn\r\r\r");
    assert!(out.contains("Cannot find \"Nobody\" in the Clearinghouse."), "{out}");
    assert!(srv.sms.servers().unwrap().is_empty());
}

#[test]
fn the_server_monitors_commands_are_there_only_while_it_is_started() {
    let srv = server("started");
    const NONE: &str = "This Server Monitor does not have a configuration of servers to monitor.";
    let out = run(&srv, "server monitor\rstop\rlist monitored servers\r");
    assert!(out.contains("This Server Monitor is now stopped.") && !out.contains(NONE), "{out}");
    let out = run(&srv, "server monitor\rstart\r\rlist monitored servers\r");
    let (start, list) = out.split_once("This Server Monitor is now started.").unwrap();
    assert!(start.ends_with(&format!("Starting Server Monitor with local configuration.\n{NONE}\n")), "{out}");
    assert!(list.contains(NONE), "{out}");
}

fn lark(host: u8) -> crate::sms::Watched {
    crate::sms::Watched { name: "Lark:Drongo:Xerox".into(), net: 1, host: [0, 0, 0xAA, 0, 0, host], rate: 15 }
}

fn goes_down(srv: &Server, w: &crate::sms::Watched) -> crate::sms::Change {
    srv.sms.polled(w, Some(0), 0);
    srv.sms.polled(w, None, 900);
    srv.sms.polled(w, None, 1200).unwrap()
}

fn told(server: &crate::sms::Watched, user: &str, workstation: Option<crate::sms::Workstation>) -> crate::sms::Notification {
    crate::sms::Notification { server: server.name.clone(), user: user.into(), workstation }
}

fn log(srv: &Server) -> Vec<(String, String)> {
    let c = srv.prefix.config.lock();
    let mut q = c.prepare("SELECT source, message FROM log").unwrap();
    let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect();
    v
}

#[test]
fn a_change_of_state_is_mailed_to_the_users_with_a_mailbox() {
    let srv = server("mail");
    let w = lark(1);
    srv.sms.add(&w).unwrap();
    srv.mail.add_mailbox("Ann Admin:Drongo:Xerox").unwrap();
    srv.sms.add_notification(&told(&w, "Ann Admin:Drongo:Xerox", None)).unwrap();
    srv.sms.add_notification(&told(&w, "Nobody:Drongo:Xerox", None)).unwrap();
    let c = goes_down(&srv, &w);
    srv.notify_monitor_change(&c);
    let got = srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let m = &got[0].message;
    assert_eq!(m.contents_type, crate::mail::heading::STANDARD_MESSAGE);
    let h = crate::mail::format::Heading::decode(&srv.mail.part(m, 0).unwrap());
    assert_eq!(h.subject, "Lark:Drongo:Xerox is unavailable.");
    let body = String::from_utf8_lossy(&srv.mail.content(m, &[1]).unwrap().whole()).into_owned();
    assert!(body.contains(&c.text()), "{body}");
    let said = |what: String| assert!(log(&srv).contains(&("Server Monitor Service".to_string(), what.clone())), "{what}: {:?}", log(&srv));
    said(c.long());
    said("Invalid mail recipient: \"Nobody:Drongo:Xerox\"".into());
}

/// The Server Monitor posts through the Mail Service's routing, so a list's
/// members hear too.
#[test]
fn a_change_of_state_is_mailed_to_the_members_of_a_group() {
    let srv = server("mail-group");
    let w = lark(1);
    let crew = crate::chs::Name::new("Crew", "Drongo", "Xerox");
    let ann = crate::chs::Name::new("Ann Admin", "Drongo", "Xerox");
    srv.mail.add_mailbox(&ann.to_string()).unwrap();
    srv.chs.create_object(&crew).unwrap();
    srv.chs.add_group(&crew, crate::chs::property::MEMBERS, std::slice::from_ref(&ann)).unwrap();
    srv.sms.add(&w).unwrap();
    srv.sms.add_notification(&told(&w, "Crew:Drongo:Xerox", None)).unwrap();
    srv.notify_monitor_change(&goes_down(&srv, &w));
    assert_eq!(srv.mail.deliveries(&ann.to_string()).unwrap().len(), 1);
}

#[test]
fn a_user_with_immediate_notification_is_told_on_the_workstation() {
    let a = on_hub("now-a", "Drongo:Drongo:Xerox", "00-00-AA-00-00-3A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = on_hub("now-b", "Daybreak:Drongo:Xerox", "00-00-AA-00-00-3B", Some(hub));
    let w = lark(1);
    a.sms.add(&w).unwrap();
    let at = b.courier_address();
    let workstation = crate::sms::Workstation { name: "Daybreak:Drongo:Xerox".into(), net: u32::from_be_bytes(at.net), host: at.host };
    a.sms.add_notification(&told(&w, "Ann Admin:Drongo:Xerox", Some(workstation))).unwrap();
    let c = goes_down(&a, &w);
    a.notify_monitor_change(&c);
    let heard = log(&b).into_iter().find(|(source, _)| source == "Asynchronous Messages").expect("the workstation heard").1;
    assert!(heard.starts_with("Message for Ann Admin:Drongo:Xerox from net 1,") && heard.ends_with(&c.long()), "{heard}");
}

#[test]
fn a_user_is_added_and_a_rate_changed_only_when_confirmed() {
    let srv = server("confirm");
    let w = lark(1);
    srv.sms.add(&w).unwrap();
    run(&srv, "server monitor\radd user notification\rLark\rAnn Admin\rn\rn\r\r");
    assert!(srv.sms.notifications(&w.name).unwrap().is_empty());
    run(&srv, "server monitor\rchange sampling rate\rLark\r60\rn\r");
    assert_eq!(srv.sms.server(&w.name).unwrap().rate, 15);
    let out = run(&srv, "server monitor\radd user notification\rLark\rAnn Admin\rn\ry\r\rchange sampling rate\rLark\r14\r60\ry\r");
    assert_eq!(srv.sms.notifications(&w.name).unwrap().len(), 1, "{out}");
    assert_eq!(srv.sms.server(&w.name).unwrap().rate, 60, "14 is too low and asked again: {out}");
}

#[test]
fn statistics_are_of_every_server_unless_another_choice_is_made() {
    let srv = server("statistics");
    srv.sms.add(&lark(1)).unwrap();
    srv.sms.add(&crate::sms::Watched { name: "Wren:Drongo:Xerox".into(), ..lark(2) }).unwrap();
    let out = run(&srv, "server monitor\rshow monitored server statistics\r\r");
    assert!(out.contains("        1    Specified monitored server\n        2    All monitored servers\n"), "{out}");
    assert!(out.contains("[Lark:Drongo:Xerox (Net") && out.contains("[Wren:Drongo:Xerox (Net"), "{out}");
    assert!(out.contains("        Down time: since session started\n        Up-down count: 0\n"), "{out}");
    let out = run(&srv, "server monitor\rshow monitored server statistics\r1\rWren\r");
    assert!(!out.contains("[Lark") && out.contains("[Wren:Drongo:Xerox (Net"), "{out}");
}

#[test]
fn a_servers_event_recipients_are_listed_without_monitoring_it() {
    let srv = server("recipients");
    let out = run(&srv, "server monitor\rlist remote server's event recipients\rDrongo\r");
    assert!(out.contains("Total SMS Event Recipients: 0"), "{out}");
}

#[test]
fn a_server_that_was_never_registered_with_is_removed_without_a_call() {
    let srv = server("never");
    let w = lark(1);
    srv.sms.add(&w).unwrap();
    assert_eq!(super::remove_monitored(&srv, &w, None), None, "nothing answers there, and nothing was asked");
    assert!(srv.sms.servers().unwrap().is_empty());
}

#[test]
fn verifying_a_server_does_not_poll_it() {
    let srv = server("verify-only");
    let w = lark(1);
    srv.sms.add(&w).unwrap();
    srv.sms.polled(&w, Some(0), 0);
    let before = srv.sms.record(&w.name);
    let said = super::verify_one(&srv, &w, None);
    assert!(said.starts_with("Verify Lark:Drongo:Xerox failed."), "{said}");
    assert_eq!(srv.sms.record(&w.name), before);
}

#[test]
fn the_backup_location_is_offered_again_and_a_restore_that_fails_starts_with_the_local_configuration() {
    let srv = server("restore");
    let w = lark(1);
    srv.sms.add(&w).unwrap();
    let path = "(Drongo)Nowhere";
    srv.sms.set_backup_location(path).unwrap();
    let out = run(&srv, "server monitor\rstop\rstart\ry\r\ry\r");
    assert!(out.contains(&format!("Backup location:  {path}\nConfirm (Y/N):  y\n")), "{out}");
    assert!(out.contains("Starting Server Monitor with local configuration.\nThis Server Monitor is now started."), "{out}");
    assert_eq!(srv.sms.servers().unwrap(), [w]);
}

#[test]
fn expunging_the_server_monitor_says_what_is_deleted_and_deletes_it() {
    use crate::catalog::Service;
    let d = std::env::temp_dir().join(format!("drongo-sms-expunge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    srv.sms.add(&lark(1)).unwrap();
    srv.sms.set_backup_location("(Drongo)Backups").unwrap();
    let n = Service::ALL.into_iter().position(|s| s == Service::ServerMonitor).unwrap() + 1;
    let out = run(&srv, &format!("expunge service\r{n}\ry\r"));
    assert!(out.contains("Expunging Server Monitor Service.\nDeleting the SMS Server Profile information...\nDeleting the SMS backup configuration...\nServer Monitor Service expunged."), "{out}");
    assert!(srv.sms.servers().unwrap().is_empty() && srv.sms.backup_location().is_empty());
}

fn on_hub(tag: &str, name: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    use crate::prefix::profile::{NETWORK, SERVER};
    let d = std::env::temp_dir().join(format!("drongo-sms-esr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(addr) => {
            p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
            p.set(NETWORK, "NetHub Address", addr).unwrap();
        }
        None => p.set(NETWORK, "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set(SERVER, "Server Name", name).unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

#[test]
fn verify_registers_with_the_monitored_servers_event_site_registration_and_remove_unregisters() {
    let a = on_hub("a", "Drongo:Drongo:Xerox", "00-00-AA-00-00-2A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = on_hub("b", "Lark:Drongo:Xerox", "00-00-AA-00-00-2B", Some(hub));
    let lark = crate::chs::Name::new("Lark", "Drongo", "Xerox");
    let w = crate::sms::Watched { name: lark.to_string(), net: 1, host: [0, 0, 0xAA, 0, 0, 0x2B], rate: 60 };
    a.sms.add(&w).unwrap();
    let verify = "server monitor\rverify monitored server\r1\rLark\r";
    // A's Clearinghouse has no key for Lark and nobody is logged on: no credentials Lark takes.
    let out = run(&a, verify);
    assert!(out.contains("Verify Lark:Drongo:Xerox failed. Credentials invalid."), "{out}");
    // Once it keeps Lark's key, A calls as itself with strong credentials.
    a.chs.create_object(&lark).unwrap();
    a.chs.set_strong_key(&lark, b.chs.strong_key(&lark)).unwrap();
    let out = run(&a, verify);
    assert!(out.contains("Verified Lark:Drongo:Xerox."), "{out}");
    let got = b.esr.recipients(2).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].name.to_string(), got[0].privileged, got[0].address), ("Drongo:Drongo:Xerox".to_string(), 1, a.courier_address()), "privileged: Lark is in Genesis");
    let out = run(&a, verify);
    assert!(out.contains("Server is already verified."), "{out}");
    let out = run(&a, "server monitor\rlist remote server's event recipients\rLark\r");
    assert!(out.contains(&format!("Drongo:Drongo:Xerox (Net 0-001,  Processor {})", crate::exec::format::processor(a.courier_address().host))), "{out}");
    assert!(out.contains("Total SMS Event Recipients: 1"), "{out}");
    let out = run(&a, "server monitor\rdelete remote server's event recipient\rLark\r1\r");
    assert!(out.contains("Done"), "{out}");
    assert!(b.esr.recipients(2).unwrap().is_empty());
    let out = run(&a, "server monitor\rlist remote server's event recipients\rLark\r");
    assert!(out.contains("Total SMS Event Recipients: 0"), "{out}");
    let out = run(&a, "server monitor\rdelete remote server's event recipient\rLark\r");
    assert!(out.contains("There are no SMS Event Recipients."), "{out}");
    run(&a, verify);
    assert_eq!(b.esr.recipients(2).unwrap().len(), 1);
    let out = run(&a, "server monitor\rremove monitored server\rLark\ry\ry\r");
    assert!(!out.contains("unregister failed"), "{out}");
    assert!(b.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn a_failed_call_says_what_the_server_monitor_says() {
    use crate::xns::esr::Failure;
    assert_eq!(super::failure_text(&Failure::Error { error: 1, problem: 4 }), "Too many event recipients.");
    assert_eq!(super::failure_text(&Failure::Error { error: 3, problem: 1 }), "Access rights insufficient.");
    assert_eq!(super::failure_text(&Failure::Error { error: 2, problem: 3 }), "Strong key does not exist.");
    assert_eq!(super::failure_text(&Failure::Error { error: 2, problem: 12 }), "Other error reason.");
    assert_eq!(super::failure_text(&Failure::Rejected(1)), "Protocol version mismatch.");
    assert_eq!(super::failure_text(&Failure::Call(crate::xns::client::Error::NoAnswer)), "Unknown error reason.");
}

#[test]
fn a_part_too_long_is_said_with_the_kind_of_name_as_sm_operator_support_says_it() {
    let srv = server("too-long");
    let long = "x".repeat(41);
    let out = run(&srv, &format!("server monitor\radd monitored server\r{long}\r\rAnn Admin\rn\r\r\r"));
    assert!(out.contains("Failed. Server local name is too long."), "{out}");
    assert!(!out.contains(&format!("Failed. {long}")), "{out}");
    let out = run(&srv, &format!("server monitor\radd monitored server\rDrongo:{}\r\rAnn Admin\rn\r\r\r", "d".repeat(21)));
    assert!(out.contains("Failed. Server domain name is too long."), "{out}");
}
