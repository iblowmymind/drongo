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
    let parts = to_new(&lafite_note("John Smith:Dunnock:Xerox", "Fence", "Paint it."), "Tom Sawyer:Dunnock:Xerox", "7").unwrap();
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [HEADING_PART, MULTINATIONAL_NOTE]);
    let h = crate::mail::format::Heading::decode(&parts[0].1);
    assert_eq!(h.originator.as_deref(), Some("Tom Sawyer:Dunnock:Xerox"));
    assert_eq!(h.to, ["John Smith:Dunnock:Xerox"]);
    assert_eq!(h.subject, "Fence");
    assert_eq!(crate::mail::format::note_text(&parts[1].1), "Paint it.");
}

#[test]
fn a_new_note_reads_back_as_the_old_attributes_lafite_wrote() {
    let parts = to_new(&lafite_note("John Smith:Dunnock:Xerox", "Fence", "Paint it."), "Tom Sawyer:Dunnock:Xerox", "7").unwrap();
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
    let parts = to_new(&w.done(), "Tom Sawyer:Dunnock:Xerox", "8").unwrap();
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [HEADING_PART, 2]);
    let body = read_file(&parts[1].1).unwrap();
    assert_eq!((body.data.as_slice(), body.attributes.len()), (&b"abc"[..], 1));
    let (file, _) = to_old(&parts, "Tom Sawyer:Dunnock:Xerox");
    let back = read_file(&file).unwrap();
    assert_eq!(back.data, b"abc");
    let (h, rest) = decode(back.attributes);
    assert_eq!((h.subject.as_str(), h.body_type, h.body_size, rest.len()), ("Report", 2, 3, 1));
}

#[test]
fn body_parts_an_old_client_cannot_hold_are_named_in_the_note() {
    let parts = vec![(HEADING_PART, vec![0, 0]), (MULTINATIONAL_NOTE, string("Hi")), (12, vec![1, 2])];
    let (file, _) = to_old(&parts, "Tom Sawyer:Dunnock:Xerox");
    let (h, _) = decode(read_file(&file).unwrap().attributes);
    assert!(h.note.starts_with("[1 more body part") && h.note.ends_with("Hi"), "{}", h.note);
}

#[test]
fn old_body_types_map_as_sds_maps_them() {
    assert_eq!([1, 2, 3, 4, 0x1400, 4353].map(body_part_type), [Some(1), Some(2), Some(3), None, Some(0x15), Some(4)]);
}
