//! Filing 2 and 3, as Services 11.2 answers them (NSFileCourierServerImpl5).

use super::*;

/// A service with the volumes Finance (drawer Ledgers) and Planning (drawer
/// Plans).
fn two_volumes(tag: &str) -> Arc<Service> {
    let base = std::env::temp_dir().join(format!("dunnock-filing-before-four-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let share = |server: &str, drawer: &str| {
        let dir = base.join(server).join(drawer);
        std::fs::create_dir_all(&dir).unwrap();
        Share { server: format!("{server}:Dunnock:Xerox"), volume: drawer.into(), dir }
    };
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    Arc::new(Service::new(Tree::new(vec![share("Finance", "Ledgers"), share("Planning", "Plans")]), ch))
}

fn logon_with(s: &Arc<Service>, v: u16, password: &str) -> Outcome {
    let mut w = Writer::default();
    w.word(0).words(&name_value("John Smith")).words(&[hash(password)]);
    s.call(v, 0, &w.done())
}

fn set_service(s: &Arc<Service>, v: u16, sess: &[u8], volume: &str) -> Outcome {
    let mut w = Writer::default();
    Name::new(volume, "Dunnock", "Xerox").write(&mut w);
    s.call(v, 21, &w.bytes(sess).done())
}

fn names(files: &[Vec<Attribute>]) -> Vec<Vec<u8>> {
    files.iter().map(|f| read_string(&value(f, NAME)).unwrap()).collect()
}

#[test]
fn a_filing_two_or_three_client_logs_on_first_and_names_its_volume_afterwards_once() {
    let s = two_volumes("service");
    for v in [2, 3] {
        assert_eq!(aborted(logon_with(&s, v, "wrong")), (7, vec![0, 0]), "one word, credentialsInvalid");
        let sess = returned(logon_with(&s, v, "secret"));
        assert_eq!(aborted(set_service(&s, v, &sess, "Elsewhere")), (11, vec![0, 4]), "ServiceError [serviceUnknown]");
        returned(set_service(&s, v, &sess, "Planning"));
        assert_eq!(names(&list(&s, v, &sess, 0, &[NAME])), [b"Plans".to_vec()]);
        assert_eq!(aborted(set_service(&s, v, &sess, "Finance")), (12, vec![0, 1]), "SessionError [serviceAlreadySet]");
        // One that asked for something first has the first volume for good.
        let sess = returned(logon_with(&s, v, "secret"));
        assert_eq!(names(&list(&s, v, &sess, 0, &[NAME])), [b"Ledgers".to_vec()]);
        assert_eq!(aborted(set_service(&s, v, &sess, "Planning")), (12, vec![0, 1]));
    }
}

#[test]
fn a_filing_three_open_of_a_volume_id_and_a_name_opens_the_volume_of_that_name() {
    let s = two_volumes("open");
    let volume = |name: &[u8]| [attr(VOLUME_ID, vec![0, 0, 0, 0, 7]), attr(NAME, string_value(name))];
    let sess = returned(logon_with(&s, 3, "secret"));
    assert_eq!(aborted(open(&s, 3, &sess, 0, &volume(b"Elsewhere"))), (6, vec![0, 8]), "AccessError [volumeNotFound]");
    let root = handle(open(&s, 3, &sess, 0, &volume(b"Planning")));
    assert_eq!(names(&list(&s, 3, &sess, root, &[NAME])), [b"Plans".to_vec()]);
    // Elsewhere the volume says nothing of a file.
    let plans = [attr(VOLUME_ID, vec![0; 5]), attr(NAME, string_value(b"Plans")), attr(SYSTEM_ELEMENT, vec![0; 6])];
    assert_ne!(handle(open(&s, 3, &sess, 0, &plans)), 0);
}

#[test]
fn filing_three_tells_a_files_volume_and_machine_and_takes_an_ordering_of_four_words() {
    let (s, _dir) = service("before-four-forms");
    let sess = returned(logon_with(&s, 3, "secret"));
    let d = drawer(&s, 3, &sess);
    for name in [b"A", b"B"] {
        let mut w = Writer::default();
        w.long(d);
        write_sequence(&mut w, &[attr(NAME, string_value(name))]);
        handle(s.call(3, 4, &w.word(0).bytes(&sess).done()));
    }
    // One type that is not asked for by number, then "all".
    let got = get_attributes(&s, 3, &sess, d, &[VOLUME_ID, SYSTEM_ELEMENT, SUBTREE_SIZE_LIMIT]);
    assert_eq!((value(&got, VOLUME_ID).len(), value(&got, SYSTEM_ELEMENT).len()), (5, 6));
    let all = get_attributes(&s, 3, &sess, d, &[ALL]);
    assert_eq!((value(&all, VOLUME_ID), value(&all, SYSTEM_ELEMENT)), (value(&got, VOLUME_ID), value(&got, SYSTEM_ELEMENT)));
    // ordering [name, descending, string], and one with a depth, which
    // there is none of.
    let listed = |scope: &[u16]| {
        let mut w = Writer::default();
        w.long(d).word(1).long(NAME);
        for x in scope {
            w.word(*x);
        }
        s.call(3, 18, &w.word(1).bytes(&sess).done())
    };
    let Some(bulk) = sent(listed(&[1, 3, 0, NAME as u16, 0, 7])) else { panic!("list") };
    assert_eq!(names(&segments(&bulk)), [b"B".to_vec(), b"A".to_vec()]);
    assert_eq!(listed(&[1, 4, 1]), Outcome::Reject(Reject::InvalidArguments));
    // A bad lock: ControlValueError with the problem and the type (lock, 0)
    // in one word.
    let mut w = Writer::default();
    w.long(d).word(1).word(2).word(0x20).bytes(&sess);
    assert_eq!(aborted(s.call(3, 7, &w.done())), (3, vec![0, 2]), "[illegal, access]");
    assert_eq!(s.call(3, 22, &[]), Outcome::Reject(Reject::NoSuchProcedure));
}

#[test]
fn up_to_filing_four_a_new_file_may_be_given_its_size_in_stored_pages() {
    let (s, _dir) = service("before-four-size");
    for v in [3, 4, 5] {
        let sess = if v < 4 { returned(logon_with(&s, v, "secret")) } else { session(&s, v) };
        let d = drawer(&s, v, &sess);
        let mut w = Writer::default();
        w.long(d);
        write_sequence(&mut w, &[attr(NAME, string_value(b"Sized")), attr(STORED_SIZE, long_value(3))]);
        let made = s.call(v, 4, &w.word(0).bytes(&sess).done());
        if v < 5 {
            assert_ne!(handle(made), 0, "version {v}");
        } else {
            assert_eq!(aborted(made).0, 0, "AttributeTypeError");
        }
    }
}
