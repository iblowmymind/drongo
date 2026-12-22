use super::*;

pub(crate) fn recipient(host: u8, privileged: u16) -> Recipient {
    let name = Name::new(&format!("S{host}"), "Dunnock", "Xerox");
    Recipient { name: name.clone(), privileged, server_name: name, address: Addr { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, host], socket: 5 } }
}

fn problem<T: std::fmt::Debug>(r: Result<T>) -> Problem {
    match r {
        Err(Failed::Problem(p)) => p,
        other => panic!("not one of ESR's problems: {other:?}"),
    }
}

#[test]
fn a_recipient_is_known_by_its_net_and_host_and_kept_in_order() {
    let s = Store::memory().unwrap();
    assert_eq!(problem(s.recipients(2)), Problem::NoSuchClientEntity, "no slot until a register");
    assert_eq!(s.register(2, &recipient(1, 0)).unwrap(), None);
    assert_eq!(s.register(2, &recipient(2, 1)).unwrap(), None);
    let again = Recipient { address: Addr { socket: 0x4001, ..recipient(1, 0).address }, ..recipient(1, 1) };
    assert_eq!(problem(s.register(2, &again)), Problem::AlreadyRegistered, "the socket is not part of the key");
    assert_eq!(s.recipients(2).unwrap(), vec![recipient(1, 0), recipient(2, 1)]);
    assert_eq!(s.find(2, &recipient(2, 0).address).unwrap(), recipient(2, 1));
    s.unregister(2, &recipient(1, 0).address).unwrap();
    assert_eq!(problem(s.unregister(2, &recipient(1, 0).address)), Problem::NoSuchEventRecipient);
    assert_eq!(s.recipients(2).unwrap(), vec![recipient(2, 1)]);
    assert_eq!(s.entities().unwrap(), vec![2], "the slot stays");
}

#[test]
fn recipients_are_listed_by_server_name_whatever_their_letters_size() {
    let s = Store::memory().unwrap();
    let named = |host: u8, object: &str| Recipient { server_name: Name::new(object, "Dunnock", "Xerox"), ..recipient(host, 0) };
    for r in [named(1, "Wren"), named(2, "lark"), named(4, "Robin"), named(3, "Robin")] {
        s.register(2, &r).unwrap();
    }
    let hosts: Vec<u8> = s.recipients(2).unwrap().iter().map(|r| r.address.host[5]).collect();
    assert_eq!(hosts, [2, 3, 4, 1]);
}

#[test]
fn entity_ids_run_1_to_6_and_five_have_slots_at_most() {
    let s = Store::memory().unwrap();
    assert_eq!(problem(s.register(0, &recipient(1, 0))), Problem::InvalidClientEntityId);
    assert_eq!(problem(s.register(7, &recipient(1, 0))), Problem::InvalidClientEntityId);
    assert_eq!(problem(s.recipients(9)), Problem::InvalidClientEntityId);
    for e in [3, 1, 2, 5, 4] {
        s.register(e, &recipient(1, 0)).unwrap();
    }
    assert_eq!(problem(s.register(6, &recipient(1, 0))), Problem::TooManyClientEntities);
    assert_eq!(s.entities().unwrap(), vec![1, 2, 3, 4, 5], "by id, however they were made");
}

#[test]
fn a_full_entity_replaces_its_first_unprivileged_recipient_or_refuses() {
    let s = Store::memory().unwrap();
    for (h, p) in [(1, 1), (2, 0), (3, 1), (4, 0), (5, 1)] {
        s.register(2, &recipient(h, p)).unwrap();
    }
    assert_eq!(s.register(2, &recipient(6, 0)).unwrap(), Some(recipient(2, 0)));
    let hosts: Vec<u8> = s.recipients(2).unwrap().iter().map(|r| r.address.host[5]).collect();
    assert_eq!(hosts, vec![1, 3, 4, 5, 6]);
    assert_eq!(s.register(2, &recipient(7, 1)).unwrap(), Some(recipient(6, 0)));
    assert_eq!(s.register(2, &recipient(8, 1)).unwrap(), Some(recipient(4, 0)));
    assert_eq!(problem(s.register(2, &recipient(9, 1))), Problem::TooManyEventRecipients, "all privileged");
}

#[test]
fn the_recipients_are_kept_on_disk() {
    let d = std::env::temp_dir().join(format!("drongo-esr-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap().register(2, &recipient(1, 1)).unwrap();
    assert_eq!(Store::open(&d).unwrap().recipients(2).unwrap(), vec![recipient(1, 1)]);
    let _ = std::fs::remove_dir_all(&d);
}
