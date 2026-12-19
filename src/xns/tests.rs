//! The services end to end: packets in, packets out.

use super::clearinghouse::{tests::agent, Name, USER_DATA};
use super::courier::{Reader, Writer};
use super::spp::tests::{from_ws, header, ws};
use super::*;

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

#[test]
fn the_expanding_ring_broadcast_finds_this_server() {
    let x = xns();
    // PEX id, client type 2, versions 3-3, call tid 0, program 2 version 2 procedure 0.
    let body = Writer::default().long(0x1234).word(2).word(3).word(3).word(0).word(0).long(2).word(2).word(0).done();
    let p = idp::build(idp::PEX, Addr { net: [0; 4], host: [0xff; 6], socket: CLEARINGHOUSE_SOCKET }, ws(), &body);
    let reply = courier::expedited(Packet::parse(&p).unwrap().data, &Programs(&x.dir)).unwrap();
    let mut r = Reader::new(&reply);
    assert_eq!((r.long().unwrap(), r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (0x1234, 2, 3, 3));
    assert_eq!((r.word().unwrap(), r.word().unwrap(), r.word().unwrap()), (2, 0, 1), "a return with one address");
    assert_eq!(r.rest(), &Addr { net: NET, host: SERVER_MAC, socket: COURIER_SOCKET }.bytes());
}

#[test]
fn a_courier_call_over_spp_checks_a_password_and_retrieves_user_data() {
    let x = xns();
    let now = Duration::ZERO;
    let mut conns: HashMap<(Addr, u16), spp::Connection<Courier>> = HashMap::new();
    let mut send = |pkt: Vec<u8>| -> Vec<Vec<u8>> {
        let p = Packet::parse(&pkt).unwrap();
        let (theirs, _) = spp::ids(&p).unwrap();
        let c = conns.entry((p.src, theirs)).or_insert_with(|| {
            spp::Connection::open(&p, 0x77, Courier { session: Session::default(), dir: x.dir.clone() }, now).unwrap()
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
