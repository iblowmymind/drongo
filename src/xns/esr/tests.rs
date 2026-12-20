use super::*;
use crate::xns::clearinghouse::tests::{agent, directory};
use crate::xns::courier::{Call, Dispatch};
use std::sync::Arc;

fn at(host: u8) -> Addr {
    Addr { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, host], socket: 0x4123 }
}

/// What a Server Monitor sends: its name, privileged 3 (ignored), and its
/// own Courier address.
fn monitor(host: u8) -> Recipient {
    let n = Name::new(&format!("Monitor{host}"), "Dunnock", "Xerox");
    Recipient { name: n.clone(), privileged: 3, server_name: n, address: Addr { socket: 5, ..at(host) } }
}

fn args(user: &str, password: &str, entity: Option<u16>, r: Option<&Recipient>) -> Vec<u8> {
    let mut w = Writer::default();
    agent(&mut w, user, password);
    if let Some(e) = entity {
        w.word(e);
    }
    if let Some(r) = r {
        write_recipient(&mut w, r);
    }
    w.done()
}

fn abort(error: u16, problem: u16) -> Outcome {
    Outcome::Abort { error, args: Writer::default().word(problem).done() }
}

/// ListRecipients as nobody: the recipients, after an empty verifier.
fn listed(dir: &Directory, store: &Store, entity: u16) -> Result<Vec<Recipient>, Outcome> {
    match call(dir, store, None, VERSION, RECIPIENTS, &args("", "", Some(entity), None)) {
        Outcome::Return(b) => {
            let mut r = Reader::new(&b);
            assert!(r.words().unwrap().is_empty(), "no verifier for nobody");
            let n = r.word().unwrap();
            Ok((0..n).map(|_| read_recipient(&mut r).unwrap()).collect())
        }
        other => Err(other),
    }
}

#[test]
fn register_takes_the_callers_address_and_sets_privileged_by_the_administrator_check() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    // Tom Sawyer administers the domain; John Smith does not.
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(9)))), Outcome::Return(Vec::new()));
    assert_eq!(call(&dir, &store, Some(at(2)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(2)))), Outcome::Return(Vec::new()));
    let got = listed(&dir, &store, 2).unwrap();
    assert_eq!(got[0], Recipient { privileged: 1, address: Addr { socket: 5, ..at(1) }, ..monitor(9) }, "the connection's net and host, socket 5");
    assert_eq!(got[1], Recipient { privileged: 0, ..monitor(2) });
    let again = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(1))));
    assert_eq!(again, abort(ESR_ERROR, Problem::AlreadyRegistered as u16));
}

#[test]
fn register_and_unregister_need_good_credentials() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    let bad = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "wrong", Some(2), Some(&monitor(1))));
    assert_eq!(bad, abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
    let nobody = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("", "", Some(2), Some(&monitor(1))));
    assert_eq!(nobody, abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("John Smith", "secret", Some(0), Some(&monitor(1)))), abort(ESR_ERROR, Problem::InvalidClientEntityId as u16));
    assert_eq!(call(&dir, &store, None, VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1)))), abort(ESR_ERROR, Problem::InvalidAddress as u16), "no caller's address to keep");
}

#[test]
fn unregister_is_for_the_recipients_own_host_or_an_administrator() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    for h in [1, 2] {
        call(&dir, &store, Some(at(h)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(h))));
    }
    let elsewhere = call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1))));
    assert_eq!(elsewhere, abort(ACCESS_ERROR, Access::AccessRightsInsufficient as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1)))), Outcome::Return(Vec::new()), "from its own host");
    assert_eq!(call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(2)))), Outcome::Return(Vec::new()), "by an administrator");
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(1)))), abort(ESR_ERROR, Problem::NoSuchEventRecipient as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(4), Some(&monitor(1)))), abort(ESR_ERROR, Problem::NoSuchClientEntity as u16));
    assert!(listed(&dir, &store, 2).unwrap().is_empty());
}

#[test]
fn the_lists_take_anyone_and_name_entities_event_types_and_recipients() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    assert_eq!(listed(&dir, &store, 2), Err(abort(ESR_ERROR, Problem::NoSuchClientEntity as u16)));
    assert_eq!(listed(&dir, &store, 7), Err(abort(ESR_ERROR, Problem::InvalidClientEntityId as u16)));
    call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1))));
    let Outcome::Return(b) = call(&dir, &store, None, VERSION, ENTITIES, &args("John Smith", "secret", None, None)) else { panic!("ListEntities returns") };
    assert_eq!(b, Writer::default().word(0).word(1).word(2).done(), "an empty verifier for simple credentials, then [2]");
    let Outcome::Return(b) = call(&dir, &store, None, VERSION, EVENT_TYPES, &args("", "", Some(2), None)) else { panic!("ListEventTypes returns") };
    assert_eq!(b, Writer::default().word(0).word(0).done(), "Drongo reports no event types");
    assert_eq!(call(&dir, &store, None, VERSION, EVENT_TYPES, &args("", "", Some(3), None)), abort(ESR_ERROR, Problem::NoSuchClientEntity as u16));
    assert_eq!(call(&dir, &store, None, VERSION, ENTITIES, &args("Tom Sawyer", "wrong", None, None)), abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
}

#[test]
fn other_procedures_and_versions_are_rejected() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    assert_eq!(call(&dir, &store, None, VERSION, 5, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(&dir, &store, None, VERSION, 12, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(&dir, &store, None, 1, ENTITIES, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 0 }));
}

#[test]
fn the_server_serves_program_139_with_the_connections_address() {
    let mut s = crate::services::Services {
        clearinghouse: true,
        xns_organization: "Xerox".into(),
        xns_domain: "Dunnock".into(),
        accounts: vec![crate::services::Account { on: true, user: "John Smith".into(), password: "secret".into() }],
        ..Default::default()
    };
    let without = crate::xns::Xns::for_services(&s).unwrap();
    let list = Call { tid: 1, program: REGISTRATION, version: VERSION, procedure: ENTITIES, args: args("", "", None, None) };
    assert_eq!(without.programs.call(&list), Outcome::Reject(Reject::NoSuchProgram), "no store, no program");
    let store = Arc::new(Store::memory().unwrap());
    s.esr = Some(store.clone());
    let x = crate::xns::Xns::for_services(&s).unwrap();
    let register = Call { tid: 2, program: REGISTRATION, version: VERSION, procedure: REGISTER, args: args("John Smith", "secret", Some(2), Some(&monitor(9))) };
    let caller = crate::xns::Caller { programs: x.programs.as_ref(), from: at(4) };
    assert_eq!(caller.call(&register), Outcome::Return(Vec::new()));
    // Nobody administers this database yet (Genesis), so anyone is privileged.
    assert_eq!(store.recipients(2).unwrap(), vec![Recipient { privileged: 1, address: Addr { socket: 5, ..at(4) }, ..monitor(9) }]);
    assert!(matches!(caller.call(&list), Outcome::Return(_)));
}
