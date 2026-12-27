//! The services end to end: packets in, packets out.

use super::clearinghouse::tests::agent;
use crate::chs::{property::USER_DATA, Name};
use super::courier::{give_bulk, Reader, Writer};
use super::spp::tests::{from_ws, header, ws};
use super::*;
use std::time::Duration;

fn xns() -> Xns {
    let s = Services {
        clearinghouse: true,
        xns_organization: "Xerox".into(),
        xns_domain: "Dunnock".into(),
        accounts: vec![crate::services::Account { on: true, user: "John Smith".into(), password: "secret".into() }],
        ..Default::default()
    };
    Xns::for_services(&s).unwrap()
}

/// A network the services send on, and what they sent.
fn network() -> (crate::PupNet, std::sync::mpsc::Receiver<Vec<u8>>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let here = idp::Here { net: [0, 0, 0, 1], host: crate::SERVER_MAC };
    let net = crate::PupNet {
        clock: crate::clock::RunClock::default(),
        gone: std::sync::atomic::AtomicBool::new(false),
        out: crate::Output::Ethernet10(tx),
        pup_net: crate::PUP_NET,
        here,
        ours: vec![1],
        st: std::sync::Mutex::new(crate::NetState::default()),
        logger: None,
        router: None,
        zone: None,
        directory: None,
        stats: None,
        wire3: std::sync::Mutex::default(),
    };
    (net, rx)
}

#[test]
fn the_expanding_ring_broadcast_finds_this_server() {
    let x = xns();
    // PEX id, client type 2, versions 3-3, call tid 0, program 2 version 2 procedure 0.
    let body = Writer::default().long(0x1234).word(2).word(3).word(3).word(0).word(0).long(2).word(2).word(0).done();
    let p = idp::build(idp::PEX, Addr { net: [0; 4], host: [0xff; 6], socket: CLEARINGHOUSE_SOCKET }, ws(), &body);
    let reply = courier::expedited(Packet::parse(&p).unwrap().data, x.programs.as_ref()).unwrap();
    let mut r = Reader::new(&reply);
    assert_eq!((r.long().unwrap(), r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (0x1234, 2, 3, 3));
    assert_eq!((r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (2, 0, 1), "a return with one address");
    assert_eq!(r.rest(), &Addr { net: idp::Here::default().net, host: idp::Here::default().host, socket: 0 }.bytes(), "no socket, as Services 11.2 answers");
}

/// GlobalView finds a Mail Service to post to by an expedited
/// MailTransport ServerPoll on the mail socket (26), broadcast or sent to
/// the addresses the Clearinghouse gives; with no answer it says it
/// could not contact any mail server.
/// `MSInterserverImpl.ExpeditedCheck`: program 126 takes QueryUp (0) and
/// SendCacheFlush (1) on the mail socket, in every version; ForwardMessage
/// needs a connection.
#[test]
fn a_mail_service_answers_interserver_query_up_on_the_mail_socket() {
    let d = std::env::temp_dir().join(format!("drongo-xns-isq-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut s = Services { clearinghouse: true, xns_organization: "Xerox".into(), xns_domain: "Dunnock".into(), ..Default::default() };
    s.mail = Some(Arc::new(crate::mail::Store::open(&d).unwrap()));
    let x = Xns::for_services(&s).unwrap();
    let call = |version: u16, procedure: u16| {
        let mut w = Writer::default();
        w.long(0x55aa).word(2).word(3).word(3).word(0).word(0).long(126).word(version).word(procedure);
        if version > 1 {
            crate::chs::Name::new("Nobody", "Dunnock", "Xerox").write(&mut w);
        }
        if version == 3 {
            crate::chs::Name::new("Nobody", "Dunnock", "Xerox").write(&mut w);
            w.bool(false);
        }
        w.done()
    };
    for v in 1..=3 {
        let reply = x.expedited(MAIL_SOCKET, ws(), &call(v, 0)).expect("QueryUp is answered on the mail socket");
        let mut r = Reader::new(&reply[10..]);
        assert_eq!((r.word().unwrap(), r.word().unwrap()), (2, 0), "a return for version {v}");
        let reply = x.expedited(MAIL_SOCKET, ws(), &call(v, 2)).expect("a reject");
        let mut r = Reader::new(&reply[10..]);
        assert_eq!((r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (1, 0, 2), "ForwardMessage needs a connection");
    }
}

#[test]
fn a_mail_service_answers_server_poll_on_the_mail_socket_and_nothing_else_there() {
    let d = std::env::temp_dir().join(format!("drongo-xns-mailpoll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut s = Services { clearinghouse: true, xns_organization: "Xerox".into(), xns_domain: "Dunnock".into(), ..Default::default() };
    let without = Xns::for_services(&s).unwrap();
    s.mail = Some(Arc::new(crate::mail::Store::open(&d).unwrap()));
    let x = Xns::for_services(&s).unwrap();
    // PEX id, client type 2, versions 3-3, call tid 0, program 17 version 5 procedure.
    let poll = |procedure: u16| Writer::default().long(0x55aa).word(2).word(3).word(3).word(0).word(0).long(17).word(5).word(procedure).done();

    let reply = x.expedited(MAIL_SOCKET, ws(), &poll(0)).expect("ServerPoll is answered on the mail socket");
    let mut r = Reader::new(&reply);
    assert_eq!((r.long().unwrap(), r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (0x55aa, 2, 3, 3));
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (2, 0), "a return for tid 0");
    let n = r.word().unwrap();
    for _ in 0..n {
        r.word().unwrap();
    }
    assert_eq!(r.word().unwrap(), 1, "one address");
    for _ in 0..5 {
        r.word().unwrap();
    }
    assert_eq!(r.word().unwrap(), COURIER_SOCKET, "where to post: the Courier socket");

    let reply = x.expedited(MAIL_SOCKET, ws(), &poll(1)).expect("an error");
    assert_eq!(reply[10..], [0, 3, 0, 0, 0, 6, 0, 0], "BeginPost needs a connection: OtherError use Courier");
    let inbasket = Writer::default().long(0x55aa).word(2).word(3).word(3).word(0).word(0).long(18).word(2).word(1).done();
    let reply = x.expedited(MAIL_SOCKET, ws(), &inbasket).expect("an error");
    assert_eq!(reply[10..], [0, 3, 0, 0, 0, 8, 0, 0], "and so does Inbasket's Logon");
    assert!(without.expedited(MAIL_SOCKET, ws(), &poll(0)).is_none(), "no Mail Service, no answer");

    // Nobody may post: a poll in a packet is left to other Mail Services,
    // and one over a connection hears serviceFull.
    let store = s.mail.as_ref().unwrap();
    store.policy.set(crate::mail::policy::Op::ClientInput, false, 4);
    assert!(x.expedited(MAIL_SOCKET, ws(), &poll(0)).is_none());
    let over_courier = x.programs.mail.as_ref().unwrap().call_transport(5, 0, &[]);
    assert!(matches!(&over_courier, Outcome::Abort { error: 4, args } if args[..] == [0, 1]), "{over_courier:?}");
}

/// Online Volume refuses such a name; a volume that is online as the server
/// starts must leave the entry alone too.
#[test]
fn a_volume_named_as_another_object_does_not_take_its_entry_over_at_start() {
    let dir = std::env::temp_dir().join(format!("drongo-xns-taken-{}", std::process::id()));
    let ada = Name::new("Ada", "Dunnock", "Xerox");
    let db = Arc::new(chs::Database::memory(Name::new("", "Dunnock", "Xerox")));
    db.create_organization("Xerox").unwrap();
    db.create_domain("Xerox", "Dunnock").unwrap();
    add_user(&db, &ada, "secret", None, "Ada").unwrap();
    let share = |server: &str| crate::store::Share { server: server.into(), volume: "Drawer".into(), dir: dir.clone() };
    let told = Arc::new(std::sync::Mutex::new(Vec::new()));
    let counters = Arc::new(Counters::default());
    let t = told.clone();
    counters.refusals.set(Arc::new(move |w: &str| t.lock().unwrap().push(w.to_string())));
    let s = Services {
        xns_filing: true,
        directory: Some(db.clone()),
        directory_counters: Some(counters),
        shares: vec![share("Ada:Dunnock:Xerox"), share("Mark:Dunnock:Xerox")],
        ..Default::default()
    };
    let _x = Xns::for_services(&s).unwrap();
    assert!(db.retrieve_item(&ada, property::FILE_SERVICE).is_err() && db.retrieve_item(&ada, property::ADDRESS_LIST).is_err(), "still only a user");
    assert!(db.retrieve_item(&Name::new("Mark", "Dunnock", "Xerox"), property::FILE_SERVICE).is_ok());
    assert_eq!(*told.lock().unwrap(), ["Ada:Dunnock:Xerox is not registered as a file service: the Clearinghouse has another object of that name."]);
}

/// `SelfRegImpl.CHEntryStatus`: an alias, another kind of object and a
/// service at another machine are left alone.
#[test]
fn a_server_and_its_volumes_do_not_register_over_an_alias_or_another_machines_service() {
    let dir = std::env::temp_dir().join(format!("drongo-xns-in-use-{}", std::process::id()));
    let name = |o: &str| Name::new(o, "Dunnock", "Xerox");
    let run = |db: &Arc<chs::Database>, server: &str, volumes: &[&str]| {
        let told = Arc::new(std::sync::Mutex::new(Vec::new()));
        let counters = Arc::new(Counters::default());
        let t = told.clone();
        counters.refusals.set(Arc::new(move |w: &str| t.lock().unwrap().push(w.to_string())));
        let shares = volumes.iter().map(|v| crate::store::Share { server: format!("{v}:Dunnock:Xerox"), volume: "Drawer".into(), dir: dir.clone() }).collect();
        let s = Services { xns_filing: true, server_object: server.into(), xns_domain: "Dunnock".into(), xns_organization: "Xerox".into(), directory: Some(db.clone()), directory_counters: Some(counters), shares, ..Default::default() };
        drop(Xns::for_services(&s).unwrap());
        let told = told.lock().unwrap().clone();
        told
    };
    let db = Arc::new(chs::Database::memory(name("")));
    db.create_organization("Xerox").unwrap();
    db.create_domain("Xerox", "Dunnock").unwrap();
    add_user(&db, &name("Ada"), "secret", None, "Ada").unwrap();
    db.create_alias(&name("Boss"), &name("Ada")).unwrap();
    let far = address_item(Addr { net: [0, 0, 0, 9], host: [2, 0, 0, 0, 0, 9], socket: COURIER_SOCKET });
    db.create_object(&name("Far")).unwrap();
    db.set_item(&name("Far"), property::FILE_SERVICE, &chs::string_item("Far")).unwrap();
    db.set_item(&name("Far"), property::ADDRESS_LIST, &far).unwrap();

    assert_eq!(run(&db, "Boss", &["Far", "Near"]), ["Boss:Dunnock:Xerox is not registered: Server name already exists as alias.", "Far:Dunnock:Xerox is not registered as a file service: the Clearinghouse has another object of that name."]);
    assert_eq!(run(&db, "Ada", &["Near"]), ["Ada:Dunnock:Xerox is not registered: Entry already exists in Clearinghouse."]);
    assert!(db.retrieve_item(&name("Ada"), property::SERVER).is_err(), "still only a user");
    assert_eq!(db.retrieve_item(&name("Far"), property::ADDRESS_LIST).unwrap().1, far);

    // A server that moved takes its own entry and its volumes with it.
    assert!(run(&db, "Svc", &["Near"]).is_empty());
    let here = db.retrieve_item(&name("Svc"), property::ADDRESS_LIST).unwrap().1;
    for n in ["Svc", "Near"] {
        db.set_item(&name(n), property::ADDRESS_LIST, &far).unwrap();
    }
    assert!(run(&db, "Svc", &["Near"]).is_empty());
    assert_eq!(db.retrieve_item(&name("Near"), property::ADDRESS_LIST).unwrap().1, here);
}

/// SDS 14 GVDS `CHServerPacketExchanger`.
#[test]
fn an_expedited_clearinghouse_call_that_needs_a_connection_is_told_to_use_courier() {
    let s = Services { clearinghouse: true, xns_organization: "Xerox".into(), xns_domain: "Dunnock".into(), ..Default::default() };
    let x = Xns::for_services(&s).unwrap();
    let ada = crate::chs::Name::new("Ada", "Dunnock", "Xerox");
    let db = &x.programs.dir.db;
    db.create_object(&ada).unwrap();
    db.add_item(&ada, 10000, &[7; 100]).unwrap();
    db.add_item(&ada, 10001, &[7; 400]).unwrap();
    let call = |program: u32, version: u16, procedure: u16, args: &[u8]| {
        let mut w = Writer::default();
        w.long(1).word(courier::PEX_EXPEDITED_COURIER).word(3).word(3).word(0).word(9).long(program).word(version).word(procedure).bytes(args);
        x.expedited(CLEARINGHOUSE_SOCKET, ws(), &w.done()).expect("an answer")[10..].to_vec()
    };
    let use_courier = [0, 3, 0, 9, 0, 1, 0, 4];
    assert_eq!(call(2, 3, 2, &[]), use_courier, "CreateObject");
    assert_eq!(call(2, 3, 1, &[]), use_courier, "ListDomainsServed has bulk data");
    assert_eq!(call(127, 1, 30, &[]), use_courier, "the access lists");
    let retrieve = |property: u32| {
        let mut w = Writer::default();
        ada.write(&mut w);
        w.long(property);
        crate::xns::client::simple_credentials(&mut w, None);
        call(2, 3, 16, &w.done())
    };
    assert_eq!(retrieve(10000)[..4], [0, 2, 0, 9], "a small item comes back");
    assert_eq!(retrieve(10001), use_courier, "one larger than a packet does not");
}

#[test]
fn a_courier_call_over_spp_checks_a_password_and_retrieves_user_data() {
    let x = xns();
    let now = Duration::ZERO;
    let mut conns: std::collections::HashMap<(Addr, u16), spp::Connection<Courier>> = Default::default();
    let mut send = |pkt: Vec<u8>| -> Vec<Vec<u8>> {
        let p = Packet::parse(&pkt).unwrap();
        let (theirs, _) = spp::ids(&p).unwrap();
        let c = conns.entry((p.src, theirs)).or_insert_with(|| {
            spp::Connection::open(&p, idp::Here { net: [0, 0, 0, 1], host: crate::SERVER_MAC }, 0x77, Courier { session: Session::default(), programs: x.programs.clone(), remote: ws(), local: crate::SERVER_MAC }, now).unwrap()
        });
        c.receive(&p, now)
    };
    // CheckSimpleCredentials: versions, then the call, one message.
    let mut args = Writer::default();
    agent(&mut args, "John Smith", "secret");
    let mut msg = Writer::default().word(3).word(3).done();
    msg.extend(Writer::default().word(0).word(1).long(14).word(2).word(2).bytes(&args.done()).done());
    let out = send(from_ws(0x10, 0, (0x4321, 0), 0, 0, 4, &msg));
    let data: Vec<u8> = out.iter().flat_map(|p| header(p).6).collect();
    assert_eq!(data, vec![0, 3, 0, 3, 0, 2, 0, 1, 0, 1], "versions, then return tid 1: ok TRUE");

    // RetrieveItem userData for the same user.
    let mut args = Writer::default();
    Name::new("John Smith", "", "").write(&mut args);
    args.long(USER_DATA);
    agent(&mut args, "John Smith", "secret");
    let msg = Writer::default().word(0).word(2).long(2).word(3).word(16).bytes(&args.done()).done();
    let out = send(from_ws(0x10, 0, (0x4321, 0x77), 1, 2, 5, &msg));
    let (cc, _, _, seq, _, _, data) = header(&out[0]);
    assert_eq!((cc & 0x10, seq), (0x10, 2));
    let mut r = Reader::new(&data);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (2, 2), "a return for tid 2");
    assert_eq!(Name::read(&mut r).unwrap(), Name::new("John Smith", "Dunnock", "Xerox"));
}

#[test]
fn a_file_stored_over_spp_arrives_whole_from_its_bulk_data_packets() {
    let dir = std::env::temp_dir().join(format!("dunnock-xns-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = Services {
        xns_filing: true,
        shares: vec![crate::store::Share { server: String::new(), volume: "Drawer".into(), dir: dir.clone() }],
        accounts: vec![crate::services::Account { on: true, user: "John Smith".into(), password: "secret".into() }],
        ..Default::default()
    };
    let x = Xns::for_services(&s).unwrap();
    let now = Duration::ZERO;
    let mut c = spp::Connection::open(&Packet::parse(&from_ws(0, 0, (0x4321, 0), 0, 0, 4, &[])).unwrap(), idp::Here { net: [0, 0, 0, 1], host: crate::SERVER_MAC }, 0x77, Courier { session: Session::default(), programs: x.programs.clone(), remote: ws(), local: crate::SERVER_MAC }, now).unwrap();
    let mut seq = 0;
    let mut send = |cc: u8, sst: u8, data: &[u8]| -> Vec<u8> {
        let pkt = from_ws(cc, sst, (0x4321, 0x77), seq, 0, 4, data);
        seq += 1;
        let out = c.receive(&Packet::parse(&pkt).unwrap(), now);
        out.iter().flat_map(|p| header(p).6).collect()
    };
    // Logon (Filing 6): versions first.
    let mut w = Writer::default();
    w.word(3).word(3).word(0).word(1).long(10).word(6).word(0);
    Name::new("Dunnock", "", "").write(&mut w);
    let mut user = Writer::default();
    Name::new("John Smith", "", "").write(&mut user);
    let user: Vec<u16> = user.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    w.word(0).words(&user).word(0).words(&[authentication::hash("secret")]);
    let reply = send(0x10, 0, &w.done());
    let mut r = Reader::new(&reply[4..]);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (2, 1), "logon returns");
    let session = r.rest().to_vec();
    // Open the drawer.
    let mut w = Writer::default();
    w.word(0).word(2).long(10).word(6).word(2).word(1).long(9).words(&filing::attributes::string_value(b"Drawer")).long(0).word(0).bytes(&session);
    let reply = send(0x10, 0, &w.done());
    let drawer = Reader::new(&reply[4..]).long().unwrap();
    // Store "Big" with 1200 bytes of bulk data in three packets.
    let mut w = Writer::default();
    w.word(0).word(3).long(10).word(6).word(12).long(drawer).word(1).long(9).words(&filing::attributes::string_value(b"Big")).word(0).word(1).bytes(&session);
    assert!(send(0x10, 0, &w.done()).is_empty(), "nothing until the content is in");
    let data: Vec<u8> = (0..1200u32).map(|i| i as u8).collect();
    assert!(send(0, 1, &data[..500]).is_empty());
    assert!(send(0, 1, &data[500..1000]).is_empty());
    let reply = send(0x10, 1, &data[1000..]);
    assert_eq!(&reply[..4], &[0, 2, 0, 3], "Store returns its handle");
    assert_eq!(std::fs::read(dir.join("Big!1")).unwrap(), data);
    let _ = std::fs::remove_dir_all(dir);
}

/// The Courier trace shows a Filing call's arguments, so a client's List
/// scope can be read from it, but never a Logon's credentials nor any
/// other program's.
#[test]
fn the_courier_trace_shows_filing_arguments_but_not_logon_or_other_programs() {
    let call = |program, procedure, args: &[u8]| courier::Call { tid: 0, program, version: 5, procedure, args: args.to_vec() };
    assert_eq!(traced_arguments(&call(filing::PROGRAM, 18, &[0, 1, 0xab, 0xcd, 7])).as_deref(), Some("0001 abcd 0700"));
    assert_eq!(traced_arguments(&call(filing::PROGRAM, 0, &[0, 1])), None, "Logon carries credentials");
    assert_eq!(traced_arguments(&call(authentication::PROGRAM, 1, &[0, 1])), None);
    assert!(traced_arguments(&call(filing::PROGRAM, 18, &[1; 400])).unwrap().ends_with(" ..."), "long arguments are cut");
}

#[test]
fn the_courier_trace_says_how_a_call_taking_bulk_data_ended() {
    let d = std::env::temp_dir().join(format!("drongo-bulk-trace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let t = Arc::new(crate::trace::Traces::open(&d).unwrap());
    t.start(crate::trace::COURIER).unwrap();
    let call = courier::Call { tid: 0, program: filing::PROGRAM, version: 5, procedure: 12, args: Vec::new() };
    let take = || courier::Finish::outcome(|got: Result<Vec<u8>, courier::Incomplete>| match got {
        Ok(_) => Outcome::Return(vec![0, 1]),
        Err(_) => Outcome::Return(Vec::new()),
    });
    for got in [Ok(vec![0; 6]), Err(courier::Incomplete::Aborted)] {
        let Outcome::ReceiveBulk(finish) = traced_bulk_end(take(), t.clone(), &call) else { panic!("still takes bulk data") };
        (finish.0)(got);
    }
    let lines = std::fs::read_to_string(d.join(format!("COURIER_{}", std::process::id()))).unwrap();
    assert!(lines.contains("program 10 version 5 procedure 12: bulk data 6 bytes taken; "), "{lines}");
    assert!(lines.contains("program 10 version 5 procedure 12: bulk data aborted; "), "{lines}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_color_printers_clearinghouse_entry_says_it_has_color_and_a_black_only_ones_does_not() {
    use crate::chs::property::PRINT_SERVICE_EXTENDED_SUPPORT;
    let db = chs::Database::memory(Name::new("", "Drongo", "Xerox"));
    let n = Name::new("Siena", "Drongo", "Xerox");
    let addr = Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, 1], socket: 0 };
    register_service(&db, &n, addr, chs::property::PRINT_SERVICE).unwrap();
    set_print_color(&db, &n, true).unwrap();
    assert_eq!(db.retrieve_item(&n, PRINT_SERVICE_EXTENDED_SUPPORT).unwrap().1, [1]);
    set_print_color(&db, &n, false).unwrap();
    assert!(db.retrieve_item(&n, PRINT_SERVICE_EXTENDED_SUPPORT).is_err());
    // An entry that is no print service is not given it.
    let user = Name::new("Tom Sawyer", "Drongo", "Xerox");
    add_user(&db, &user, "fence", None, "Tom").unwrap();
    set_print_color(&db, &user, true).unwrap();
    assert!(db.retrieve_item(&user, PRINT_SERVICE_EXTENDED_SUPPORT).is_err());
}

#[test]
fn nsinstaller_pre_1986_spp_establish_and_auth_v2_succeeds() {
    let x = xns();
    let (net, _sent) = network();
    // 1. Expedited Courier call on socket 20 (CHS v3 proc 0) and 21 (Auth v2 proc 0).
    let exp_ch = x.expedited(CLEARINGHOUSE_SOCKET, ws(), &Writer::default().long(1).word(courier::PEX_EXPEDITED_COURIER).word(3).word(3).word(0).word(1).long(2).word(3).word(0).done()).unwrap();
    assert_eq!(exp_ch.len(), 28, "10-byte PEX header + 4-byte return + 14-byte address list");
    let exp_auth = x.expedited(AUTHENTICATION_SOCKET, ws(), &Writer::default().long(2).word(courier::PEX_EXPEDITED_COURIER).word(3).word(3).word(0).word(1).long(14).word(2).word(0).done()).unwrap();
    assert_eq!(exp_auth.len(), 28, "10-byte PEX header + 4-byte return + 14-byte address list");

    // 2. Client opens SPP with SYSTEM (0x80), dst_id = 0, SEND_ACK = 0 (pre-Dec 1985 Pilot).
    let open = from_ws(0x80, 0, (0x2222, 0), 0, 0, 0, &[]);
    let p = Packet::parse(&open).unwrap();
    let replies = x.spp(&net, &p, &open);
    assert_eq!(replies.len(), 1, "server must answer pre-Dec 1985 SYSTEM establish");
    let (_, _, theirs, seq, ack, _, _) = header(&replies[0]);
    assert_eq!((theirs, seq, ack), (0x2222, 0, 0));
    let mine = {
        let rp = Packet::parse(&replies[0]).unwrap();
        u16::from_be_bytes([rp.data[2], rp.data[3]])
    };
    assert_ne!(mine, 0);

    // 3. Client sends Courier version handshake + Authentication v2 CheckSimpleCredentials.
    let mut args = Writer::default();
    agent(&mut args, "John Smith", "secret");
    let mut msg = Writer::default().word(3).word(3).done();
    msg.extend(Writer::default().word(0).word(1).long(14).word(2).word(2).bytes(&args.done()).done());
    let call_pkt = from_ws(0x10, 0, (0x2222, mine), 0, 0, 4, &msg);
    let out = x.spp(&net, &Packet::parse(&call_pkt).unwrap(), &call_pkt);
    let data: Vec<u8> = out.iter().flat_map(|r| header(r).6).collect();
    assert_eq!(data, vec![0, 3, 0, 3, 0, 2, 0, 1, 0, 1], "Auth v2 CheckSimpleCredentials returns ok TRUE");
}

/// Open a connection with the workstation's ID `theirs`; the answer's
/// connection ID.
fn open(x: &Xns, net: &crate::PupNet, theirs: u16) -> Option<u16> {
    let opening = from_ws(0xc0, 0, (theirs, 0), 0, 0, 4, &[]);
    let out = x.spp(net, &Packet::parse(&opening).unwrap(), &opening);
    out.first().and_then(|a| spp::ids(&Packet::parse(a)?)).map(|(mine, _)| mine)
}

/// An emulated workstation that starts again counts its connection IDs
/// from the same place.
#[test]
fn a_restarted_workstation_opens_a_connection_it_had_before() {
    let x = xns();
    let (net, _sent) = network();
    let first = open(&x, &net, 0x2222).unwrap();
    assert_eq!(open(&x, &net, 0x2222), Some(first), "an open sent twice is one connection");
    let versions = [0, 3, 0, 3];
    let pkt = from_ws(0, 0, (0x2222, first), 0, 0, 4, &versions);
    x.spp(&net, &Packet::parse(&pkt).unwrap(), &pkt);
    let second = open(&x, &net, 0x2222).unwrap();
    assert_ne!(second, first);
    let pkt = from_ws(0, 0, (0x2222, second), 0, 0, 4, &versions);
    let out = x.spp(&net, &Packet::parse(&pkt).unwrap(), &pkt);
    assert_eq!(header(&out[0]).6, versions, "the new connection starts from the beginning");
}

#[test]
fn a_connection_ends_when_the_workstation_says_it_has_no_such_socket() {
    let x = xns();
    let (net, _sent) = network();
    let mine = open(&x, &net, 0x2222).unwrap();
    let us = Addr { net: [0, 0, 0, 1], host: crate::SERVER_MAC, socket: 5 };
    let report = |number: u8, mine: u16| {
        let mut ours = vec![0, 0];
        for w in [mine, 0x2222, 0, 0, 7] {
            ours.extend_from_slice(&w.to_be_bytes());
        }
        let mut body = vec![0, number, 0, 0];
        body.extend(idp::build(idp::SPP, ws(), us, &ours));
        let mut frame = vec![0; 14];
        frame.extend(idp::build(idp::ERROR, us, ws(), &body));
        assert!(x.receive(&net, &frame));
        x.courier.open()
    };
    assert_eq!(report(1, mine), 1, "a bad checksum there is not the end of it");
    assert_eq!(report(2, mine ^ 2), 1, "nor is an older connection's packet");
    assert_eq!(report(2, mine), 0);
}

#[test]
fn only_print_jobs_from_a_workstation_with_fix_color_canvas_are_printed_so() {
    let dir = std::env::temp_dir().join(format!("drongo-canvas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let spooler = crate::print::spooler::Spooler::open(&dir, std::sync::Arc::new(crate::prefix::secret::Sealer::from_key([7; 32]))).unwrap();
    spooler.add_printer("Iris:Dunnock:Xerox").unwrap();
    let x = Xns::for_services(&Services { clearinghouse: true, xns_organization: "Xerox".into(), xns_domain: "Dunnock".into(), spooler: Some(spooler.clone()), ..Default::default() }).unwrap();
    let db = &x.programs.dir.db;
    let name = Name::new("Windows PC", "Dunnock", "Xerox");
    add_workstation(db, &name, "").unwrap();
    let windows = [2, 0, 0xaa, 0, 0x12, 0x34];
    let entry = chs::workstation::Workstation { processor: Some(windows), workarounds: vec![Workaround::FixColorCanvas], clock: None };
    db.set_workstation(&name, [0, 0, 0, 1], &entry).unwrap();
    // Print [immediate source, no attributes, no options].
    let call = Call { tid: 0, program: printing::PROGRAM, version: printing::VERSION, procedure: 0, args: Writer::default().word(1).word(0).word(0).done() };
    for host in [windows, [2, 0, 0xaa, 0, 0x12, 0x35]] {
        let from = Addr { net: [0, 0, 0, 1], host, socket: 3000 };
        let taking = x.programs.call_from(&call, Some(from), crate::SERVER_MAC);
        assert!(matches!(give_bulk(taking, b"Interpress/Xerox/3.0 "), Outcome::Return(_)));
    }
    let canvases: Vec<CanvasPixels> = spooler.documents("Iris:Dunnock:Xerox", false).unwrap().iter().map(|d| d.options.canvas).collect();
    assert_eq!(canvases, [CanvasPixels::Exchanged, CanvasPixels::AsSent]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_connection_is_not_opened_with_a_group_of_machines() {
    // Services 11.2 Pilot NetworkStreamMgr.12 throws such a packet away.
    let (net, _wire) = network();
    let group = [0xff; 6];
    let (me, ws) = (net.here.host, [2, 0, 0xaa, 1, 2, 3]);
    let server = echo::Server::default();
    let opened = |to: [u8; 6], from: [u8; 6]| {
        let end = |host, socket| idp::Addr { net: net.here.net, host, socket };
        let mut f = [to, from].concat();
        f.extend_from_slice(&crate::ET_XNS);
        f.extend(idp::build(idp::SPP, end(to, crate::XNS_ECHO_SOCKET), end(from, 0x4001), &[0xc0, 0, 0x43, 0x21, 0, 0, 0, 0, 0, 0, 0, 3]));
        server.receive(&net, net.here, &f);
        server.open()
    };
    assert_eq!(opened(group, ws), 0);
    assert_eq!(opened(me, group), 0);
    assert_eq!(opened(me, ws), 1);
}

/// The services know whose clock to go by from the packet a call came in,
/// and other servers' calls go by the real one.
#[test]
fn a_call_is_answered_by_the_clock_of_the_machine_it_came_from() {
    const DAY: u32 = 86_400;
    let x = xns();
    let db = &x.programs.dir.db;
    let name = Name::new("Star", "Dunnock", "Xerox");
    add_workstation(db, &name, "").unwrap();
    let (star, other) = ([0, 0, 0xaa, 0, 0x12, 0x34], [0, 0, 0xaa, 0, 0x12, 0x35]);
    let mut entry = chs::workstation::Workstation { processor: Some(star), workarounds: vec![Workaround::ClockOffset], clock: None };
    assert!(entry.set_offset(crate::time::ClockOffset { days: -1, ..Default::default() }, crate::store::now_unix()));
    db.set_workstation(&name, [0, 0, 0, 1], &entry).unwrap();
    let from = |host| Addr { net: [0, 0, 0, 1], host, socket: 3000 };
    // Network Management's times: when it started, and now.
    let started = |host| {
        let call = Call { tid: 0, program: netmgt::PROGRAM, version: 0, procedure: 1, args: Vec::new() };
        let Outcome::Return(r) = x.programs.call_from(&call, Some(from(host)), crate::SERVER_MAC) else { panic!("times") };
        Reader::new(&r).long().unwrap()
    };
    assert_eq!(started(star), started(other) - DAY);
    // Workstation information's pilotInfo: when it started is its second time.
    let (net, wire) = network();
    let ask = Writer::default().long(1).word(0).word(3).word(3).word(0).word(0).long(23).word(6).word(1).word(2).done();
    let started = |host: [u8; 6]| {
        let mut f = [net.here.host, host].concat();
        f.extend_from_slice(&crate::ET_XNS);
        f.extend(idp::build(idp::PEX, Addr { net: net.here.net, host: net.here.host, socket: wsinfo::SOCKET }, from(host), &ask));
        assert!(x.receive(&net, &f));
        let f = wire.try_recv().unwrap();
        u32::from_be_bytes(f[14 + 30 + 22..][..4].try_into().unwrap())
    };
    assert_eq!(started(star), started(other) - DAY);
}
