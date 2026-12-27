use super::files::{Change, Kind, Place, Problem};
use super::*;
use crate::catalog::Service;
use crate::chs::{AccessList, Scope};
use crate::mail::format::Heading;
use crate::mail::heading;
use crate::print::spooler::{Options, Status, Submitted, Switch};
use crate::volumes::{rights, DESKTOPS};
use crate::xns::courier::Writer;
use crate::xns::filing::attributes::{self as fa, Attribute, T_TEXT, T_UNSPECIFIED};
use crate::xns::filing::local::{As, Local};
use crate::xns::filing::tree::Tree;

pub(super) const VOLUME: &str = "Drongo:Drongo:Xerox";
const DOCUMENT: u32 = 4353;

fn name(object: &str) -> Name {
    Name::new(object, "Drongo", "Xerox")
}

/// A server whose File Service is stopped, administered by Ann, with Tom's
/// drawer (Becky may read it, Huck nothing) and a printer that is stopped.
pub(super) fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-client-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set_active(Service::File, false).unwrap();
    let s = Server::start(p).unwrap();
    let _ = s.chs.create_organization("Xerox");
    let _ = s.chs.create_domain("Xerox", "Drongo");
    for who in ["Ann", "Tom", "Becky", "Huck"] {
        crate::xns::add_user(&s.chs, &name(who), "secret", None, "").unwrap();
    }
    s.chs.set_acl(&Scope::Domain("Xerox".into(), "Drongo".into()), AccessList::Administrators, &name("Ann"), true).unwrap();
    s.fs.add_drawer(VOLUME, "Fence", "Tom:Drongo:Xerox", 0).unwrap();
    s.fs.set_access(VOLUME, "Fence", "Tom:Drongo:Xerox", rights::ALL).unwrap();
    s.fs.set_access(VOLUME, "Fence", "Becky:Drongo:Xerox", rights::READ).unwrap();
    s.spool.set_printing(VOLUME, &Switch::Stopped { by: "Ann".into(), reason: String::new() }).unwrap();
    s
}

pub(super) fn client(s: &Arc<Server>, who: &str) -> Client {
    Client::new(s.clone(), name(who))
}

fn fence() -> Place {
    Place::volume(VOLUME).child("Fence")
}

/// `data` stored by `who` as `file` in `place`: its key.
fn put(c: &Client, place: &Place, file: &str, data: &[u8]) -> files::Result<String> {
    let f = c.files();
    let mut up = f.upload(place)?;
    up.write(data)?;
    Ok(f.store(up, file, T_TEXT)?.key)
}

fn renamed(name: &str, version: u16) -> Change {
    Change { name: Some(name.into()), version: Some(version), ..Change::default() }
}

fn text(c: &Client, place: &Place) -> files::Result<Vec<u8>> {
    c.files().read(place).map(|(_, source)| source.whole())
}

#[test]
fn a_person_reads_and_changes_only_what_the_access_list_lets_them_with_the_file_service_stopped() {
    let s = server("rights");
    let [ann, tom, becky, huck] = ["Ann", "Tom", "Becky", "Huck"].map(|w| client(&s, w));
    let memo = fence().child(&put(&tom, &fence(), "Memo", b"whitewash").unwrap());
    for c in [&ann, &tom, &becky] {
        assert_eq!(text(c, &memo).unwrap(), b"whitewash", "{}", c.user());
    }
    assert_eq!(text(&huck, &memo).unwrap_err(), Problem::NotAllowed);
    assert_eq!(huck.files().list(&fence()).unwrap_err(), Problem::NotAllowed);
    assert_eq!(huck.files().details(&memo).unwrap_err(), Problem::NotAllowed);
    // Nor whether a file is there.
    assert_eq!(text(&huck, &fence().child("None")).unwrap_err(), Problem::NotAllowed);
    assert_eq!(put(&becky, &fence(), "Mine", b"").unwrap_err(), Problem::NotAllowed);
    assert_eq!(becky.files().add_folder(&fence(), "Mine").unwrap_err(), Problem::NotAllowed);
    assert_eq!(becky.files().change(&memo, &renamed("Mine", 1)).unwrap_err(), Problem::NotAllowed);
    assert_eq!(becky.files().delete(&memo).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().list(&fence()).unwrap().len(), 1);
    ann.files().delete(&memo).unwrap();
    assert_eq!(tom.files().list(&fence()).unwrap(), []);
}

#[test]
fn every_drawer_is_listed_with_the_rights_the_person_has_and_without_the_desktops() {
    let s = server("drawers");
    let of = |who: &str| -> Vec<(String, u8)> { client(&s, who).files().drawers(VOLUME).unwrap().into_iter().map(|d| (d.entry.name, d.rights)).collect() };
    assert_eq!(of("Tom"), [("Fence".to_string(), rights::ALL)]);
    assert_eq!(of("Becky"), [("Fence".to_string(), rights::READ)]);
    assert_eq!(of("Huck"), [("Fence".to_string(), 0)]);
    assert_eq!(client(&s, "Tom").files().volumes(), [VOLUME]);
    assert_eq!(client(&s, "Tom").files().list(&Place::volume("Other:Drongo:Xerox")).unwrap_err(), Problem::NotFound);
}

#[test]
fn a_name_stored_again_is_its_next_version_and_details_say_who_did_what() {
    let s = server("versions");
    let tom = client(&s, "Tom");
    put(&tom, &fence(), "Memo", b"one").unwrap();
    let second = fence().child(&put(&tom, &fence(), "Memo", b"two!").unwrap());
    let mut seen: Vec<_> = tom.files().list(&fence()).unwrap().into_iter().map(|e| (e.name, e.version, e.kind, e.size)).collect();
    seen.sort_by_key(|e| e.1);
    assert_eq!(seen, [("Memo".to_string(), 1, Kind::File, 3), ("Memo".to_string(), 2, Kind::File, 4)]);
    assert_eq!(tom.files().details(&second).unwrap().read, None);
    text(&client(&s, "Becky"), &second).unwrap();
    let d = tom.files().details(&second).unwrap();
    assert_eq!((d.created_by, d.read.and_then(|(_, by)| by)), (Some(name("Tom")), Some(name("Becky"))));
    assert!((crate::store::now_unix() - d.created).abs() < 60, "{}", d.created);
    assert_eq!(tom.files().change(&second, &renamed("Memo", 1)).unwrap_err(), Problem::NameTaken);
    tom.files().change(&second, &renamed("Letter", 1)).unwrap();
    assert_eq!(tom.files().list(&fence()).unwrap().iter().filter(|e| e.name == "Letter").count(), 1);
    let letter = tom.files().list(&fence()).unwrap().into_iter().find(|e| e.name == "Letter").unwrap();
    let is = tom.files().change(&fence().child(&letter.key), &Change { file_type: Some(DOCUMENT), created: Some(500_000_000), ..Change::default() }).unwrap();
    let d = tom.files().details(&fence().child(&is.key)).unwrap();
    assert_eq!((is.name.as_str(), is.version, d.entry.file_type, d.created), ("Letter", 1, DOCUMENT, 500_000_000));
    for bad in ["", "  ", "a\nb", &"x".repeat(101)] {
        assert_eq!(put(&tom, &fence(), bad, b"").unwrap_err(), Problem::BadName);
    }
}

#[test]
fn a_file_is_copied_and_moved_between_folders_and_a_folder_never_into_itself() {
    let s = server("moves");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let a = fence().child(&f.add_folder(&fence(), "A").unwrap().key);
    let b = a.child(&f.add_folder(&a, "B").unwrap().key);
    let memo = fence().child(&put(&tom, &fence(), "Memo", b"whitewash").unwrap());
    let copy = a.child(&f.copy(&memo, &a).unwrap().key);
    let moved = b.child(&f.relocate(&memo, &b).unwrap().key);
    assert_eq!(text(&tom, &memo).unwrap_err(), Problem::NotFound);
    assert_eq!((text(&tom, &copy).unwrap(), text(&tom, &moved).unwrap()), (b"whitewash".to_vec(), b"whitewash".to_vec()));
    assert_eq!(f.relocate(&a, &b).unwrap_err(), Problem::IntoItself);
    // Read is enough to copy from, not to move or to copy into.
    let becky = client(&s, "Becky");
    assert_eq!(becky.files().relocate(&copy, &fence()).unwrap_err(), Problem::NotAllowed);
    assert_eq!(becky.files().copy(&copy, &fence()).unwrap_err(), Problem::NotAllowed);
}

#[test]
fn an_upload_past_the_drawers_page_limit_is_refused_and_leaves_nothing() {
    let s = server("limit");
    let old = s.fs.drawer(VOLUME, "Fence").unwrap().unwrap();
    assert!(s.fs.change_drawer(VOLUME, "Fence", &crate::volumes::Drawer { page_limit: 8, ..old }).unwrap());
    let tom = client(&s, "Tom");
    assert_eq!(put(&tom, &fence(), "Big", &[1; 20 * 512]).unwrap_err(), Problem::DrawerFull);
    assert_eq!(tom.files().list(&fence()).unwrap(), []);
    let left = std::fs::read_dir(s.fs.drawer_dir(VOLUME, "Fence")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(crate::xns::spool::PREFIX)).count();
    assert_eq!(left, 0);
}

#[test]
fn a_path_that_climbs_out_of_its_drawer_finds_nothing() {
    let s = server("climb");
    let tom = client(&s, "Tom");
    for key in ["..", ".", "", "/etc", "../Fence", ".xns-attributes"] {
        assert_eq!(text(&tom, &fence().child(key)).unwrap_err(), Problem::NotFound, "{key}");
    }
    assert_eq!(put(&tom, &Place::volume(VOLUME), "Loose", b"").unwrap_err(), Problem::NotAllowed);
}

/// A desktop stored by `who` under `called`, with one document in it.
fn store_desktop(s: &Arc<Server>, who: [&str; 3], called: &str) {
    let service = crate::exec::remote::filing_over(s, Tree::new(Vec::new())).with_activity(s.filing_activity.clone());
    let tree = service.tree();
    let root = tree.roots().next().unwrap();
    let desktops = tree.child_node(&root, DESKTOPS).unwrap();
    let local = Local::new(service, As::User(who.map(String::from)), 0);
    let attrs = |n: &str, t: u32, dir: bool| {
        [(fa::NAME, fa::string_value(n.as_bytes())), (fa::TYPE, fa::long_value(t)), (fa::IS_DIRECTORY, fa::bool_value(dir))].map(|(kind, value)| Attribute { kind, value })
    };
    let desktop = local.store(&desktops, &attrs(called, T_UNSPECIFIED, true), None).unwrap();
    local.store(&desktop, &attrs("Report", DOCUMENT, false), None).unwrap();
}

#[test]
fn a_stored_desktop_opens_for_its_owner_and_nothing_in_it_changes() {
    let s = server("desktop");
    s.fs.ensure_desktops(VOLUME).unwrap();
    assert_eq!(client(&s, "Tom").files().desktop(), None);
    store_desktop(&s, ["Xerox", "Drongo", "Tom"], "Tom:Drongo:Xerox");
    // Someone of another domain with Becky's name.
    store_desktop(&s, ["Xerox", "Elsewhere", "Becky"], "Becky");
    let tom = client(&s, "Tom");
    let desktop = tom.files().desktop().unwrap();
    let before = tom.files().list(&desktop).unwrap();
    assert_eq!(before.iter().map(|e| (e.name.as_str(), e.file_type)).collect::<Vec<_>>(), [("Report", DOCUMENT)]);
    let report = desktop.child(&before[0].key);
    text(&tom, &report).unwrap();
    assert_eq!(tom.files().details(&report).unwrap().read, None);
    assert_eq!(put(&tom, &desktop, "More", b"").unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().change(&report, &renamed("Other", 1)).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().delete(&report).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().relocate(&report, &fence()).unwrap_err(), Problem::NotAllowed);
    tom.files().copy(&report, &fence()).unwrap();
    assert_eq!(tom.files().list(&desktop).unwrap(), before);
    let becky = client(&s, "Becky");
    assert_eq!(becky.files().desktop(), None);
    for place in [&report, &desktop, &Place::volume(VOLUME).child(DESKTOPS)] {
        assert_eq!(becky.files().list(place).unwrap_err(), Problem::NotAllowed);
        assert_eq!(becky.files().details(place).unwrap_err(), Problem::NotAllowed);
        assert_eq!(becky.files().copy(place, &fence()).unwrap_err(), Problem::NotAllowed);
    }
}

/// A serialized file with these attributes and what is in it, as version 2
/// has it.
fn serial_two(attrs: &[(u32, Vec<u16>)], data: &[u8], within: &[Vec<u8>]) -> Vec<u8> {
    let mut w = Writer::default();
    fa::write_sequence(&mut w, &attrs.iter().map(|(kind, value)| Attribute { kind: *kind, value: value.clone() }).collect::<Vec<_>>());
    crate::xns::filing::serial::write_stream(&mut w, &fa::words(data));
    w.bool(data.len().is_multiple_of(2)).word(within.len() as u16);
    [w.done(), within.concat()].concat()
}

/// GlobalView 2.x stores a desktop so at logoff with "Move to File
/// Service" (seen in GVWin 2.1).
#[test]
fn a_desktop_globalview_stored_as_one_file_is_opened_and_copied_from() {
    let s = server("one-file-desktop");
    let named = |n: &str, t: u32, dir: bool| vec![(fa::NAME, fa::string_value(n.as_bytes())), (fa::TYPE, fa::long_value(t)), (fa::IS_DIRECTORY, fa::bool_value(dir))];
    let at = |mut a: Vec<(u32, Vec<u16>)>, x: u16, y: u16| {
        a.push((4403, vec![x, y]));
        a
    };
    let note = [at(named("Re: Fence", files::MAIL_NOTE, false), 96, 81), vec![(4687, fa::string_value(b"Paint it."))]].concat();
    let kit = serial_two(&at(named("Kit", 1, true), 240, 153), b"", &[serial_two(&named("Brush", T_TEXT, false), b"thin", &[])]);
    let book = serial_two(&[named("Fences", 4534, true), vec![(fa::CREATED_ON, fa::long_value(2_177_452_800 + 86_400))]].concat(), b"", &[serial_two(&named("One", T_TEXT, false), b"", &[])]);
    store_icons(&s, &[serial_two(&note, b"", &[]), kit, book]);

    let tom = client(&s, "Tom");
    let desktop = tom.files().desktop().unwrap();
    let icons = tom.files().list(&desktop).unwrap();
    assert_eq!(icons.iter().map(|e| (e.name.as_str(), e.kind, e.at)).collect::<Vec<_>>(), [("Re: Fence", files::Kind::File, Some((1, 0))), ("Kit", files::Kind::Folder, Some((3, 1))), ("Fences", files::Kind::Folder, None)]);
    assert_eq!(icons[2].modified, tom.unix(2_177_452_800 + 86_400), "the only date a serialized file has");
    assert!(tom.files().details(&desktop).unwrap().entry.modified > 0, "when it was stored");
    let documents::Opened::Book(chapters) = tom.open(&documents::Which::File(desktop.child("2"))).unwrap() else { panic!() };
    assert_eq!(chapters[0].entry.name, "One");
    let documents::Opened::File(crate::preview::Opened::Text(words)) = tom.open(&documents::Which::File(desktop.child("0"))).unwrap() else { panic!() };
    assert_eq!(words, "Paint it.");
    let kit = desktop.child("1");
    let brush = kit.child(&tom.files().list(&kit).unwrap()[0].key);
    assert_eq!(text(&tom, &brush).unwrap(), b"thin");
    assert_eq!(tom.files().details(&brush).unwrap().entry.name, "Brush");
    assert_eq!(tom.files().delete(&brush).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().list(&desktop.child("7")).unwrap_err(), Problem::NotFound);
    let copied = tom.files().copy(&kit, &fence()).unwrap();
    assert_eq!(tom.files().list(&fence().child(&copied.key)).unwrap()[0].name, "Brush");
    assert_eq!(client(&s, "Becky").files().list(&desktop).unwrap_err(), Problem::NotAllowed);
}

/// A Base View without records, in ViewPoint 2.0's form: one field, "Name",
/// in two views, 50 and 100 pixels wide.
fn base_view() -> Vec<u8> {
    let block = |part: u16, items: &[(u16, Vec<u16>)]| {
        let mut words = vec![0; 5 + 3 * items.len()];
        words[1] = 1 << 12 | (items.len() as u16) << 4 | part;
        words[3..5].fill(0xFFFF);
        for (n, (flags, item)) in items.iter().enumerate() {
            let entry = [*flags, words.len() as u16, item.len() as u16];
            words[5 + 3 * n..][..3].copy_from_slice(&entry);
            words.extend(item);
        }
        words.resize(512, 0);
        words
    };
    let view = |width: u16| (0x5000, vec![0, 0, 3, 7, 0, 0, 0, 0, 0, 0, 0x8000 | width]);
    // Where each field is, then the record itself, what the software alone
    // uses, and the name.
    let mut fields = vec![1, 7, 8, 21, 21, 21, 21, 21, 34];
    fields.extend([13, 13, 13, 13, 13, 1 << 6, 0, 0, 0, 0, 0, 1, 2]);
    fields.extend([13, 13, 13, 13, 13, 0, 0, 0, 0, 0, 0, 0, 0]);
    fields.extend([15, 15, 15, 15, 15, 2 << 6, 0, 0, 0, 0, 1, 0, 0]);
    fields.extend([u16::from_be_bytes(*b"Na"), u16::from_be_bytes(*b"me")]);
    let blocks = [block(0, &[(0x5000, vec![0])]), block(1, &[view(50), view(100)]), block(2, &[(0x4000, fields)])];
    [vec![0; 512], blocks.concat().iter().flat_map(|w| w.to_be_bytes()).collect()].concat()
}

#[test]
fn a_view_of_a_record_file_shows_what_the_base_view_beside_it_has() {
    let s = server("record-file");
    let named = |n: &str, t: u32, dir: bool| vec![(fa::NAME, fa::string_value(n.as_bytes())), (fa::TYPE, fa::long_value(t)), (fa::IS_DIRECTORY, fa::bool_value(dir))];
    let numbered = |n: &str, number: u16| [named(n, xerox_documents::VIEW, false), vec![(xerox_documents::VIEW_NUMBER, vec![number])]].concat();
    let views = [serial_two(&numbered("Wide", 1), b"", &[]), serial_two(&named("Base View", xerox_documents::BASE_VIEW, false), &base_view(), &[]), serial_two(&numbered("Gone", 2), b"", &[])];
    store_icons(&s, &[serial_two(&named("Friends", 4365, true), b"", &views), serial_two(&numbered("Alone", 1), b"", &[])]);

    let tom = client(&s, "Tom");
    let desktop = tom.files().desktop().unwrap();
    let friends = desktop.child("0");
    let width = |place: &Place| match tom.open(&documents::Which::File(place.clone())) {
        Ok(documents::Opened::File(crate::preview::Opened::Pages { sizes, .. })) => Ok(sizes[0].0),
        Ok(other) => panic!("{other:?}"),
        Err(problem) => Err(problem),
    };
    assert_eq!(width(&friends.child("0")), Ok(100 + 8));
    assert_eq!(width(&friends.child("1")), Ok(50 + 8));
    assert_eq!(width(&friends.child("2")), Err(documents::Problem::Preview(crate::preview::Problem::NoSuchPage)));
    assert_eq!(width(&desktop.child("1")), Err(documents::Problem::File(Problem::NotFound)));
}

/// A serialized file named `n`.
fn serialized(n: &str, data: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(3);
    fa::write_sequence(&mut w, &[Attribute { kind: fa::NAME, value: fa::string_value(n.as_bytes()) }, Attribute { kind: fa::TYPE, value: fa::long_value(DOCUMENT) }]);
    crate::xns::filing::serial::write_stream(&mut w, &fa::words(data));
    w.bool(data.len().is_multiple_of(2)).word(0);
    w.done()
}

#[test]
fn mail_read_in_the_browser_stays_new_for_the_workstation() {
    let s = server("mail");
    let tom = client(&s, "Tom");
    assert_eq!(tom.inbox().unwrap_err(), mail::Problem::NoMailbox);
    let to = name("Tom").to_string();
    s.mail.add_mailbox(&to).unwrap();
    let h = |subject: &str| Heading { originator: Some("Becky:Drongo:Xerox".into()), to: vec![to.clone()], copies: vec!["Huck:Drongo:Xerox".into()], subject: subject.into(), ..Heading::default() };
    s.mail.post_note("Becky:Drongo:Xerox", &h("Fence"), heading::MULTINATIONAL_NOTE, "Whitewash it.\rBecky", std::slice::from_ref(&to)).unwrap();
    let parts = [
        (heading::HEADING_PART, h("Chapter").encode().into()),
        (heading::MULTINATIONAL_NOTE, crate::mail::format::note("Here it is.").into()),
        (3, serialized("Chapter 1", b"text").into()),
        (3, vec![1, 2, 3, 4].into()),
    ];
    s.mail.post("Becky:Drongo:Xerox", heading::STANDARD_MESSAGE, &[], &parts, &[crate::mail::routing::Destination::Mailbox(to.clone())]).unwrap();
    let before = s.mail.deliveries(&to).unwrap();

    let inbox = tom.inbox().unwrap();
    assert_eq!(inbox.iter().map(|m| (m.subject.as_str(), m.new, m.attached)).collect::<Vec<_>>(), [("Chapter", true, true), ("Fence", true, false)]);
    let fence = tom.letter(inbox[1].index).unwrap();
    assert_eq!((fence.note.as_str(), fence.to, fence.copies), ("Whitewash it.\nBecky", vec![to.clone()], vec!["Huck:Drongo:Xerox".to_string()]));
    let chapter = tom.letter(inbox[0].index).unwrap();
    assert_eq!(chapter.attachments, [2, 3]);
    let file = tom.attachment(inbox[0].index, 2).unwrap();
    assert_eq!((file.name.as_slice(), file.file_type, file.data.as_slice()), (b"Chapter 1".as_slice(), DOCUMENT, b"text".as_slice()));
    assert_eq!(tom.attachment(inbox[0].index, 3).unwrap_err(), mail::Problem::Damaged);
    assert_eq!(tom.attachment(inbox[0].index, 0).unwrap_err(), mail::Problem::NotFound);

    assert_eq!(s.mail.deliveries(&to).unwrap(), before);
    assert_eq!(s.mail.sessions.holder(&to), None);
    assert_eq!(client(&s, "Ann").inbox().unwrap_err(), mail::Problem::NoMailbox, "not even an administrator reads another's mail");
}

#[test]
fn a_person_sees_and_cancels_only_their_own_documents_and_an_administrator_all() {
    let s = server("print");
    let queue = |doc: &str, sender: &str, key: Option<&str>| {
        let o = Options { release_key: key.map(crate::xns::authentication::hash), ..Options::default() };
        match s.spool.submit_with(VOLUME, b"Interpress/Xerox/3.0 ".as_slice(), doc, sender, Some(1), &o).unwrap() {
            Submitted::Queued(id) => id,
            Submitted::QueueFull => panic!("the queue is full"),
        }
    };
    let fence = queue("Fence", "Tom:Drongo:Xerox", None);
    let short = queue("Short", "tom", None);
    let held = queue("Held", "Tom:Drongo:Xerox", Some("open sesame"));
    let other = queue("Other", "Tom:Elsewhere:Xerox", None);
    let hers = queue("Hers", "Becky:Drongo:Xerox", None);
    let nobody = queue("Nobody's", "", None);
    let [ann, tom, becky] = ["Ann", "Tom", "Becky"].map(|w| client(&s, w));
    let waiting = |c: &Client| -> Vec<i64> { c.documents().unwrap().queue.iter().map(|d| d.id).collect() };
    assert_eq!(waiting(&tom), [fence, short, held]);
    assert_eq!(waiting(&becky), [hers]);
    assert_eq!(waiting(&ann), [fence, short, other, hers, nobody, held]);

    for id in [fence, held, other, 999] {
        assert_eq!(becky.cancel(id), Err(print::Problem::NotFound));
        assert_eq!(becky.release(id, "open sesame"), Err(print::Problem::NotFound));
        assert_eq!(becky.printed(id), Err(print::Problem::NotFound));
        assert!(matches!(becky.preview(id, 1, crate::print::spooler::Fineness::Screen), Err(crate::print::spooler::NoPreview::Missing)));
    }
    assert_eq!(tom.release(held, "open"), Err(print::Problem::WrongPassword));
    assert_eq!(tom.release(held, "open sesame"), Ok(()));
    assert_eq!(tom.release(held, "open sesame"), Err(print::Problem::TooLate));
    assert_eq!(tom.cancel(fence), Ok(()));
    assert_eq!(tom.cancel(fence), Err(print::Problem::TooLate));
    let done = tom.documents().unwrap().history;
    assert_eq!(done.iter().map(|d| (d.id, d.status)).collect::<Vec<_>>(), [(fence, Status::Canceled)]);
    assert_eq!(becky.documents().unwrap().history, []);
}

#[test]
fn a_folder_downloaded_as_pc_file_access_is_uploaded_again_with_all_it_held() {
    let s = server("wrapped");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let trip = fence().child(&f.add_folder(&fence(), "Trip").unwrap().key);
    let mut up = f.upload(&trip).unwrap();
    up.write(b"raft").unwrap();
    f.store(up, "River", DOCUMENT).unwrap();
    let file = tom.wrapped(&f.whole(&trip).unwrap());

    let again = f.add_folder(&fence(), "Again").unwrap();
    let again = fence().child(&again.key);
    let made = f.unwrap(&again, &file).unwrap();
    assert_eq!((made.name.as_str(), made.kind), ("Trip", Kind::Folder));
    let river = &f.list(&again.child(&made.key)).unwrap()[0];
    assert_eq!((river.name.as_str(), river.file_type, river.size), ("River", DOCUMENT, 4));
    let river = f.details(&again.child(&made.key).child(&river.key)).unwrap();
    assert!(river.created_by.unwrap().same(&name("Tom")));
    assert_eq!(f.unwrap(&again, b"plain words").unwrap_err(), Problem::Damaged);
}

#[test]
fn wrapping_gives_nothing_the_access_list_keeps_from_the_person_and_stores_only_where_they_may() {
    let s = server("wrapped-rights");
    let [tom, becky, huck] = ["Tom", "Becky", "Huck"].map(|w| client(&s, w));
    let memo = fence().child(&put(&tom, &fence(), "Memo", b"whitewash").unwrap());
    let file = becky.wrapped(&becky.files().whole(&memo).unwrap());
    assert_eq!(crate::pcfa::parse(&file).unwrap().data, b"whitewash");
    assert_eq!(huck.files().whole(&memo).unwrap_err(), Problem::NotAllowed);
    assert_eq!(becky.files().unwrap(&fence(), &file).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().unwrap(&Place::volume(VOLUME).child(DESKTOPS), &file).unwrap_err(), Problem::NotAllowed);
    assert_eq!(tom.files().unwrap(&fence(), &file).unwrap().version, 2);
}

#[test]
fn a_desktops_icons_tell_where_the_workstation_left_them() {
    let s = server("places");
    s.fs.ensure_desktops(VOLUME).unwrap();
    store_desktop(&s, ["Xerox", "Drongo", "Tom"], "Tom:Drongo:Xerox");
    let service = crate::exec::remote::filing_over(&s, Tree::new(Vec::new())).with_activity(s.filing_activity.clone());
    let tree = service.tree();
    let root = tree.roots().next().unwrap();
    let desktops = tree.child_node(&root, DESKTOPS).unwrap();
    let host = tree.children(&desktops)[0].host.clone();
    let desktop = tree.child_node(&desktops, &host).unwrap();
    let local = Local::new(service, As::Server, 0);
    let attrs = [(fa::NAME, fa::string_value(b"Memo")), (fa::TYPE, fa::long_value(DOCUMENT)), (4403, vec![5 * 72 + 9, 2 * 72 + 7])].map(|(kind, value)| Attribute { kind, value });
    local.store(&desktop, &attrs, None).unwrap();
    let tom = client(&s, "Tom");
    let desktop = tom.files().desktop().unwrap();
    let there = tom.files().list(&desktop).unwrap();
    // It is an attribute that the workstation's software keeps.
    let memo = there.iter().find(|e| e.name == "Memo").unwrap();
    assert_eq!(tom.files().attribute(&desktop.child(&memo.key), 4403), Some(vec![5 * 72 + 9, 2 * 72 + 7]));
    let mut at: Vec<_> = there.into_iter().map(|e| (e.name, e.at)).collect();
    at.sort();
    assert_eq!(at, [("Memo".to_string(), Some((5, 1))), ("Report".to_string(), None)]);
}

#[test]
fn an_interpress_master_is_printed_as_told_and_only_by_who_may_read_it() {
    let s = server("printing");
    let [tom, huck] = ["Tom", "Huck"].map(|w| client(&s, w));
    let f = tom.files();
    let store = |n: &str, t: u32| {
        let mut up = f.upload(&fence()).unwrap();
        up.write(b"Interpress/Xerox/3.0 ").unwrap();
        documents::Which::File(fence().child(&f.store(up, n, t).unwrap().key))
    };
    let (master, memo) = (store("Master", crate::preview::INTERPRESS), store("Memo", T_TEXT));
    let how = print::How { printer: VOLUME.into(), copies: 3, pages: Some((2, 4)), paper: None, two_sided: Some(true) };
    let id = tom.print(&master, "Master", &how).unwrap()[0];
    let queue = tom.documents().unwrap().queue;
    assert_eq!(queue.iter().map(|d| (d.id, d.name.as_str(), d.sender.as_str())).collect::<Vec<_>>(), [(id, "Master", "Tom:Drongo:Xerox")]);
    assert_eq!(tom.print(&memo, "Memo", &how).unwrap_err(), documents::Problem::Preview(crate::preview::Problem::UnknownType));
    assert_eq!(huck.print(&master, "Master", &how).unwrap_err(), documents::Problem::File(Problem::NotAllowed));
    let nowhere = print::How { printer: "None:Drongo:Xerox".into(), ..how };
    assert_eq!(tom.print(&master, "Master", &nowhere).unwrap_err(), documents::Problem::Print(print::Problem::NotFound));
}

#[test]
fn a_canvas_is_shown_and_goes_to_a_printer() {
    let s = server("canvas");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let mut up = f.upload(&fence()).unwrap();
    up.write(crate::preview::CANVAS_OF_TWO).unwrap();
    let canvas = documents::Which::File(fence().child(&f.store(up, "Two", xerox_documents::CANVAS).unwrap().key));
    assert_eq!(tom.open(&canvas).unwrap(), documents::Opened::File(crate::preview::Opened::Pages { sizes: vec![(2, 1)], prints: true }));
    let shown = crate::print::spooler::picture(2, 1, |x, _| [if x == 0 { 0 } else { 255 }; 3]);
    assert_eq!(tom.page(&canvas, 1, false).unwrap().png, shown);
    assert_eq!(tom.page(&canvas, 2, false).err(), Some(documents::Problem::Preview(crate::preview::Problem::NoSuchPage)));
    let how = print::How { printer: VOLUME.into(), copies: 1, pages: None, paper: None, two_sided: None };
    let id = tom.print(&canvas, "Two", &how).unwrap()[0];
    assert_eq!(tom.preview(id, 1, crate::print::spooler::Fineness::Screen).map(|p| p.pages).ok(), Some(1));
}

#[test]
fn the_small_picture_of_a_book_is_its_first_page() {
    let s = server("book-cover");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let key = f.add_folder(&fence(), "Fences").unwrap().key;
    let book = fence().child(&key);
    let mut up = f.upload(&book).unwrap();
    up.write(&crate::print::pages::test_pattern("Alignment Grid").unwrap()).unwrap();
    let cover = documents::Which::File(book.child(&f.store(up, "Cover", crate::preview::INTERPRESS).unwrap().key));
    let whole = documents::Which::File(book);
    assert!(tom.page(&whole, 1, true).is_err(), "a folder has none");
    f.change(&fence().child(&key), &Change { file_type: Some(4534), ..Change::default() }).unwrap();
    assert_eq!(tom.page(&whole, 1, true).unwrap().png, tom.page(&cover, 1, true).unwrap().png);
}

#[test]
fn a_book_is_printed_a_document_at_a_time_and_its_pages_count_through() {
    let s = server("book-print");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let key = f.add_folder(&fence(), "Fences").unwrap().key;
    let book = fence().child(&key);
    let store = |name: &str, file_type: u32, data: &[u8]| {
        let mut up = f.upload(&book).unwrap();
        up.write(data).unwrap();
        f.store(up, name, file_type).unwrap();
    };
    for name in ["One", "Two"] {
        store(name, xerox_documents::CANVAS, crate::preview::CANVAS_OF_TWO);
    }
    store("Words", T_TEXT, b"Not printed");
    store("Zebra", xerox_documents::CANVAS, crate::preview::CANVAS_OF_TWO);
    let which = documents::Which::File(book);
    let how = |pages| print::How { printer: VOLUME.into(), copies: 1, pages, paper: None, two_sided: None };
    assert_eq!(tom.print(&which, "Fences", &how(None)).unwrap_err(), documents::Problem::Preview(crate::preview::Problem::UnknownType), "a folder");
    f.change(&fence().child(&key), &Change { file_type: Some(4534), ..Change::default() }).unwrap();
    let names = |ids: Vec<i64>| {
        let queue = tom.documents().unwrap().queue;
        ids.iter().map(|id| queue.iter().find(|d| d.id == *id).unwrap().name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(tom.print(&which, "Fences", &how(None)).unwrap()), ["One", "Two", "Zebra"]);
    assert_eq!(names(tom.print(&which, "Fences", &how(Some((2, 3)))).unwrap()), ["Two", "Zebra"]);
    assert!(tom.print(&which, "Fences", &how(Some((4, 9)))).is_err());
}

#[test]
fn a_stack_of_cards_is_opened_and_printed_as_one_document() {
    let s = server("stack-print");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let key = f.add_folder(&fence(), "Cards").unwrap().key;
    let stack = fence().child(&key);
    f.change(&stack, &Change { file_type: Some(xerox_documents::STACK), ..Change::default() }).unwrap();
    let (file_type, data) = crate::preview::cards(2);
    // Its software empties the type of the file it wrote before.
    for (name, file_type) in [("a", 0), ("b", file_type)] {
        let mut up = f.upload(&stack).unwrap();
        up.write(&data).unwrap();
        f.store(up, name, file_type).unwrap();
    }
    let which = documents::Which::File(stack);
    let documents::Opened::File(crate::preview::Opened::Pages { sizes, prints: true }) = tom.open(&which).unwrap() else { panic!() };
    assert_eq!(sizes.len(), 2);
    let how = print::How { printer: VOLUME.into(), copies: 1, pages: None, paper: None, two_sided: None };
    let ids = tom.print(&which, "Cards", &how).unwrap();
    let queue = tom.documents().unwrap().queue;
    assert_eq!(ids.iter().map(|id| queue.iter().find(|d| d.id == *id).unwrap().name.as_str()).collect::<Vec<_>>(), ["Cards"]);
}

#[test]
fn a_file_says_what_is_on_each_of_its_pages_or_nothing() {
    let s = server("page-text");
    let tom = client(&s, "Tom");
    let f = tom.files();
    let store = |name: &str, file_type: u32, data: &[u8]| {
        let mut up = f.upload(&fence()).unwrap();
        up.write(data).unwrap();
        documents::Which::File(fence().child(&f.store(up, name, file_type).unwrap().key))
    };
    let master = store("Master", crate::preview::INTERPRESS, &crate::print::pages::test_pattern("Alignment Grid").unwrap());
    let said = tom.document_text(&master, 1).unwrap();
    let documents::Opened::File(crate::preview::Opened::Pages { sizes, .. }) = tom.open(&master).unwrap() else { panic!() };
    assert_eq!((said.pages.clone(), sizes), (vec![(612.0, 792.0)], vec![(612, 792)]));
    assert_eq!(said.texts.concat().iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Alignment Grid"]);
    assert_eq!(tom.document_text(&master, 2), Err(documents::Problem::Preview(crate::preview::Problem::NoSuchPage)));
    let picture = store("Picture", 0, &crate::print::spooler::picture(3, 2, |_, _| [255; 3]));
    assert_eq!(tom.document_text(&picture, 1).unwrap().texts, [Vec::new()], "a picture says nothing");
}

/// Tom's desktop as one file in the Desktops folder, holding these icons.
fn store_icons(s: &Arc<Server>, icons: &[Vec<u8>]) {
    s.fs.ensure_desktops(VOLUME).unwrap();
    let all = serial_two(&[(fa::NAME, fa::string_value(b"Tom:Drongo:Xerox")), (fa::TYPE, fa::long_value(4352)), (fa::IS_DIRECTORY, fa::bool_value(true))], b"", icons);
    let service = crate::exec::remote::filing_over(s, Tree::new(Vec::new())).with_activity(s.filing_activity.clone());
    let tree = service.tree();
    let desktops = tree.child_node(&tree.roots().next().unwrap(), DESKTOPS).unwrap();
    let local = Local::new(service, As::User(["Xerox", "Drongo", "Tom"].map(String::from)), 0);
    let mut spool = local.receive(&desktops).unwrap();
    spool.write(&[&[0, 0, 0, 2][..], &all].concat()).unwrap();
    local.store(&desktops, &[Attribute { kind: fa::NAME, value: fa::string_value(b"Tom:Drongo:Xerox") }, Attribute { kind: fa::TYPE, value: fa::long_value(4352) }], Some(spool)).unwrap();
}

#[test]
fn icons_stand_where_the_last_workstation_put_them_globalview_for_x_or_another() {
    let icon = |name: &[u8], places: &[(u32, u16)]| {
        let mut a = vec![(fa::NAME, fa::string_value(name)), (fa::TYPE, fa::long_value(T_TEXT))];
        a.extend(places.iter().map(|(kind, column)| (*kind, vec![column * 72 + 32, 5 * 72 + 5])));
        a
    };
    for (tag, icons, places) in [
        // From GlobalView for X, one of them once on another's desktop.
        ("gvx-places", vec![icon(b"Caf\xC2e", &[(4415, 3)]), icon(b"Two", &[(4403, 9), (4415, 4)])], [(0, 0), (1, 0)]),
        ("other-places", vec![icon(b"Caf\xC2e", &[(4403, 1)]), icon(b"Two", &[(4403, 9), (4415, 4)])], [(1, 4), (9, 4)]),
    ] {
        let s = server(tag);
        store_icons(&s, &icons.iter().map(|a| serial_two(a, b"", &[])).collect::<Vec<_>>());
        let f = client(&s, "Tom");
        let all = f.files().list(&f.files().desktop().unwrap()).unwrap();
        assert_eq!(all.iter().map(|e| e.at).collect::<Vec<_>>(), places.map(Some));
        assert_eq!(all[0].name, "Café");
    }
}

#[test]
fn a_file_has_the_workstations_icon_once_icons_and_the_font_of_their_names_are_installed() {
    let s = server("icons");
    let c = client(&s, "Tom");
    assert!(c.small_icon(T_TEXT).is_none());
    let mut file = [&xerox_documents::icon::MARK[..], &[0, T_TEXT as u8, 0, 0]].concat();
    file.resize(1024 + 2560, 0);
    file[1025] = T_TEXT as u8;
    file[1024 + 12] = 0x80;
    file[1024 + 70] = 0xFF;
    s.web.install_fonts(&file).unwrap();
    assert_eq!(c.small_icon(T_TEXT).unwrap()[..2], [0x8000, 0]);
    assert!(c.icon(T_TEXT, "Notes").is_none(), "its name could not be read");
}

/// A server with the Mail Service started, and mailboxes for these.
fn mailing(tag: &str, who: &[&str]) -> Arc<Server> {
    let s = server(tag);
    for w in who {
        crate::mail::registration::give(&s.mail, &s.chs, &Name::parse(&s.name(), &Name::default()), &name(w)).unwrap();
    }
    s
}

fn draft(to: &[&str], subject: &str, note: &str) -> mail::Draft {
    mail::Draft { to: to.iter().map(|t| t.to_string()).collect(), subject: subject.into(), note: note.into(), ..mail::Draft::default() }
}

#[test]
fn a_message_sent_in_the_browser_is_a_mail_note_as_a_workstation_posts_it() {
    let s = mailing("send", &["Tom", "Becky", "Huck"]);
    let [tom, becky, huck] = ["Tom", "Becky", "Huck"].map(|w| client(&s, w));
    tom.send(&mail::Draft { copies: vec!["huck".into(), "Becky".into()], ..draft(&["Becky", " becky:drongo:xerox "], "Café", "It’s at noon.\nTom") }).unwrap();
    let d = s.mail.deliveries(&name("Becky").to_string()).unwrap();
    assert_eq!(d.len(), 1, "once, though named three times");
    let m = &d[0].message;
    assert_eq!((m.contents_type, m.parts.iter().map(|p| p.0).collect::<Vec<_>>()), (heading::STANDARD_MESSAGE, vec![heading::HEADING_PART, heading::MULTINATIONAL_NOTE]));
    assert_eq!(crate::mail::format::note_text(&s.mail.part(m, 1).unwrap()), "It\u{B9}s at noon.\rTom");
    assert_eq!(crate::mail::format::Heading::decode(&s.mail.part(m, 0).unwrap()).subject, "Caf\u{C2}e");
    let l = becky.letter(d[0].index).unwrap();
    assert_eq!((l.summary.from.as_str(), l.summary.subject.as_str(), l.note.as_str()), ("Tom:Drongo:Xerox", "Café", "It’s at noon.\nTom"));
    assert_eq!((l.to, l.copies), (vec!["Becky:Drongo:Xerox".to_string()], vec!["Huck:Drongo:Xerox".to_string(), "Becky:Drongo:Xerox".to_string()]));
    assert_eq!(huck.inbox().unwrap().len(), 1);
    assert_eq!(tom.suggest("eck"), ["Becky:Drongo:Xerox"]);
    assert_eq!(tom.suggest("*"), Vec::<String>::new());
}

#[test]
fn nothing_is_sent_when_a_name_or_a_character_is_not_known_or_the_service_is_stopped() {
    let s = mailing("send-refused", &["Tom", "Becky"]);
    let tom = client(&s, "Tom");
    let refused = |d: mail::Draft| tom.send(&d).unwrap_err();
    assert_eq!(refused(draft(&["Becky", "Nobody", "*"], "", "")), mail::Problem::Unknown(vec!["Nobody".into(), "*".into()]));
    assert_eq!(refused(draft(&[" "], "", "")), mail::Problem::NoRecipient);
    assert_eq!(refused(draft(&["Becky"], "", "Lunch 🍕")), mail::Problem::Characters("🍕".into()));
    assert_eq!(refused(draft(&["Becky"], "", &"x".repeat(70_000))), mail::Problem::TooLong);
    s.stop_service(crate::catalog::Service::Mail).unwrap();
    assert_eq!(refused(draft(&["Becky"], "", "Hello")), mail::Problem::NoService);
    assert!(client(&s, "Becky").inbox().unwrap().is_empty());
}

#[test]
fn files_of_a_message_are_forwarded_and_only_from_the_persons_own_mailbox() {
    let s = mailing("forward", &["Tom", "Becky", "Huck"]);
    let [tom, becky] = ["Tom", "Becky"].map(|w| client(&s, w));
    let to = name("Becky").to_string();
    let h = Heading { originator: Some(to.clone()), to: vec![to.clone()], ..Heading::default() };
    let parts = [(heading::HEADING_PART, h.encode().into()), (3, serialized("Chapter 1", b"text").into())];
    s.mail.post(&to, heading::STANDARD_MESSAGE, &[], &parts, &[crate::mail::routing::Destination::Mailbox(to.clone())]).unwrap();
    let index = becky.inbox().unwrap()[0].index;
    let with = |parts: &[usize]| mail::Draft { forwarded: Some((index, parts.to_vec())), ..draft(&["Huck"], "Fwd", "See this.") };
    assert_eq!(tom.send(&with(&[1])).unwrap_err(), mail::Problem::NotFound);
    assert_eq!(becky.send(&with(&[0])).unwrap_err(), mail::Problem::NotFound, "the heading is no file");
    becky.send(&with(&[1])).unwrap();
    let huck = client(&s, "Huck");
    let got = huck.letter(huck.inbox().unwrap()[0].index).unwrap();
    assert_eq!(got.attachments, [2]);
    assert_eq!(huck.attachment(got.summary.index, 2).unwrap().data, b"text");
}

#[test]
fn a_message_is_deleted_for_good_but_not_while_a_workstation_has_the_mailbox() {
    let s = mailing("discard", &["Tom", "Becky"]);
    let [tom, becky] = ["Tom", "Becky"].map(|w| client(&s, w));
    for subject in ["One", "Two", "Three"] {
        becky.send(&draft(&["Tom", "Becky"], subject, "")).unwrap();
    }
    let all = tom.inbox().unwrap();
    let mailbox = name("Tom").to_string();
    let running = s.mail.policy.begin(crate::mail::policy::Op::Logon).unwrap();
    let held = s.mail.sessions.open(crate::mail::sessions::Session::Inbasket { mailbox, deleted: Default::default() }, name("Tom"), running).unwrap();
    assert_eq!(tom.discard(&[all[0].index]).unwrap_err(), mail::Problem::InUse);
    s.mail.sessions.end(held, |_| true).unwrap();
    tom.discard(&[all[0].index, all[2].index]).unwrap();
    assert_eq!(tom.inbox().unwrap().iter().map(|m| m.subject.as_str()).collect::<Vec<_>>(), ["Two"]);
    assert_eq!(tom.discard(&[all[0].index]).unwrap_err(), mail::Problem::NotFound);
    assert_eq!(becky.inbox().unwrap().len(), 3, "hers are not touched");
    assert!(s.mail.sessions.active().is_empty());
}
