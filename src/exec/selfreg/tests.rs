use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{self, property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-selfreg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let _ = srv.start_service(Service::InteractiveTerminal);
    srv.chs.create_object(&name("Ada")).unwrap();
    srv.chs.set_item(&name("Ada"), property::USER, &crate::chs::string_item("Ada")).unwrap();
    srv.chs.create_alias(&name("Boss"), &name("Ada")).unwrap();
    srv
}

fn name(object: &str) -> Name {
    Name::new(object, "Drongo", "Xerox")
}

fn rename(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(&format!("interactive terminal\rrename\r{typed}"));
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn a_service_name_that_will_not_do_is_said_to_be_so_and_asked_for_again() {
    let srv = server("again");
    let out = rename(&srv, "Boss\rDial-in\ry\rAda\ry\rn\rTerminals:Nowhere\ry\rTerminals\ry\r");
    assert!(out.contains("Validating Clearinghouse entry for: Boss:Drongo:Xerox\n        Clearinghouse entry already in use as an alias.\n  Enter service name:  Ada\nConfirm? (Y/N):  y\n"), "{out}");
    assert!(out.contains("Clearinghouse entry appears to be in use.\nShould the current entry be overwritten? (Y/N):  n\n  Enter service name:  Terminals:Nowhere\nConfirm? (Y/N):  y\n        Invalid service name.\n"), "{out}");
    assert!(out.contains("  Enter service name:  Terminals\nConfirm? (Y/N):  y\n        A new Clearinghouse entry was created.\n        Done\n"), "{out}");
    assert!(srv.chs.retrieve_item(&name("Terminals"), property::INTERACTIVE_TERMINAL_SERVICE).is_ok());
    assert!(srv.chs.retrieve_item(&name("Ada"), property::ADDRESS_LIST).is_err(), "the user's entry is untouched");
}

#[test]
fn an_entry_in_use_is_overwritten_only_when_sure() {
    let srv = server("sure");
    let out = rename(&srv, "Ada\rDial-in\ry\ry\ry\r");
    assert!(out.contains("overwritten? (Y/N):  y\nAre you sure? (Y/N):  y\n        Existing Clearinghouse entry was updated.\n        Done\n"), "{out}");
    assert!(srv.chs.retrieve_item(&name("Ada"), property::INTERACTIVE_TERMINAL_SERVICE).is_ok());
    assert_eq!(srv.its.name(), Some(("Ada:Drongo:Xerox".into(), "Dial-in".into())));
}

#[test]
fn a_refused_registration_is_told_in_registrations_own_words() {
    let said = |e| super::Refused::Clearinghouse(e).to_string();
    let n = Name::parse("Print Server:Drongo:Xerox", &Name::default());
    assert_eq!(said(chs::Error::Access), "Insufficient access for Clearinghouse operation.");
    assert_eq!(said(chs::Error::Property(chs::PropertyProblem::Missing, n)), "Name not registered with correct property.");
    assert_eq!(said(chs::Error::Other("disk".into())), "Unexpected system error: disk");
}
