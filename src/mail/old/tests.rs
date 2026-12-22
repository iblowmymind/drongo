use super::from_new::{words, FORWARDED_HEADINGS, ISO6937_NOTE, JP1_NOTE};
use super::*;
use crate::chs::Name;
use crate::mail::heading::IA5_NOTE;

const TOM: &str = "Tom Sawyer:Dunnock:Xerox";

fn converted(parts: &[(u32, Vec<u8>)]) -> (Vec<u8>, Vec<Attribute>) {
    let form = to_old(&NewMessage { parts, originator: TOM, report: None, owners: &|_| Vec::new() });
    (form.file, form.attributes)
}

/// A note as Lafite's \NSMAIL.SEND.MESSAGE.CONTENT sends it: version 2,
/// Date, From, the header fields, BodyType 4 (empty), BodySize 0, Note,
/// an empty content and no children.
pub fn lafite_note(to: &str, subject: &str, note: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(SERIALIZED_VERSION);
    w.word(7);
    w.long(4673).word(2).long(0x9d00_0000);
    w.long(attr::FROM).bytes(&{
        let v = name_list(&["Tom Sawyer:Dunnock:Xerox".to_string()]);
        let mut x = Writer::default();
        x.word((v.len() / 2) as u16).bytes(&v);
        x.done()
    });
    for (t, v) in [(attr::TO, name_list(&[to.to_string()])), (attr::SUBJECT, string(subject))] {
        w.long(t).word((v.len() / 2) as u16).bytes(&v);
    }
    w.long(attr::BODY_TYPE).word(2).long(EMPTY_BODY);
    w.long(attr::BODY_SIZE).word(2).long(0);
    let n = string(note);
    w.long(attr::NOTE).word((n.len() / 2) as u16).bytes(&n);
    w.word(1).word(0).bool(true).word(0);
    w.done()
}

#[test]
fn an_old_note_becomes_a_heading_and_a_multinational_note() {
    let parts = to_new(&lafite_note("John Smith:Dunnock:Xerox", "Fence", "Paint it."), "Tom Sawyer:Dunnock:Xerox", "7", "").unwrap();
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [HEADING_PART, MULTINATIONAL_NOTE]);
    let h = crate::mail::format::Heading::decode(&parts[0].1);
    assert_eq!(h.originator.as_deref(), Some("Tom Sawyer:Dunnock:Xerox"));
    assert_eq!(h.to, ["John Smith:Dunnock:Xerox"]);
    assert_eq!(h.subject, "Fence");
    assert_eq!(crate::mail::format::note_text(&parts[1].1), "Paint it.");
}

#[test]
fn a_new_note_reads_back_as_the_old_attributes_lafite_wrote() {
    let parts = to_new(&lafite_note("John Smith:Dunnock:Xerox", "Fence", "Paint it."), "Tom Sawyer:Dunnock:Xerox", "7", "").unwrap();
    let (file, attributes) = converted(&parts);
    let tree = read_file(&file).unwrap();
    assert_eq!(tree.attributes, attributes);
    let h = decode(&attributes);
    assert_eq!(h.from, ["Tom Sawyer:Dunnock:Xerox"]);
    assert_eq!(h.to, ["John Smith:Dunnock:Xerox"]);
    assert_eq!((h.subject.as_str(), h.note.as_str(), h.body_type), ("Fence", "Paint it.", EMPTY_BODY));
}

#[test]
fn an_old_body_keeps_its_own_attributes_and_content_in_a_file_body_part() {
    let mut w = Writer::default();
    w.long(SERIALIZED_VERSION).word(3);
    w.long(attr::BODY_TYPE).word(2).long(2);
    w.long(attr::SUBJECT).bytes(&{
        let s = string("Report");
        let mut x = Writer::default();
        x.word((s.len() / 2) as u16).bytes(&s);
        x.done()
    });
    w.long(4).word(2).long(0x1234_5678);
    w.word(1).word(2).bytes(b"abc\0").bool(false).word(0);
    let parts = to_new(&w.done(), "Tom Sawyer:Dunnock:Xerox", "8", "").unwrap();
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [HEADING_PART, 2]);
    let body = read_file(&parts[1].1).unwrap();
    assert_eq!((body.data.as_slice(), body.attributes.len()), (&b"abc"[..], 3));
    assert_eq!(decode(&body.attributes).subject, "Report");
    let (file, _) = converted(&parts);
    let back = read_file(&file).unwrap();
    assert_eq!(back.data, b"abc");
    let h = decode(&back.attributes);
    assert_eq!((h.subject.as_str(), h.body_type, h.body_size), ("Report", 2, parts[1].1.len() as u32));
    assert!(back.attributes.contains(&(4, long(0x1234_5678))));
}

fn old_note(parts: &[(u32, Vec<u8>)]) -> String {
    let (file, _) = converted(parts);
    decode(&read_file(&file).unwrap().attributes).note
}

fn too_complex() -> String {
    format!("[{}].\r\r", words::TOO_COMPLEX)
}

/// SDS 14 `NewToOldAttributes`: no subject, and no extra text from the
/// caller (the old Inbasket's readers give none), is "Undeliverable Mail".
#[test]
fn a_message_with_no_subject_reads_as_undeliverable_mail_to_an_old_client() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("Hi"))];
    let (file, _) = converted(&parts);
    assert_eq!(decode(&read_file(&file).unwrap().attributes).subject, UNDELIVERABLE);
    assert_eq!(UNDELIVERABLE, "Undeliverable Mail");
}

#[test]
fn body_parts_an_old_client_cannot_hold_are_named_in_the_note() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("Hi")), (12, vec![1, 2])];
    assert_eq!(old_note(&parts), "Hi".to_string() + &too_complex());
}

/// SDS 14 `ConvertBodyParts`: every note goes into the old Note, a blank
/// line between two, not only the first.
#[test]
fn every_note_goes_into_the_old_note_a_blank_line_apart() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("One")), (IA5_NOTE, string("Two"))];
    assert_eq!(old_note(&parts), "One\r\rTwo");
}

/// `ConvertBodyParts`: a note that would take the Note past 8000
/// characters is left out, and the too-complex line says so; ISO 6937 and
/// JP1 notes and a second body each add the line once more.
#[test]
fn notes_an_old_client_cannot_show_add_the_too_complex_line_once_per_cause() {
    let long = "x".repeat(7995);
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string(&long)), (IA5_NOTE, string("over"))];
    assert_eq!(old_note(&parts), long + "\r\r" + &too_complex());
    let body = write_file(&Tree::default());
    let parts = vec![(HEADING_PART, vec![0, 0]), (ISO6937_NOTE, string("a")), (JP1_NOTE, string("b")), (2, body.clone()), (2, body), (MULTINATIONAL_NOTE, string("Hi"))];
    assert_eq!(old_note(&parts), "Hi".to_string() + &too_complex().repeat(3));
}

/// `NewToOldAttributes`: a heading attribute that is neither MailFormat's
/// nor an old one (type + 100) has no place in an old message.
#[test]
fn a_heading_attribute_with_no_old_place_adds_the_too_complex_line() {
    let mut w = Writer::default();
    write_attributes(&mut w, &[(4910, vec![0, 1]), (116, long(3))]);
    let parts = vec![(HEADING_PART, w.done()), (MULTINATIONAL_NOTE, string("Hi"))];
    assert_eq!(old_note(&parts), "Hi".to_string() + &too_complex());
}

fn forwarded(originator: &str, posted: u32, heading: &[Attribute], parts: &[u16], parent: Option<u16>) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(2);
    w.long(0).bytes(&{
        let mut v = Writer::default();
        rname(&mut v, "Pa:Dunnock:Xerox");
        v.long(posted);
        let v = v.done();
        let mut x = Writer::default();
        x.word((v.len() / 2) as u16).bytes(&v);
        x.done()
    });
    w.long(5).bytes(&{
        let mut v = Writer::default();
        rname(&mut v, originator);
        let v = v.done();
        let mut x = Writer::default();
        x.word((v.len() / 2) as u16).bytes(&v);
        x.done()
    });
    write_attributes(&mut w, heading);
    w.words(parts);
    match parent {
        None => w.word(0),
        Some(p) => w.word(1).word(p),
    };
    w.done()
}

fn heading_with_forwards(forwards: &[Vec<u8>]) -> Vec<u8> {
    let mut list = Writer::default();
    list.word(forwards.len() as u16);
    for f in forwards {
        list.bytes(f);
    }
    let mut w = Writer::default();
    write_attributes(&mut w, &[(new::SUBJECT, string("Fwd")), (FORWARDED_HEADINGS, list.done())]);
    w.done()
}

/// SDS 14 `AppendForwardedMessagesToNote` and `FormatForwardedHeader`: a
/// forwarded message's heading and own notes follow the Note between
/// lines of 60 dashes, a message forwarded inside it 55 dashes in; names
/// in the forwarded message's sender's domain and organization lose them.
#[test]
fn forwarded_headings_and_their_notes_follow_the_note_between_dashes() {
    let t = 0x9d00_0000;
    let date = crate::exec::format::local_date(i64::from(t) - crate::xns::filing::tree::XEROX_EPOCH);
    let inner = [(new::SUBJECT, string("Lunch")), (new::PRIMARY_RECIPIENTS, rname_list(&["Bo:Dunnock:Xerox".to_string(), "Cy:Other:Xerox".to_string()]))];
    let outer_heading = [(new::SUBJECT, string("Plan"))];
    let parts = vec![
        (HEADING_PART, heading_with_forwards(&[forwarded("Al:Dunnock:Xerox", t, &outer_heading, &[2], None), forwarded("Al:Dunnock:Xerox", t, &inner, &[3], Some(0))])),
        (MULTINATIONAL_NOTE, string("See below.")),
        (MULTINATIONAL_NOTE, string("Outer note")),
        (MULTINATIONAL_NOTE, string("Inner note")),
    ];
    let d60 = "-".repeat(60);
    let d55 = "-".repeat(55);
    let want = format!(
        "See below.\r\r{d60}\rSender: Al:Dunnock:Xerox\rDate: {date}\r\rSubject: Plan\rFrom: Al\r\rOuter note\r\r{d55}\rSender: Al:Dunnock:Xerox\rDate: {date}\r\rSubject: Lunch\rFrom: Al\rTo: Bo, Cy:Other\r\rInner note\r{d60}\r"
    );
    assert_eq!(old_note(&parts), want);
}

#[test]
fn old_body_types_map_as_sds_maps_them() {
    assert_eq!([1, 2, 3, 4, 0x1400, 4353].map(body_part_type), [Some(1), Some(2), Some(3), None, Some(0x15), Some(4)]);
}

fn heading_part(a: &[Attribute]) -> Vec<u8> {
    let mut w = Writer::default();
    write_attributes(&mut w, a);
    w.done()
}

/// SDS 14 `ExpandNewHeaderParts`: what a new heading says and an old one
/// can't is told at the front of the Note.
#[test]
fn heading_attributes_old_clients_lack_are_lines_before_the_note() {
    let mut to = Writer::default();
    to.word(2);
    rname(&mut to, "Bo:Dunnock:Xerox");
    crate::mail::rname::tests::write_gateway(&mut to);
    let mut ids = Writer::default();
    ids.word(2).bytes(&message_id("Bo:Dunnock:Xerox", "12")).bytes(&message_id("", "34"));
    let t = 0x9d00_0000;
    let heading = heading_part(&[
        (new::PRIMARY_RECIPIENTS, to.done()),
        (new::IN_REPLY_TO, message_id("Bo:Dunnock:Xerox", "56")),
        (8, ids.done()),
        (12, long(t)),
        (14, vec![0, 2]),
        (15, vec![0, 1]),
        (18, rname_list(&["Bo:Dunnock:Xerox".into(), "Cy:Dunnock:Xerox".into()])),
    ]);
    let (file, _) = converted(&[(HEADING_PART, heading), (MULTINATIONAL_NOTE, string("Hi"))]);
    let h = decode(&read_file(&file).unwrap().attributes);
    let date = crate::exec::format::local_date(i64::from(t) - crate::xns::filing::tree::XEROX_EPOCH);
    let want = [
        "To: US:ATT::Acme:R':D:Lee;Ann;;;TTY;7",
        "Obsoletes: Bo:Dunnock:Xerox's message <12>, 34",
        &format!("Reply-by: {date}"),
        "Importance: high",
        "Sensitivity: private",
        "Please-reply: Bo:Dunnock:Xerox, Cy:Dunnock:Xerox",
        "",
        "Hi",
    ];
    assert_eq!(h.note, want.join("\r"));
    assert_eq!(h.to, ["Bo:Dunnock:Xerox", "Lee:Acme%R:D:US%ATT"].map(|n| Name::parse(n, &Name::default()).to_string()));
    assert_eq!(h.in_reply_to, "Bo:Dunnock:Xerox's message <56>");
}

/// `MergeMailingAndFilingAttributes`: the heading's attributes win over the
/// body file's, but the file's own size and type stay.
#[test]
fn a_body_file_keeps_its_own_size_and_type_but_not_its_name() {
    let own = |attributes| write_file(&Tree { version: 3, attributes, data: b"abc".to_vec(), ..Tree::default() });
    let heading = heading_part(&[(new::SUBJECT, string("Plan"))]);
    let body = own(vec![(attr::SUBJECT, string("File")), (attr::BODY_SIZE, long(3)), (attr::BODY_TYPE, long(4353))]);
    let (file, attributes) = converted(&[(HEADING_PART, heading.clone()), (OTHER_NS_FILE, body)]);
    let tree = read_file(&file).unwrap();
    let h = decode(&tree.attributes);
    assert_eq!((h.subject.as_str(), h.body_size, h.body_type), ("Plan", 3, 4353));
    assert_eq!(tree.version, 3);
    let listed = decode(&attributes);
    assert_eq!((listed.body_size, listed.body_type), (50, 3), "List tells what the message says, not the file");
    let body = own(Vec::new());
    let size = body.len() as u32;
    let h = decode(&converted(&[(HEADING_PART, heading), (OTHER_NS_FILE, body)]).1);
    assert_eq!((h.body_size, h.body_type), (size, VP_DOCUMENT));
}

/// A report's envelope item about a message Al posted: its fate, then
/// `kind`, the report type and what it holds.
fn report_item(kind: &[u8]) -> Vec<u8> {
    let mut from = Writer::default();
    rname(&mut from, "Al:Dunnock:Xerox");
    let mut at = Writer::default();
    rname(&mut at, "Pa:Dunnock:Xerox");
    at.long(0x9d00_0000);
    let mut w = Writer::default();
    write_attributes(&mut w, &[(0, at.done()), (5, from.done())]);
    w.word(0).word(1).bytes(kind);
    w.done()
}

fn failed(w: &mut Writer, names: &[(&str, u16)]) {
    w.word(names.len() as u16);
    for (who, reason) in names {
        rname(w, who);
        w.word(0).word(0).word(*reason);
    }
}

fn read_report(report: &[u8]) -> OldHeading {
    let owners = |list: &Name| vec![Name::new("Owner", &list.domain, &list.organization)];
    decode(&to_old(&NewMessage { parts: &[], originator: "Mail:Dunnock:Xerox", report: Some(report), owners: &owners }).attributes)
}

/// `MakeOldReportAttributes`, `GetBadGroupText`.
#[test]
fn an_old_client_reads_a_report_on_a_group_as_a_note_to_its_owners() {
    let mut kind = Writer::default();
    kind.word(0);
    rname(&mut kind, "All:Dunnock:Xerox");
    failed(&mut kind, &[("Ghost:Dunnock:Xerox", 0), ("Bo:Dunnock:Xerox", 1)]);
    let h = read_report(&report_item(&kind.done()));
    assert_eq!((h.from[0].as_str(), h.to[0].as_str(), h.subject.as_str()), ("Mail:Dunnock:Xerox", "Owner:Dunnock:Xerox", words::BAD_MEMBERS));
    assert_eq!(h.note, "This group is out of date: All:Dunnock:Xerox        Invalid Recipients: (Ghost:Dunnock:Xerox - Name unknown) (Bo:Dunnock:Xerox - No Mailbox) ");
}

/// `MakeOldReportAttributes`; `IsFullyCompatibleWithOldEnvelope`: an old
/// envelope can't say who did get the message.
#[test]
fn an_old_client_reads_a_report_without_contents_as_mail_from_the_messages_sender() {
    let other = |delivered: bool| {
        let mut kind = Writer::default();
        kind.word(1).word(u16::from(delivered));
        if delivered {
            rname(&mut kind, "Bo:Dunnock:Xerox");
            kind.word(0).word(0).long(0x9d00_0000);
        }
        failed(&mut kind, &[("Ghost:Dunnock:Xerox", 0)]);
        read_report(&report_item(&kind.done()))
    };
    let h = other(false);
    assert_eq!((h.from[0].as_str(), h.subject.as_str(), h.body_type, h.note.as_str()), ("Al:Dunnock:Xerox", UNDELIVERABLE, EMPTY_BODY, ""));
    assert_eq!(other(true).note, too_complex());
}

/// `FormatForwardedHeader`, `GetProblemInfoList`.
#[test]
fn a_forwarded_report_names_the_recipients_its_message_did_not_reach() {
    let mut kind = Writer::default();
    kind.word(1).word(0);
    failed(&mut kind, &[("Ghost:Dunnock:Xerox", 0), ("Late:Dunnock:Xerox", 3), ("Gone:Dunnock:Xerox", 1)]);
    let report = report_item(&kind.done());
    let mut from = Writer::default();
    rname(&mut from, "Mail:Dunnock:Xerox");
    let mut one = Writer::default();
    write_attributes(&mut one, &[(5, from.done()), (6, report)]);
    write_attributes(&mut one, &[(new::SUBJECT, string("Plan"))]);
    one.word(0).word(0);
    let note = old_note(&[(HEADING_PART, heading_with_forwards(&[one.done()]))]);
    let date = crate::exec::format::local_date(0x9d00_0000 - crate::xns::filing::tree::XEROX_EPOCH);
    let want = [
        "Date: ",
        "Subject: Returned Mail",
        "From: Mail (an XNS Mail Service)",
        "To: Al:Dunnock:Xerox",
        "",
        "Could not deliver to the following recipients because no such recipient name is registered in the Clearinghouse (code = noSuchRecipient): Ghost:Dunnock:Xerox, Gone:Dunnock:XeroxCould not deliver to the following recipients because message could not be delivered within a reasonable amount of time (code = timeout): Late:Dunnock:Xerox.",
        "",
        "--------------------",
        "Sender: Al:Dunnock:Xerox",
        &format!("Date: {date}"),
        "",
        "Subject: Plan",
    ];
    assert!(note.contains(&want.join("\r")), "{note}");
}

/// `AR11683`: a returned heading for forwarded messages whose parts did not
/// come with it says nothing an old client could use.
#[test]
fn a_heading_whose_forwarded_messages_are_missing_is_left_out() {
    let mut kind = Writer::default();
    kind.word(1).word(0);
    failed(&mut kind, &[("Ghost:Dunnock:Xerox", 0)]);
    let report = report_item(&kind.done());
    let parts = [(HEADING_PART, heading_with_forwards(&[forwarded("Al:Dunnock:Xerox", 0x9d00_0000, &[], &[2], None)]))];
    let h = decode(&to_old(&NewMessage { parts: &parts, originator: "Mail:Dunnock:Xerox", report: Some(&report), owners: &|_| Vec::new() }).attributes);
    assert_eq!((h.from[0].as_str(), h.subject.as_str(), h.note.as_str()), ("Al:Dunnock:Xerox", UNDELIVERABLE, ""));
}
