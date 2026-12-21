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
