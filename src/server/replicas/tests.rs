use super::*;
use crate::catalog::Service;
use crate::chs::Scope;
use crate::server::peers::tests::{first, hub, name, soon};

/// Tell a server's system of a Clearinghouse outside it, as that one does
/// itself when it is set up: its entry, and the domain it keeps.
fn admit(s: &Server, other: &Server) -> Name {
    s.chs.admit_xerox(true).unwrap();
    let it = clearinghouse_name(&other.full_name());
    s.chs.create_object(&it).unwrap();
    s.chs.add_item(&it, property::ADDRESS_LIST, &crate::xns::address_item(other.courier_address())).unwrap();
    s.chs.add_keeper("Xerox", "PARC", &other.full_name()).unwrap();
    it
}

#[test]
fn two_systems_that_keep_one_domain_take_each_others_changes_as_xeroxs_servers_do() {
    let hub = hub();
    let a = first("xerox-a", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = first("xerox-b", &hub, "Two:PARC:Xerox", &[Service::Clearinghouse]);
    let ada = name("Ada:PARC:Xerox");
    crate::xns::add_user(&a.chs, &ada, "engine", None, "").unwrap();
    let (two, one) = (admit(&a, &b), admit(&b, &a));
    let met = std::cell::RefCell::new(Met::new());
    let in_step = || {
        soon("both are asked without a fault", || round(&b, &one, &mut met.borrow_mut()).is_ok());
    };
    in_step();
    assert!(b.logon("Ada", "engine").is_ok(), "a user comes with the password");
    soon("a server that answers is up", || a.served_by(&Scope::Domain("Xerox".into(), "PARC".into())).contains(&(two.clone(), Reach::Up)));

    a.chs.set_password(&ada, "difference").unwrap();
    in_step();
    assert!(b.logon("Ada", "difference").is_ok() && b.logon("Ada", "engine").is_err());

    a.chs.delete_object(&ada).unwrap();
    in_step();
    assert!(b.chs.lookup(&ada).is_err(), "what is deleted at one is gone at the other");

    a.chs.admit_xerox(false).unwrap();
    assert!(a.chs.xerox_servers().is_empty());
    assert!(round(&b, &one, &mut Met::new()).is_err(), "with the setting off, nobody is answered with a built-in key");
}

/// Services 5.0 has no EnumerateChecksumAndGts, only names and entries.
#[test]
fn what_an_older_clearinghouse_has_is_told_from_its_names_and_entries() {
    let hub = hub();
    let a = first("xerox-c", &hub, "One:PARC:Xerox", &[Service::Clearinghouse]);
    let b = first("xerox-d", &hub, "Two:PARC:Xerox", &[Service::Clearinghouse]);
    crate::xns::add_user(&a.chs, &name("Ada:PARC:Xerox"), "engine", None, "").unwrap();
    let (_, one) = (admit(&a, &b), admit(&b, &a));
    let asked = std::cell::RefCell::new(None);
    soon("it is asked without a fault", || {
        let Ok(mut r) = Replica::open(&b.client, &b.chs, Clock(b.clock_offset()), address(&b.chs, &one).unwrap()) else { return false };
        let got = r.described("Xerox", "PARC").and_then(|new| Ok((new, r.described_by_the_entries("Xerox", "PARC")?))).ok();
        r.close();
        asked.replace(got);
        asked.borrow().is_some()
    });
    let (new, old) = asked.take().unwrap();
    assert!(new.iter().any(|d| d.object.eq_ignore_ascii_case("Ada")));
    assert_eq!(old, new);
}
