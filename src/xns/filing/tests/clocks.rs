//! Workstations whose own clock is not the server's (the Clock Offset
//! workaround): one file has each one's times.

use super::*;
use crate::time::Shift;

/// 28 years, as the Star of these tests is set back.
const YEARS: i64 = 10_227 * 86_400;
/// 14 June 1997 and 2025, in seconds since 1901.
const IN_1997: u32 = 866_246_400 + 2_177_452_800;
const IN_2025: u32 = IN_1997 + YEARS as u32;

/// The service as a workstation reaches it whose clock is `seconds` from
/// the server's.
fn from(s: &Arc<Service>, seconds: i64) -> Arc<Service> {
    let dir = Arc::new(Directory { shift: Shift::seconds(seconds), ..Directory::clone(&s.dir) });
    s.for_caller(&dir)
}

fn time(attrs: &[Attribute], kind: u32) -> u32 {
    let v = value(attrs, kind);
    (u32::from(v[0]) << 16) | u32::from(v[1])
}

#[test]
fn a_file_dated_1997_on_a_star_is_kept_as_2025_and_is_of_1997_there_again() {
    let (s, dir) = service("star-clock");
    let star = from(&s, -YEARS);
    for v in [4, 5, 6] {
        let (at_star, elsewhere) = (session(&star, v), session(&s, v));
        let name = format!("Memo {v}");
        let named = attr(NAME, string_value(name.as_bytes()));
        store(&star, v, &at_star, drawer(&star, v, &at_star), &[named.clone(), attr(CREATED_ON, long_value(IN_1997))], b"x");
        let host = std::fs::metadata(dir.join(format!("{name}!1"))).unwrap().modified().unwrap();
        let unix = host.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!((unix - crate::store::now_unix()).abs() < 60, "the host's own date of it is now");
        let of = |s: &Arc<Service>, sess: &[u8]| {
            let f = handle(open(s, v, sess, drawer(s, v, sess), std::slice::from_ref(&named)));
            get_attributes(s, v, sess, f, &[CREATED_ON, FILED_ON, MODIFIED_ON])
        };
        let (there, here) = (of(&star, &at_star), of(&s, &elsewhere));
        assert_eq!((time(&there, CREATED_ON), time(&here, CREATED_ON)), (IN_1997, IN_2025));
        for kind in [FILED_ON, MODIFIED_ON] {
            assert!(time(&here, kind).abs_diff(super::tree::now(0)) < 60, "{kind}: now");
            assert_eq!(time(&there, kind), time(&here, kind) - YEARS as u32, "{kind}: 28 years ago there");
        }
        let listed = |s: &Arc<Service>, sess: &[u8]| list(s, v, sess, drawer(s, v, sess), &[NAME, CREATED_ON]).into_iter().find(|a| value(a, NAME) == named.value).map(|a| time(&a, CREATED_ON));
        assert_eq!((listed(&star, &at_star), listed(&s, &elsewhere)), (Some(IN_1997), Some(IN_2025)));
    }
}

#[test]
fn a_file_from_another_machine_is_of_1997_on_a_star_and_a_date_changed_there_is_moved_back() {
    let (s, _dir) = service("star-other");
    let star = from(&s, -YEARS);
    let (at_star, elsewhere) = (session(&star, 5), session(&s, 5));
    let made = store(&s, 5, &elsewhere, drawer(&s, 5, &elsewhere), &[attr(NAME, string_value(b"Memo")), attr(CREATED_ON, long_value(IN_2025))], b"x");
    let there = handle(open(&star, 5, &at_star, drawer(&star, 5, &at_star), &[attr(NAME, string_value(b"Memo"))]));
    assert_eq!(time(&get_attributes(&star, 5, &at_star, there, &[CREATED_ON]), CREATED_ON), IN_1997);
    returned(change_attributes(&star, 5, &at_star, there, &[attr(CREATED_ON, long_value(IN_1997 + 60))]));
    assert_eq!(time(&get_attributes(&s, 5, &elsewhere, made, &[CREATED_ON]), CREATED_ON), IN_2025 + 60);
    // A third workstation has an offset of its own.
    let ahead = from(&s, 3600);
    let sess = session(&ahead, 5);
    let f = handle(open(&ahead, 5, &sess, drawer(&ahead, 5, &sess), &[attr(NAME, string_value(b"Memo"))]));
    assert_eq!(time(&get_attributes(&ahead, 5, &sess, f, &[CREATED_ON]), CREATED_ON), IN_2025 + 3660);
}

#[test]
fn a_time_that_says_there_is_none_is_not_moved() {
    let (s, _dir) = service("star-null");
    let star = from(&s, -YEARS);
    let (at_star, elsewhere) = (session(&star, 5), session(&s, 5));
    let name = [attr(NAME, string_value(b"Unread"))];
    store(&star, 5, &at_star, drawer(&star, 5, &at_star), &name, b"x");
    let read_on = |s: &Arc<Service>, sess: &[u8]| {
        let f = handle(open(s, 5, sess, drawer(s, 5, sess), &name));
        value(&get_attributes(s, 5, sess, f, &[READ_ON]), READ_ON)
    };
    assert_eq!(read_on(&star, &at_star), read_on(&s, &elsewhere));
}

#[test]
fn a_star_finds_a_file_by_the_date_it_has_there() {
    let (s, _dir) = service("star-filter");
    let star = from(&s, -YEARS);
    let sess = session(&star, 5);
    let d = drawer(&star, 5, &sess);
    for (n, t) in [("Before", IN_1997 - 600), ("After", IN_1997 + 600)] {
        store(&star, 5, &sess, d, &[attr(NAME, string_value(n.as_bytes())), attr(CREATED_ON, long_value(t))], b"x");
    }
    // One scope: a filter (2), greater (5), its interpretation a time (4).
    let found = listed_names(&star, &sess, d, |w| {
        w.word(1).word(2).word(5).long(CREATED_ON).words(&long_value(IN_1997)).word(4);
    });
    assert_eq!(found, ["After"]);
}

#[test]
fn a_folder_goes_from_a_star_to_another_machine_whole_with_its_times_moved() {
    let (s, _dir) = service("star-serial");
    let star = from(&s, -YEARS);
    let (at_star, elsewhere) = (session(&star, 6), session(&s, 6));
    let d = drawer(&star, 6, &at_star);
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Folder")), attr(IS_DIRECTORY, vec![1]), attr(CREATED_ON, long_value(IN_1997))]);
    w.word(0).bytes(&at_star);
    let folder = handle(star.call(6, 4, &w.done()));
    store(&star, 6, &at_star, folder, &[attr(NAME, string_value(b"Inside")), attr(CREATED_ON, long_value(IN_1997 + 5))], b"abc");
    let serialized = |s: &Arc<Service>, sess: &[u8]| {
        let f = handle(open(s, 6, sess, drawer(s, 6, sess), &[attr(NAME, string_value(b"Folder"))]));
        sent(s.call(6, 15, &Writer::default().long(f).word(1).bytes(sess).done())).expect("serialized")
    };
    let has = |bulk: &[u8], t: u32| bulk.windows(4).any(|w| w == t.to_be_bytes());
    let (there, here) = (serialized(&star, &at_star), serialized(&s, &elsewhere));
    assert!(has(&there, IN_1997) && has(&there, IN_1997 + 5) && !has(&there, IN_2025), "by the Star's clock");
    assert!(has(&here, IN_2025) && has(&here, IN_2025 + 5) && !has(&here, IN_1997), "by the server's");
    assert_eq!(there.len(), here.len());
    // What the Star has serialized, on a floppy say, it stores again.
    let mut w = Writer::default();
    w.long(d);
    write_sequence(&mut w, &[attr(NAME, string_value(b"Again"))]);
    w.word(0).word(1).bytes(&at_star);
    handle(give_bulk(star.call(6, 16, &w.done()), &there));
    let again = handle(open(&s, 6, &elsewhere, drawer(&s, 6, &elsewhere), &[attr(NAME, string_value(b"Again"))]));
    let inside = handle(open(&s, 6, &elsewhere, again, &[attr(NAME, string_value(b"Inside"))]));
    assert_eq!(time(&get_attributes(&s, 6, &elsewhere, inside, &[CREATED_ON]), CREATED_ON), IN_2025 + 5);
}

#[test]
fn a_workstations_offset_is_on_top_of_the_servers() {
    // The server's clock is a day fast for everyone, and a Star's 28 years
    // back of that.
    let (s, dir) = service("star-both");
    let mut directory = Arc::into_inner(s).unwrap().dir;
    Arc::get_mut(&mut directory).unwrap().clock_offset = 86_400;
    let s = Arc::new(Service::new(Tree::new(vec![Share { server: String::new(), volume: "Drawer".into(), dir }]), directory));
    let star = from(&s, -YEARS);
    let sess = session(&star, 5);
    let f = store(&star, 5, &sess, drawer(&star, 5, &sess), &[attr(NAME, string_value(b"Now"))], b"x");
    let filed = time(&get_attributes(&star, 5, &sess, f, &[FILED_ON]), FILED_ON);
    assert!(filed.abs_diff(super::tree::now(86_400 - YEARS)) < 60);
}
