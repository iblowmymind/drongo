use super::*;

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
    let (file, attributes) = to_old(&parts, "Tom Sawyer:Dunnock:Xerox");
    let tree = read_file(&file).unwrap();
    assert_eq!(tree.attributes, attributes);
    let (h, rest) = decode(attributes);
    assert!(rest.is_empty());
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
    assert_eq!((body.data.as_slice(), body.attributes.len()), (&b"abc"[..], 1));
    let (file, _) = to_old(&parts, "Tom Sawyer:Dunnock:Xerox");
    let back = read_file(&file).unwrap();
    assert_eq!(back.data, b"abc");
    let (h, rest) = decode(back.attributes);
    assert_eq!((h.subject.as_str(), h.body_type, h.body_size, rest.len()), ("Report", 2, 3, 1));
}

fn old_note(parts: &[(u32, Vec<u8>)]) -> String {
    let (file, _) = to_old(parts, "Tom Sawyer:Dunnock:Xerox");
    decode(read_file(&file).unwrap().attributes).0.note
}

fn too_complex() -> String {
    format!("[{}].\r\r", words::TOO_COMPLEX)
}

/// SDS 14 `NewToOldAttributes`: no subject, and no extra text from the
/// caller (the old Inbasket's readers give none), is "Undeliverable Mail".
#[test]
fn a_message_with_no_subject_reads_as_undeliverable_mail_to_an_old_client() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("Hi"))];
    let (file, _) = to_old(&parts, "Tom Sawyer:Dunnock:Xerox");
    assert_eq!(decode(read_file(&file).unwrap().attributes).0.subject, UNDELIVERABLE);
    assert_eq!(UNDELIVERABLE, "Undeliverable Mail");
}

#[test]
fn body_parts_an_old_client_cannot_hold_are_named_in_the_note() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("Hi")), (12, vec![1, 2])];
    assert_eq!(old_note(&parts), too_complex() + "Hi");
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
fn notes_an_old_client_cannot_show_put_the_too_complex_line_first_once_per_cause() {
    let long = "x".repeat(7999);
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string(&long)), (IA5_NOTE, string("over"))];
    assert_eq!(old_note(&parts), too_complex() + &long);
    let body = write_file(&Tree::default());
    let parts = vec![(HEADING_PART, vec![0, 0]), (ISO6937_NOTE, string("a")), (JP1_NOTE, string("b")), (2, body.clone()), (2, body), (MULTINATIONAL_NOTE, string("Hi"))];
    assert_eq!(old_note(&parts), too_complex().repeat(3) + "Hi");
}

/// `NewToOldAttributes`: a heading attribute that is neither MailFormat's
/// nor an old one (type + 100) has no place in an old message.
#[test]
fn a_heading_attribute_with_no_old_place_puts_the_too_complex_line_first() {
    let mut w = Writer::default();
    write_attributes(&mut w, &[(4910, vec![0, 1]), (116, long(3))]);
    let parts = vec![(HEADING_PART, w.done()), (MULTINATIONAL_NOTE, string("Hi"))];
    assert_eq!(old_note(&parts), too_complex() + "Hi");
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
        "See below.\r\r{d60}\rSender: Al:Dunnock:Xerox\rDate: {date}\rSubject: Plan\rFrom: Al\r\rOuter note\r\r{d55}\rSender: Al:Dunnock:Xerox\rDate: {date}\rSubject: Lunch\rFrom: Al\rTo: Bo, Cy:Other\r\rInner note\r{d60}\r"
    );
    assert_eq!(old_note(&parts), want);
}

#[test]
fn old_body_types_map_as_sds_maps_them() {
    assert_eq!([1, 2, 3, 4, 0x1400, 4353].map(body_part_type), [Some(1), Some(2), Some(3), None, Some(0x15), Some(4)]);
}
