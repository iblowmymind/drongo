use super::*;
use crate::its::files::T_VP_DOCUMENT;
use crate::mail::heading;
use crate::xns::filing::serial;
use crate::mail::format::note_text;

struct Plain;

impl Names for Plain {
    fn name(&mut self, address: &str) -> String {
        format!("{address}:Internet:Internet")
    }
}

const ME: &str = "Tom:Dunnock:Xerox";

fn made(raw: &str) -> Made {
    make(raw.replace('\n', "\r\n").as_bytes(), ME, &mut Plain)
}

fn bytes_of(b: &Body) -> Vec<u8> {
    b.read().unwrap()
}

fn note_of(m: &Made) -> String {
    let (_, b) = m.parts.iter().find(|(k, _)| *k == heading::MULTINATIONAL_NOTE).expect("a note");
    note_text(&bytes_of(b))
}

fn heading_of(m: &Made) -> Heading {
    Heading::decode(&bytes_of(&m.parts[0].1))
}

fn file_of(m: &Made) -> Item {
    serial::read(&bytes_of(&m.parts.last().unwrap().1)).expect("a file")
}

fn first_in(m: &Made) -> Item {
    file_of(m).children.swap_remove(0)
}

#[test]
fn a_letter_has_its_sender_subject_and_text() {
    let m = made("Message-ID: <a@x>\nReferences: <1@x> <2@x>\nFrom: \"Ann Lee\" <ann@example.org>\nTo: tom@example.com, bob@example.net\nCc: eve@example.net\nSubject: =?utf-8?q?Caf=C3=A9?=\nContent-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\nHello,=20\n\nna=C3=AFve\n");
    let h = heading_of(&m);
    assert_eq!(h.originator.as_deref(), Some("ann@example.org:Internet:Internet"));
    assert_eq!(h.to, ["tom@example.com:Internet:Internet", "bob@example.net:Internet:Internet"]);
    assert_eq!(h.copies, ["eve@example.net:Internet:Internet"]);
    assert_eq!(h.subject, to_xerox("Café").text);
    assert_eq!(note_of(&m), to_xerox("From: Ann Lee\n\nHello, \n\nnaïve").text);
    assert_eq!((m.whole, m.message_id.as_deref(), m.references.len(), m.parts.len()), (true, Some("a@x"), 2, 2));
}

#[test]
fn a_letter_of_html_alone_is_read_as_text() {
    let m = made("From: a@example.org\nSubject: x\nContent-Type: text/html\n\n<p>One</p><p>Two &amp; three</p>\n");
    assert!(note_of(&m).contains("Two & three") && !note_of(&m).contains('<'), "{:?}", note_of(&m));
    assert!(m.whole);
}

/// Japanese and emoji have no Xerox letters here.
#[test]
fn a_letter_that_loses_letters_comes_with_the_original_and_is_not_whole() {
    let m = made("From: a@example.org\nSubject: x\nContent-Type: text/plain; charset=utf-8\n\nこんにちは、お元気ですか\n");
    assert!(!m.whole);
    let f = first_in(&m);
    assert_eq!(f.name, b"Original message.eml");
    assert!(String::from_utf8(f.data).unwrap().contains("こんにちは"));
}

#[test]
fn what_is_no_message_comes_as_the_file_it_is() {
    let raw = b"\xff\xfe\0garbage".as_slice();
    let m = make(raw, ME, &mut Plain);
    assert!(!m.whole);
    assert_eq!(first_in(&m).data, raw);
}

#[test]
fn attachments_come_in_a_folder_with_every_byte() {
    let with = |n: usize| {
        let part = |i: usize| format!("--b\nContent-Type: application/pdf\nContent-Disposition: attachment; filename=\"a/{i}.pdf\"\nContent-Transfer-Encoding: base64\n\nAAEC/w==\n");
        made(&format!("From: a@example.org\nSubject: x\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\nHi\n{}--b--\n", (0..n).map(part).collect::<String>()))
    };
    let one = with(1);
    assert!(one.whole);
    let [f] = &file_of(&one).children[..] else { panic!("one file in the folder") };
    assert_eq!((f.name.as_slice(), f.data.as_slice()), (b"a-0.pdf".as_slice(), [0, 1, 2, 255].as_slice()));
    assert_eq!(note_of(&one), "Hi");
    let two = file_of(&with(2));
    assert_eq!((two.is_dir, two.children.len(), two.children[1].name.as_slice()), (true, 2, b"a-1.pdf".as_slice()));
}

#[test]
fn a_long_text_comes_as_a_file() {
    let m = made(&format!("From: a@example.org\nSubject: x\n\n{}", "word \n".repeat(5000)));
    let f = first_in(&m);
    assert_eq!((f.file_type, m.whole), (T_TEXT, true));
    assert!(f.data.len() >= 25_000);
}

#[test]
fn a_message_that_is_not_fetched_is_told_of() {
    let m = not_fetched(b"From: a@example.org\r\nSubject: Films\r\n\r\n", Why::Size(100 << 20), ME, "tom@example.com", &mut Plain);
    assert!(!m.whole);
    assert_eq!(heading_of(&m).subject, "Films");
    assert_eq!(note_of(&m), "This message is too large for Drongo (100 megabytes).  It is still at tom@example.com.");
    let m = not_fetched(b"", Why::Trouble, ME, "tom@example.com", &mut Plain);
    assert!(note_of(&m).contains("could not be fetched"), "{}", note_of(&m));
}

/// GlobalView answers "Unable to open object" for a document that comes as
/// just any file, and shows no note beside a plain file.
#[test]
fn a_globalview_document_comes_as_the_document_it_is() {
    let document = Item { name: b"Plan".to_vec(), file_type: T_VP_DOCUMENT, data: vec![1, 2, 3, 4], ..Item::default() };
    let sent = mail_builder::MessageBuilder::new().from("a@example.org").subject("x").text_body("Hi").attachment("application/x-nsformat", "Plan.pcfa", pcfa::write(&document, 0));
    let m = make(&sent.write_to_vec().unwrap(), ME, &mut Plain);
    assert_eq!((m.parts.last().unwrap().0, file_of(&m).name, file_of(&m).data), (3, document.name, document.data));
}

/// Star stops for good at a folder that does not say how its files are
/// ordered and how large they are, and GlobalView can't list a book that
/// says it is in the order of names.
#[test]
fn a_folder_says_how_large_it_is_and_in_what_order() {
    use crate::xns::filing::attributes::*;
    let folder = |file_type| Item { name: b"F".to_vec(), file_type, is_dir: true, children: vec![Item { data: vec![1; 700], ..Item::default() }], ..Item::default() };
    let said = |it: &Item, kind| serial::attributes(&serial::write(it, &Default::default())).unwrap().into_iter().find(|a| a.kind == kind).map(|a| a.value);
    let plain = folder(T_DIRECTORY);
    assert_eq!((said(&plain, DATA_SIZE), said(&plain, SUBTREE_SIZE)), (Some(long_value(0)), Some(long_value(700))));
    assert_eq!(said(&plain, ORDERING), Some(Order::default().value()));
    assert_eq!(said(&folder(4428), ORDERING), Some(Order { key: POSITION, ..Order::default() }.value()));
    assert_eq!(said(&plain.children[0], ORDERING), None);
}
