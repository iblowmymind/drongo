use super::*;
use crate::xns::clearinghouse::tests::{agent, directory};

fn service(tag: &str) -> Service {
    let d = std::env::temp_dir().join(format!("drongo-xlib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store = Arc::new(Store::open(&d).unwrap());
    store.create("Tools").unwrap();
    Service::new(store, directory())
}

fn logon(s: &Service, user: &str, password: &str) -> [u16; 3] {
    let mut w = Writer::default();
    w.string("Tools:Dunnock:Xerox");
    agent(&mut w, user, password);
    let Outcome::Return(r) = s.call(2, 8, &w.done()) else { panic!("logon refused") };
    let mut r = Reader::new(&r);
    let h = [r.word().unwrap(), r.word().unwrap(), r.word().unwrap()];
    assert!(r.words().unwrap().is_empty(), "simple credentials: an empty verifier");
    h
}

fn call(s: &Service, procedure: u16, h: [u16; 3], args: impl FnOnce(&mut Writer)) -> Outcome {
    let mut w = Writer::default();
    w.word(h[0]).word(h[1]).word(h[2]).word(0);
    args(&mut w);
    s.call(2, procedure, &w.done())
}

fn named(s: &Service, procedure: u16, h: [u16; 3], libject: &str) -> Outcome {
    call(s, procedure, h, |w| {
        w.string(libject);
    })
}

fn verifier_only() -> Outcome {
    Outcome::Return(Writer::default().word(0).done())
}

/// Read every property: the list, then whether it is checked out.
fn read(s: &Service, h: [u16; 3], libject: &str) -> (Vec<Property>, bool) {
    let Outcome::Return(b) = call(s, 2, h, |w| {
        w.string(libject).word(0);
    }) else {
        panic!("read refused")
    };
    let mut r = Reader::new(&b);
    let ps = read_list(&mut r).unwrap();
    (ps, r.bool().unwrap())
}

#[test]
fn a_libject_is_created_checked_out_written_and_checked_in_over_courier() {
    let s = service("cycle");
    let h = logon(&s, "Tom Sawyer", "fence");
    assert_eq!(named(&s, 0, h, "Windows.df"), verifier_only());
    assert_eq!(named(&s, 0, h, "windows.DF"), abort(error::EXISTS));
    let (ps, locked) = read(&s, h, "Windows.df");
    assert!(!locked);
    assert_eq!(ps.iter().map(|p| p.atom).collect::<Vec<_>>(), [CHANGE_TIME, CHECK_OUT_USER]);
    // Writing needs a checkout.
    let reason = Property::string(40, 3, "Bug fix");
    let write = |p: u16| {
        call(&s, p, h, |w| {
            w.string("Windows.df");
            write_list(w, std::slice::from_ref(&reason));
        })
    };
    assert_eq!(write(5), abort(error::NOT_LOCKED));
    assert_eq!(named(&s, 4, h, "Windows.df"), verifier_only());
    assert_eq!(named(&s, 4, h, "Windows.df"), abort(error::LOCKED));
    assert_eq!(write(7), verifier_only(), "WriteAndUnlock");
    let (ps, locked) = read(&s, h, "Windows.df");
    assert!(!locked);
    assert_eq!(ps.iter().find(|p| p.atom == CHECK_OUT_USER).and_then(Property::text).as_deref(), Some("Tom Sawyer:Dunnock:Xerox"), "who had it last stays");
    assert!(ps.contains(&reason));
    assert_eq!(named(&s, 3, h, "Windows.df"), abort(error::NOT_LOCKED));
    assert_eq!(named(&s, 1, h, "Windows.df"), verifier_only());
    assert_eq!(named(&s, 1, h, "Windows.df"), abort(error::NO_SUCH_LIBJECT));
}

#[test]
fn only_who_checked_a_libject_out_checks_it_in() {
    let s = service("owner");
    let tom = logon(&s, "Tom Sawyer", "fence");
    let john = logon(&s, "John Smith", "secret");
    named(&s, 0, tom, "A.mesa");
    assert_eq!(named(&s, 4, tom, "A.mesa"), verifier_only());
    assert_eq!(named(&s, 3, john, "A.mesa"), abort(error::NOT_YOURS));
    assert_eq!(named(&s, 3, tom, "A.mesa"), verifier_only());
}

#[test]
fn enumeration_follows_names_patterns_and_checkouts() {
    let s = service("next");
    let tom = logon(&s, "Tom Sawyer", "fence");
    let john = logon(&s, "John Smith", "secret");
    for n in ["Windows.df", "Wisk.df", "WiskSupport.df", "Tools.df"] {
        named(&s, 0, tom, n);
    }
    named(&s, 4, john, "Wisk.df");
    named(&s, 4, tom, "Tools.df");
    let all = |pattern: &str, condition: u16, user: &str| {
        let mut out = Vec::new();
        let mut after = String::new();
        loop {
            let Outcome::Return(b) = call(&s, 12, tom, |w| {
                w.string(&after).string(pattern).word(condition).string(user);
            }) else {
                panic!("next refused")
            };
            let n = Reader::new(&b).string().unwrap();
            if n.is_empty() {
                return out;
            }
            out.push(n.clone());
            after = n;
        }
    };
    assert_eq!(all("Wi*", 0, ""), ["Windows.df", "Wisk.df", "WiskSupport.df"]);
    assert_eq!(all("", 1, ""), ["Tools.df", "Wisk.df"]);
    assert_eq!(all("*", 2, "John Smith:Dunnock:Xerox"), ["Wisk.df"]);
    assert_eq!(all("W##k*", 0, ""), ["Wisk.df", "WiskSupport.df"]);
}

#[test]
fn atoms_name_properties_and_sessions_are_checked() {
    let s = service("atoms");
    let h = logon(&s, "Tom Sawyer", "fence");
    let atom = |name: &str| {
        let Outcome::Return(b) = call(&s, 10, h, |w| {
            w.string(name);
        }) else {
            panic!("atom refused")
        };
        Reader::new(&b).word().unwrap()
    };
    assert_eq!(atom("CheckOutUser"), CHECK_OUT_USER);
    let reason = atom("reason");
    assert_eq!(atom("Reason"), reason, "names are matched without regard to case");
    let Outcome::Return(b) = call(&s, 11, h, |w| {
        w.word(reason);
    }) else {
        panic!("name refused")
    };
    assert_eq!(Reader::new(&b).string().unwrap(), "reason");
    assert_eq!(call(&s, 9, h, |_| {}), Outcome::Return(Vec::new()), "Logoff");
    assert_eq!(named(&s, 0, h, "X"), abort(error::BAD_SESSION));
}

#[test]
fn logon_checks_the_database_and_its_groups() {
    let s = service("logon");
    let mut w = Writer::default();
    w.string("Nothing");
    agent(&mut w, "Tom Sawyer", "fence");
    assert_eq!(s.call(2, 8, &w.done()), abort(error::NO_SUCH_DATABASE));
    let mut w = Writer::default();
    w.string("Tools");
    agent(&mut w, "Tom Sawyer", "wrong");
    assert_eq!(s.call(2, 8, &w.done()), abort(error::AUTHENTICATION));
    s.store.set_writers("Tools", "Writers:Dunnock:Xerox").unwrap();
    s.store.set_readers("Tools", "Readers:Dunnock:Xerox").unwrap();
    let mut w = Writer::default();
    w.string("Tools");
    agent(&mut w, "Tom Sawyer", "fence");
    assert_eq!(s.call(2, 8, &w.done()), abort(error::ACCESS_DENIED));
    s.store.set_readers("Tools", "*").unwrap();
    let h = logon(&s, "Tom Sawyer", "fence");
    assert_eq!(named(&s, 0, h, "A"), abort(error::ACCESS_DENIED), "a reader cannot create");
    s.store.set_strong("Tools", true).unwrap();
    let mut w = Writer::default();
    w.string("Tools");
    agent(&mut w, "Tom Sawyer", "fence");
    assert_eq!(s.call(2, 8, &w.done()), abort(error::STRONG_REQUIRED));
}

#[test]
fn property_lists_of_any_bytes_are_read_or_refused() {
    for b in [vec![], vec![0xff; 7], vec![0, 1, 0, 1, 0, 2, 0xff, 0xff], vec![0, 0, 0, 200], vec![0, 1, 0, 1, 0, 9, 0, 3, 0, 5]] {
        let _ = read_list(&mut Reader::new(&b));
        let _ = decode(&b);
    }
    let p = Property::string(7, 7, "x");
    assert!(Property::read(&mut Reader::new(&Writer::default().word(7).word(7).word(1).string("x").done())).is_ok());
    assert_ne!(p.choice, Vec::<u8>::new());
}
