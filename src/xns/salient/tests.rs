use super::*;

/// What GlobalView sent to an SDS 14 server for the password "testadmin".
const SEALED: [u16; 8] = [0xc077, 0x716d, 0x7f11, 0x1fc5, 0x5795, 0xff2e, 0x99e7, 0x8b92];

#[test]
fn the_password_globalview_sends_is_read() {
    assert_eq!(password(&SEALED).as_deref(), Ok("testadmin"));
    assert_eq!(password(&[]), Err(Malformed));
    assert_eq!(password(&SEALED[..3]), Err(Malformed));
}

/// Rule: only the last block is also combined with the clear ones before
/// it, which tells from the third block on (SDS 14's `DescryptPasswd` and
/// `setty`'s `encrypt_passwd`).
#[test]
fn a_password_of_more_than_two_blocks_is_read() {
    let long = "a password of thirty-one letters";
    let sealed = crate::chs::crypto::cbcc_encrypt(&PASSWORD_KEY, &Writer::default().string(long).done());
    let words: Vec<u16> = sealed.chunks(2).map(|w| u16::from_be_bytes([w[0], w[1]])).collect();
    assert_eq!(password(&words).as_deref(), Ok(long));
}

/// Rule: Connect says who calls, and so where messages go; version 1,
/// SDS 12's only one, does not say it.
#[test]
fn messages_go_to_the_program_of_whoever_connects() {
    let from = Addr { net: [0, 0, 0, 1], host: [2, 0, 0xaa, 0, 0, 1], socket: 3000 };
    let address = "0000 0001 0200 aa00 0001 0bb8";
    let program = |version, args: &str| {
        let s = Scripted::default();
        assert!(matches!(call(&s, from, version, 0, &hex(args)), Outcome::Return(_)));
        let caller = s.1.lock().unwrap().take();
        caller.unwrap().program()
    };
    assert_eq!(program(1, address), Some(1421));
    assert_eq!(program(2, &format!("0000 0000 {address}")), Some(1421));
    assert_eq!(program(2, &format!("0000 0001 {address}")), Some(2552));
    assert_eq!(program(2, &format!("0000 0002 {address}")), None);
    assert_eq!(call(&Scripted::default(), from, 3, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 }));
}

/// Answers from a script; what is asked is kept.
#[derive(Default)]
pub(crate) struct Scripted(std::sync::Mutex<(Vec<Ask>, Vec<Told>)>, std::sync::Mutex<Option<Caller>>);

impl Executives for Scripted {
    fn connect(&self, _: Addr, caller: Caller) -> Result<Connected, Rc> {
        let server = Name::new("Drongo", "Drongo", "Xerox");
        *self.1.lock().unwrap() = Some(caller);
        Ok(Connected { handle: 1, services: vec![Offer { kind: "Clearinghouse Service".into(), name: server.clone() }], server })
    }

    fn ask(&self, _: Addr, _: u32, ask: Ask) -> Result<Receiver<Told>, Rc> {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut s = self.0.lock().unwrap();
        s.0.push(ask);
        if !s.1.is_empty() {
            tx.send(s.1.remove(0)).unwrap();
        }
        Ok(rx)
    }

    fn destroy(&self, _: Addr, _: u32) -> Rc {
        Rc::Normal
    }
}

fn answered(told: Told, procedure: u16, args: &[u8]) -> (Vec<Ask>, Vec<u8>) {
    let s = Scripted(std::sync::Mutex::new((Vec::new(), vec![told])), Default::default());
    let from = Addr { net: [0, 0, 0, 1], host: [2, 0, 0xaa, 0, 0, 1], socket: 3000 };
    let mut o = call(&s, from, 2, procedure, args);
    if let Outcome::Later(Later(poll)) = &mut o {
        o = poll().expect("the answer is there");
    }
    let Outcome::Return(b) = o else { panic!("{o:?}") };
    let asked = std::mem::take(&mut s.0.lock().unwrap().0);
    (asked, b)
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace().flat_map(|w| u16::from_str_radix(w, 16).unwrap().to_be_bytes()).collect()
}

/// Rule: the words are those GlobalView sent when a user was added with
/// SDS 14's Add User form.
#[test]
fn a_form_globalview_filled_in_is_read() {
    let args = hex("0000 0000 0005 0000 0000 0009 0005 4368 616f 7300 0004 486f 6d65 0009 466f 726d 2054 6573 7400 0000 0001 0002 0007 7465 7374 696e 6700 0000 0002 0002 0007 7465 7374 696e 6700 0000 0003 0002 000b 4120 666f 726d 2075 7365 7200 0000 0004 0009 0005 4368 616f 7300 0004 486f 6d65 0000 0001");
    let (asked, b) = answered(Told::Done(Rc::Normal), 8, &args);
    let text = |id, t: &str| Filled { id, value: Value::Text(t.into()) };
    let name = |id, o: &str| Filled { id, value: Value::Name(Name::new(o, "Home", "Chaos")) };
    assert_eq!(asked, [Ask::Results(vec![name(0, "Form Test"), text(1, "testing"), text(2, "testing"), text(3, "A form user"), name(4, "")])]);
    assert_eq!(b, [0; 4]);
}

/// Rule: a form's page is laid out as SDS 14's.
#[test]
fn a_page_of_a_form_is_laid_out_as_sds_lays_it_out() {
    let items = vec![Item { id: 0, label: "Go on".into(), special: true, kind: Kind::YesNo { default: None } }];
    let page = || Told::Page { items: items.clone(), all: false, confirm: String::new(), rc: Rc::Normal };
    let item = "0001 0005 476f 206f 6e00 0000 0001 0000 0000 0005 0000 0002";
    let (asked, b) = answered(page(), 5, &hex("0000 0000 0000 0001 0000 0002"));
    assert_eq!(asked, [Ask::Execute { help: false, server: true, command: 2 }]);
    assert_eq!(b, hex(&format!("{item} 0000 0000 0000 0001 0000 0000")));
    // Without the number of items to be expected.
    let (_, b) = answered(page(), 6, &hex("0000 0000 0000 0000 0005 0001"));
    assert_eq!(b, hex(&format!("{item} 0000 0000 0000 0000")));
}

#[test]
fn an_executive_that_has_gone_is_said_to_have_timed_out() {
    let s = Scripted::default();
    let from = Addr { net: [0, 0, 0, 1], host: [2, 0, 0xaa, 0, 0, 1], socket: 3000 };
    let Outcome::Later(Later(mut poll)) = call(&s, from, 2, 12, &[0; 4]) else { panic!("it waits") };
    assert_eq!(poll(), Some(Outcome::Return(vec![0, 0, 0, 4])));
}

#[test]
fn a_message_is_laid_out_as_sds_sends_it() {
    assert_eq!(message(0, "Done.\n", Pane::Messages), hex("0000 0000 0006 446f 6e65 2e0d 0000 0003"));
}

/// Rule: a processor number is the first six of its eight bytes; the last
/// two are whatever GlobalView had there.
#[test]
fn a_processor_number_globalview_sends_back_is_the_one_it_was_shown() {
    let host = [2, 0, 0xaa, 0xc1, 0x90, 0];
    let args = hex("0000 0001 0001 0000 0001 000b 0200 aac1 9000 000a 0000 0000");
    let (asked, _) = answered(Told::Done(Rc::Normal), 8, &args);
    assert_eq!(asked, [Ask::Results(vec![Filled { id: 1, value: Value::Host(host) }])]);
    let mut w = Writer::default();
    write_item(&mut w, &Item { id: 1, label: "N".into(), special: false, kind: Kind::Host { default: Some(host) } });
    assert_eq!(w.done(), hex("0001 4e00 0000 0000 0000 0001 000c 0200 aac1 9000 0000"));
}
