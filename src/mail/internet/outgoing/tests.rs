use super::super::{imap, Provider, Server};
use super::*;

fn account() -> Account {
    let at = Server::new("mail.example.com", 1);
    Account { mailbox: "Tom:D:X".into(), address: "tom@example.com".into(), login: "tom".into(), at: Provider { read: at.clone(), send: at }, checked: None, failure: None, start: 0, seen: imap::Inbox { validity: 1, next: 1 }, due: 0 }
}

fn written(h: &Heading, note: &str, files: &[Item]) -> String {
    let user = ["Tom", "D", "X"].map(String::from);
    let mut parts = vec![(heading::HEADING_PART, h.encode()), (heading::MULTINATIONAL_NOTE, format::note(note))];
    parts.extend(files.iter().map(|f| (4, serial::write(f, &user))));
    let m = Message { id: 5, posted: 1_700_000_000, originator: "Tom:D:X".into(), contents_type: 4, optional: vec![0, 0], parts: parts.iter().map(|(k, b)| (*k, b.len() as u32)).collect(), clock_offset: 0 };
    let address = |n: &str| n.split(':').next().filter(|a| a.contains('@')).map(str::to_string);
    let a = account();
    String::from_utf8(write(&m, &Sender { account: &a, name: "Tom" }, None, &address, &|n| Ok(parts[n].1.clone())).unwrap()).unwrap()
}

#[test]
fn a_message_names_its_sender_and_only_those_who_have_an_address() {
    let h = Heading { originator: Some("Tom:D:X".into()), to: vec!["ann@example.org:Internet:Internet".into(), "Eve:D:X".into()], subject: super::super::letters::to_xerox("Café").text, ..Heading::default() };
    let s = written(&h, &super::super::letters::to_xerox("Grüße").text, &[]);
    let m = mail_parser::MessageParser::new().parse(s.as_bytes()).unwrap();
    assert_eq!(m.subject(), Some("Café"));
    assert_eq!(m.from().and_then(|f| f.first()).and_then(|f| f.address()), Some("tom@example.com"));
    assert_eq!(m.to().map(|t| t.mailboxes().count()), Some(1));
    let text = m.root().text_body().next().and_then(|p| p.text()).unwrap().into_owned();
    assert!(text.starts_with("Grüße") && text.contains("Also sent to: Eve:D:X"), "{text}");
    assert!(m.message_id().is_some_and(|i| i.ends_with("@example.com")));
}

/// What a PC knows goes as it is, a document as a PC File Access file that
/// comes back whole.
#[test]
fn files_go_as_attachments_that_come_back_the_same() {
    let file = |name: &str, file_type, data: &[u8]| Item { name: name.as_bytes().to_vec(), file_type, data: data.to_vec(), ..Item::default() };
    let s = written(&Heading::default(), "Hi", &[file("Plan", 0, b"\0\xff\r\n."), file("Report", 4353, &[1, 2, 3, 0]), file("Read me", T_TEXT, b"One\rTwo")]);
    let m = mail_parser::MessageParser::new().parse(s.as_bytes()).unwrap();
    let got: Vec<(String, Vec<u8>)> = m.root().attachments().map(|p| (p.attachment_name().unwrap_or_default().to_string(), p.decoded_checked().0.into_owned())).collect();
    assert_eq!(got[0], ("Plan".to_string(), b"\0\xff\r\n.".to_vec()));
    assert_eq!(got[1].0, "Report.pcfa");
    let back = pcfa::parse(&got[1].1).unwrap();
    assert_eq!((back.name.as_slice(), back.file_type, back.data.as_slice()), (b"Report".as_slice(), 4353, [1, 2, 3, 0].as_slice()));
    assert_eq!(got[2].0, "Read me.txt");
    assert!(s.contains("X-Gvdoc: NSInterop"));
}
