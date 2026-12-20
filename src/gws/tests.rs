use super::*;
use crate::catalog::Service;
use crate::chs::Name;
use crate::prefix::Prefix;
use crate::rbs::bsc::{read_frame, DLE, ENQ, EOT, RECEIVE};

#[test]
fn a_poll_is_name_slash_password_and_nothing_else() {
    assert_eq!(parse_poll("John Smith/secret"), Some(("John Smith".into(), "secret".into())));
    assert_eq!(parse_poll(" Ann:Drongo:Xerox/p w "), Some(("Ann:Drongo:Xerox".into(), "p w".into())));
    assert_eq!(parse_poll("no slash"), None);
    assert_eq!(parse_poll("/pw"), None);
    assert_eq!(parse_poll("a/b/c"), None);
    assert_eq!(parse_poll("Dear John,\rsee you/soon"), None);
}

#[test]
fn an_850_or_860_names_itself_in_its_identification() {
    let e = |s: &str| s.bytes().map(ebcdic::to_ebcdic).collect::<Vec<u8>>();
    assert!(identifies(&e("XEROX860")));
    assert!(identifies(b"850"));
    assert!(!identifies(&e("IBM3780")));
}

#[test]
fn a_configuration_is_kept_whole() {
    let c = Config { clerk: "Mike Jones:Pasadena:Calif".into(), duplex: Duplex::Half, speed: 3, address: "127.0.0.1:850".into() };
    assert_eq!(Config::parse(&c.text()), c);
    assert_eq!(Config::parse("speed=99").speed, SPEEDS.len() - 1);
}

/// An 860 calls, sends a document (mail for the clerk), polls for its
/// user's mail (sent, then deleted) and hangs up.
#[test]
fn an_860_sends_documents_to_the_clerk_and_polls_for_its_users_mail() {
    let d = std::env::temp_dir().join(format!("drongo-gws-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let pf = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&pf);
    pf.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(pf).unwrap();
    let _ = srv.run_service(Service::Mail);
    for (user, pw) in [("Mike Jones", "clerk"), ("John Smith", "secret")] {
        let n = Name::new(user, "Drongo", "Xerox");
        srv.chs.create_object(&n).unwrap();
        srv.chs.set_password(&n, pw).unwrap();
        srv.mail.add_mailbox(&n.to_string()).unwrap();
    }
    srv.mail.post_text("Ann:Drongo:Xerox", "Hi", "MEETING AT NOON", &["John Smith:Drongo:Xerox".into()]).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    srv.gws.set_config(Some(&Config { clerk: "Mike Jones:Drongo:Xerox".into(), address: addr.clone(), ..Config::default() })).unwrap();
    srv.gws.start(&srv);
    assert_eq!(srv.gws.state(), LineState::Awaiting);
    let e = |s: &str| s.bytes().map(ebcdic::to_ebcdic).collect::<Vec<u8>>();
    let mut line = TcpStream::connect(&addr).unwrap();
    let mut st = Station { line: &mut line, primary: true, counts: bsc::Counts::default() };
    st.line.send(&[e("860").as_slice(), &[ENQ]].concat()).unwrap();
    assert_eq!(read_frame(st.line, RECEIVE).unwrap(), Some(Frame::Ack(0)));
    st.send_blocks(&bsc::blocks(&[e("QUARTERLY REPORT"), e("ALL WELL")], 512)).unwrap();
    st.end().unwrap();
    st.bid().unwrap();
    st.send_blocks(&bsc::blocks(&[e("John Smith/secret")], 512)).unwrap();
    st.end().unwrap();
    assert_eq!(read_frame(st.line, RECEIVE).unwrap(), Some(Frame::Enq));
    let mail = st.receive().unwrap();
    st.line.send(&[DLE, EOT]).unwrap();
    let (_, recs) = bsc::records(&mail[0].blocks);
    assert!(recs.contains(&e("MEETING AT NOON")), "{recs:?}");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while srv.gws.stats().remote_disconnects == 0 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    srv.gws.stop(true);
    let clerk = srv.mail.deliveries("Mike Jones:Drongo:Xerox").unwrap();
    assert_eq!(clerk.len(), 1);
    let note = crate::mail::format::note_text(&srv.mail.part(&clerk[0].message, 1).unwrap());
    assert_eq!(note, "QUARTERLY REPORT\rALL WELL");
    assert!(srv.mail.deliveries("John Smith:Drongo:Xerox").unwrap().is_empty());
    let s = *srv.gws.stats();
    assert_eq!((s.sessions, s.invalid_ids, s.remote_disconnects), (1, 0, 1));
}
