//! The service over a server's volumes, which it follows as they change.
use super::*;
use crate::volumes::{rights, State, Volumes, DESKTOPS};

const VOLUME: &str = "Dunnock:Dunnock:Xerox";

/// The volumes of a server with one online volume holding "Drawer", John
/// Smith's; Ann Admin administers the domain.
fn volumes(tag: &str) -> Arc<Volumes> {
    let dir = std::env::temp_dir().join(format!("drongo-filing-drawers-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let v = Volumes::open(&dir).unwrap();
    v.create(VOLUME).unwrap();
    v.set_state(VOLUME, State::Online).unwrap();
    v.add_drawer(VOLUME, "Drawer", "John Smith:Dunnock:Xerox", 0).unwrap();
    Arc::new(v)
}

/// The File Service as put on the network, with the server's activity.
fn on_network(activity: &Arc<activity::Activity>) -> Arc<Service> {
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("Ann Admin", "boss"), ("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    Arc::new(Service::new(Tree::new(Vec::new()), ch).with_activity(activity.clone()))
}

fn following(v: &Arc<Volumes>) -> (Arc<activity::Activity>, Arc<Service>) {
    let activity = Arc::new(activity::Activity::following(v.clone()));
    let service = on_network(&activity);
    (activity, service)
}

fn names(s: &Arc<Service>, sess: &[u8]) -> Vec<String> {
    list(s, 5, sess, 0, &[NAME]).iter().map(|a| String::from_utf8(read_string(&value(a, NAME)).unwrap()).unwrap()).collect()
}

fn content(s: &Arc<Service>, sess: &[u8], h: u32) -> Vec<u8> {
    let b = retrieve(s, 5, sess, h);
    b.to_vec()
}

#[test]
fn a_drawer_added_renamed_or_deleted_is_served_at_once_to_those_already_logged_on() {
    let v = volumes("live");
    let (_, s) = following(&v);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let file = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Fence"))], b"whitewash");
    let id = value(&get_attributes(&s, 5, &sess, file, &[FILE_ID]), FILE_ID);
    v.add_drawer(VOLUME, "Another", "John Smith:Dunnock:Xerox", 0).unwrap();
    assert_eq!(names(&s, &sess), ["Another", DESKTOPS, "Drawer"]);
    // The open file stays the one it was, though "Drawer" now comes last.
    let old = v.drawer(VOLUME, "Drawer").unwrap().unwrap();
    assert!(v.change_drawer(VOLUME, "Drawer", &Drawer { name: "Zebra".into(), ..old }).unwrap());
    v.delete_drawer(VOLUME, "Another").unwrap();
    assert_eq!(names(&s, &sess), [DESKTOPS, "Zebra"]);
    assert_eq!(content(&s, &sess, file), b"whitewash");
    assert_eq!(value(&get_attributes(&s, 5, &sess, file, &[FILE_ID]), FILE_ID), id);
}

#[test]
fn sessions_and_open_files_outlast_the_services_being_put_back_on_the_network() {
    let v = volumes("again");
    let (activity, s) = following(&v);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let file = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Fence"))], b"whitewash");
    drop(s);
    let s = on_network(&activity);
    assert_eq!(content(&s, &sess, file), b"whitewash");
    assert_eq!(activity.connections().len(), 1);
}

#[test]
fn taking_a_volume_offline_ends_its_sessions_and_refuses_a_logon() {
    let v = volumes("offline");
    let (activity, s) = following(&v);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    assert!(activity.in_use(VOLUME, "Drawer", Path::new("")));
    assert!(!activity.in_use(VOLUME, DESKTOPS, Path::new("")));
    v.set_state(VOLUME, State::Open).unwrap();
    activity.disconnect(Some(VOLUME));
    assert!(activity.connections().is_empty() && !activity.in_use(VOLUME, "Drawer", Path::new("")));
    // SessionError [tokenInvalid].
    let (error, _) = aborted(close(&s, 5, &sess, d));
    let Outcome::Abort { error: expected, .. } = Fail::Session.outcome(5) else { panic!() };
    assert_eq!(error, expected);
    // ServiceError [serviceUnavailable].
    let Outcome::Abort { error: expected, args } = Fail::Service(ServiceProblem::ServiceUnavailable).outcome(5) else { panic!() };
    assert_eq!(aborted(logon(&s, 5, "secret")), (expected, args));
    v.set_state(VOLUME, State::Online).unwrap();
    let sess = session(&s, 5);
    assert_eq!(names(&s, &sess), [DESKTOPS, "Drawer"]);
}

#[test]
fn a_drawers_access_list_and_page_limit_are_the_same_over_filing_and_in_the_executive() {
    let v = volumes("unified");
    let (_, s) = following(&v);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let list = access_list(&[("John Smith:Dunnock:Xerox", rights::ALL), ("*:Dunnock:Xerox", rights::READ)], false);
    returned(change_attributes(&s, 5, &sess, d, &[attr(ACCESS_LIST, list.clone())]));
    assert_eq!(v.drawer(VOLUME, "Drawer").unwrap().unwrap().access, [("John Smith:Dunnock:Xerox".to_string(), rights::ALL), ("*:Dunnock:Xerox".to_string(), rights::READ)]);
    v.set_access(VOLUME, "Drawer", "*:Dunnock:Xerox", 0).unwrap();
    assert_eq!(value(&get_attributes(&s, 5, &sess, d, &[ACCESS_LIST]), ACCESS_LIST), access_list(&[("John Smith:Dunnock:Xerox", rights::ALL)], false));
    let old = v.drawer(VOLUME, "Drawer").unwrap().unwrap();
    v.change_drawer(VOLUME, "Drawer", &Drawer { page_limit: 3, ..old }).unwrap();
    assert_eq!(value(&get_attributes(&s, 5, &sess, d, &[SUBTREE_SIZE_LIMIT]), SUBTREE_SIZE_LIMIT), long_value(3 * 512));
}

#[test]
fn an_administrator_makes_renames_and_deletes_a_drawer_from_a_workstation_and_no_one_else_may() {
    let v = volumes("admin");
    let (_, s) = following(&v);
    let create = |sess: &[u8], name: &[u8]| {
        let root = handle(open(&s, 5, sess, 0, &[attr(FILE_ID, tree::ROOT_ID.to_vec())]));
        let mut w = Writer::default();
        w.long(root);
        write_sequence(&mut w, &[attr(NAME, string_value(name)), attr(IS_DIRECTORY, bool_value(true)), attr(TYPE, long_value(4098)), attr(DRAWER_OWNER, string_value(b"John Smith:Dunnock:Xerox"))]);
        w.word(0).bytes(sess);
        s.call(5, 4, &w.done())
    };
    let delete = |sess: &[u8], h: u32| {
        let mut w = Writer::default();
        w.long(h).bytes(sess);
        s.call(5, 5, &w.done())
    };
    let user = session(&s, 5);
    // AccessError [accessRightsInsufficient].
    assert_eq!(aborted(create(&user, b"Plans")), (6, vec![0, 0]));
    assert_eq!(aborted(delete(&user, drawer(&s, 5, &user))), (6, vec![0, 0]));
    let admin = returned(logon_as(&s, 5, "Ann Admin", "boss"));
    let h = handle(create(&admin, b"Plans"));
    assert_eq!(v.drawer(VOLUME, "Plans").unwrap().unwrap().owner, "John Smith:Dunnock:Xerox");
    // InsertionError [fileNotUnique].
    let Outcome::Abort { error, args } = Fail::Insertion(InsertionProblem::FileNotUnique).outcome(5) else { panic!() };
    assert_eq!(aborted(create(&admin, b"plans")), (error, args));
    returned(change_attributes(&s, 5, &admin, h, &[attr(NAME, string_value(b"Schemes"))]));
    assert!(v.drawer(VOLUME, "Plans").unwrap().is_none() && v.drawer_dir(VOLUME, "Schemes").is_dir());
    returned(delete(&admin, h));
    assert!(v.drawer(VOLUME, "Schemes").unwrap().is_none() && !v.dir(VOLUME).join("Schemes").exists());
    let desktops = handle(open(&s, 5, &admin, 0, &[attr(NAME, string_value(DESKTOPS.as_bytes()))]));
    assert_eq!(aborted(delete(&admin, desktops)), (6, vec![0, 0]));
}

#[test]
fn a_volume_keeps_one_desktop_of_a_name_and_its_user_may_change_and_delete_it() {
    let v = volumes("desktops");
    let (_, s) = following(&v);
    let sess = session(&s, 5);
    let desktops = handle(open(&s, 5, &sess, 0, &[attr(NAME, string_value(DESKTOPS.as_bytes()))]));
    let create = || {
        let mut w = Writer::default();
        w.long(desktops);
        write_sequence(&mut w, &[attr(NAME, string_value(b"John Smith")), attr(IS_DIRECTORY, bool_value(true))]);
        w.word(0).bytes(&sess);
        s.call(5, 4, &w.done())
    };
    let h = handle(create());
    let Outcome::Abort { error, args } = Fail::Insertion(InsertionProblem::FileNotUnique).outcome(5) else { panic!() };
    assert_eq!(aborted(create()), (error, args));
    store(&s, 5, &sess, h, &[attr(NAME, string_value(b"Memo"))], b"text");
    let mut w = Writer::default();
    w.long(h).bytes(&sess);
    returned(s.call(5, 5, &w.done()));
    assert!(v.desktops(VOLUME).is_empty());
}

/// The lines the server log is given.
fn logged(activity: &activity::Activity) -> Arc<std::sync::Mutex<Vec<String>>> {
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let to = lines.clone();
    activity.refused.log.set(Arc::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
    lines
}

#[test]
fn a_refused_request_is_logged_with_who_asked_what_and_why_and_a_missing_file_is_not() {
    let v = volumes("refused");
    let (activity, s) = following(&v);
    let lines = logged(&activity);
    let told = || std::mem::take(&mut *lines.lock().unwrap());
    let call = |procedure, sess: &[u8], h: u32, rest: &[u16]| {
        let mut w = Writer::default();
        w.long(h);
        for r in rest {
            w.word(*r);
        }
        s.call(5, procedure, &w.bytes(sess).done())
    };
    let sess = session(&s, 5);
    let admin = returned(logon_as(&s, 5, "Ann Admin", "boss"));
    let d = drawer(&s, 5, &sess);
    let file = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Fence"))], b"whitewash");
    aborted(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"No Such File"))]));
    assert!(told().is_empty(), "ordinary work");

    let theirs = handle(open(&s, 5, &admin, 0, &[attr(PATHNAME, string_value(b"Drawer/Fence"))]));
    aborted(call(5, &sess, file, &[]));
    assert_eq!(told(), ["John Smith:Dunnock:Xerox was refused deleting \"Drawer/Fence\" on Dunnock:Dunnock:Xerox: the file is in use."]);
    returned(close(&s, 5, &admin, theirs));

    // A read is refused; tried again, it is not written again.
    v.set_access(VOLUME, "Drawer", "John Smith:Dunnock:Xerox", 0).unwrap();
    for _ in 0..3 {
        aborted(call(13, &sess, file, &[1]));
    }
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Plans"))]);
    aborted(s.call(5, 4, &w.word(0).bytes(&sess).done()));
    // Deserialize, as GlobalView copies a document to a drawer: no name.
    aborted(call(16, &sess, d, &[0, 0, 1]));
    v.set_state(VOLUME, State::Open).unwrap();
    aborted(logon(&s, 5, "secret"));
    assert_eq!(
        told(),
        [
            "John Smith:Dunnock:Xerox was refused reading \"Drawer/Fence\" on Dunnock:Dunnock:Xerox: insufficient access rights.",
            "John Smith:Dunnock:Xerox was refused making \"Drawer/Plans\" on Dunnock:Dunnock:Xerox: insufficient access rights.",
            "John Smith:Dunnock:Xerox was refused storing a file in \"Drawer\" on Dunnock:Dunnock:Xerox: insufficient access rights.",
            "John Smith:Dunnock:Xerox was refused logon to \"Dunnock:Dunnock:Xerox\": no such volume is online.",
        ]
    );
}

#[test]
fn a_file_too_long_for_its_drawer_is_logged_once_it_has_come() {
    let v = volumes("refused-full");
    let (activity, s) = following(&v);
    let lines = logged(&activity);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let old = v.drawer(VOLUME, "Drawer").unwrap().unwrap();
    v.change_drawer(VOLUME, "Drawer", &Drawer { page_limit: 3, ..old }).unwrap();
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Fence"))]);
    w.word(0).word(1).bytes(&sess);
    aborted(give_bulk(s.call(5, 12, &w.done()), &[0; 4096]));
    assert_eq!(*lines.lock().unwrap(), ["John Smith:Dunnock:Xerox was refused storing \"Drawer/Fence\" on Dunnock:Dunnock:Xerox: the page limit is reached."]);
}

/// What a workstation does with the drawer Xerox's Star upgrade
/// instructions have sites make.  A `*` in a name is itself; in a pathname
/// it may have a `'` before it; only a filter that matches takes it for
/// any characters.
#[test]
fn a_drawer_named_with_an_asterisk_is_made_opened_renamed_and_deleted_from_a_workstation() {
    let v = volumes("asterisk");
    for name in ["STAR Samples", "XSTAR Samples"] {
        v.add_drawer(VOLUME, name, "John Smith:Dunnock:Xerox", 0).unwrap();
    }
    let others = || ["STAR Samples", "XSTAR Samples"].map(|n| v.drawer(VOLUME, n).unwrap());
    let before = others();
    let (_, s) = following(&v);
    let admin = returned(logon_as(&s, 5, "Ann Admin", "boss"));
    let missing = [attr(NAME, string_value(b"*STAR Samples")), attr(PATHNAME, string_value(b"*STAR Samples")), attr(PATHNAME, string_value(b"'*STAR Samples"))];
    for a in &missing {
        // AccessError [fileNotFound].
        assert_eq!(aborted(open(&s, 5, &admin, 0, std::slice::from_ref(a))), (6, vec![0, 5]));
    }
    let root = handle(open(&s, 5, &admin, 0, &[attr(FILE_ID, tree::ROOT_ID.to_vec())]));
    let mut w = Writer::default();
    w.long(root);
    write_sequence(&mut w, &[attr(NAME, string_value(b"*STAR Samples")), attr(IS_DIRECTORY, bool_value(true)), attr(TYPE, long_value(4098)), attr(DRAWER_OWNER, string_value(b"John Smith:Dunnock:Xerox"))]);
    w.word(0).bytes(&admin);
    let made = handle(s.call(5, 4, &w.done()));
    let id = value(&get_attributes(&s, 5, &admin, made, &[FILE_ID]), FILE_ID);
    assert_eq!(read_string(&value(&get_attributes(&s, 5, &admin, made, &[PATHNAME]), PATHNAME)).unwrap(), b"'*STAR Samples!1");
    close(&s, 5, &admin, made);
    v.set_access(VOLUME, "*STAR Samples", "John Smith:Dunnock:Xerox", rights::ALL).unwrap();

    let user = session(&s, 5);
    assert_eq!(names(&s, &user), ["*STAR Samples", DESKTOPS, "Drawer", "STAR Samples", "XSTAR Samples"]);
    for a in &missing {
        let h = handle(open(&s, 5, &user, 0, std::slice::from_ref(a)));
        assert_eq!(value(&get_attributes(&s, 5, &user, h, &[FILE_ID]), FILE_ID), id);
        close(&s, 5, &user, h);
    }
    // Filter matches [name, pattern].
    let matching = |pattern: &'static [u8]| {
        listed_names(&s, &user, 0, move |w| {
            let mut filter = Writer::default();
            filter.word(11).long(NAME).words(&string_value(pattern));
            w.word(1).word(2).bytes(&filter.done());
        })
    };
    assert_eq!(matching(b"*STAR Samples"), ["*STAR Samples", "STAR Samples", "XSTAR Samples"]);
    assert_eq!(matching(b"'*STAR Samples"), ["*STAR Samples"]);
    let d = handle(open(&s, 5, &user, 0, &missing[..1]));
    let file = store(&s, 5, &user, d, &[attr(NAME, string_value(b"Memo"))], b"star");
    assert_eq!(read_string(&value(&get_attributes(&s, 5, &user, file, &[PATHNAME]), PATHNAME)).unwrap(), b"'*STAR Samples!1/Memo!1");
    let again = handle(open(&s, 5, &user, 0, &[attr(PATHNAME, string_value(b"'*STAR Samples!1/Memo!1"))]));
    assert_eq!(content(&s, &user, again), b"star");
    returned(change_attributes(&s, 5, &user, d, &[attr(ACCESS_LIST, access_list(&[("John Smith:Dunnock:Xerox", rights::ALL), ("*:Dunnock:Xerox", rights::READ)], false))]));
    assert_eq!(v.drawer(VOLUME, "*STAR Samples").unwrap().unwrap().access.len(), 2);
    for h in [again, file, d] {
        close(&s, 5, &user, h);
    }
    let h = handle(open(&s, 5, &admin, 0, &missing[..1]));
    returned(change_attributes(&s, 5, &admin, h, &[attr(NAME, string_value(b"Star*Samples"))]));
    // AttributeValueError [illegal]: nothing would tell this name from all.
    assert_eq!(aborted(change_attributes(&s, 5, &admin, h, &[attr(NAME, string_value(b"*"))])).0, 1);
    assert_eq!(names(&s, &user), [DESKTOPS, "Drawer", "STAR Samples", "Star*Samples", "XSTAR Samples"]);
    let mut w = Writer::default();
    w.long(h).bytes(&admin);
    returned(s.call(5, 5, &w.done()));
    assert_eq!(names(&s, &user), [DESKTOPS, "Drawer", "STAR Samples", "XSTAR Samples"]);
    assert_eq!(others(), before);
}
