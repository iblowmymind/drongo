use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-its-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let _ = srv.run_service(Service::InteractiveTerminal);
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
fn list_users_shows_each_session_and_who_is_on_it() {
    let srv = server("users");
    let n = srv.its.open_session().unwrap();
    srv.its.set_user(n, Some("John Smith:Drongo:Xerox"));
    let out = run(&srv, "interactive terminal\rlist users\r");
    assert!(out.contains("The name of this ITS is:\nDrongo:Drongo:Xerox\n1 users connected to ITS. ITS is currently started.\n    User John Smith logged on since "), "{out}");
}

#[test]
fn tracing_shows_session_events_at_the_next_prompt_of_the_executive_that_set_it() {
    let srv = server("trace");
    let mut t = Script::typing("interactive terminal\rset tracing\ry\r\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        // The trace is shown before a prompt: an event lands while the
        // session reads its first lines, so run a session after it.
        srv.its.set_tracing(Some(super::mark(&s)));
        let n = srv.its.open_session().unwrap();
        srv.its.note(n, "John Smith:Drongo:Xerox logged on.");
        s.run();
    }
    assert!(t.out.contains(": session 0 created."), "{}", t.out);
    assert!(t.out.contains(": session 0 John Smith:Drongo:Xerox logged on."), "{}", t.out);
}

#[test]
fn only_as_many_sessions_open_as_the_resources_allow() {
    let srv = server("limit");
    srv.its.set_resources(2, 100).unwrap();
    assert!(srv.its.open_session().is_some());
    assert!(srv.its.open_session().is_some());
    assert!(srv.its.open_session().is_none());
    let out = run(&srv, "interactive terminal\rset resources\r3\r50\r");
    assert!(out.contains("configured for 3 users and 50 file pages per user."), "{out}");
    assert!(srv.its.open_session().is_some());
}

#[test]
fn rename_registers_the_service_under_its_new_name_and_takes_it_off_the_server() {
    let srv = server("rename");
    let _ = srv.start_service(Service::InteractiveTerminal);
    let out = run(&srv, "interactive terminal\rrename\rTerminals\rDial-in terminals\ry\r");
    assert!(out.contains("Deleting Clearinghouse entry for: Drongo:Drongo:Xerox\n        Done\n        Service name and description unknown.\n"), "{out}");
    assert!(out.contains("Validating Clearinghouse entry for: Terminals:Drongo:Xerox\n        A new Clearinghouse entry was created.\n        Done\n"), "{out}");
    let n = Name::new("Terminals", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&n, property::INTERACTIVE_TERMINAL_SERVICE).is_ok());
    assert!(srv.chs.retrieve_item(&n, property::ADDRESS_LIST).is_ok());
    let me = Name::new("Drongo", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&me, property::INTERACTIVE_TERMINAL_SERVICE).is_err());
}
