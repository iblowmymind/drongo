use super::*;

fn host(name: &str, port: &str, controllers: Vec<Controller>) -> Host {
    Host { family: Family::Ibm3270, name: name.into(), description: "Mainframe".into(), port: port.into(), phone: String::new(), controllers, address: "localhost:23".into() }
}

fn ports(tag: &str) -> Ports {
    let d = std::env::temp_dir().join(format!("drongo-hosts-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Ports::open(&d).unwrap()
}

#[test]
fn hosts_are_kept_with_their_controllers_and_a_default_follows_a_rename() {
    let p = ports("keep");
    let c = Controller { address: 193, xid: "054FD".into(), buffer: 265, ports: 4, access: vec!["Marketing".into(), String::new(), String::new(), String::new()], language: ENGLISH_US };
    p.put_host(None, &host("Dev:Drongo:Xerox", "Sna:Drongo:Xerox", vec![c.clone()])).unwrap();
    assert_eq!(p.hosts(Family::Ibm3270).unwrap()[0].controllers, [c]);
    assert!(p.hosts(Family::Siemens9750).unwrap().is_empty(), "families are kept apart");
    p.set_default_host("Sna:Drongo:Xerox", Family::Ibm3270, "Dev:Drongo:Xerox").unwrap();
    p.put_host(Some("Dev:Drongo:Xerox"), &host("Prod:Drongo:Xerox", "Sna:Drongo:Xerox", vec![Controller::default()])).unwrap();
    assert_eq!(p.default_host("Sna:Drongo:Xerox", Family::Ibm3270).unwrap().as_deref(), Some("Prod:Drongo:Xerox"));
    assert!(p.is_default_host("Prod:Drongo:Xerox").unwrap());
    assert!(p.delete_host("Prod:Drongo:Xerox").unwrap());
    assert!(!p.is_default_host("Prod:Drongo:Xerox").unwrap(), "deleting a host takes its assignment too");
}

#[test]
fn devices_are_numbered_across_a_hosts_controllers() {
    let two = |n| Controller { ports: n, ..Controller::default() };
    let h = host("Dev:Drongo:Xerox", "Sna", vec![two(2), two(3)]);
    let place = |number, controller, port| Place { number, controller, port };
    assert_eq!(h.places(None).unwrap(), [place(0, 0, 0), place(1, 0, 1), place(2, 1, 0), place(3, 1, 1), place(4, 1, 2)]);
}

#[test]
fn a_controllers_name_ends_with_its_number_in_octal() {
    assert_eq!(controller_name("PaloAltoHost#5B"), ("PaloAltoHost", Some(5)));
    assert_eq!(controller_name("Development#301B"), ("Development", Some(193)));
    assert_eq!(controller_name("Development"), ("Development", None));
    // Not a controller number: part of the name.
    for odd in ["Host#", "Host#5", "Host#9B", "Host#400B", "Host#B"] {
        assert_eq!(controller_name(odd), (odd, None));
    }
    let c = |address, ports| Controller { address, ports, ..Controller::default() };
    let h = host("Dev:Drongo:Xerox", "Sna", vec![c(193, 2), c(194, 2)]);
    assert_eq!(h.places(Some(194)).unwrap().iter().map(|p| p.number).collect::<Vec<_>>(), [2, 3]);
    assert_eq!(h.places(Some(195)), None);
}

#[test]
fn emulation_is_kept_per_family_and_a_device_is_had_once() {
    let p = ports("emulation");
    assert!(!p.emulating(Family::Ibm3270));
    p.set_emulating(Family::Ibm3270, true).unwrap();
    assert!(p.emulating(Family::Ibm3270) && !p.emulating(Family::Univac50));
    let s = p.sessions(Family::Ibm3270);
    let stop = s.take("Dev", 1, "Jones", 100).unwrap();
    assert!(s.take("dev", 1, "Smith", 110).is_none());
    assert_eq!(s.active(), 1);
    s.stop();
    assert!(stop.load(Ordering::Relaxed));
    s.give_back("Dev", 1, 160);
    assert_eq!(s.active(), 0);
    // The device keeps its last user, the session's times and the busy
    // reject.
    assert_eq!(s.devices("DEV"), [(1, Device { user: "Jones".into(), start: 100, end: Some(160), busy_rejects: 1 })]);
}

#[test]
fn stored_controllers_out_of_range_are_left_out() {
    let ok = r#"{"address":1,"xid":"","buffer":265,"ports":8,"access":[],"language":8}"#;
    let text = format!(r#"[{ok},{{"address":1,"buffer":20,"ports":8,"language":8}},{{"address":1,"buffer":265,"ports":9,"language":8}},{{"address":1,"buffer":265,"ports":2,"language":99}},7]"#);
    assert_eq!(controllers_from(&text).len(), 1);
    assert!(controllers_from("not json").is_empty());
    assert!(phone_ok("9#5551212*") && !phone_ok("555-1212") && !phone_ok(""));
    assert!(phone_ok(&"5".repeat(50)) && !phone_ok(&"5".repeat(51)));
    assert!(xid_ok("054fd") && !xid_ok("054fg") && !xid_ok("54fd") && !xid_ok("0054fd") && !xid_ok(""));
}

#[test]
fn languages_are_written_in_services_own_numbering() {
    assert_eq!(services_language(ENGLISH_US), 0);
    let at = |name: &str| LANGUAGES.iter().position(|l| *l == name).unwrap() as u8;
    assert_eq!(services_language(at("Austrian")), 1);
    assert_eq!(services_language(at("Danish")), 8);
    assert_eq!(services_language(at("English (UK)")), 25);
    assert_eq!(services_language(at("Japanese (Kanji)")), 26);
    assert!(LANGUAGES.iter().all(|l| SERVICES_LANGUAGES.contains(l)), "the same 27 languages");
    assert_eq!((link_text(link_word(Family::Ibm3270, false)), link_text(link_word(Family::Ibm3270, true)), link_text(link_word(Family::Siemens9750, false))), ("SDLC/SNA", "BSC", "Siemens 8171 Emulation Protocol"));
}

#[test]
fn a_host_becomes_its_ports_default_when_the_port_has_none_and_gives_it_up_when_changed() {
    let p = ports("default");
    let default = |port: &str| p.default_host(port, Family::Ibm3270).unwrap();
    let (one, two) = (host("One", "Sna", vec![Controller::default()]), host("Two", "Sna", vec![Controller::default()]));
    p.put_host(None, &one).unwrap();
    p.put_host(None, &two).unwrap();
    assert_eq!(default("Sna").as_deref(), Some("One"));
    // Changed to another port, it is that one's default and no longer the
    // first's, which takes the next host changed.
    p.put_host(Some("One"), &Host { port: "Bsc".into(), ..one }).unwrap();
    assert_eq!((default("Sna"), default("Bsc").as_deref()), (None, Some("One")));
    p.put_host(Some("Two"), &two).unwrap();
    assert_eq!(default("Sna").as_deref(), Some("Two"));
}
