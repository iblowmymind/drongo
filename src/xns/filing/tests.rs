//! The file service through its Courier calls, on a folder of the host.

use super::*;
use crate::store::Share;
use crate::xns::authentication::hash;
use crate::xns::Offered;
use crate::xns::idp::Addr;

/// A service over a fresh folder, "Drawer", with John Smith (secret).
fn service(tag: &str) -> (Arc<Service>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("dunnock-filing-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let address = Addr { net: [0, 0, 0, 1], host: crate::SERVER_MAC, socket: 5 };
    let _ = address;
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    let tree = Tree::new(vec![Share { server: String::new(), volume: "Drawer".into(), dir: dir.clone() }]);
    (Arc::new(Service::new(tree, ch)), dir)
}

fn name_value(object: &str) -> Vec<u16> {
    let mut w = Writer::default();
    Name::new(object, "Dunnock", "Xerox").write(&mut w);
    words(&w.done())
}

/// Logon, as version `v` carries credentials; the session record's words.
fn logon(s: &Arc<Service>, v: u16, password: &str) -> Outcome {
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value("John Smith"));
    if v >= 6 {
        w.word(0);
    }
    w.words(&[hash(password)]);
    s.call(v, 0, &w.done())
}

fn session(s: &Arc<Service>, v: u16) -> Vec<u8> {
    match logon(s, v, "secret") {
        Outcome::Return(b) => b,
        o => panic!("logon: {o:?}"),
    }
}

fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(b) => b,
        o => panic!("expected a return, got {o:?}"),
    }
}

fn handle(o: Outcome) -> u32 {
    let b = returned(o);
    Reader::new(&b).long().unwrap()
}

fn attr(kind: u32, value: Vec<u16>) -> Attribute {
    Attribute { kind, value }
}

/// Open by attributes from `dir`.
fn open(s: &Arc<Service>, v: u16, sess: &[u8], dir: u32, attrs: &[Attribute]) -> Outcome {
    let mut w = Writer::default();
    write_sequence(&mut w, attrs);
    w.long(dir).word(0).bytes(sess);
    s.call(v, 2, &w.done())
}

/// The root's drawer "Drawer".
fn drawer(s: &Arc<Service>, v: u16, sess: &[u8]) -> u32 {
    handle(open(s, v, sess, 0, &[attr(NAME, string_value(b"Drawer"))]))
}

/// Store `data` as `name` in `dir`, its bulk data given to the call.
fn store(s: &Arc<Service>, v: u16, sess: &[u8], dir: u32, attrs: &[Attribute], data: &[u8]) -> u32 {
    let mut w = Writer::default();
    w.long(dir);
    write_sequence(&mut w, attrs);
    w.word(0).word(1).bytes(sess);
    match s.call(v, 12, &w.done()) {
        Outcome::ReceiveBulk(f) => handle((f.0)(Ok(data.to_vec()))),
        o => panic!("store: {o:?}"),
    }
}

fn get_attributes(s: &Arc<Service>, v: u16, sess: &[u8], h: u32, types: &[u32]) -> Vec<Attribute> {
    let mut w = Writer::default();
    w.long(h).word(types.len() as u16);
    for t in types {
        w.long(*t);
    }
    w.bytes(sess);
    let b = returned(s.call(v, 8, &w.done()));
    read_sequence(&mut Reader::new(&b)).unwrap()
}

fn value(attrs: &[Attribute], kind: u32) -> Vec<u16> {
    attrs.iter().find(|a| a.kind == kind).unwrap_or_else(|| panic!("no attribute {kind}")).value.clone()
}

/// List `dir` (all, one level) for the given types: each file's attributes.
fn list(s: &Arc<Service>, v: u16, sess: &[u8], dir: u32, types: &[u32]) -> Vec<Vec<Attribute>> {
    let mut w = Writer::default();
    w.long(dir).word(types.len() as u16);
    for t in types {
        w.long(*t);
    }
    w.word(0).word(1).bytes(sess);
    let Outcome::ReturnWithBulk { bulk, .. } = s.call(v, 18, &w.done()) else { panic!("list") };
    let mut r = Reader::new(&bulk);
    assert_eq!(r.word().unwrap(), 1, "one last segment");
    let n = r.word().unwrap();
    (0..n).map(|_| read_sequence(&mut r).unwrap()).collect()
}

fn retrieve(s: &Arc<Service>, v: u16, sess: &[u8], h: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(h).word(1).bytes(sess);
    match s.call(v, 13, &w.done()) {
        Outcome::ReturnWithBulk { bulk, .. } => bulk,
        o => panic!("retrieve: {o:?}"),
    }
}

#[test]
fn logon_takes_each_versions_credentials_and_refuses_a_wrong_password() {
    let (s, _) = service("logon");
    for v in 4..=6 {
        assert!(matches!(logon(&s, v, "secret"), Outcome::Return(_)), "version {v}");
        let refused = logon(&s, v, "wrong");
        let Outcome::Abort { error, args } = refused else { panic!("{refused:?}") };
        assert_eq!((error, args[..2].to_vec()), (7, vec![0, 1]), "AuthenticationError verifierInvalid, version {v}");
        assert_eq!(args.len(), if v >= 6 { 4 } else { 2 }, "version 6 adds the secondary type");
    }
    assert_eq!(s.call(3, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 4, high: 6 }));
    // A call on a session nobody opened.
    let mut w = Writer::default();
    w.long(0x1234).word(0);
    assert!(matches!(s.call(6, 19, &w.done()), Outcome::Abort { error: 12, .. }));
}

#[test]
fn a_stored_file_lands_in_the_host_folder_and_lists_and_retrieves_with_its_attributes() {
    let (s, dir) = service("store");
    std::fs::write(dir.join("Host Memo"), b"from the host").unwrap();
    let sess = session(&s, 6);
    let d = drawer(&s, 6, &sess);
    let star_attr = 4938;
    let f = store(&s, 6, &sess, d, &[attr(NAME, string_value(b"Letter")), attr(TYPE, long_value(4353)), attr(star_attr, vec![1, 2, 3])], b"Dear Sir");
    assert_eq!(std::fs::read(dir.join("Letter")).unwrap(), b"Dear Sir");
    let a = get_attributes(&s, 6, &sess, f, &[NAME, TYPE, DATA_SIZE, VERSION, star_attr, IS_DIRECTORY]);
    assert_eq!(value(&a, TYPE), long_value(4353));
    assert_eq!(value(&a, DATA_SIZE), long_value(8));
    assert_eq!(value(&a, star_attr), vec![1, 2, 3], "an attribute the service does not interpret is kept");
    assert_eq!(value(&a, IS_DIRECTORY), vec![0]);
    let names: Vec<Vec<u8>> = list(&s, 6, &sess, d, &[NAME]).iter().map(|a| read_string(&value(a, NAME)).unwrap()).collect();
    assert_eq!(names, vec![b"Host Memo".to_vec(), b"Letter".to_vec()]);
    assert_eq!(retrieve(&s, 6, &sess, f), b"Dear Sir");
    let host = handle(open(&s, 6, &sess, d, &[attr(NAME, string_value(b"host memo"))]));
    assert_eq!(retrieve(&s, 6, &sess, host), b"from the host", "names match without case");
}

#[test]
fn a_name_the_host_cannot_hold_keeps_its_xerox_name_and_a_second_store_is_version_two() {
    let (s, dir) = service("names");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Q1/Q2: plans"))], b"one");
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Q1/Q2: plans"))], b"two");
    assert_eq!(std::fs::read(dir.join("Q1%2FQ2%3A plans")).unwrap(), b"one");
    assert_eq!(std::fs::read(dir.join("Q1%2FQ2%3A plans!2")).unwrap(), b"two");
    let listing = list(&s, 5, &sess, d, &[NAME, VERSION]);
    assert_eq!(listing.len(), 2);
    assert!(listing.iter().all(|a| read_string(&value(a, NAME)).unwrap() == b"Q1/Q2: plans"));
    let newest = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Q1/Q2: plans"))]));
    assert_eq!(retrieve(&s, 5, &sess, newest), b"two", "the highest version by default");
    let oldest = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Q1/Q2: plans")), attr(VERSION, vec![0])]));
    assert_eq!(retrieve(&s, 5, &sess, oldest), b"one");
    let by_path = handle(open(&s, 5, &sess, 0, &[attr(PATHNAME, string_value(b"Drawer/Q1'/Q2: plans!1"))]));
    assert_eq!(retrieve(&s, 5, &sess, by_path), b"one");
}

#[test]
fn folders_move_and_copy_keep_their_contents_and_a_moved_file_keeps_its_id() {
    let (s, dir) = service("move");
    let sess = session(&s, 6);
    let d = drawer(&s, 6, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Folder")), attr(IS_DIRECTORY, bool_value(true))]);
    w.word(0).bytes(&sess);
    let folder = handle(s.call(6, 4, &w.done()));
    assert!(dir.join("Folder").is_dir());
    let f = store(&s, 6, &sess, d, &[attr(NAME, string_value(b"Doc"))], b"text");
    let id = value(&get_attributes(&s, 6, &sess, f, &[FILE_ID]), FILE_ID);
    // Move Doc into Folder.
    let mut w = Writer::default();
    w.long(f).long(folder).word(0).bytes(&sess);
    returned(s.call(6, 11, &w.done()));
    assert!(dir.join("Folder/Doc").is_file() && !dir.join("Doc").exists());
    assert_eq!(value(&get_attributes(&s, 6, &sess, f, &[FILE_ID]), FILE_ID), id, "the handle follows the file");
    let by_id = handle(open(&s, 6, &sess, 0, &[attr(FILE_ID, id.clone())]));
    assert_eq!(retrieve(&s, 6, &sess, by_id), b"text");
    // Copy Folder as "Folder Copy".
    let mut w = Writer::default();
    w.long(folder).long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Folder Copy"))]);
    w.word(0).bytes(&sess);
    handle(s.call(6, 10, &w.done()));
    assert_eq!(std::fs::read(dir.join("Folder Copy/Doc")).unwrap(), b"text");
    // A folder cannot go inside itself.
    let mut w = Writer::default();
    w.long(d).long(folder).word(0).bytes(&sess);
    assert!(matches!(s.call(6, 11, &w.done()), Outcome::Abort { error: 6, .. }), "a drawer stays where it is");
    let inner = handle(open(&s, 6, &sess, folder, &[]));
    let mut w = Writer::default();
    w.long(folder).long(inner).word(0).bytes(&sess);
    assert!(matches!(s.call(6, 11, &w.done()), Outcome::Abort { error: 10, args } if args == [0, 2]), "loopInHierarchy");
}

#[test]
fn a_serialized_folder_deserializes_into_the_same_tree() {
    let (s, dir) = service("serial");
    let sess = session(&s, 6);
    let d = drawer(&s, 6, &sess);
    std::fs::create_dir(dir.join("Proj")).unwrap();
    std::fs::write(dir.join("Proj/odd"), b"abc").unwrap();
    std::fs::write(dir.join("Proj/even"), b"abcd").unwrap();
    let proj = handle(open(&s, 6, &sess, d, &[attr(NAME, string_value(b"Proj"))]));
    let mut w = Writer::default();
    w.long(proj).word(1).bytes(&sess);
    let Outcome::ReturnWithBulk { bulk, .. } = s.call(6, 15, &w.done()) else { panic!("serialize") };
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Proj Again"))]);
    w.word(0).word(1).bytes(&sess);
    let args = w.done();
    let Outcome::ReceiveBulk(f) = s.call(6, 16, &args) else { panic!("deserialize") };
    handle((f.0)(Ok(bulk)));
    assert_eq!(std::fs::read(dir.join("Proj Again/odd")).unwrap(), b"abc", "an odd length keeps its last byte out");
    assert_eq!(std::fs::read(dir.join("Proj Again/even")).unwrap(), b"abcd");
    let Outcome::ReceiveBulk(f) = s.call(6, 16, &args) else { panic!("deserialize") };
    assert!(matches!((f.0)(Ok(vec![0, 0, 0, 3, 0xff])), Outcome::Abort { error: 14, args } if args == [0, 2]), "formatIncorrect");
}

#[test]
fn byte_ranges_read_and_write_from_version_five_and_not_before() {
    let (s, dir) = service("bytes");
    for v in [4, 5] {
        let sess = session(&s, v);
        let d = drawer(&s, v, &sess);
        let name = format!("v{v}");
        let f = store(&s, v, &sess, d, &[attr(NAME, string_value(name.as_bytes()))], b"0123456789");
        let mut w = Writer::default();
        w.long(f).long(2).long(3).word(1).bytes(&sess);
        let got = s.call(v, 22, &w.done());
        if v == 4 {
            assert_eq!(got, Outcome::Reject(Reject::NoSuchProcedure));
            continue;
        }
        assert!(matches!(got, Outcome::ReturnWithBulk { ref bulk, .. } if bulk == b"234"));
        let mut w = Writer::default();
        w.long(f).long(8).long(4).word(1).bytes(&sess);
        let Outcome::ReceiveBulk(fin) = s.call(v, 23, &w.done()) else { panic!("replace bytes") };
        returned((fin.0)(Ok(b"ABCD".to_vec())));
        assert_eq!(std::fs::read(dir.join(&name)).unwrap(), b"01234567ABCD");
    }
}

#[test]
fn find_and_list_follow_the_scope_and_a_drawer_is_never_deleted() {
    let (s, dir) = service("find");
    let sess = session(&s, 6);
    let d = drawer(&s, 6, &sess);
    for n in ["apple", "banana", "cherry"] {
        std::fs::write(dir.join(n), n).unwrap();
    }
    // Find [directory, scope: filter matches "b*", controls, session].
    let mut w = Writer::default();
    w.long(d).word(1).word(2).word(11).long(NAME).words(&string_value(b"B*")).word(0).bytes(&sess);
    let f = handle(s.call(6, 17, &w.done()));
    assert_eq!(retrieve(&s, 6, &sess, f), b"banana");
    // List backward, two of them.
    let mut w = Writer::default();
    w.long(d).word(1).long(NAME).word(2).word(1).word(1).word(0).word(2).word(1).bytes(&sess);
    let Outcome::ReturnWithBulk { bulk, .. } = s.call(6, 18, &w.done()) else { panic!("list") };
    let mut r = Reader::new(&bulk);
    r.word().unwrap();
    assert_eq!(r.word().unwrap(), 2);
    assert_eq!(read_string(&value(&read_sequence(&mut r).unwrap(), NAME)).unwrap(), b"cherry");
    // Delete the drawer: refused.
    let mut w = Writer::default();
    w.long(d).bytes(&sess);
    assert!(matches!(s.call(6, 5, &w.done()), Outcome::Abort { error: 6, .. }));
    assert!(dir.is_dir());
    // Delete a file.
    let mut w = Writer::default();
    w.long(f).bytes(&sess);
    returned(s.call(6, 5, &w.done()));
    assert!(!dir.join("banana").exists());
}

/// A passive or active source carries ten words after its designator
/// (network, host, identifier); reading eight took the session's first
/// words for its last, and the call failed on a session it could not
/// find instead of the transfer it cannot make.
#[test]
fn a_third_party_source_is_refused_as_a_transfer_not_misread() {
    let (s, _dir) = service("passive");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Elsewhere"))]);
    w.word(0).word(2).bytes(&[0; 20]).bytes(&sess);
    assert_eq!(s.call(5, 12, &w.done()), Fail::Transfer(TransferProblem::NoRendezvous).outcome(5));
}

/// Logon to the file service `service` (an object in Dunnock:Xerox).
fn logon_to(s: &Arc<Service>, v: u16, service: &str) -> Outcome {
    let mut w = Writer::default();
    Name::new(service, "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value("John Smith"));
    w.words(&[hash("secret")]);
    s.call(v, 0, &w.done())
}

#[test]
fn each_volume_is_a_file_service_of_its_own_whose_root_holds_only_its_drawers() {
    let base = std::env::temp_dir().join(format!("dunnock-filing-volumes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let share = |server: &str, drawer: &str| {
        let dir = base.join(server).join(drawer);
        std::fs::create_dir_all(&dir).unwrap();
        Share { server: format!("{server}:Dunnock:Xerox"), volume: drawer.into(), dir }
    };
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    let s = Arc::new(Service::new(Tree::new(vec![share("Finance", "Ledgers"), share("Planning", "Plans")]), ch));
    let Outcome::Return(sess) = logon_to(&s, 5, "Planning") else { panic!("logon") };
    assert!(matches!(open(&s, 5, &sess, 0, &[attr(NAME, string_value(b"Plans"))]), Outcome::Return(_)));
    assert!(matches!(open(&s, 5, &sess, 0, &[attr(NAME, string_value(b"Ledgers"))]), Outcome::Abort { .. }));
    // With two volumes, a name that is neither is refused: ServiceError [serviceUnknown].
    match logon_to(&s, 5, "Elsewhere") {
        Outcome::Abort { error: 11, args } => assert_eq!(args, vec![0, 4]),
        o => panic!("{o:?}"),
    }
}

/// A service whose drawer has `policy`'s access list and page limit.
fn service_with_policy(tag: &str, access: &[(&str, u8)], page_limit: u32) -> Arc<Service> {
    let (s, dir) = service(tag);
    let policy = crate::services::DrawerPolicy { dir: dir.clone(), access: access.iter().map(|(m, r)| (m.to_string(), *r)).collect(), page_limit };
    let tree = Tree::new(s.tree.shares.clone()).with_policy(&[policy]);
    Arc::new(Service::new(tree, s.dir.clone()))
}

fn aborted(o: Outcome) -> (u16, Vec<u8>) {
    match o {
        Outcome::Abort { error, args } => (error, args),
        o => panic!("expected an abort, got {o:?}"),
    }
}

#[test]
fn a_drawer_access_list_lets_a_reader_open_but_not_add_files() {
    use crate::volumes::rights;
    let s = service_with_policy("acl", &[("*:Dunnock:Xerox", rights::READ)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"New"))]);
    w.word(0).word(0).bytes(&sess);
    // AccessError [accessRightsInsufficient].
    assert_eq!(aborted(s.call(5, 12, &w.done())), (6, vec![0, 0]));
}

#[test]
fn a_store_past_the_drawer_page_limit_is_refused_with_allocation_exceeded() {
    use crate::volumes::rights;
    let s = service_with_policy("limit", &[("John Smith:Dunnock:Xerox", rights::ALL)], 1);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Small"))], &[1; 100]);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Big"))]);
    w.word(0).word(1).bytes(&sess);
    let Outcome::ReceiveBulk(f) = s.call(5, 12, &w.done()) else { panic!("store") };
    // SpaceError [allocationExceeded].
    assert_eq!(aborted((f.0)(Ok(vec![2; 600]))), (13, vec![0, 0]));
}

#[test]
fn a_logon_is_shown_as_activity_until_logoff_and_its_calls_are_counted() {
    let (s, dir) = service("activity");
    let sess = session(&s, 6);
    let c = s.activity.connections();
    assert_eq!((c.len(), c[0].user.as_str()), (1, "John Smith:Dunnock:Xerox"));
    let _ = s.call(6, 1, &sess);
    assert!(s.activity.connections().is_empty());
    assert_eq!(s.activity.statistics().connections, 1);
    let _ = std::fs::remove_dir_all(dir);
}
