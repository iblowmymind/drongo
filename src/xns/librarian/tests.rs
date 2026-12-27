use super::*;
use crate::xns::clearinghouse::tests::{agent, directory};

fn service(tag: &str) -> Service {
    let d = std::env::temp_dir().join(format!("drongo-xlib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store = Arc::new(Store::open(&d).unwrap());
    store.create("Tools").unwrap();
    Service::new(store, directory(), Arc::new(|_| {}))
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
    assert!(locked);
    assert_eq!(ps.iter().map(|p| p.atom).collect::<Vec<_>>(), [CHANGE_TIME, CHECK_OUT_USER]);
    let reason = Property::string(40, 3, "Bug fix");
    let write = |p: u16| {
        call(&s, p, h, |w| {
            w.string("Windows.df");
            write_list(w, std::slice::from_ref(&reason));
        })
    };
    assert_eq!(write(5), verifier_only(), "whoever creates a libject has it checked out");
    assert_eq!(named(&s, 4, h, "Windows.df"), verifier_only(), "procedure 4 checks in");
    // Writing needs a checkout.
    assert_eq!(write(5), abort(error::NOT_LOCKED));
    assert_eq!(named(&s, 3, h, "Windows.df"), verifier_only(), "procedure 3 checks out");
    assert_eq!(named(&s, 3, h, "Windows.df"), abort(error::LOCKED));
    assert_eq!(write(7), verifier_only(), "WriteAndUnlock");
    let (ps, locked) = read(&s, h, "Windows.df");
    assert!(!locked);
    assert_eq!(ps.iter().find(|p| p.atom == CHECK_OUT_USER).and_then(Property::text).as_deref(), Some("Tom Sawyer:Dunnock:Xerox"), "who had it last stays");
    assert!(ps.contains(&reason));
    assert_eq!(named(&s, 4, h, "Windows.df"), abort(error::NOT_LOCKED));
    assert_eq!(named(&s, 1, h, "Windows.df"), verifier_only());
    assert_eq!(named(&s, 1, h, "Windows.df"), abort(error::NO_SUCH_LIBJECT));
}

#[test]
fn only_who_checked_a_libject_out_checks_it_in() {
    let s = service("owner");
    let tom = logon(&s, "Tom Sawyer", "fence");
    let john = logon(&s, "John Smith", "secret");
    named(&s, 0, tom, "A.mesa");
    assert_eq!(named(&s, 4, john, "A.mesa"), abort(error::NOT_YOURS));
    let write = call(&s, 5, john, |w| {
        w.string("A.mesa");
        write_list(w, &[Property::long(40, 1)]);
    });
    assert_eq!(write, abort(error::NOT_YOURS));
    assert_eq!(named(&s, 4, tom, "A.mesa"), verifier_only());
}

#[test]
fn a_write_changes_all_or_nothing_and_never_the_librarians_own_properties() {
    let s = service("write");
    let h = logon(&s, "Tom Sawyer", "fence");
    named(&s, 0, h, "A.mesa");
    let write = |ps: &[Property]| {
        call(&s, 5, h, |w| {
            w.string("A.mesa");
            write_list(w, ps);
        })
    };
    let empty = |atom: u16| Property { atom, choice: Writer::default().word(0).done() };
    assert_eq!(write(&[Property::long(40, 1), Property::string(CHECK_OUT_USER, 6, "Me")]), abort(error::READ_ONLY));
    assert_eq!(write(&[Property::long(40, 1), Property { atom: 41, choice: Writer::default().word(8).done() }]), abort(error::BAD_PROPERTY));
    assert_eq!(read(&s, h, "A.mesa").0.len(), 2, "nothing of a refused write is kept");
    assert_eq!(write(&[Property::long(40, 1), Property::long(41, 2)]), verifier_only());
    assert_eq!(write(&[empty(40)]), verifier_only());
    // What is asked for comes in the order asked, empty where there is none.
    let Outcome::Return(b) = call(&s, 2, h, |w| {
        w.string("A.mesa").word(3).word(41).word(40).word(CHANGE_TIME);
    }) else {
        panic!("read refused")
    };
    let ps = read_list(&mut Reader::new(&b)).unwrap();
    assert_eq!((ps.len(), &ps[0], &ps[1], ps[2].atom), (3, &Property::long(41, 2), &empty(40), CHANGE_TIME));
}

#[test]
fn reading_and_checking_out_at_once_tells_who_had_the_libject_last() {
    let s = service("readlock");
    let tom = logon(&s, "Tom Sawyer", "fence");
    let john = logon(&s, "John Smith", "secret");
    named(&s, 0, tom, "A.mesa");
    named(&s, 4, tom, "A.mesa");
    let take = |h| {
        call(&s, 6, h, |w| {
            w.string("A.mesa").word(1).word(CHECK_OUT_USER);
        })
    };
    let Outcome::Return(b) = take(john) else { panic!("refused") };
    let mut r = Reader::new(&b);
    let ps = read_list(&mut r).unwrap();
    assert_eq!((ps[0].text().as_deref(), r.bool().unwrap()), (Some("Tom Sawyer:Dunnock:Xerox"), true));
    assert_eq!(take(tom), abort(error::LOCKED));
    assert_eq!(read(&s, tom, "A.mesa").0.iter().find(|p| p.atom == CHECK_OUT_USER).and_then(Property::text).as_deref(), Some("John Smith:Dunnock:Xerox"));
}

#[test]
fn version_1_has_its_own_error_numbers_and_no_xstrings() {
    let s = service("v1");
    let h = logon(&s, "Tom Sawyer", "fence");
    named(&s, 0, h, "A.mesa");
    let v1 = |procedure: u16, args: &dyn Fn(&mut Writer)| {
        let mut w = Writer::default();
        w.word(h[0]).word(h[1]).word(h[2]).word(0);
        args(&mut w);
        s.call(1, procedure, &w.done())
    };
    assert_eq!(v1(0, &|w| {
        w.string("a.MESA");
    }), abort(14));
    assert_eq!(v1(1, &|w| {
        w.string("None");
    }), abort(13));
    let Outcome::Return(b) = v1(2, &|w| {
        w.string("A.mesa").word(1).word(CHECK_OUT_USER);
    }) else { panic!("refused") };
    assert_eq!(read_list(&mut Reader::new(&b)).unwrap(), [Property::string(CHECK_OUT_USER, 3, "Tom Sawyer:Dunnock:Xerox")]);
    call(&s, 5, h, |w| {
        w.string("A.mesa");
        write_list(w, &[Property::string(40, 6, "x")]);
    });
    assert_eq!(v1(2, &|w| {
        w.string("A.mesa").word(0);
    }), abort(18), "an XString property can't be told in version 1");
}

#[test]
fn of_many_who_check_a_libject_out_at_once_one_has_it() {
    let s = service("race");
    let h = logon(&s, "Tom Sawyer", "fence");
    named(&s, 0, h, "A.mesa");
    for _ in 0..20 {
        assert_eq!(named(&s, 4, h, "A.mesa"), verifier_only());
        let had = std::thread::scope(|t| {
            let all: Vec<_> = (0..4).map(|_| t.spawn(|| matches!(named(&s, 3, h, "A.mesa"), Outcome::Return(_)))).collect();
            all.into_iter().map(|j| j.join().unwrap()).filter(|got| *got).count()
        });
        assert_eq!(had, 1);
    }
}

#[test]
fn an_idle_session_makes_way_when_all_are_in_use() {
    let s = service("sessions");
    let first = logon(&s, "Tom Sawyer", "fence");
    for _ in 1..MAX_SESSIONS {
        logon(&s, "Tom Sawyer", "fence");
    }
    let mut w = Writer::default();
    w.string("Tools");
    agent(&mut w, "Tom Sawyer", "fence");
    let args = w.done();
    assert_eq!(s.call(2, 8, &args), abort(error::UNAVAILABLE));
    if let Some(Some(o)) = s.sessions.lock().unwrap().first_mut() {
        o.used = Instant::now().checked_sub(IDLE + Duration::from_secs(1)).unwrap();
    }
    assert!(matches!(s.call(2, 8, &args), Outcome::Return(_)));
    assert_eq!(named(&s, 0, first, "A"), abort(error::BAD_SESSION));
}

#[test]
fn enumeration_follows_names_patterns_and_checkouts() {
    let s = service("next");
    let tom = logon(&s, "Tom Sawyer", "fence");
    let john = logon(&s, "John Smith", "secret");
    for n in ["Windows.df", "Wisk.df", "WiskSupport.df", "Tools.df"] {
        named(&s, 0, tom, n);
    }
    for n in ["Windows.df", "Wisk.df", "WiskSupport.df"] {
        named(&s, 4, tom, n);
    }
    named(&s, 3, john, "Wisk.df");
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
    assert_eq!(atom(""), 0);
    let name = |a: u16| {
        call(&s, 11, h, |w| {
            w.word(a);
        })
    };
    assert_eq!(name(0), Outcome::Return(Writer::default().string("").word(0).done()));
    assert_eq!(name(reason + 1), abort(error::NO_SUCH_ATOM));
    let long = call(&s, 10, h, |w| {
        w.string(&"x".repeat(250));
    });
    assert_eq!(long, abort(error::LONG_NAME));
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
    s.store.set_writers("Tools", "Tom Sawyer:Dunnock:Xerox").unwrap();
    let h = logon(&s, "Tom Sawyer", "fence");
    assert_eq!(named(&s, 0, h, "A"), verifier_only(), "a user may stand where a group does");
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

#[test]
fn change_time_is_told_by_the_callers_clock() {
    let s = service("star-clock");
    let h = logon(&s, "Tom Sawyer", "fence");
    assert_eq!(named(&s, 0, h, "Windows.df"), verifier_only());
    let star = s.for_caller(&Arc::new(Directory { shift: Shift::seconds(-86_400), ..Directory::clone(&s.dir) }));
    let time = |s: &Service| read(s, h, "Windows.df").0.into_iter().find(|p| p.atom == CHANGE_TIME).unwrap();
    let t = Reader::new(&time(&s).choice[2..]).long().unwrap();
    assert_eq!(time(&star), Property::long(CHANGE_TIME, t - 86_400));
}
