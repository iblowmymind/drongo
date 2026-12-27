//! The file service through its Courier calls, on a folder of the host.

mod before_four;
mod clocks;
mod drawers;
use crate::xns::courier::{give_bulk, MAX_BULK};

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
    logon_as(s, v, "John Smith", password)
}

fn logon_as(s: &Arc<Service>, v: u16, user: &str, password: &str) -> Outcome {
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value(user));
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
        o @ (Outcome::ReceiveBulk(_) | Outcome::ReceiveSpool(_)) => handle(give_bulk(o, data)),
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
    segments(&bulk)
}

/// A listing's attribute sequences: each file in a next segment of one,
/// then an empty last segment.
fn segments(bulk: &[u8]) -> Vec<Vec<Attribute>> {
    let mut r = Reader::new(bulk);
    let mut out = Vec::new();
    loop {
        let last = r.word().unwrap() == 1;
        let n = r.word().unwrap();
        assert_eq!(n, u16::from(!last), "one file per next segment and none in the last");
        out.extend((0..n).map(|_| read_sequence(&mut r).unwrap()));
        if last {
            return out;
        }
    }
}

/// The bulk data an answer sends, in memory or read from a file.
fn sent(o: Outcome) -> Option<Vec<u8>> {
    match o {
        Outcome::ReturnWithBulk { bulk, .. } => Some(bulk),
        Outcome::ReturnWithFile { source, .. } => Some(source.read_all(usize::MAX).expect("the file reads")),
        _ => None,
    }
}

fn retrieve(s: &Arc<Service>, v: u16, sess: &[u8], h: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(h).word(1).bytes(sess);
    match s.call(v, 13, &w.done()) {
        Outcome::ReturnWithBulk { bulk, .. } => bulk,
        Outcome::ReturnWithFile { source, .. } => source.read_all(usize::MAX).expect("the file reads"),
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
        assert_eq!((error, args[..2].to_vec()), (7, vec![0, 0]), "AuthenticationError credentialsInvalid, version {v}");
        assert_eq!(args.len(), if v >= 6 { 4 } else { 2 }, "version 6 adds the secondary type");
    }
    assert_eq!(s.call(1, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 2, high: 6 }));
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
    assert_eq!(std::fs::read(dir.join("Letter!1")).unwrap(), b"Dear Sir");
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
    assert_eq!(std::fs::read(dir.join("Q1%2FQ2%3A plans!1")).unwrap(), b"one");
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
    assert!(dir.join("Folder/Doc!1").is_file() && !dir.join("Doc!1").exists());
    assert_eq!(value(&get_attributes(&s, 6, &sess, f, &[FILE_ID]), FILE_ID), id, "the handle follows the file");
    let by_id = handle(open(&s, 6, &sess, 0, &[attr(FILE_ID, id.clone())]));
    assert_eq!(retrieve(&s, 6, &sess, by_id), b"text");
    // Copy Folder as "Folder Copy".
    let mut w = Writer::default();
    w.long(folder).long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Folder Copy"))]);
    w.word(0).bytes(&sess);
    handle(s.call(6, 10, &w.done()));
    assert_eq!(std::fs::read(dir.join("Folder Copy/Doc!1")).unwrap(), b"text");
    // A folder cannot go inside itself.
    let mut w = Writer::default();
    w.long(d).long(folder).word(0).bytes(&sess);
    assert!(matches!(s.call(6, 11, &w.done()), Outcome::Abort { error: 6, .. }), "a drawer stays where it is");
    // Doc open in another session keeps Folder in use: AccessError
    // [fileInUse]; this session's own handles on it do not.
    let other = session(&s, 6);
    let elsewhere = handle(open(&s, 6, &other, 0, &[attr(FILE_ID, id.clone())]));
    let mut w = Writer::default();
    w.long(folder).long(folder).word(0).bytes(&sess);
    assert_eq!(aborted(s.call(6, 11, &w.done())), (6, vec![0, 4]));
    returned(close(&s, 6, &other, elsewhere));
    let mut w = Writer::default();
    w.long(folder).long(folder).word(0).bytes(&sess);
    assert_eq!(aborted(s.call(6, 11, &w.done())), (10, vec![0, 2]), "loopInHierarchy");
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
    let Some(bulk) = sent(s.call(6, 15, &w.done())) else { panic!("serialize") };
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Proj Again"))]);
    w.word(0).word(1).bytes(&sess);
    let args = w.done();
    let f = s.call(6, 16, &args);
    handle(give_bulk(f, &bulk));
    assert_eq!(std::fs::read(dir.join("Proj Again/odd!1")).unwrap(), b"abc", "an odd length keeps its last byte out");
    assert_eq!(std::fs::read(dir.join("Proj Again/even!1")).unwrap(), b"abcd");
    let f = s.call(6, 16, &args);
    assert!(matches!(give_bulk(f, &[0, 0, 0, 3, 0xff]), Outcome::Abort { error: 14, args } if args == [0, 2]), "formatIncorrect");
}

/// A folder whose second file cannot be made is not left behind with its
/// first (SDS DeletePartiallyCreatedFiles).
#[test]
fn a_deserialize_that_fails_part_way_leaves_nothing() {
    let (s, dir) = service("serial-part");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    let file = |w: &mut Writer, attrs: &[Attribute], children: u16| {
        write_sequence(w, attrs);
        serial::write_stream(w, &[]);
        w.word(0).word(children);
    };
    w.long(3);
    file(&mut w, &[attr(NAME, string_value(b"Proj")), attr(IS_DIRECTORY, bool_value(true))], 2);
    file(&mut w, &[attr(NAME, string_value(b"First"))], 0);
    file(&mut w, &[attr(TYPE, long_value(2))], 0);
    let bulk = w.done();
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[]);
    w.word(0).word(1).bytes(&sess);
    // AttributeTypeError [missing, name].
    assert_eq!(aborted(give_bulk(s.call(5, 16, &w.done()), &bulk)), (0, vec![0, 5, 0, 0, 0, 9]));
    assert!(!dir.join("Proj").exists());
}

/// SDS p10.v4 FS_Serialize writes version 2: its attribute list
/// (GetSerInterpretedAttributes) adds storedSize and subtreeSize, in
/// Filing 4's form (sizes in pages); p10.v5 writes version 3. Either reads
/// back into the same file.
#[test]
fn filing_four_serializes_in_version_two_with_sizes_in_pages_and_reads_it_back() {
    let (s, dir) = service("serial4");
    for v in [4, 5] {
        let sess = session(&s, v);
        let d = drawer(&s, v, &sess);
        let name = format!("Note{v}");
        let f = store(&s, v, &sess, d, &[attr(NAME, string_value(name.as_bytes()))], &[7u8; 1000]);
        let mut w = Writer::default();
        w.long(f).word(1).bytes(&sess);
        let Some(bulk) = sent(s.call(v, 15, &w.done())) else { panic!("serialize {v}") };
        let mut r = Reader::new(&bulk);
        assert_eq!(r.long().unwrap(), if v == 4 { 2 } else { 3 }, "version for Filing {v}");
        let attrs = read_sequence(&mut r).unwrap();
        let kinds: Vec<u32> = attrs.iter().map(|a| a.kind).collect();
        if v == 4 {
            assert_eq!(kinds, [ACCESS_LIST, CHECKSUM, CREATED_BY, CREATED_ON, IS_DIRECTORY, NAME, DATA_SIZE, STORED_SIZE, SUBTREE_SIZE, TYPE]);
            assert_eq!(value(&attrs, STORED_SIZE), long_value(2), "two pages");
        } else {
            assert!(!kinds.contains(&STORED_SIZE));
        }
        let again = format!("Again{v}");
        let mut w = Writer::default();
        w.long(d);
        write_sequence(&mut w, &[attr(NAME, string_value(again.as_bytes()))]);
        w.word(0).word(1).bytes(&sess);
        handle(give_bulk(s.call(v, 16, &w.done()), &bulk));
        assert_eq!(std::fs::read(dir.join(format!("{again}!1"))).unwrap(), [7u8; 1000]);
    }
}

/// Services 11.2 `NSFileCourierClientImpl8` 41 and 6: what a client sends
/// a Filing 4 server to deserialize is version 2, in Filing 4's form.
#[test]
fn a_serialized_folder_goes_to_a_filing_four_server_in_version_two() {
    let (s, _) = service("serial-to-4");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut folder = Writer::default();
    folder.long(d);
    write_sequence(&mut folder, &[attr(NAME, string_value(b"Folder")), attr(IS_DIRECTORY, vec![1]), attr(TYPE, long_value(T_DIRECTORY)), attr(SUBTREE_SIZE_LIMIT, long_value(5120))]);
    folder.word(0).bytes(&sess);
    let folder = handle(s.call(5, 4, &folder.done()));
    store(&s, 5, &sess, folder, &[attr(NAME, string_value(b"Note"))], &[7u8; 999]);
    let mut w = Writer::default();
    w.long(folder).word(1).bytes(&sess);
    let Some(three) = sent(s.call(5, 15, &w.done())) else { panic!("serialize") };
    let two = serial::for_filing_4(&three).expect("a serialized file");
    let (mut a, mut b) = (Reader::new(&three), Reader::new(&two));
    assert_eq!((a.long().unwrap(), b.long().unwrap()), (3, 2));
    let (top3, top2) = (read_sequence(&mut a).unwrap(), read_sequence(&mut b).unwrap());
    assert_eq!((value(&top3, SUBTREE_SIZE_LIMIT), value(&top2, SUBTREE_SIZE_LIMIT)), (long_value(5120), long_value(10)), "in pages");
    // A Filing 4 session makes the same folder of it.
    let sess = session(&s, 4);
    let d = drawer(&s, 4, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Copy"))]);
    w.word(0).word(1).bytes(&sess);
    let copy = handle(give_bulk(s.call(4, 16, &w.done()), &two));
    let mut w = Writer::default();
    w.long(copy).word(1).bytes(&sess);
    let Some(again) = sent(s.call(4, 15, &w.done())) else { panic!("serialize") };
    assert!(again.windows(998).any(|x| x == [7u8; 998]), "with its file");
    assert_eq!(serial::for_filing_4(&two), Some(two.clone()), "version 2 goes as it is");
    assert_eq!(serial::for_filing_4(&three[..three.len() - 1]), None, "cut short");
}

/// When a file was backed up (23) is an attribute the service keeps in a
/// serialized file and also one a client stores as it likes.
#[test]
fn an_attribute_kept_and_stored_is_serialized_once() {
    let (s, _dir) = service("seronce");
    for v in [4, 5] {
        let sess = session(&s, v);
        let d = drawer(&s, v, &sess);
        let f = store(&s, v, &sess, d, &[attr(NAME, string_value(format!("Backed{v}").as_bytes())), attr(23, long_value(9))], &[7; 10]);
        let mut w = Writer::default();
        w.long(f).word(1).bytes(&sess);
        let Some(bulk) = sent(s.call(v, 15, &w.done())) else { panic!("serialize {v}") };
        let mut r = Reader::new(&bulk);
        r.long().unwrap();
        let kinds: Vec<u32> = read_sequence(&mut r).unwrap().iter().map(|a| a.kind).collect();
        assert_eq!(kinds.iter().filter(|k| **k == 23).count(), 1, "Filing {v}: {kinds:?}");
    }
}

#[test]
fn a_deserialized_file_keeps_the_modified_and_read_times_it_carries() {
    let (s, _dir) = service("sertimes");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(3);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Old")), attr(MODIFIED_ON, long_value(2_900_000_000)), attr(READ_ON, long_value(2_900_000_100))]);
    serial::write_stream(&mut w, &[0x4142]);
    w.bool(true).word(0);
    let bulk = w.done();
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[]);
    w.word(0).word(1).bytes(&sess);
    let h = handle(give_bulk(s.call(5, 16, &w.done()), &bulk));
    let a = get_attributes(&s, 5, &sess, h, &[MODIFIED_ON, READ_ON]);
    assert_eq!(value(&a, MODIFIED_ON), long_value(2_900_000_000));
    assert_eq!(value(&a, READ_ON), long_value(2_900_000_100));
}

#[test]
fn byte_ranges_read_and_write_in_filing_four_and_five_with_each_ones_end_of_file() {
    let (s, dir) = service("bytes");
    for (v, eof) in [(4, 0x1fff_ffff), (5, u32::MAX)] {
        let sess = session(&s, v);
        let d = drawer(&s, v, &sess);
        let name = format!("v{v}");
        let f = store(&s, v, &sess, d, &[attr(NAME, string_value(name.as_bytes()))], b"0123456789");
        let mut w = Writer::default();
        w.long(f).long(2).long(3).word(1).bytes(&sess);
        let got = s.call(v, 22, &w.done());
        assert_eq!(sent(got).as_deref(), Some(&b"234"[..]), "version {v}");
        let mut w = Writer::default();
        w.long(f).long(7).long(eof).word(1).bytes(&sess);
        let got = s.call(v, 22, &w.done());
        assert_eq!(sent(got).as_deref(), Some(&b"789"[..]), "version {v} reads to the end");
        let mut w = Writer::default();
        w.long(f).long(8).long(4).word(1).bytes(&sess);
        let fin = s.call(v, 23, &w.done());
        returned(give_bulk(fin, b"ABCD"));
        let mut w = Writer::default();
        w.long(f).long(eof).long(1).word(1).bytes(&sess);
        let fin = s.call(v, 23, &w.done());
        returned(give_bulk(fin, b"!"));
        assert_eq!(std::fs::read(dir.join(format!("{name}!1"))).unwrap(), b"01234567ABCD!");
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
    let listed = segments(&bulk);
    assert_eq!(listed.len(), 2);
    assert_eq!(read_string(&value(&listed[0], NAME)).unwrap(), b"cherry");
    // Delete the drawer: refused.
    let mut w = Writer::default();
    w.long(d).bytes(&sess);
    assert!(matches!(s.call(6, 5, &w.done()), Outcome::Abort { error: 6, .. }));
    assert!(dir.is_dir());
    // Delete a file.
    let mut w = Writer::default();
    w.long(f).bytes(&sess);
    returned(s.call(6, 5, &w.done()));
    assert!(!dir.join("banana!1").exists());
}

/// A passive or active source carries ten words after its designator
/// (network, host, identifier).  Read as eight, it would shift the session
/// after it, and the call would fail on a session it can't find instead of
/// the transfer it can't make.
#[test]
fn a_third_party_source_is_refused_as_a_transfer_not_misread() {
    let (s, _dir) = service("passive");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Elsewhere"))]);
    w.word(0).word(2).bytes(&[0; 20]).bytes(&sess);
    // The SDS server takes only immediate transfers: TransferError [aborted].
    assert_eq!(s.call(5, 12, &w.done()), Fail::Transfer(TransferProblem::Aborted).outcome(5));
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
    // With two volumes, a name that is neither is refused: ServiceError
    // [serviceUnavailable], as SDS FS_Logon gives in Filing 4 and 5.
    match logon_to(&s, 5, "Elsewhere") {
        Outcome::Abort { error: 11, args } => assert_eq!(args, vec![0, 2]),
        o => panic!("{o:?}"),
    }
}

/// Rule: an online volume with no drawer yet is still a File Service of
/// its own (genesis makes one so): a workstation logs on to it, not to
/// another volume, and its root is empty.
#[test]
fn a_volume_with_no_drawers_is_still_a_file_service_to_log_on_to() {
    let base = std::env::temp_dir().join(format!("dunnock-filing-empty-volume-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("Finance").join("Ledgers");
    std::fs::create_dir_all(&dir).unwrap();
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    let tree = Tree::new(vec![Share { server: "Finance:Dunnock:Xerox".into(), volume: "Ledgers".into(), dir }]).with_volumes(&["Home:Dunnock:Xerox".to_string()]);
    let s = Arc::new(Service::new(tree, ch));
    let Outcome::Return(sess) = logon_to(&s, 5, "Home") else { panic!("logon to the empty volume") };
    assert!(list(&s, 5, &sess, 0, &[NAME]).is_empty(), "its root holds no drawers");
    assert!(matches!(open(&s, 5, &sess, 0, &[attr(NAME, string_value(b"Ledgers"))]), Outcome::Abort { .. }), "another volume's drawer is not here");
}

/// A service whose drawer has `policy`'s access list and page limit.
fn service_with_policy(tag: &str, access: &[(&str, u8)], page_limit: u32) -> Arc<Service> {
    let (s, dir) = service(tag);
    let policy = crate::services::DrawerPolicy { dir: dir.clone(), access: access.iter().map(|(m, r)| (m.to_string(), *r)).collect(), page_limit, owner: access.first().map_or_else(String::new, |(m, _)| m.to_string()) };
    let tree = Tree::new(s.tree().shares.clone()).with_policy(&[policy]);
    // The first user administers the domain; John Smith does not.
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("Ann Admin", "boss"), ("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    Arc::new(Service::new(tree, ch))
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
    w.word(0).word(1).bytes(&sess);
    // AccessError [accessRightsInsufficient].
    assert_eq!(aborted(s.call(5, 12, &w.done())), (6, vec![0, 0]));
}

/// SDS CheckAccessList: a right that hangs on a group the Clearinghouse
/// has no answer for is indeterminate, one no entry could give insufficient.
#[test]
fn a_right_only_a_group_of_an_unknown_organization_could_give_is_indeterminate() {
    use crate::volumes::rights;
    let s = service_with_policy("doubt", &[("John Smith:Dunnock:Xerox", rights::READ), ("Writers:Sales:Elsewhere", rights::ADD)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"New"))]);
    w.word(0).word(1).bytes(&sess);
    // AccessError [accessRightsIndeterminate].
    assert_eq!(aborted(s.call(5, 12, &w.done())), (6, vec![0, 1]));
    // Nobody could give the right to change the drawer.
    assert_eq!(aborted(change_attributes(&s, 5, &sess, d, &[attr(READ_ON, long_value(1))])).0, 0);
    assert_eq!(aborted(change_attributes(&s, 5, &sess, d, &[attr(CREATED_ON, long_value(1))])), (6, vec![0, 0]));
}

/// SDS IsMemberOfGroup: an entry that is another name of the user gives
/// them its rights; an alias of somebody else gives none.
#[test]
fn an_access_list_naming_a_user_by_an_alias_gives_them_its_rights() {
    use crate::volumes::rights;
    let s = service_with_policy("alias", &[("JS:Dunnock:Xerox", rights::READ | rights::ADD), ("Boss:Dunnock:Xerox", rights::ALL)], 0);
    for (alias, of) in [("JS", "John Smith"), ("Boss", "Ann Admin")] {
        s.dir.db.create_alias(&Name::new(alias, "Dunnock", "Xerox"), &Name::new(of, "Dunnock", "Xerox")).unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"New"))], b"n");
    assert_eq!(aborted(change_attributes(&s, 5, &sess, d, &[attr(CREATED_ON, long_value(1))])), (6, vec![0, 0]));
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
    let f = s.call(5, 12, &w.done());
    // SpaceError [allocationExceeded].
    assert_eq!(aborted(give_bulk(f, &[2; 600])), (13, vec![0, 0]));
}

#[test]
fn a_file_with_a_long_japanese_name_is_stored_and_found_again() {
    let (s, _) = service("long-name");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    // 100 code bytes none of which a host name may have: 300 as `%XX`.
    let names = [0xa1, 0xa2].map(|last| [vec![0xff], vec![0xa4; 98], vec![last]].concat());
    for (i, name) in names.iter().enumerate() {
        store(&s, 5, &sess, d, &[attr(NAME, string_value(name))], &[b'x'; 5][..=i]);
    }
    for (i, name) in names.iter().enumerate() {
        let h = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(name))]));
        let got = get_attributes(&s, 5, &sess, h, &[NAME, DATA_SIZE]);
        assert_eq!((value(&got, NAME), value(&got, DATA_SIZE)), (string_value(name), long_value(i as u32 + 1)));
    }
}

#[test]
fn a_volumes_root_says_everyone_may_read_it_and_nothing_of_a_drawers_list() {
    use crate::volumes::rights;
    let s = service_with_policy("root-access", &[("John Smith:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let root = handle(open(&s, 5, &sess, 0, &[]));
    let got = get_attributes(&s, 5, &sess, root, &[ACCESS_LIST, DEFAULT_ACCESS_LIST]);
    let read = |defaulted| attributes::access_list_value(&vec![(["*".into(), "*".into(), "*".into()], rights::READ)], defaulted);
    assert_eq!((value(&got, ACCESS_LIST), value(&got, DEFAULT_ACCESS_LIST)), (read(false), read(true)));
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

fn close(s: &Arc<Service>, v: u16, sess: &[u8], h: u32) -> Outcome {
    let mut w = Writer::default();
    w.long(h).bytes(sess);
    s.call(v, 3, &w.done())
}

fn change_attributes(s: &Arc<Service>, v: u16, sess: &[u8], h: u32, attrs: &[Attribute]) -> Outcome {
    let mut w = Writer::default();
    w.long(h);
    write_sequence(&mut w, attrs);
    w.bytes(sess);
    s.call(v, 9, &w.done())
}

fn access_list(entries: &[(&str, u8)], defaulted: bool) -> Vec<u16> {
    let e = entries
        .iter()
        .map(|(n, r)| {
            let n = Name::parse(n, &Name::new("", "Dunnock", "Xerox"));
            ([n.object, n.domain, n.organization], *r)
        })
        .collect();
    access_list_value(&e, defaulted)
}

/// Each procedure refuses the attributes SDS check_for_forbidden_attributes
/// lists for it, naming the first, before anything else.
#[test]
fn a_procedure_refuses_the_attributes_the_sds_server_forbids_it_naming_the_first() {
    let (s, _) = service("forbidden");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"A")), attr(READ_ON, long_value(1)), attr(FILE_ID, vec![0; 5])]);
    w.word(0).word(1).bytes(&sess);
    // AttributeTypeError [disallowed, readOn].
    assert_eq!(aborted(s.call(5, 12, &w.done())), (0, vec![0, 1, 0, 0, 0, 15]));
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"A"))], b"a");
    assert_eq!(aborted(change_attributes(&s, 5, &sess, f, &[attr(IS_TEMPORARY, bool_value(true))])), (0, vec![0, 1, 0, 0, 0, 6]));
    assert_eq!(aborted(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"A")), attr(TYPE, long_value(0))])), (0, vec![0, 1, 0, 0, 0, 17]));
}

/// SDS FS_Open: a directory handle with nothing to look for is
/// AttributeTypeError [missing, fileID]; an attribute Open has no use for
/// (and does not forbid) is passed over.
#[test]
fn open_in_a_directory_needs_a_name_pathname_or_file_id_and_passes_over_other_attributes() {
    let (s, _) = service("open");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"m");
    assert_eq!(aborted(open(&s, 5, &sess, d, &[])), (0, vec![0, 5, 0, 0, 0, 4]));
    let h = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo")), attr(4711, vec![1, 2, 3])]));
    assert_eq!(retrieve(&s, 5, &sess, h), b"m");
    // A file is not a directory to open in: HandleError [directoryRequired].
    assert_eq!(aborted(open(&s, 5, &sess, h, &[attr(NAME, string_value(b"X"))])), (9, vec![0, 2]));
}

#[test]
fn closing_the_handle_that_made_a_temporary_file_deletes_it_and_closing_another_does_not() {
    let (s, dir) = service("temporary");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Scratch")), attr(IS_TEMPORARY, bool_value(true))], b"x");
    let other = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Scratch"))]));
    returned(close(&s, 5, &sess, other));
    assert!(dir.join("Scratch!1").exists());
    returned(close(&s, 5, &sess, h));
    assert!(!dir.join("Scratch!1").exists());
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Scratch")), attr(IS_TEMPORARY, bool_value(true))], b"x");
    let _still_open = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Scratch"))]));
    returned(close(&s, 5, &sess, h));
    assert!(!dir.join("Scratch!1").exists(), "the session's own other handle does not keep it");
}

#[test]
fn a_session_that_ends_takes_its_temporary_files_with_it_unless_another_has_them_open() {
    let (s, dir) = service("temporary-end");
    let (sess, other) = (session(&s, 5), session(&s, 5));
    let d = drawer(&s, 5, &sess);
    let temporary = |sess: &[u8], d: u32, name: &[u8]| store(&s, 5, sess, d, &[attr(NAME, string_value(name)), attr(IS_TEMPORARY, bool_value(true))], b"x");
    temporary(&sess, d, b"Scratch");
    temporary(&sess, d, b"Read");
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Kept"))], b"x");
    let od = drawer(&s, 5, &other);
    handle(open(&s, 5, &other, od, &[attr(NAME, string_value(b"Read"))]));
    returned(s.call(5, 1, &sess));
    assert_eq!(["Scratch!1", "Read!1", "Kept!1"].map(|n| dir.join(n).exists()), [false, true, true]);
}

/// SDS FS_Delete and FS_Move refuse a file another handle has open, and
/// an exclusive lock keeps others from locking it.
#[test]
fn a_file_open_in_another_session_is_in_use_for_delete_and_an_exclusive_lock_but_not_in_its_own() {
    let (s, dir) = service("inuse");
    let sess = session(&s, 5);
    let other = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let od = drawer(&s, 5, &other);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Shared"))], b"x");
    let open_locked = |sess: &[u8], d: u32, lock: u16| {
        let mut w = Writer::default();
        write_sequence(&mut w, &[attr(NAME, string_value(b"Shared"))]);
        w.long(d).word(1).word(0).word(lock).bytes(sess);
        s.call(5, 2, &w.done())
    };
    let mine = handle(open_locked(&sess, d, 2));
    let also_mine = handle(open_locked(&sess, d, 1));
    returned(close(&s, 5, &sess, also_mine));
    returned(close(&s, 5, &sess, mine));
    let exclusive = handle(open_locked(&other, od, 2));
    let mut w = Writer::default();
    w.long(h).bytes(&sess);
    assert_eq!(aborted(s.call(5, 5, &w.done())), (6, vec![0, 4]), "fileInUse");
    assert_eq!(aborted(open_locked(&sess, d, 1)), (6, vec![0, 4]), "a share lock beside another session's exclusive one");
    returned(close(&s, 5, &other, exclusive));
    let mut w = Writer::default();
    w.long(h).bytes(&sess);
    returned(s.call(5, 5, &w.done()));
    assert!(!dir.join("Shared!1").exists());
}

/// A file's own access list rules it; one without takes its directory's
/// default, shown expanded and marked defaulted (SDS CheckXNSAccessRights,
/// ExpandDefaultedAccessListAttr).
#[test]
fn a_file_access_list_decides_and_one_without_takes_its_directorys_default() {
    use crate::volumes::rights;
    let s = service_with_policy("fileacl", &[("*:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    let read_only = access_list(&[("*:Dunnock:Xerox", rights::READ)], false);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Folder")), attr(IS_DIRECTORY, bool_value(true)), attr(DEFAULT_ACCESS_LIST, read_only.clone())]);
    w.word(0).bytes(&sess);
    let folder = handle(s.call(5, 4, &w.done()));
    let f = store(&s, 5, &sess, folder, &[attr(NAME, string_value(b"Inside"))], b"i");
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[ACCESS_LIST]), ACCESS_LIST), access_list(&[("*:Dunnock:Xerox", rights::READ)], true));
    // Write is not in the default: AccessError [accessRightsInsufficient].
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[]);
    w.word(1).bytes(&sess);
    assert_eq!(aborted(s.call(5, 14, &w.done())), (6, vec![0, 0]));
    // The drawer's own file has the drawer's list and may be replaced.
    let g = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Outside")), attr(ACCESS_LIST, access_list(&[("John Smith:Dunnock:Xerox", rights::READ)], false))], b"o");
    let mut w = Writer::default();
    w.long(g);
    write_sequence(&mut w, &[]);
    w.word(1).bytes(&sess);
    assert_eq!(aborted(s.call(5, 14, &w.done())), (6, vec![0, 0]), "its own list grants John read only");
}

/// SDS CheckXNSAccessRights: a folder with no default list gives its files
/// its own access list.  Going on to the folder above would leave files in a
/// folder closed to others open to them.
#[test]
fn a_folder_without_a_default_access_list_gives_its_files_its_own_list() {
    use crate::volumes::rights;
    let s = service_with_policy("folderacl", &[("*:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let directory = |parent: u32, name: &[u8], more: &[Attribute]| {
        let mut w = Writer::default();
        w.long(parent);
        write_sequence(&mut w, &[&[attr(NAME, string_value(name)), attr(IS_DIRECTORY, bool_value(true))], more].concat());
        w.word(0).bytes(&sess);
        handle(s.call(5, 4, &w.done()))
    };
    let folder = directory(d, b"Closed", &[]);
    let inner = directory(folder, b"Inner", &[]);
    let f = store(&s, 5, &sess, inner, &[attr(NAME, string_value(b"Plans"))], b"p");
    let own = |defaulted| access_list(&[("John Smith:Dunnock:Xerox", rights::READ), ("Ann Admin:Dunnock:Xerox", rights::ALL)], defaulted);
    returned(change_attributes(&s, 5, &sess, folder, &[attr(ACCESS_LIST, own(false))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[ACCESS_LIST]), ACCESS_LIST), own(true));
    assert_eq!(value(&get_attributes(&s, 5, &sess, folder, &[DEFAULT_ACCESS_LIST]), DEFAULT_ACCESS_LIST), own(true));
    // AccessError [accessRightsInsufficient].
    assert_eq!(aborted(change_attributes(&s, 5, &sess, f, &[attr(TYPE, long_value(9))])), (6, vec![0, 0]));
}

/// Filing 4 gives an access entry's rights as one set word and sizes in
/// pages (SDS convert_access_entry_4to5, convert_attribute_size_4to5),
/// and an entry's type between its name and its rights: without that word
/// Star reads past the list ("Courier parameter inconsistency").
#[test]
fn a_filing_4_client_gets_access_sets_and_sizes_in_pages() {
    let (s, _) = service("v4");
    let sess = session(&s, 4);
    let d = drawer(&s, 4, &sess);
    let mut w = Writer::default();
    w.word(1).string("Xerox").string("Dunnock").string("John Smith").word(3).word(0x10 | 0x08).bool(false);
    let v4_list = words(&w.done());
    let f = store(&s, 4, &sess, d, &[attr(NAME, string_value(b"Old")), attr(ACCESS_LIST, v4_list.clone())], &[7; 600]);
    let got = get_attributes(&s, 4, &sess, f, &[ACCESS_LIST, STORED_SIZE]);
    assert_eq!(value(&got, ACCESS_LIST), v4_list);
    assert_eq!(value(&got, STORED_SIZE), long_value(2), "600 bytes are two pages");
    let sess5 = session(&s, 5);
    let d5 = drawer(&s, 5, &sess5);
    let f5 = handle(open(&s, 5, &sess5, d5, &[attr(NAME, string_value(b"Old"))]));
    use crate::volumes::rights;
    assert_eq!(value(&get_attributes(&s, 5, &sess5, f5, &[ACCESS_LIST]), ACCESS_LIST), access_list(&[("John Smith", rights::READ | rights::WRITE)], false));
}

/// The SDS server takes immediate bulk data only: a null sink is
/// TransferError [aborted], not an empty answer.
#[test]
fn a_null_sink_or_source_moves_nothing_and_the_call_returns() {
    let (s, dir) = service("nullsink");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"F"))], b"f");
    let mut w = Writer::default();
    w.long(f).word(0).bytes(&sess);
    assert_eq!(returned(s.call(5, 13, &w.done())), b"", "Retrieve");
    let mut w = Writer::default();
    w.long(d).word(0).word(0).word(0).bytes(&sess);
    assert_eq!(returned(s.call(5, 18, &w.done())), b"", "List");
    let mut w = Writer::default();
    w.long(f).word(0).word(0).bytes(&sess);
    returned(s.call(5, 14, &w.done()));
    assert_eq!(std::fs::read(dir.join("F!1")).unwrap(), b"f", "Replace leaves the content");
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"G"))]);
    w.word(0).word(0).bytes(&sess);
    assert_eq!(returned(s.call(5, 12, &w.done())), [0, 0, 0, 0], "Store gives the null handle");
    assert!(!dir.join("G!1").exists());
}

/// SDS FS_Replace: new content is created and modified now by the
/// caller; FS_Copy keeps when the file was made but not its version.
#[test]
fn replace_renews_created_and_a_copy_keeps_created_but_takes_the_next_version() {
    let (s, _) = service("replace");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Note")), attr(CREATED_ON, long_value(1000))], b"one");
    let copy = {
        let mut w = Writer::default();
        w.long(f).long(d);
        write_sequence(&mut w, &[]);
        w.word(0).bytes(&sess);
        handle(s.call(5, 10, &w.done()))
    };
    let c = get_attributes(&s, 5, &sess, copy, &[CREATED_ON, VERSION]);
    assert_eq!((value(&c, CREATED_ON), value(&c, VERSION)), (long_value(1000), vec![2]));
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[]);
    w.word(1).bytes(&sess);
    let fin = s.call(5, 14, &w.done());
    returned(give_bulk(fin, b"two"));
    assert_ne!(value(&get_attributes(&s, 5, &sess, f, &[CREATED_ON]), CREATED_ON), long_value(1000));
}

/// The SDS server never checks a session's verifier after Logon
/// (check_session): a changed one is not an error.
#[test]
fn a_session_is_known_by_its_token_whatever_verifier_comes_with_it() {
    let (s, _) = service("verifier");
    let mut sess = session(&s, 5);
    let last = sess.len() - 1;
    sess[last] ^= 0xff;
    drawer(&s, 5, &sess);
}

/// SDS FS_Retrieve sends a host text file (no type of its own, all
/// ASCII) with each LF as CR; a file stored through Filing goes as stored.
#[test]
fn a_host_text_file_is_retrieved_with_line_feeds_as_carriage_returns_and_a_stored_one_as_stored() {
    let (s, dir) = service("text");
    std::fs::write(dir.join("Lines"), b"one\ntwo\n").unwrap();
    std::fs::write(dir.join("Binary"), b"x\n\x80").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let t = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Lines"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, t, &[TYPE]), TYPE), long_value(T_TEXT), "typed text from its bytes");
    assert_eq!(retrieve(&s, 5, &sess, t), b"one\rtwo\r");
    let b = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Binary"))]));
    assert_eq!(retrieve(&s, 5, &sess, b), b"x\n\x80");
    // A compiled TIP table is all ASCII but for its counts, which can be
    // 10: ViewPoint crashes at 7600 with them changed.
    for (name, bytes) in [("KeyboardKey.TIPC", &b"TIPTABLE4FMFFTSU((1/U9(1\nKeyboardUp)))D((1/D9(1\x0cKeyboardDown)))"[..]), ("Counts", b"(1\x0eCopy)(1\nMode)")] {
        std::fs::write(dir.join(name), bytes).unwrap();
        let t = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(name.as_bytes()))]));
        assert_eq!(retrieve(&s, 5, &sess, t), bytes, "{name}");
    }
    let u = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Stored")), attr(TYPE, long_value(T_TEXT))], b"x\ny");
    assert_eq!(retrieve(&s, 5, &sess, u), b"x\ny", "a stored text file goes as it was stored");
}

#[test]
fn a_host_file_is_typed_by_its_first_bytes_and_made_by_nobody_in_particular() {
    let (s, dir) = service("sniff");
    std::fs::write(dir.join("Master"), b"Interpress/Xerox/3.0 \x80\x01").unwrap();
    std::fs::write(dir.join("Scan"), b"\x00\x01  RasterEncoding").unwrap();
    std::fs::write(dir.join("Empty"), b"").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let kind = |name: &[u8]| {
        let h = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(name))]));
        let a = get_attributes(&s, 5, &sess, h, &[TYPE, CREATED_BY, READ_BY]);
        assert_eq!(value(&a, CREATED_BY), user_value(&["  ".into(), "  ".into(), "  ".into()]));
        read_long(&value(&a, TYPE)).unwrap()
    };
    assert_eq!(kind(b"Master"), 4361);
    assert_eq!(kind(b"Scan"), 4428);
    assert_eq!(kind(b"Empty"), T_UNSPECIFIED);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"New"))], b"");
    let a = get_attributes(&s, 5, &sess, f, &[READ_BY, READ_ON, TYPE]);
    assert_eq!((value(&a, READ_BY), value(&a, READ_ON), value(&a, TYPE)), (user_value(&User::default()), long_value(0), long_value(0)), "a stored file was never read");
}

/// The drawer's subtreeSizeLimit holds what goes in it (SDS CheckLimit):
/// a store past it is SpaceError [allocationExceeded]; subtreeSize counts
/// pages; a directory whose children are uniquely named takes no second
/// file of a name.
#[test]
fn a_store_past_the_drawers_subtree_size_limit_or_a_unique_name_is_refused() {
    let (s, _) = service("subtree");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    returned(change_attributes(&s, 5, &sess, d, &[attr(SUBTREE_SIZE_LIMIT, long_value(1024)), attr(CHILDREN_UNIQUELY_NAMED, bool_value(true))]));
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Page"))], &[1; 500]);
    assert_eq!(value(&get_attributes(&s, 5, &sess, d, &[SUBTREE_SIZE]), SUBTREE_SIZE), long_value(512));
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Big"))]);
    w.word(0).word(1).bytes(&sess);
    let f = s.call(5, 12, &w.done());
    assert_eq!(aborted(give_bulk(f, &[2; 1000])), (13, vec![0, 0]));
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"page"))]);
    w.word(0).word(1).bytes(&sess);
    let f = s.call(5, 12, &w.done());
    // InsertionError [fileNotUnique].
    assert_eq!(aborted(give_bulk(f, &[3; 10])), (10, vec![0, 1]));
}

/// Every directory above has its limit looked at, for a store, a copy and
/// a move (SDS PropagateSubtreeChanges: SpaceError [allocationExceeded]);
/// a move inside the directory that has the limit adds nothing to it.
#[test]
fn a_folders_own_size_limit_stops_a_store_a_copy_and_a_move_into_it() {
    let (s, _) = service("folder-limit");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let folder = |at: u32, name: &[u8], more: &[Attribute]| {
        let mut w = Writer::default();
        w.long(at);
        let mut attrs = vec![attr(NAME, string_value(name)), attr(IS_DIRECTORY, bool_value(true)), attr(TYPE, long_value(T_DIRECTORY))];
        attrs.extend(more.iter().cloned());
        write_sequence(&mut w, &attrs);
        handle(s.call(5, 4, &w.word(0).bytes(&sess).done()))
    };
    let small = folder(d, b"Small", &[attr(SUBTREE_SIZE_LIMIT, long_value(1024))]);
    let inner = folder(small, b"Inner", &[]);
    let big = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Big"))], &[1; 1100]);
    let page = store(&s, 5, &sess, small, &[attr(NAME, string_value(b"Page"))], &[1; 1000]);
    let full = (13, vec![0, 0]);
    let mut w = Writer::default();
    w.long(inner);
    write_sequence(&mut w, &[attr(NAME, string_value(b"More"))]);
    let f = s.call(5, 12, &w.word(0).word(1).bytes(&sess).done());
    assert_eq!(aborted(give_bulk(f, &[2; 10])), full);
    let into = |procedure: u16, file: u32| {
        let mut w = Writer::default();
        w.long(file).long(inner).word(0);
        if procedure == 10 {
            w.word(0);
        }
        s.call(5, procedure, &w.bytes(&sess).done())
    };
    assert_eq!(aborted(into(10, big)), full);
    assert_eq!(aborted(into(11, big)), full);
    returned(into(11, page));
}

/// GlobalView lists a volume's root with the filter type = 4098, and the
/// SDS File Service gives each drawer that type and Desktops 4352
/// (fsadmin CreateFileDrawer, CreateDesktopsDirAttributes): the drawers
/// are listed and Desktops is not.  A folder inside a drawer stays a
/// plain directory.
#[test]
fn a_volume_root_listed_for_file_drawers_shows_its_drawers_but_not_desktops() {
    let base = std::env::temp_dir().join(format!("dunnock-filing-drawer-type-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let share = |drawer: &str| {
        let dir = base.join(drawer);
        std::fs::create_dir_all(&dir).unwrap();
        Share { server: "Vol1:Dunnock:Xerox".into(), volume: drawer.into(), dir }
    };
    std::fs::create_dir_all(base.join("Fs1").join("Inner")).unwrap();
    let ch = crate::xns::clearinghouse::tests::directory_with(&[("John Smith", "secret")], Offered { filing: true, ..Offered::default() });
    let s = Arc::new(Service::new(Tree::new(vec![share("Desktops"), share("Fs1")]), ch));
    let Outcome::Return(sess) = logon_to(&s, 5, "Vol1") else { panic!("logon") };
    let mut w = Writer::default();
    w.long(0).word(1).long(NAME);
    // Scope: one filter, equal [type, 4098], no interpretation.
    w.word(1).word(2).word(2).long(TYPE).word(2).long(T_FILE_DRAWER).word(0);
    w.word(1).bytes(&sess);
    let Outcome::ReturnWithBulk { bulk, .. } = s.call(5, 18, &w.done()) else { panic!("list") };
    let names: Vec<Vec<u16>> = segments(&bulk).iter().map(|a| value(a, NAME)).collect();
    assert_eq!(names, vec![string_value(b"Fs1")]);
    let types: Vec<u32> = list(&s, 5, &sess, 0, &[TYPE]).iter().map(|a| read_long(&value(a, TYPE)).unwrap()).collect();
    assert_eq!(types, vec![T_DESKTOPS, T_FILE_DRAWER]);
    let fs1 = handle(open(&s, 5, &sess, 0, &[attr(NAME, string_value(b"Fs1"))]));
    let inner: Vec<u32> = list(&s, 5, &sess, fs1, &[TYPE]).iter().map(|a| read_long(&value(a, TYPE)).unwrap()).collect();
    assert_eq!(inner, vec![T_DIRECTORY]);
}

/// A drawer carries its owner as attribute 4351, a string, as SDS
/// fsadmin CreateFileDrawer gives it; a folder inside has none (asked
/// for it, it answers an empty value).
#[test]
fn a_drawer_gives_its_owner_as_attribute_4351_and_a_folder_inside_does_not() {
    let s = service_with_policy("drawer-owner", &[("John Smith:Dunnock:Xerox", crate::volumes::rights::ALL)], 0);
    let Outcome::Return(sess) = logon(&s, 5, "secret") else { panic!("logon") };
    let listed = list(&s, 5, &sess, 0, &[NAME, DRAWER_OWNER]);
    assert_eq!(value(&listed[0], DRAWER_OWNER), string_value(b"John Smith:Dunnock:Xerox"));
    let d = drawer(&s, 5, &sess);
    std::fs::create_dir_all(s.tree().shares[0].dir.join("Inner")).unwrap();
    let inner = list(&s, 5, &sess, d, &[NAME, DRAWER_OWNER]);
    assert_eq!(inner.len(), 1);
    assert_eq!(value(&inner[0], DRAWER_OWNER), Vec::<u16>::new(), "asked for, so answered, with no value");
}

#[test]
fn every_attribute_type_asked_for_is_answered_in_order_one_a_file_lacks_with_an_empty_value() {
    let (s, _) = service("asked");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"hi");
    // The types GlobalView lists a folder with; 4420 is its own.
    let types = [FILE_ID, IS_DIRECTORY, NAME, PARENT_ID, POSITION, TYPE, VERSION, 4420];
    for got in [list(&s, 5, &sess, d, &types).remove(0), get_attributes(&s, 5, &sess, f, &types)] {
        assert_eq!(got.iter().map(|a| a.kind).collect::<Vec<_>>(), types, "every type, in the order asked");
        assert_eq!(value(&got, 4420), Vec::<u16>::new(), "no value: an empty one");
    }
    // A file asked for its ordering gives the default; all of a file's
    // attributes leave out those only a directory has.
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[ORDERING]), ORDERING), Order::default().value());
    let all = get_attributes(&s, 5, &sess, f, &[ALL]);
    for k in [SUBTREE_SIZE_LIMIT, CHILDREN_UNIQUELY_NAMED, ORDERING, DEFAULT_ACCESS_LIST] {
        assert!(all.iter().all(|a| a.kind != k), "a file's all has no {k}");
    }
    let all = get_attributes(&s, 5, &sess, d, &[ALL]);
    for k in [SUBTREE_SIZE_LIMIT, CHILDREN_UNIQUELY_NAMED, ORDERING, DEFAULT_ACCESS_LIST] {
        assert!(all.iter().any(|a| a.kind == k), "a directory's all has {k}");
    }
}

/// An access list on the wire names each entry as a Clearinghouse name,
/// organization first (Filing AccessEntry key).
#[test]
fn access_list_entries_go_on_the_wire_organization_first_and_are_read_that_way() {
    use crate::volumes::rights;
    let s = service_with_policy("aclorder", &[("John Smith:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let wire = |org: &str, domain: &str, object: &str, types: &[u16], defaulted: bool| {
        let mut w = Writer::default();
        w.word(1).string(org).string(domain).string(object).word(types.len() as u16);
        for t in types {
            w.word(*t);
        }
        w.bool(defaulted);
        words(&w.done())
    };
    assert_eq!(value(&get_attributes(&s, 5, &sess, d, &[ACCESS_LIST]), ACCESS_LIST), wire("Xerox", "Dunnock", "John Smith", &[0xffff], true));
    // A list a client gives grants John read only: Replace is refused.
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Mine")), attr(ACCESS_LIST, wire("Xerox", "Dunnock", "John Smith", &[0], false))], b"m");
    assert!(matches!(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Mine"))]), Outcome::Return(_)), "read");
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[]);
    w.word(1).bytes(&sess);
    assert_eq!(aborted(s.call(5, 14, &w.done())), (6, vec![0, 0]), "no write");
}

/// Each interpreted attribute's value decodes as exactly its Filing 5
/// type, no word over or short: a Mesa client (GlobalView) reads a value
/// with the type's description and calls a value with words left over a
/// parameterInconsistency.  Position is a SEQUENCE OF UNSPECIFIED (SDS
/// PositionToAttr), not a LONG CARDINAL.
#[test]
fn each_attribute_globalview_lists_decodes_as_exactly_its_filing_type() {
    let (s, _) = service("typed");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"hi");
    let types = [FILE_ID, IS_DIRECTORY, NAME, PARENT_ID, POSITION, TYPE, VERSION, 4420];
    let exact = |kind: u32, v: &[u16]| -> bool {
        match kind {
            FILE_ID | PARENT_ID => v.len() == 5,
            IS_DIRECTORY | VERSION => v.len() == 1,
            TYPE => v.len() == 2,
            NAME => v.first().is_some_and(|&n| v.len() == 1 + usize::from(n).div_ceil(2)),
            POSITION => v.first().is_some_and(|&n| v.len() == 1 + usize::from(n)),
            _ => v.is_empty(),
        }
    };
    for listed in [list(&s, 5, &sess, 0, &types), list(&s, 5, &sess, d, &types)] {
        assert!(!listed.is_empty());
        for file in listed {
            for a in file {
                assert!(exact(a.kind, &a.value), "attribute {} = {:?}", a.kind, a.value);
            }
        }
    }
}

/// The names a List of `dir` with a scope gives, the scope's words
/// written by `scope` (its count first).
fn listed_names(s: &Arc<Service>, sess: &[u8], dir: u32, scope: impl Fn(&mut Writer)) -> Vec<String> {
    let mut w = Writer::default();
    w.long(dir).word(1).long(NAME);
    scope(&mut w);
    w.word(1).bytes(sess);
    let Outcome::ReturnWithBulk { bulk, .. } = s.call(5, 18, &w.done()) else { panic!("list") };
    segments(&bulk).iter().map(|a| String::from_utf8(read_string(&value(a, NAME)).unwrap()).unwrap()).collect()
}

#[test]
fn a_deep_list_gives_each_folder_then_its_contents_walking_each_level_in_the_scopes_direction() {
    let (s, dir) = service("walk");
    for d in ["a", "c"] {
        std::fs::create_dir(dir.join(d)).unwrap();
    }
    for f in ["a/a1", "a/a2", "b", "c/c1"] {
        std::fs::write(dir.join(f), f).unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let depth2 = |w: &mut Writer| {
        w.word(1).word(3).word(2);
    };
    assert_eq!(listed_names(&s, &sess, d, depth2), ["a", "a1", "a2", "b", "c", "c1"]);
    let backward = |w: &mut Writer| {
        w.word(2).word(3).word(2).word(1).word(1);
    };
    assert_eq!(listed_names(&s, &sess, d, backward), ["c", "c1", "b", "a", "a2", "a1"]);
    let three = |w: &mut Writer| {
        w.word(2).word(3).word(2).word(0).word(3);
    };
    assert_eq!(listed_names(&s, &sess, d, three), ["a", "a1", "a2"]);
}

#[test]
fn a_deep_list_can_match_pathnames_from_the_folder_listed_as_services_11_2_does() {
    let (s, dir) = service("pathnames");
    std::fs::create_dir_all(dir.join("Memos/Old")).unwrap();
    for f in ["Top.mesa", "Memos/Tool.mesa", "Memos/Tool.bcd", "Memos/Old/Tool.mesa"] {
        std::fs::write(dir.join(f), f).unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let matching = |pattern: &[u8]| {
        listed_names(&s, &sess, d, |w| {
            w.word(2).word(3).word(65535).word(2);
            let mut filter = Writer::default();
            filter.word(11).long(PATHNAME).words(&string_value(pattern));
            w.bytes(&filter.done());
        })
    };
    assert_eq!(matching(b"memos/*.mesa"), ["Tool.mesa"]);
    assert_eq!(matching(b"**/*.mesa"), ["Tool.mesa", "Tool.mesa", "Top.mesa"]);
    assert_eq!(matching(b"Memos/Old"), ["Old"]);
}

#[test]
fn a_list_of_depth_zero_gives_nothing_and_a_count_of_zero_sets_no_limit() {
    let (s, dir) = service("depth0");
    for f in ["x", "y"] {
        std::fs::write(dir.join(f), f).unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    assert!(listed_names(&s, &sess, d, |w| {
        w.word(1).word(3).word(0);
    })
    .is_empty());
    assert_eq!(listed_names(&s, &sess, d, |w| {
        w.word(1).word(0).word(0);
    }), ["x", "y"]);
}

#[test]
fn a_scope_ordering_orders_each_directory_and_a_descending_one_walks_it_backward() {
    let (s, dir) = service("ordering");
    for f in ["x", "z", "y"] {
        std::fs::write(dir.join(f), f).unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    // ordering [key name, ascending FALSE, interpretation string]
    assert_eq!(listed_names(&s, &sess, d, |w| {
        w.word(1).word(4).long(NAME).word(0).word(7);
    }), ["z", "y", "x"]);
    // ...and backward on top of it is ascending again.
    assert_eq!(listed_names(&s, &sess, d, |w| {
        w.word(2).word(4).long(NAME).word(0).word(7).word(1).word(1);
    }), ["x", "y", "z"]);
}

#[test]
fn find_passes_over_a_folder_that_fails_the_filter_but_looks_inside_it() {
    let (s, dir) = service("findinside");
    std::fs::create_dir(dir.join("box")).unwrap();
    std::fs::write(dir.join("box/note"), "inside").unwrap();
    std::fs::write(dir.join("zeta"), "outside").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    // Find [directory, scope: depth 2 and isDirectory = FALSE, controls].
    let mut w = Writer::default();
    w.long(d).word(2).word(3).word(2).word(2).word(2).long(IS_DIRECTORY).words(&[0]).word(0).word(0).bytes(&sess);
    let f = handle(s.call(5, 17, &w.done()));
    assert_eq!(retrieve(&s, 5, &sess, f), b"inside", "box is passed over, but note within it comes before zeta");
}

#[test]
fn a_handle_opened_for_reading_only_may_not_write_and_gets_its_controls_back_one_by_one() {
    let (s, _dir) = service("access");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"x");
    returned(close(&s, 5, &sess, h));
    // Open with controls [access: (read)].
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(NAME, string_value(b"Memo"))]);
    w.long(d).word(1).word(2).word(1).word(0).bytes(&sess);
    let r = handle(s.call(5, 2, &w.done()));
    let mut w = Writer::default();
    w.long(r).bytes(&sess);
    assert_eq!(aborted(s.call(5, 5, &w.done())), (6, vec![0, 0]), "Delete needs write through the handle");
    // GetControls [lock, timeout, access].
    let get = |h: u32| {
        let mut w = Writer::default();
        w.long(h).word(3).word(0).word(1).word(2).bytes(&sess);
        returned(s.call(5, 6, &w.done()))
    };
    let mut w = Writer::default();
    w.word(3).word(0).word(0).word(1).word(20).word(2).word(1).word(0);
    assert_eq!(get(r), w.done(), "no lock, timeout 20, read alone");
    let full = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))]));
    let mut w = Writer::default();
    w.word(3).word(0).word(0).word(1).word(20).word(2).words(&[0, 1, 2, 3, 4]);
    assert_eq!(get(full), w.done(), "every right named, never fullAccess");
    let open_for = |types: &[u16]| {
        let mut w = Writer::default();
        write_sequence(&mut w, &[attr(NAME, string_value(b"Memo"))]);
        w.long(d).word(1).word(2).words(types).bytes(&sess);
        s.call(5, 2, &w.done())
    };
    // Mesa clients ask for fullAccess as the one type 177777B.
    let all = handle(open_for(&[0xffff]));
    let mut w = Writer::default();
    w.word(3).word(0).word(0).word(1).word(20).word(2).words(&[0, 1, 2, 3, 4]);
    assert_eq!(get(all), w.done());
    // An access type past remove is ControlValueError [illegal, access].
    assert_eq!(aborted(open_for(&[5])), (3, vec![0, 0, 0, 2]));
    assert_eq!(aborted(open_for(&[0, 0xffff])), (3, vec![0, 0, 0, 2]));
}

#[test]
fn logon_refuses_nobody_and_a_full_session_table_instead_of_dropping_a_session() {
    let (s, _dir) = service("nobody");
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    let mut nobody = Writer::default();
    Name::new("", "", "").write(&mut nobody);
    w.word(0).words(&words(&nobody.done())).word(0);
    assert_eq!(aborted(s.call(5, 0, &w.done())), (7, vec![0, 0]), "AuthenticationError [credentialsInvalid]");
    let first = session(&s, 5);
    for _ in 1..MAX_SESSIONS {
        session(&s, 5);
    }
    assert_eq!(aborted(logon(&s, 5, "secret")), (11, vec![0, 1]), "ServiceError [serviceFull]");
    let d = drawer(&s, 5, &first);
    assert_ne!(d, 0, "the first session is still there");
}

#[test]
fn another_sessions_exclusive_lock_stops_reading_and_its_share_lock_stops_changing() {
    let (s, _dir) = service("implicit");
    let sess = session(&s, 5);
    let other = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let od = drawer(&s, 5, &other);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Ledger"))], b"x");
    let lock = |lock: u16| {
        let mut w = Writer::default();
        write_sequence(&mut w, &[attr(NAME, string_value(b"Ledger"))]);
        w.long(od).word(1).word(0).word(lock).bytes(&other);
        handle(s.call(5, 2, &w.done()))
    };
    let shared = lock(1);
    assert_eq!(retrieve(&s, 5, &sess, h), b"x", "a share lock lets others read");
    let rename = || change_attributes(&s, 5, &sess, h, &[attr(NAME, string_value(b"Journal"))]);
    assert_eq!(aborted(rename()), (6, vec![0, 4]), "but not change");
    returned(close(&s, 5, &other, shared));
    let exclusive = lock(2);
    let mut w = Writer::default();
    w.long(h).word(1).long(NAME).bytes(&sess);
    assert_eq!(aborted(s.call(5, 8, &w.done())), (6, vec![0, 4]), "an exclusive lock stops GetAttributes");
    returned(close(&s, 5, &other, exclusive));
    returned(rename());
}

#[test]
fn a_byte_range_starts_inside_the_file_marks_it_read_and_a_write_takes_every_byte_sent() {
    let (s, dir) = service("ranges");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Digits"))], b"0123");
    let mut w = Writer::default();
    w.long(f).long(4).long(1).word(1).bytes(&sess);
    assert_eq!(aborted(s.call(5, 22, &w.done())), (16, vec![0, 2]), "RangeError [unreasonable] at the end");
    let mut w = Writer::default();
    w.long(f).long(3).long(1).word(1).bytes(&sess);
    assert_eq!(sent(s.call(5, 22, &w.done())).as_deref(), Some(&b"3"[..]));
    assert_ne!(value(&get_attributes(&s, 5, &sess, f, &[READ_ON]), READ_ON), long_value(0), "read now");
    // ReplaceBytes [first 1, count 1] with three bytes: all three go in.
    let mut w = Writer::default();
    w.long(f).long(1).long(1).word(1).bytes(&sess);
    let fin = s.call(5, 23, &w.done());
    returned(give_bulk(fin, b"abc"));
    assert_eq!(std::fs::read(dir.join("Digits!1")).unwrap(), b"0abc");
}

#[test]
fn replace_keeps_a_created_date_the_client_gives_and_a_type_of_directory_makes_no_folder() {
    let (s, dir) = service("replacecreated");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Doc"))], b"old");
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[attr(CREATED_ON, long_value(2_600_000_000))]);
    w.word(1).bytes(&sess);
    let fin = s.call(5, 14, &w.done());
    returned(give_bulk(fin, b"new"));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[CREATED_ON]), CREATED_ON), long_value(2_600_000_000));
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Typed")), attr(TYPE, long_value(T_DIRECTORY))]);
    w.word(0).bytes(&sess);
    handle(s.call(5, 4, &w.done()));
    assert!(dir.join("Typed!1").is_file(), "only isDirectory makes a directory");
}

#[test]
fn a_moved_file_takes_the_next_version_where_it_goes_and_is_modified_now() {
    let (s, dir) = service("moveversion");
    std::fs::create_dir(dir.join("Inbox")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let inbox = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Inbox"))]));
    store(&s, 5, &sess, inbox, &[attr(NAME, string_value(b"Memo"))], b"one");
    std::fs::write(dir.join("Memo"), b"two").unwrap();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    std::fs::File::options().write(true).open(dir.join("Memo")).unwrap().set_modified(old).unwrap();
    let f = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))]));
    let before = read_long(&value(&get_attributes(&s, 5, &sess, f, &[MODIFIED_ON]), MODIFIED_ON)).unwrap();
    let mut w = Writer::default();
    w.long(f).long(inbox).word(0).bytes(&sess);
    returned(s.call(5, 11, &w.done()));
    let a = get_attributes(&s, 5, &sess, f, &[VERSION, MODIFIED_ON]);
    assert_eq!(value(&a, VERSION), vec![2]);
    assert!(read_long(&value(&a, MODIFIED_ON)).unwrap() > before);
}

#[test]
fn a_rename_keeping_the_name_keeps_the_version_and_a_unique_folder_does_not_count_the_file_itself() {
    let (s, _dir) = service("renameversion");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Unique")), attr(IS_DIRECTORY, bool_value(true)), attr(CHILDREN_UNIQUELY_NAMED, bool_value(true))]);
    w.word(0).bytes(&sess);
    let u = handle(s.call(5, 4, &w.done()));
    let f = store(&s, 5, &sess, u, &[attr(NAME, string_value(b"memo")), attr(VERSION, vec![7])], b"x");
    returned(change_attributes(&s, 5, &sess, f, &[attr(NAME, string_value(b"MEMO"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[VERSION]), VERSION), vec![7]);
    returned(change_attributes(&s, 5, &sess, f, &[attr(NAME, string_value(b"Note"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[VERSION]), VERSION), vec![1], "a new name takes its next version");
    // Copying Note into its own unique folder: InsertionError [fileNotUnique].
    let mut w = Writer::default();
    w.long(f).long(u).word(0).word(0).bytes(&sess);
    assert_eq!(aborted(s.call(5, 10, &w.done())), (10, vec![0, 1]));
}

#[test]
fn changing_only_an_access_list_still_needs_write_on_the_file() {
    let (s, _dir) = service("aclwrite");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"x");
    returned(close(&s, 5, &sess, f));
    // Open with access (owner) alone.
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(NAME, string_value(b"Memo"))]);
    w.long(d).word(1).word(2).word(1).word(2).bytes(&sess);
    let o = handle(s.call(5, 2, &w.done()));
    let acl = access_list(&[("John Smith", crate::volumes::rights::ALL)], false);
    assert_eq!(aborted(change_attributes(&s, 5, &sess, o, &[attr(ACCESS_LIST, acl)])), (6, vec![0, 0]));
}

#[test]
fn deleting_a_folder_removes_what_the_caller_may_write_and_keeps_the_rest_with_the_folder() {
    let s = service_with_policy("deletefolder", &[("*:Dunnock:Xerox", crate::volumes::rights::ALL)], 0);
    let dir = s.tree().shares[0].dir.clone();
    std::fs::create_dir(dir.join("Box")).unwrap();
    std::fs::write(dir.join("Box/mine"), b"m").unwrap();
    std::fs::write(dir.join("Box/theirs"), b"t").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let b = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Box"))]));
    let t = handle(open(&s, 5, &sess, b, &[attr(NAME, string_value(b"theirs"))]));
    let theirs = access_list(&[("Someone Else", crate::volumes::rights::ALL)], false);
    returned(change_attributes(&s, 5, &sess, t, &[attr(ACCESS_LIST, theirs)]));
    returned(close(&s, 5, &sess, t));
    let mut w = Writer::default();
    w.long(b).bytes(&sess);
    assert_eq!(aborted(s.call(5, 5, &w.done())), (6, vec![0, 0]));
    assert!(!dir.join("Box/mine").exists() && dir.join("Box/theirs").exists());
}

#[test]
fn a_file_id_opens_its_file_whatever_parent_id_comes_with_it() {
    let (s, dir) = service("openid");
    std::fs::create_dir(dir.join("Elsewhere")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"memo");
    let id = value(&get_attributes(&s, 5, &sess, f, &[FILE_ID]), FILE_ID);
    let e = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Elsewhere"))]));
    let other = value(&get_attributes(&s, 5, &sess, e, &[FILE_ID]), FILE_ID);
    let h = handle(open(&s, 5, &sess, 0, &[attr(FILE_ID, id), attr(PARENT_ID, other)]));
    assert_eq!(retrieve(&s, 5, &sess, h), b"memo");
}

#[test]
fn a_serialized_file_carries_the_sds_attributes_in_their_order_and_is_read_by_serializing() {
    let (s, _dir) = service("serialattrs");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo")), attr(VERSION, vec![4])], b"hi");
    let mut w = Writer::default();
    w.long(f).word(1).bytes(&sess);
    let Some(bulk) = sent(s.call(5, 15, &w.done())) else { panic!("serialize") };
    let mut r = Reader::new(&bulk);
    assert_eq!(r.long().unwrap(), 3);
    let kinds: Vec<u32> = read_sequence(&mut r).unwrap().iter().map(|a| a.kind).collect();
    assert_eq!(kinds, [ACCESS_LIST, CHECKSUM, CREATED_BY, CREATED_ON, DATA_SIZE, IS_DIRECTORY, NAME, TYPE], "no version, modified, read or ordering");
    assert_ne!(value(&get_attributes(&s, 5, &sess, f, &[READ_ON]), READ_ON), long_value(0), "serializing reads it");
}

#[test]
fn a_folder_nobody_ordered_is_by_name_and_serializes_an_interpreted_ordering_without_its_interpretation() {
    let (s, dir) = service("ordering");
    std::fs::create_dir(dir.join("Plain")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let plain = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Plain"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, plain, &[ORDERING]), ORDERING), [0, 9, 1, 0], "SDS FS_defaultOrdering");
    let by = |key, interpretation| Order { key, ascending: false, interpretation }.value();
    for (key, given, carried) in [(CREATED_ON, Interpretation::Time, Interpretation::None), (4938, Interpretation::Cardinal, Interpretation::Cardinal)] {
        returned(change_attributes(&s, 5, &sess, plain, &[attr(ORDERING, by(key, given))]));
        let mut w = Writer::default();
        w.long(plain).word(1).bytes(&sess);
        let Some(bulk) = sent(s.call(5, 15, &w.done())) else { panic!("serialize") };
        let mut r = Reader::new(&bulk);
        assert_eq!(r.long().unwrap(), 3);
        assert_eq!(value(&read_sequence(&mut r).unwrap(), ORDERING), by(key, carried), "ordered by {key}");
    }
}

/// A directory's names in the order it lists them, and their positions.
fn standing(s: &Arc<Service>, sess: &[u8], dir: u32) -> Vec<(String, Vec<u16>)> {
    list(s, 5, sess, dir, &[NAME, POSITION]).iter().map(|a| (String::from_utf8(read_string(&value(a, NAME)).unwrap()).unwrap(), value(a, POSITION))).collect()
}

fn names(standing: &[(String, Vec<u16>)]) -> Vec<&str> {
    standing.iter().map(|(n, _)| n.as_str()).collect()
}

fn folder(s: &Arc<Service>, sess: &[u8], dir: u32, name: &str, order: Order) -> u32 {
    store(s, 5, sess, dir, &[attr(NAME, string_value(name.as_bytes())), attr(IS_DIRECTORY, bool_value(true)), attr(ORDERING, order.value())], b"")
}

const BY_POSITION: Order = Order { key: POSITION, ascending: true, interpretation: Interpretation::None };

/// NSFile's DefaultPosition; SDS DuplicatePosition and GetMidPosition.
#[test]
fn a_folder_ordered_by_position_lists_files_as_they_came_and_where_they_are_put() {
    let (s, _dir) = service("byposition");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = folder(&s, &sess, d, "Mixed", BY_POSITION);
    let put = |name: &str, more: &[Attribute]| {
        let mut a = vec![attr(NAME, string_value(name.as_bytes()))];
        a.extend_from_slice(more);
        store(&s, 5, &sess, f, &a, b"x")
    };
    for name in ["cherry", "apple", "banana"] {
        put(name, &[]);
    }
    let now = standing(&s, &sess, f);
    assert_eq!(names(&now), ["cherry", "apple", "banana"]);
    assert!(now.windows(2).all(|w| w[0].1[1..] < w[1].1[1..]), "{now:?}");
    let fig = put("fig", &[attr(POSITION, now[0].1.clone())]);
    assert_eq!(names(&standing(&s, &sess, f)), ["cherry", "fig", "apple", "banana"], "right after the file it names");
    returned(change_attributes(&s, 5, &sess, fig, &[attr(POSITION, position::value(&position::LAST))]));
    assert_eq!(names(&standing(&s, &sess, f)), ["cherry", "apple", "banana", "fig"]);
    returned(change_attributes(&s, 5, &sess, fig, &[attr(POSITION, position::value(&position::FIRST))]));
    assert_eq!(names(&standing(&s, &sess, f)), ["fig", "cherry", "apple", "banana"]);
    returned(change_attributes(&s, 5, &sess, fig, &[attr(NAME, string_value(b"zucchini"))]));
    assert_eq!(names(&standing(&s, &sess, f)), ["zucchini", "cherry", "apple", "banana"], "a rename stays where it was");

    let newest = folder(&s, &sess, d, "Newest", Order { ascending: false, ..BY_POSITION });
    for name in ["one", "two", "three"] {
        store(&s, 5, &sess, newest, &[attr(NAME, string_value(name.as_bytes()))], b"x");
    }
    assert_eq!(names(&standing(&s, &sess, newest)), ["three", "two", "one"], "descending puts new files first");
}

/// SDS NewPositionForEntry and CheckPositionsInDir.
#[test]
fn positions_follow_the_folders_order_and_stay_put_when_a_file_comes_between() {
    let (s, dir) = service("byname");
    for name in ["b", "d", "f"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let before = standing(&s, &sess, d);
    assert_eq!(names(&before), ["b", "d", "f"]);
    assert!(before.windows(2).all(|w| w[0].1[1..] < w[1].1[1..]), "{before:?}");
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"c"))], b"x");
    std::fs::write(dir.join("e"), b"x").unwrap();
    let after = standing(&s, &sess, d);
    assert_eq!(names(&after), ["b", "c", "d", "e", "f"]);
    assert!(before.iter().all(|f| after.contains(f)), "a client part way through a listing goes on from where it was");
    assert!(after.windows(2).all(|w| w[0].1[1..] < w[1].1[1..]), "{after:?}");
    // From now on the order is by position, and it is the order it had.
    let g = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"a folder")), attr(IS_DIRECTORY, bool_value(true))], b"");
    for name in ["z", "y", "x"] {
        store(&s, 5, &sess, g, &[attr(NAME, string_value(name.as_bytes()))], b"x");
    }
    returned(change_attributes(&s, 5, &sess, g, &[attr(ORDERING, BY_POSITION.value())]));
    store(&s, 5, &sess, g, &[attr(NAME, string_value(b"a"))], b"x");
    assert_eq!(names(&standing(&s, &sess, g)), ["x", "y", "z", "a"]);
}

#[test]
fn a_file_that_finds_no_room_at_the_end_of_a_folder_has_the_positions_spread_anew() {
    let (s, dir) = service("manypositions");
    std::fs::create_dir(dir.join("Many")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Many"))]));
    returned(change_attributes(&s, 5, &sess, f, &[attr(ORDERING, BY_POSITION.value())]));
    let node = s.handle(f, Reader::new(&sess).long().unwrap(), false).unwrap();
    // As tight as it gets: the last file's position has no room after it.
    let mut last = vec![0xffff; position::MAX_WORDS];
    last[0] = 0xfffe;
    std::fs::write(dir.join("Many/last"), b"x").unwrap();
    let n = s.tree().child_node(&node, "last").unwrap();
    let mut meta = s.tree().meta(&n);
    meta.stand(Some(position::value(&last)));
    s.tree().set_meta(&n, meta).unwrap();
    store(&s, 5, &sess, f, &[attr(NAME, string_value(b"a new one"))], b"x");
    let now = standing(&s, &sess, f);
    assert_eq!(names(&now), ["last", "a new one"]);
    assert!(now.iter().all(|(_, p)| p[0] == 1), "spread anew: {now:?}");
}

#[test]
fn logon_of_a_user_with_no_simple_key_cannot_be_authenticated() {
    let (s, _dir) = service("nokey");
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value("Nobody Here")).words(&[hash("secret")]);
    assert_eq!(aborted(s.call(5, 0, &w.done())), (11, vec![0, 0]), "ServiceError [cannotAuthenticate]");
}

#[test]
fn opening_past_the_last_handle_is_an_undefined_error_and_leaves_the_others_open() {
    let (s, _dir) = service("handles");
    let sess = session(&s, 5);
    let first = drawer(&s, 5, &sess);
    let refused = loop {
        match open(&s, 5, &sess, 0, &[attr(NAME, string_value(b"Drawer"))]) {
            Outcome::Return(_) => {}
            o => break aborted(o),
        }
    };
    assert_eq!(refused, (15, vec![3, 0]), "UndefinedError [1400B]");
    assert_eq!(s.activity.state.lock().unwrap().handles.len(), MAX_HANDLES);
    get_attributes(&s, 5, &sess, first, &[NAME]);
}

#[test]
fn unifying_access_lists_marks_each_file_that_had_its_own_as_modified() {
    let (s, dir) = service("unify");
    std::fs::create_dir(dir.join("Box")).unwrap();
    std::fs::write(dir.join("Box/own"), b"o").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let b = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Box"))]));
    let f = handle(open(&s, 5, &sess, b, &[attr(NAME, string_value(b"own"))]));
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[attr(ACCESS_LIST, access_list(&[("John Smith", crate::volumes::rights::ALL)], false))]);
    w.bytes(&sess);
    returned(s.call(5, 9, &w.done()));
    // Back-date its modification, as if long ago.
    let node = s.handle(f, Reader::new(&sess).long().unwrap(), false).unwrap();
    let mut meta = s.tree().meta(&node);
    meta.modified_on = Some(5);
    s.tree().set_meta(&node, meta).unwrap();
    let mut w = Writer::default();
    w.long(b).bytes(&sess);
    returned(s.call(5, 20, &w.done()));
    assert!(read_long(&value(&get_attributes(&s, 5, &sess, f, &[MODIFIED_ON]), MODIFIED_ON)).unwrap() > 5);
}

/// SDS get_default_access_list_attributes gives both lists: a folder
/// that kept its default list would go on giving it to what is made in it.
#[test]
fn unifying_access_lists_takes_a_folders_default_access_list_away_too() {
    let (s, dir) = service("unify-default");
    std::fs::create_dir_all(dir.join("Box/Inner")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let b = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Box"))]));
    let f = handle(open(&s, 5, &sess, b, &[attr(NAME, string_value(b"Inner"))]));
    returned(change_attributes(&s, 5, &sess, f, &[attr(DEFAULT_ACCESS_LIST, access_list(&[("John Smith", crate::volumes::rights::ALL)], false))]));
    let mut w = Writer::default();
    w.long(b).bytes(&sess);
    returned(s.call(5, 20, &w.done()));
    let left = value(&get_attributes(&s, 5, &sess, f, &[DEFAULT_ACCESS_LIST]), DEFAULT_ACCESS_LIST);
    let (entries, defaulted) = read_access_list(&left).unwrap();
    assert!(defaulted, "still its own: {entries:?}");
}

/// A file's ID is its own: SDS takes it from the host file, so no two files
/// have one.  A copy that kept the ID of the file it was made from could be
/// opened in its place by an Open by ID.
#[test]
fn the_files_of_a_copied_folder_and_one_made_in_a_moved_files_place_have_ids_of_their_own() {
    let (s, dir) = service("own-ids");
    std::fs::create_dir_all(dir.join("Box")).unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let id_of = |h: u32| value(&get_attributes(&s, 5, &sess, h, &[FILE_ID]), FILE_ID);
    let named = |n: &[u8]| [attr(NAME, string_value(n))];
    let b = handle(open(&s, 5, &sess, d, &named(b"Box")));
    let inner = store(&s, 5, &sess, b, &named(b"Doc"), b"one");
    let mut w = Writer::default();
    w.long(b).long(d);
    write_sequence(&mut w, &named(b"Box 2"));
    w.word(0).bytes(&sess);
    let copy = handle(s.call(5, 10, &w.done()));
    let copied = handle(open(&s, 5, &sess, copy, &named(b"Doc")));
    assert_ne!(id_of(copied), id_of(inner));
    // Doc moves out, and another Doc is made where it was.
    let mut w = Writer::default();
    w.long(inner).long(d).word(0).bytes(&sess);
    returned(s.call(5, 11, &w.done()));
    let second = store(&s, 5, &sess, b, &named(b"Doc"), b"two");
    assert_ne!(id_of(second), id_of(inner));
}

/// A file put there on the host has an ID by its place, which moves with
/// the folder it is in.
#[test]
fn a_host_file_keeps_its_id_when_the_folder_it_is_in_is_renamed() {
    let (s, dir) = service("host-ids");
    std::fs::create_dir_all(dir.join("Box")).unwrap();
    std::fs::write(dir.join("Box/plain"), b"p").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let b = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Box"))]));
    let f = handle(open(&s, 5, &sess, b, &[attr(NAME, string_value(b"plain"))]));
    let id = value(&get_attributes(&s, 5, &sess, f, &[FILE_ID]), FILE_ID);
    returned(change_attributes(&s, 5, &sess, b, &[attr(NAME, string_value(b"Crate"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[FILE_ID]), FILE_ID), id);
}

/// GlobalView clients turn a sizeInPages they are given into dataSize on
/// Create, Store and Replace (NSFileCourierClientImpl CorrectSizeInPages);
/// SDS FS_Replace drops dataSize and keeps the content's size.
#[test]
fn replace_with_a_data_size_writes_the_content_and_keeps_its_size() {
    let (s, _) = service("replace-size");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Sized")), attr(DATA_SIZE, long_value(512))], b"one");
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[attr(DATA_SIZE, long_value(1024))]);
    w.word(1).bytes(&sess);
    let fin = s.call(5, 14, &w.done());
    returned(give_bulk(fin, b"three"));
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[DATA_SIZE]), DATA_SIZE), long_value(5));
}

#[test]
fn a_store_larger_than_memory_bulk_data_goes_to_disk_whole_and_an_abandoned_one_leaves_nothing() {
    use crate::xns::courier::{Call, Dispatch, Session, SST_BULK};
    struct Filing(Arc<Service>);
    impl Dispatch for Filing {
        fn call(&self, c: &Call) -> Outcome {
            self.0.call(c.version, c.procedure, &c.args)
        }
    }
    let (s, dir) = service("bigstore");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let message = |tid: u16, name: &[u8]| {
        let mut w = Writer::default();
        w.word(0).word(tid).long(PROGRAM).word(5).word(12).long(d);
        write_sequence(&mut w, &[attr(NAME, string_value(name))]);
        w.word(0).word(1).bytes(&sess);
        w.done()
    };
    let f = Filing(s.clone());
    let mut c = Session::default();
    c.data(0, &[0, 3, 0, 3], false, &f);
    assert!(c.data(0, &message(1, b"Big"), true, &f).is_empty(), "bulk data to come");
    // SDS FS_Store has no limit: more than the memory bound arrives whole.
    let chunk = vec![5u8; 1 << 20];
    let total = MAX_BULK + chunk.len();
    for _ in 0..total / chunk.len() - 1 {
        assert!(c.data(SST_BULK, &chunk, false, &f).is_empty());
    }
    let out = c.data(SST_BULK, &chunk, true, &f);
    assert_eq!(out[0].data[..2], [0, 2], "a return: {:?}", &out[0].data[..4.min(out[0].data.len())]);
    assert_eq!(std::fs::metadata(dir.join("Big!1")).unwrap().len(), total as u64);
    // A transfer given up mid-way leaves no file and no spool behind.
    assert!(c.data(0, &message(2, b"Gone"), true, &f).is_empty());
    c.data(SST_BULK, &chunk, false, &f);
    let out = c.attention(1);
    assert_eq!(out[0].data[..2], [0, 3], "an abort");
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != "Big!1" && !n.starts_with(".xns")).collect();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SDS FS_Retrieve reads the file into the stream a piece at a time, with
/// no limit: a GlobalView workspace over the memory bound comes back whole
/// and is never held in memory whole.  (GlobalView shows a refusal with
/// SpaceError [mediumFull] as too little room on its own disk.)
#[test]
fn a_file_over_the_memory_bound_is_retrieved_whole_a_piece_at_a_time() {
    use crate::xns::courier::{Call, Dispatch, Session, SST_BULK};
    struct Filing(Arc<Service>);
    impl Dispatch for Filing {
        fn call(&self, c: &Call) -> Outcome {
            self.0.call(c.version, c.procedure, &c.args)
        }
    }
    let (s, dir) = service("bigretrieve");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Workspace"))], &[7, 8, 9]);
    let total = MAX_BULK as u64 + (3 << 20) + 5;
    std::fs::OpenOptions::new().write(true).open(dir.join("Workspace!1")).unwrap().set_len(total).unwrap();
    let f = Filing(s.clone());
    let mut c = Session::default();
    c.data(0, &[0, 3, 0, 3], false, &f);
    let mut w = Writer::default();
    w.word(0).word(1).long(PROGRAM).word(5).word(13).long(h).word(1).bytes(&sess);
    let mut out = c.data(0, &w.done(), true, &f);
    let (mut got, mut head, mut largest, mut reply) = (0u64, Vec::new(), 0, None);
    for _ in 0..1_000_000 {
        for o in out.drain(..) {
            if o.sst == SST_BULK {
                assert!(reply.is_none(), "bulk data after the answer");
                if head.len() < 3 {
                    head.extend(o.data.iter().take(3 - head.len()));
                }
                got += o.data.len() as u64;
                largest = largest.max(o.data.len());
                assert_eq!(o.eom, got == total, "the end of message comes with the last byte");
            } else {
                reply = Some(o.data);
            }
        }
        if reply.is_some() {
            break;
        }
        out = c.poll();
    }
    assert_eq!(reply.as_deref().map(|r| &r[..4]), Some(&[0, 2, 0, 1][..]), "a return for transaction 1");
    assert_eq!((got, head), (total, vec![7, 8, 9]));
    assert!(largest < 1 << 20, "sent in pieces, the largest {largest} bytes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No File Service read or write has a size limit but the disk's (SDS
/// serialize_file, deserialize_main_file, FS_RetrieveBytes and
/// FS_ReplaceBytes have none): a folder holding a file past the old 64 MiB
/// memory bound serializes and deserializes whole, and its bytes past the
/// bound read and write by range.
#[test]
fn a_file_past_the_memory_bound_serializes_and_reads_and_writes_by_range() {
    use std::io::{Seek, SeekFrom, Write};
    let (s, dir) = service("bigserial");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    std::fs::create_dir(dir.join("Desk")).unwrap();
    let total = MAX_BULK as u64 + (1 << 20) + 3;
    let mut f = std::fs::File::create(dir.join("Desk/Workspace")).unwrap();
    f.set_len(total - 3).unwrap();
    f.seek(SeekFrom::End(0)).unwrap();
    f.write_all(b"end").unwrap();
    drop(f);
    let desk = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Desk"))]));
    let mut w = Writer::default();
    w.long(desk).word(1).bytes(&sess);
    let Some(bulk) = sent(s.call(5, 15, &w.done())) else { panic!("serialize") };
    assert!(bulk.len() as u64 > total, "{} bytes serialized", bulk.len());
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Desk Again"))]);
    w.word(0).word(1).bytes(&sess);
    handle(give_bulk(s.call(5, 16, &w.done()), &bulk));
    drop(bulk);
    let again = dir.join("Desk Again/Workspace!1");
    assert_eq!(std::fs::metadata(&again).unwrap().len(), total, "an odd length keeps its last byte out");
    let ws = handle(open(&s, 5, &sess, desk, &[attr(NAME, string_value(b"Workspace"))]));
    let mut w = Writer::default();
    w.long(ws).long((total - 3) as u32).long(3).word(1).bytes(&sess);
    assert_eq!(sent(s.call(5, 22, &w.done())).as_deref(), Some(&b"end"[..]), "bytes past the bound read");
    let mut w = Writer::default();
    w.long(ws).long(u32::MAX).long(2).word(1).bytes(&sess);
    returned(give_bulk(s.call(5, 23, &w.done()), b"!!"));
    let mut f = std::fs::File::open(dir.join("Desk/Workspace")).unwrap();
    f.seek(SeekFrom::End(-5)).unwrap();
    let mut tail = Vec::new();
    std::io::Read::read_to_end(&mut f, &mut tail).unwrap();
    assert_eq!(tail, b"end!!", "bytes past the bound write");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SDS unix_raise: a path too long for the host is AttributeValueError
/// [unreasonable, pathname], any other host error UndefinedError with the
/// host's own error number.
#[test]
fn a_host_error_becomes_the_filing_error_sds_raises_for_it() {
    let too_long = std::io::Error::from(std::io::ErrorKind::InvalidFilename);
    assert_eq!(Fail::from(too_long), Fail::AttributeValue(Problem::Unreasonable, PATHNAME));
    assert_eq!(Fail::from(std::io::Error::from_raw_os_error(5)), Fail::Undefined(5), "EIO keeps its number");
    assert_eq!(Fail::from(std::io::Error::from(std::io::ErrorKind::PermissionDenied)), Fail::Access(AccessProblem::AccessRightsInsufficient));
}

/// SDS gives every file it makes filed by the caller and now (24, 25:
/// `interprete_file_attributes_for_store`'s defaults, and
/// `deserialize_file`'s `get_filed_attributes` for a file inside a
/// deserialized tree) unless the client gives them; a checksum is never
/// kept (`interprete_file_attributes_for_store` drops it), so a
/// deserialized file's reads 177777B whatever it carried.
#[test]
fn files_made_get_filed_by_and_on_and_a_carried_checksum_is_not_kept() {
    let (s, _dir) = service("serfiled");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(3);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Top")), attr(IS_DIRECTORY, bool_value(true)), attr(TYPE, long_value(T_DIRECTORY)), attr(CHECKSUM, vec![0x1234])]);
    serial::write_stream(&mut w, &[]);
    w.bool(true).word(1);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Kid")), attr(FILED_ON, long_value(2_900_000_000))]);
    serial::write_stream(&mut w, &[0x4142]);
    w.bool(true).word(0);
    let bulk = w.done();
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[]);
    w.word(0).word(1).bytes(&sess);
    let top = handle(give_bulk(s.call(5, 16, &w.done()), &bulk));
    let a = get_attributes(&s, 5, &sess, top, &[CHECKSUM, FILED_BY, FILED_ON]);
    assert_eq!(value(&a, CHECKSUM), [0xffff]);
    let on = value(&a, FILED_ON);
    assert_eq!(on.len(), 2, "filed on is a time");
    assert!(((u32::from(on[0]) << 16) | u32::from(on[1])).abs_diff(super::tree::now(0)) < 60);
    assert!(!value(&a, FILED_BY).is_empty(), "filed by the caller");
    let kids = list(&s, 5, &sess, top, &[NAME, FILED_ON]);
    assert_eq!(value(&kids[0], FILED_ON), long_value(2_900_000_000), "a carried filed on is kept");
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Stored"))], b"x");
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[FILED_ON]), FILED_ON).len(), 2, "Store too");
}

/// SDS 14 p10.v5 `deserialize_file`: each file inside the tree gets its
/// index + 1 as its position, under every other attribute; a data file's
/// children are logged and none is made (`deserialize_data_file`).
#[test]
fn files_inside_a_deserialized_tree_take_their_places_and_a_data_file_makes_no_children() {
    let (s, _dir) = service("serpos");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(3);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Top")), attr(IS_DIRECTORY, bool_value(true)), attr(TYPE, long_value(T_DIRECTORY))]);
    serial::write_stream(&mut w, &[]);
    w.bool(true).word(3);
    for (name, kids) in [(&b"Ann"[..], 1u16), (&b"Bob"[..], 0), (&b"Cy"[..], 0)] {
        write_sequence(&mut w, &[attr(NAME, string_value(name))]);
        serial::write_stream(&mut w, &[0x4142]);
        w.bool(true).word(kids);
        for _ in 0..kids {
            write_sequence(&mut w, &[attr(NAME, string_value(b"Stray"))]);
            serial::write_stream(&mut w, &[0x4344]);
            w.bool(true).word(0);
        }
    }
    let bulk = w.done();
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[]);
    w.word(0).word(1).bytes(&sess);
    let top = handle(give_bulk(s.call(5, 16, &w.done()), &bulk));
    let kids = list(&s, 5, &sess, top, &[NAME, POSITION, NUMBER_OF_CHILDREN]);
    assert_eq!(kids.iter().map(|k| value(k, NAME)).collect::<Vec<_>>(), [string_value(b"Ann"), string_value(b"Bob"), string_value(b"Cy")]);
    assert_eq!(kids.iter().map(|k| value(k, POSITION)).collect::<Vec<_>>(), [vec![1, 1], vec![1, 2], vec![1, 3]]);
    assert_eq!(value(&kids[0], NUMBER_OF_CHILDREN), [0]);
}

#[test]
fn change_controls_changes_only_the_controls_it_names() {
    let (s, _dir) = service("changecontrols");
    let sess = session(&s, 5);
    let other = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let h = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Ledger"))], b"x");
    returned(close(&s, 5, &sess, h));
    // Open with [lock: exclusive].
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(NAME, string_value(b"Ledger"))]);
    w.long(d).word(1).word(0).word(2).bytes(&sess);
    let h = handle(s.call(5, 2, &w.done()));
    // ChangeControls [timeout: 7] keeps the lock (SDS FS_ChangeControls).
    let mut w = Writer::default();
    w.long(h).word(1).word(1).word(7).bytes(&sess);
    returned(s.call(5, 7, &w.done()));
    let mut w = Writer::default();
    w.long(h).word(2).word(0).word(1).bytes(&sess);
    let mut want = Writer::default();
    want.word(2).word(0).word(2).word(1).word(7);
    assert_eq!(returned(s.call(5, 6, &w.done())), want.done(), "still exclusive, timeout 7");
    let od = drawer(&s, 5, &other);
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(NAME, string_value(b"Ledger"))]);
    w.long(od).word(1).word(0).word(1).bytes(&other);
    assert_eq!(aborted(s.call(5, 2, &w.done())), (6, vec![0, 4]), "another session cannot share it");
    // ChangeControls [lock: none] keeps the timeout.
    let mut w = Writer::default();
    w.long(h).word(1).word(0).word(0).bytes(&sess);
    returned(s.call(5, 7, &w.done()));
    let mut w = Writer::default();
    w.long(h).word(2).word(0).word(1).bytes(&sess);
    let mut want = Writer::default();
    want.word(2).word(0).word(0).word(1).word(7);
    assert_eq!(returned(s.call(5, 6, &w.done())), want.done());
}

#[test]
fn serialize_checks_read_on_the_tree_before_its_sink_takes_a_null_one_and_stops_at_a_locked_file() {
    use crate::volumes::rights;
    let s = service_with_policy("serialize-null", &[("*:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let other = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Box")), attr(IS_DIRECTORY, bool_value(true))]);
    w.word(0).bytes(&sess);
    let b = handle(s.call(5, 4, &w.done()));
    let inner = store(&s, 5, &sess, b, &[attr(NAME, string_value(b"inner"))], b"i");
    let serialize = |sink: u16| {
        let mut w = Writer::default();
        w.long(b).word(sink).bytes(&sess);
        s.call(5, 15, &w.done())
    };
    // A null sink: nothing sent, and no error (SDS FS_Serialize).
    assert_eq!(returned(serialize(0)), Vec::<u8>::new());
    // Another session's exclusive lock on a file inside stops it.
    let od = drawer(&s, 5, &other);
    let ob = handle(open(&s, 5, &other, od, &[attr(NAME, string_value(b"Box"))]));
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(NAME, string_value(b"inner"))]);
    w.long(ob).word(1).word(0).word(2).bytes(&other);
    let locked = handle(s.call(5, 2, &w.done()));
    assert_eq!(aborted(serialize(1)), (6, vec![0, 4]), "AccessError [fileInUse]");
    returned(close(&s, 5, &other, locked));
    assert!(sent(serialize(1)).is_some());
    // No read on a file inside: AccessError [accessRightsInsufficient], null sink or not.
    returned(change_attributes(&s, 5, &sess, inner, &[attr(ACCESS_LIST, access_list(&[("Someone Else:Dunnock:Xerox", rights::ALL)], false))]));
    assert_eq!(aborted(serialize(0)), (6, vec![0, 0]));
    assert_eq!(aborted(serialize(1)), (6, vec![0, 0]));
}

/// In Filing a directory has content as a file does; SDS keeps it in the
/// directory's `.XNSDirContent` (FS_Store, FS_Retrieve, FS_Replace,
/// serialize_file and deserialize_directory through get_data_filename).
#[test]
fn a_directory_keeps_the_content_it_is_stored_with_through_replace_serialize_and_deserialize() {
    let (s, _dir) = service("dircontent");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Folder")), attr(IS_DIRECTORY, bool_value(true))], b"folder data");
    let inner = store(&s, 5, &sess, f, &[attr(NAME, string_value(b"inner"))], b"i");
    returned(close(&s, 5, &sess, inner));
    assert_eq!(retrieve(&s, 5, &sess, f), b"folder data");
    assert_eq!(value(&get_attributes(&s, 5, &sess, f, &[DATA_SIZE]), DATA_SIZE), long_value(11));
    assert_eq!(list(&s, 5, &sess, f, &[NAME]).len(), 1, "the content is no child");
    // Replace gives it new content.
    let mut w = Writer::default();
    w.long(f);
    write_sequence(&mut w, &[]);
    w.word(1).bytes(&sess);
    returned(give_bulk(s.call(5, 14, &w.done()), b"new"));
    assert_eq!(retrieve(&s, 5, &sess, f), b"new");
    // Serialized and deserialized, the copy has it too.
    let mut w = Writer::default();
    w.long(f).word(1).bytes(&sess);
    let Some(bulk) = sent(s.call(5, 15, &w.done())) else { panic!("serialize") };
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Again"))]);
    w.word(0).word(1).bytes(&sess);
    let again = handle(give_bulk(s.call(5, 16, &w.done()), &bulk));
    assert_eq!(retrieve(&s, 5, &sess, again), b"new");
    assert_eq!(list(&s, 5, &sess, again, &[NAME]).len(), 1);
}

#[test]
fn an_attribute_with_no_value_is_disallowed_and_a_wrong_one_illegal() {
    let (s, _dir) = service("novalue");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let create = |attrs: &[Attribute]| {
        let mut w = Writer::default();
        w.long(d);
        write_sequence(&mut w, attrs);
        w.word(0).bytes(&sess);
        s.call(5, 4, &w.done())
    };
    // SDS CheckAttribute: AttributeValueError [disallowed, type].
    assert_eq!(aborted(create(&[attr(NAME, vec![])])), (1, vec![0, 1, 0, 0, 0, NAME as u8]));
    assert_eq!(aborted(open(&s, 5, &sess, d, &[attr(FILE_ID, vec![])])), (1, vec![0, 1, 0, 0, 0, FILE_ID as u8]));
    assert_eq!(aborted(create(&[attr(NAME, vec![9])])), (1, vec![0, 0, 0, 0, 0, NAME as u8]));
}

#[test]
fn an_attribute_sent_with_words_too_many_is_given_back_in_its_own_length() {
    let (s, _dir) = service("attributelength");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(
        &mut w,
        &[
            attr(NAME, string_value(b"Folder")),
            attr(IS_DIRECTORY, vec![1]),
            attr(CHILDREN_UNIQUELY_NAMED, vec![1, 0]),
            attr(SUBTREE_SIZE_LIMIT, vec![1, 0, 7]),
            attr(ORDERING, vec![0, NAME as u16, 1, 0, 9]),
        ],
    );
    w.word(0).bytes(&sess);
    let f = handle(s.call(5, 4, &w.done()));
    let a = get_attributes(&s, 5, &sess, f, &[CHILDREN_UNIQUELY_NAMED, SUBTREE_SIZE_LIMIT, ORDERING]);
    // GlobalView 2.3's Filing client takes one word, two and four, or
    // gives up the whole reply.
    assert_eq!(value(&a, CHILDREN_UNIQUELY_NAMED), [1]);
    assert_eq!(value(&a, SUBTREE_SIZE_LIMIT), [1, 0]);
    assert_eq!(value(&a, ORDERING), [0, NAME as u16, 1, 0]);
}

#[test]
fn create_and_copy_refuse_a_null_directory_and_create_takes_its_controls_after_its_attributes() {
    let (s, _dir) = service("createorder");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let create = |dir: u32, attrs: &[Attribute], lock: Option<u16>| {
        let mut w = Writer::default();
        w.long(dir);
        write_sequence(&mut w, attrs);
        match lock {
            Some(l) => w.word(1).word(0).word(l),
            None => w.word(0),
        };
        w.bytes(&sess);
        s.call(5, 4, &w.done())
    };
    // SDS check_against_null_handle: HandleError [nullDisallowed].
    assert_eq!(aborted(create(0, &[attr(NAME, string_value(b"Top"))], None)), (9, vec![0, 1]));
    // A missing name wins over a bad control, and a bad control leaves nothing made.
    assert_eq!(aborted(create(d, &[], Some(7))), (0, vec![0, 5, 0, 0, 0, NAME as u8]));
    assert_eq!(aborted(create(d, &[attr(NAME, string_value(b"Made"))], Some(7))), (3, vec![0, 0, 0, 0]));
    assert!(list(&s, 5, &sess, d, &[NAME]).is_empty(), "nothing left behind");
    // Copy to the null handle: HandleError [nullDisallowed].
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"m");
    let mut w = Writer::default();
    w.long(f).long(0);
    write_sequence(&mut w, &[]);
    w.word(0).bytes(&sess);
    assert_eq!(aborted(s.call(5, 10, &w.done())), (9, vec![0, 1]));
}

#[test]
fn move_to_a_file_is_directory_required_before_the_file_is_in_use() {
    let (s, _dir) = service("moveorder");
    let sess = session(&s, 5);
    let other = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"m");
    let g = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Note"))], b"n");
    let od = drawer(&s, 5, &other);
    handle(open(&s, 5, &other, od, &[attr(NAME, string_value(b"Memo"))]));
    let mut w = Writer::default();
    w.long(f).long(g);
    write_sequence(&mut w, &[]);
    w.bytes(&sess);
    assert_eq!(aborted(s.call(5, 11, &w.done())), (9, vec![0, 2]), "HandleError [directoryRequired] first (SDS FS_Move)");
}

#[test]
fn byte_and_whole_transfers_look_at_their_bulk_data_before_access() {
    use crate::volumes::rights;
    let s = service_with_policy("bulkorder", &[("*:Dunnock:Xerox", rights::ALL)], 0);
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Locked")), attr(ACCESS_LIST, access_list(&[("Someone Else:Dunnock:Xerox", rights::ALL)], false))], b"x");
    // Retrieve and RetrieveBytes to a null sink: nothing, and no access needed.
    let mut w = Writer::default();
    w.long(f).word(0).bytes(&sess);
    assert_eq!(returned(s.call(5, 13, &w.done())), b"");
    let mut w = Writer::default();
    w.long(f).long(0).long(1).word(0).bytes(&sess);
    assert_eq!(returned(s.call(5, 22, &w.done())), b"");
    // Replace and ReplaceBytes from a null source: nothing, even on an invalid handle.
    let mut w = Writer::default();
    w.long(0x7777_7777);
    write_sequence(&mut w, &[]);
    w.word(0).bytes(&sess);
    returned(s.call(5, 14, &w.done()));
    let mut w = Writer::default();
    w.long(0x7777_7777).long(0).long(1).word(0).bytes(&sess);
    returned(s.call(5, 23, &w.done()));
    // An immediate sink still needs read.
    let mut w = Writer::default();
    w.long(f).word(1).bytes(&sess);
    assert_eq!(aborted(s.call(5, 13, &w.done())), (6, vec![0, 0]));
}

#[test]
fn every_pathname_component_carries_its_version_as_xde_strips_back_to_it() {
    let (s, _dir) = service("xdepath");
    let sess = session(&s, 5);
    let root = handle(open(&s, 5, &sess, 0, &[]));
    let root_attrs = get_attributes(&s, 5, &sess, root, &[CHILDREN_UNIQUELY_NAMED]);
    assert_eq!(value(&root_attrs, CHILDREN_UNIQUELY_NAMED), bool_value(true), "volume root has uniquely named drawers");
    let d = drawer(&s, 5, &sess);
    let d_path = read_string(&value(&get_attributes(&s, 5, &sess, d, &[PATHNAME]), PATHNAME)).unwrap();
    // SDS writes a version on every component, and XDE's FileTransfersNSB
    // cuts a directory's path back to its last "!": without one it is empty.
    assert_eq!(d_path, b"Drawer!1");
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Sub")), attr(IS_DIRECTORY, bool_value(true))]);
    w.word(0).bytes(&sess);
    let sub = handle(s.call(5, 4, &w.done()));
    let sub_path = read_string(&value(&get_attributes(&s, 5, &sess, sub, &[PATHNAME]), PATHNAME)).unwrap();
    assert_eq!(sub_path, b"Drawer!1/Sub!1");
    let f = store(&s, 5, &sess, sub, &[attr(NAME, string_value(b"Doc.mesa"))], b"hello");
    let f_path = read_string(&value(&get_attributes(&s, 5, &sess, f, &[PATHNAME]), PATHNAME)).unwrap();
    assert_eq!(f_path, b"Drawer!1/Sub!1/Doc.mesa!1");
    // Leading slash in pathname is accepted.
    let opened = handle(open(&s, 5, &sess, 0, &[attr(PATHNAME, string_value(b"/Drawer/Sub"))]));
    let opened_path = read_string(&value(&get_attributes(&s, 5, &sess, opened, &[PATHNAME]), PATHNAME)).unwrap();
    assert_eq!(opened_path, b"Drawer!1/Sub!1");
    // A slash alone and the empty pathname name no file.
    for none in [&b"/"[..], b""] {
        assert_eq!(aborted(open(&s, 5, &sess, 0, &[attr(PATHNAME, string_value(none))])), (6, vec![0, 5]));
    }
}

/// SDS XnsToUnixPathname and what it calls.
#[test]
fn a_pathname_is_read_as_sds_reads_it() {
    let read = |p: &[u8]| parse_pathname(p).unwrap_or_default();
    let one = |n: &[u8], v| vec![(n.to_vec(), v)];
    assert_eq!(read(b"Drawer//Don't ask!3/"), [one(b"Drawer", VERSION_HIGHEST), one(b"Don't ask", 3)].concat());
    assert_eq!(read(b"Yes!No!2"), one(b"Yes!No", 2));
    assert_eq!(read(b"Help!me"), one(b"Help!me", VERSION_HIGHEST));
    assert_eq!(read(b"Help'!1"), one(b"Help!1", VERSION_HIGHEST));
    assert_eq!(read(b"a'/b''!-"), one(b"a/b'", VERSION_LOWEST));
}

/// The bytes of "/" and "!" are ordinary letters in other character sets
/// (Japanese has both in many). SDS PrefixSpecialChars leaves them alone,
/// so a pathname neither quotes them nor is split at them.
#[test]
fn a_name_in_another_character_set_goes_through_a_pathname_whole() {
    for name in [&b"\xff\x30\x21\x2f\x27"[..], b"\xff\xff\x00\x30\x21\x21\x2f", b"a\xff\x26\x21\xff\x00/b"] {
        let mut path = Vec::new();
        quote_path_part(name, &mut path);
        path.extend_from_slice(b"!2/Doc!1");
        assert_eq!(parse_pathname(&path), Some(vec![(name.to_vec(), 2), (b"Doc".to_vec(), 1)]), "{path:x?}");
    }
    let mut path = Vec::new();
    quote_path_part(b"\xff\x30\x21", &mut path);
    assert_eq!(path, b"\xff\x30\x21\xff\x00");
}

#[test]
fn a_file_copied_in_on_the_host_keeps_its_xerox_name_in_its_pathname_and_when_changed() {
    let (s, dir) = service("host-name-path");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    std::fs::write(dir.join("Re%3A plan"), b"one").unwrap();
    let f = handle(open(&s, 5, &sess, d, &[attr(NAME, string_value(b"Re: plan"))]));
    let named = || read_string(&value(&get_attributes(&s, 5, &sess, f, &[PATHNAME]), PATHNAME)).unwrap();
    assert_eq!(named(), b"Drawer!1/Re: plan!1");
    returned(change_attributes(&s, 5, &sess, f, &[attr(TYPE, long_value(4353))]));
    assert_eq!(named(), b"Drawer!1/Re: plan!1");
}

#[test]
fn filing_4_controls_scope_and_null_file_id_work_for_installer() {
    let (s, _dir) = service("f4list");
    let sess = session(&s, 4);
    let d = drawer(&s, 4, &sess);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Scripts")), attr(IS_DIRECTORY, bool_value(true))]);
    w.word(0).bytes(&sess);
    let sub = handle(s.call(4, 4, &w.done()));
    let _ = store(&s, 4, &sess, sub, &[attr(NAME, string_value(b"DLion.script"))], &[1u8; 600]);
    let _ = store(&s, 4, &sess, sub, &[attr(NAME, string_value(b"Small.txt"))], b"hi");

    // Filing 4 Open with NULL_ID alongside NAME and a 1-word access control bitmask (0x10 = read).
    let mut w = Writer::default();
    write_sequence(&mut w, &[attr(FILE_ID, NULL_ID.to_vec()), attr(NAME, string_value(b"Scripts"))]);
    w.long(d).word(1).word(2).word(0x0010).bytes(&sess);
    let ro = handle(s.call(4, 2, &w.done()));

    // Filing 4 GetControls returns 1-word access bitmask (0x0010 for read-only).
    let mut w = Writer::default();
    w.long(ro).word(1).word(2).bytes(&sess);
    assert_eq!(returned(s.call(4, 6, &w.done())), Writer::default().word(1).word(2).word(0x0010).done());

    // Filing 4 List with swapped ScopeType tags: 3 = ordering (descending by NAME), 4 = depth (1),
    // plus a Filing 4 storedSize >= 2 pages filter (600 bytes -> 2 pages = 1024 bytes; "hi" -> 1 page = 512 bytes).
    let mut w = Writer::default();
    w.long(ro).word(1).long(NAME);
    // 3 scope items: ordering (tag 3), depth (tag 4), filter (tag 2: storedSize >= 2 pages)
    w.word(3);
    // Tag 3 = ordering in Filing 4, followed by the Mesa record's five words.
    w.word(3).long(NAME).word(0).word(7).word(0).long(NAME).word(0).word(7);
    w.word(4).word(1); // tag 4 = depth = 1 in Filing 4
    w.word(2).word(4).long(STORED_SIZE).words(&long_value(2)).word(3); // >= 2 pages (LongCardinal)
    w.word(1).bytes(&sess); // immediate sink
    let bulk = match s.call(4, 18, &w.done()) {
        Outcome::ReturnWithBulk { bulk, .. } => bulk,
        other => panic!("expected ReturnWithBulk, got {other:?}"),
    };
    let mut r = Reader::new(&bulk);
    let mut names = Vec::new();
    while r.word().unwrap() == 0 {
        for _ in 0..r.word().unwrap() {
            let seq = read_sequence(&mut r).unwrap();
            names.push(String::from_utf8(read_string(&value(&seq, NAME)).unwrap()).unwrap());
        }
    }
    assert_eq!(names, ["DLion.script"]);
}


#[test]
fn a_file_made_with_a_pathname_goes_where_it_says_and_the_missing_directories_are_made() {
    let (s, _dir) = service("createpath");
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let names = |h: u32| list(&s, 5, &sess, h, &[NAME]).iter().map(|f| read_string(&value(f, NAME)).unwrap()).collect::<Vec<_>>();
    let path = |p: &[u8]| attr(PATHNAME, string_value(p));
    store(&s, 5, &sess, d, &[path(b"Reports/1987/June!3")], b"june");
    // The directories are there now, and are used again.
    store(&s, 5, &sess, d, &[path(b"reports/1987/July")], b"july");
    assert_eq!(names(d), [b"Reports".to_vec()]);
    let year = handle(open(&s, 5, &sess, d, &[path(b"Reports/1987")]));
    assert_eq!(names(year), [b"July".to_vec(), b"June".to_vec()]);
    let june = handle(open(&s, 5, &sess, year, &[attr(NAME, string_value(b"June"))]));
    assert_eq!(value(&get_attributes(&s, 5, &sess, june, &[VERSION]), VERSION), [3]);
    let create = |attrs: &[Attribute]| {
        let mut w = Writer::default();
        w.long(d);
        write_sequence(&mut w, attrs);
        w.word(0).bytes(&sess);
        s.call(5, 4, &w.done())
    };
    handle(create(&[path(b"Reports/1988"), attr(IS_DIRECTORY, vec![1])]));
    // A file on the way is no directory: HandleError [directoryRequired].
    assert_eq!(aborted(create(&[path(b"Reports/1987/June/Draft")])), (9, vec![0, 2]));
    // A name as well: AttributeTypeError [unreasonable, pathname].
    assert_eq!(aborted(create(&[path(b"Reports/X"), attr(NAME, string_value(b"Y"))])), (0, vec![0, 2, 0, 0, 0, PATHNAME as u8]));
    // No pathname at all: AttributeValueError [illegal, pathname].
    assert_eq!(aborted(create(&[path(b"")])), (1, vec![0, 0, 0, 0, 0, PATHNAME as u8]));
}

#[test]
fn a_filing_six_logon_may_carry_encrypted_secondary_credentials_in_blocks_of_four_words() {
    let (s, _dir) = service("secondary");
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value("John Smith")).word(2).word(2);
    for block in 0..2 {
        w.long(block).long(9);
    }
    returned(s.call(6, 0, &w.words(&[hash("secret")]).done()));
}

#[test]
fn filing_subset_is_filing_six_under_its_own_program_and_version() {
    let (s, _dir) = service("subset");
    let mut w = Writer::default();
    Name::new("Dunnock", "Dunnock", "Xerox").write(&mut w);
    w.word(0).words(&name_value("John Smith")).word(0).words(&[hash("secret")]);
    let sess = returned(s.call_subset(1, 0, &w.done()));
    assert_eq!(returned(s.call_subset(1, 19, &sess)), returned(s.call(6, 19, &sess)));
    assert_eq!(s.call_subset(6, 19, &sess), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 1 }));
}

#[test]
fn a_logon_that_names_no_volume_gets_the_first_one() {
    let tree = Tree::new(Vec::new()).with_volumes(&["One:D:O".to_string(), "Two:D:O".to_string()]);
    assert_eq!((tree.volume_named(""), tree.volume_named("two"), tree.volume_named("Three")), (Some(0), Some(1), None));
}

#[test]
fn a_file_is_dated_by_the_clock_workstations_take_from_the_server() {
    // With a Clock Offset of 28 years back, Star showed a document stored a
    // moment ago as modified 28 years later.
    let offset = -28 * 365 * 86_400;
    let (s, dir) = service("clock-offset");
    let mut directory = Arc::into_inner(s).unwrap().dir;
    Arc::get_mut(&mut directory).unwrap().clock_offset = offset;
    let s = Arc::new(Service::new(Tree::new(vec![Share { server: String::new(), volume: "Drawer".into(), dir }]), directory));
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let f = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Stored"))], b"x");
    let a = get_attributes(&s, 5, &sess, f, &[CREATED_ON, FILED_ON, MODIFIED_ON]);
    for kind in [CREATED_ON, FILED_ON, MODIFIED_ON] {
        let on = value(&a, kind);
        assert!(((u32::from(on[0]) << 16) | u32::from(on[1])).abs_diff(super::tree::now(offset)) < 60, "attribute {kind}");
    }
}

/// Every version is in its file's host name, the first too, and nowhere
/// else; a file with none is version 1, and an old attributes file's own
/// word on it is not asked.
#[test]
fn versions_are_kept_in_the_host_name_alone_and_never_shown_in_a_files_name() {
    let (s, dir) = service("host-versions");
    std::fs::write(dir.join("Memo"), b"by hand").unwrap();
    std::fs::write(dir.join("Memo!3"), b"third").unwrap();
    std::fs::write(dir.join(".xns-attributes"), "Memo\ttype=2\nMemo!3\tname=Memo\tversion=9\n").unwrap();
    let sess = session(&s, 5);
    let d = drawer(&s, 5, &sess);
    let versions = |name: &[u8]| -> Vec<u16> {
        let all = list(&s, 5, &sess, d, &[NAME, VERSION]);
        all.iter().filter(|a| read_string(&value(a, NAME)).unwrap() == name).map(|a| value(a, VERSION)[0]).collect()
    };
    assert_eq!(versions(b"Memo"), [1, 3]);
    store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo"))], b"next");
    let odd = store(&s, 5, &sess, d, &[attr(NAME, string_value(b"Memo!7"))], b"odd");
    assert_eq!((versions(b"Memo"), versions(b"Memo!7")), (vec![1, 3, 4], vec![1]));
    let mut hosts: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| !n.starts_with('.')).collect();
    hosts.sort();
    assert_eq!(hosts, ["Memo", "Memo!3", "Memo!4", "Memo!7!1"]);
    assert!(!std::fs::read_to_string(dir.join(".xns-attributes")).unwrap().contains("version="));
    // A version changed is the host file renamed; one that is taken is refused.
    let change = |v: u16| {
        let mut w = Writer::default();
        w.long(odd);
        write_sequence(&mut w, &[attr(NAME, string_value(b"Memo")), attr(VERSION, vec![v])]);
        w.bytes(&sess);
        s.call(5, 9, &w.done())
    };
    assert!(matches!(change(4), Outcome::Abort { .. }));
    returned(change(8));
    assert_eq!(std::fs::read(dir.join("Memo!8")).unwrap(), b"odd");
    assert!(!dir.join("Memo!7!1").exists());
}
