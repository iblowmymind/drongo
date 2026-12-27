use super::*;
use crate::catalog::Service;
use crate::chs::workstation::{Workaround, Workstation as Entry};
use crate::chs::Name;
use crate::net::Station;
use crate::server::Server;
use crate::xns::idp::{self, Addr};
use crate::{make_pup, parse_pup, Pup, PupAddr};
use std::sync::Arc;

/// A server with `on` started, and a 3 Mb workstation on its hub.
fn network(name: &str, on: &[Service]) -> (Arc<Server>, Workstation) {
    let d = std::env::temp_dir().join(format!("drongo-ether3-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    for s in Service::ALL {
        p.set_active(s, on.contains(&s)).unwrap();
    }
    let srv = Server::start(p).unwrap();
    let station = srv.attach(name, [0; 6]).unwrap();
    (srv, Workstation { host: 0o105, station })
}

struct Workstation {
    host: u8,
    station: Station,
}

impl Workstation {
    fn send(&mut self, packet: &[u16]) {
        self.station.send(&encapsulate_ether3(self.host, packet));
    }

    /// What `want` makes of the first packet it takes, within two seconds.
    fn hear<T>(&mut self, want: impl Fn(&[u16]) -> Option<T>) -> Option<T> {
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end {
            match self.station.poll().and_then(|f| decapsulate_ether3(&f)) {
                Some(p) => {
                    if let Some(t) = want(&p) {
                        return Some(t);
                    }
                }
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        None
    }

    /// The answer of type `want` to a Pup broadcast to `socket`, and its sender.
    fn pup(&mut self, ptype: u8, want: u8, socket: u32, data: &[u8]) -> Option<(u8, Pup)> {
        let p = Pup { ptype, id: 7, dst: PupAddr { net: 0, host: 0, socket }, src: PupAddr { net: 0, host: self.host, socket: 0o777 }, data: data.to_vec() };
        let mut packet = vec![u16::from(self.host), PUP];
        packet.extend(words(&make_pup(&p)));
        self.send(&packet);
        let host = self.host;
        self.hear(|w| {
            let b: Vec<u8> = w.get(2..)?.iter().flat_map(|x| x.to_be_bytes()).collect();
            let p = (w[1] == PUP && (w[0] >> 8) as u8 == host).then(|| parse_pup(&b))??;
            (p.ptype == want).then_some((w[0] as u8, p))
        })
    }

    fn xns(&mut self, to: u8, packet: &[u8]) -> Option<(u8, Vec<u8>)> {
        let mut p = vec![u16::from_be_bytes([to, self.host]), XNS];
        p.extend(words(packet));
        self.send(&p);
        let host = self.host;
        self.hear(|w| (w[1] == XNS && (w[0] >> 8) as u8 == host).then(|| (w[0] as u8, w[2..].iter().flat_map(|x| x.to_be_bytes()).collect())))
    }
}

const TIME_REQUEST: u8 = 0o206;
const TIME_ANSWER: u8 = 0o207;
const MISC: u32 = 4;

#[test]
fn a_workstation_with_a_servers_host_number_is_answered_from_another() {
    let (_srv, mut w) = network("clash", &[Service::Pup, Service::Time]);
    let (server, _) = w.pup(TIME_REQUEST, TIME_ANSWER, MISC, &[]).expect("the time");
    w.host = server;
    let (now, _) = w.pup(TIME_REQUEST, TIME_ANSWER, MISC, &[]).expect("the time for a workstation with the server's host number");
    assert_ne!(now, server);
}

#[test]
fn servers_take_host_numbers_no_workstation_has() {
    assert_eq!(server_hosts(3, &BTreeSet::new()), [1, 0o376, 0o375]);
    assert_eq!(server_hosts(3, &BTreeSet::from([1, 0o375])), [0o376, 0o374, 0o373]);
}

#[test]
fn a_workstation_is_told_its_name_whatever_its_host_number() {
    let (_srv, mut w) = network("name", &[Service::Pup]);
    for host in [2, 0o74, 0o105, 0o360] {
        w.host = host;
        let (_, p) = w.pup(0o223, 0o224, MISC, &[5, host, 0, 0, 0, 0]).expect("a name");
        assert_eq!(p.data, b"Workstation", "host {host:o}");
    }
}

#[test]
fn services_started_after_a_workstation_joined_answer_it() {
    let (srv, mut w) = network("later", &[]);
    srv.enable_service(Service::Pup).unwrap();
    srv.enable_service(Service::Time).unwrap();
    assert!(w.pup(TIME_REQUEST, TIME_ANSWER, MISC, &[]).is_some());
}

/// A machine that gets no boot file stays dark: the server log and the
/// Manager say why.
#[test]
fn a_boot_request_without_a_file_is_kept_with_the_reason() {
    use crate::boot_service::requests::{Asker, Outcome};
    const BOOT_FILE_REQUEST: u8 = 0o244;
    let (srv, mut w) = network("noboot", &[Service::Clearinghouse]);
    let mut ask = |expected: Outcome, file: Option<&str>| {
        for _ in 0..2 {
            let p = Pup { ptype: BOOT_FILE_REQUEST, id: 0o200, dst: PupAddr { net: 0, host: 0, socket: MISC }, src: PupAddr { net: 0, host: w.host, socket: 0o777 }, data: Vec::new() };
            let mut packet = vec![u16::from(w.host), PUP];
            packet.extend(words(&make_pup(&p)));
            w.send(&packet);
        }
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            let last = srv.boot.stats.requests.newest().into_iter().next();
            if let Some(r) = last.filter(|r| r.outcome == expected && r.count >= 2) {
                assert_eq!((r.from, r.xns, r.number, r.file.as_deref()), (Asker::Pup { net: srv.pup_network(), host: 0o105 }, false, 0o200, file));
                break;
            }
            assert!(Instant::now() < end, "{expected:?} was not recorded: {:?}", srv.boot.stats.requests.newest());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    ask(Outcome::ServiceOff, None);
    srv.enable_service(Service::Pup).unwrap();
    ask(Outcome::ServiceOff, None);
    srv.enable_service(Service::Boot).unwrap();
    ask(Outcome::NoMapping, None);
    srv.boot.merge_entries(crate::boot_service::PROFILE_FILE, &["Key: Alto Boot 200 [Slate]<Boot>NetExec.boot".into()], None).unwrap();
    srv.reload_boot_profile();
    ask(Outcome::FileMissing, Some("[Slate]<Boot>NetExec.boot"));
    srv.fs.create("Slate:Drongo:Xerox").unwrap();
    srv.fs.set_state("Slate:Drongo:Xerox", crate::volumes::State::Online).unwrap();
    srv.fs.add_drawer("Slate:Drongo:Xerox", "Boot", "Alice Ames", 0).unwrap();
    let dir = srv.fs.drawer_dir("Slate:Drongo:Xerox", "Boot");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("NetExec.boot!1"), b"").unwrap();
    srv.reload_boot_profile();
    ask(Outcome::FileEmpty, Some("[Slate]<Boot>NetExec.boot"));
    let lines: Vec<String> = {
        let c = srv.prefix.config.lock();
        let mut q = c.prepare("SELECT message FROM log WHERE source = 'Boot Service' AND message LIKE '%boot file 200%' ORDER BY id").unwrap();
        let rows = q.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let who = format!("{:o}#105#", srv.pup_network());
    assert_eq!(
        lines,
        [
            format!("{who} asked for boot file 200: the Boot and Pup Services are not both started."),
            format!("{who} asked for boot file 200: no mapping."),
            format!("{who} asked for boot file 200: [Slate]<Boot>NetExec.boot is not on the File Service."),
            format!("{who} asked for boot file 200: [Slate]<Boot>NetExec.boot is empty."),
        ],
        "once each, however often it was asked"
    );
}

/// What Pilot 11 does before it can log on: find a Clearinghouse by
/// broadcast, ask for its 8-bit host number, and open a connection to it.
#[test]
fn xns_services_are_found_and_reached_from_the_three_megabit_ethernet() {
    let (_srv, mut w) = network("xns", &[Service::Clearinghouse]);
    let me = [0, 0, 0xaa, 0x19, 0, 0x45];
    let all = Addr { net: [0; 4], host: [0xff; 6], socket: 20 };
    let from = |socket| Addr { net: [0; 4], host: me, socket };
    let (host, found) = w.xns(0, &idp::build(idp::PEX, all, from(3000), &FIND_CLEARINGHOUSE)).expect("a Clearinghouse");
    let found = idp::Packet::parse(&found).unwrap();
    assert_eq!((found.dst.host, found.dst.socket, found.src.socket), (me, 3000, 20));

    let mut ask = vec![u16::from(w.host), XNS_TRANSLATION, TRANSLATION_REQUEST];
    ask.extend(words(&found.src.host));
    ask.push(0);
    ask.extend(words(&me));
    ask.push(u16::from_be_bytes([w.host, 0]));
    w.send(&ask);
    let answer = w.hear(|p| (p[1] == XNS_TRANSLATION).then(|| p.to_vec())).expect("a translation");
    assert_eq!(answer[2], TRANSLATION_REPLY);
    assert_eq!(answer[3..6], ask[3..6]);
    assert_eq!(answer[6], u16::from_be_bytes([host, 0]));

    let courier = Addr { socket: 5, ..found.src };
    let open = [0xc0, 0, 0x5c, 0xb0, 0, 0, 0, 0, 0, 0, 0, 4];
    let (_, opened) = w.xns(host, &idp::build(idp::SPP, courier, from(3001), &open)).expect("a connection");
    let opened = idp::Packet::parse(&opened).unwrap();
    assert_eq!((opened.ptype, opened.dst.host, opened.dst.socket), (idp::SPP, me, 3001));
    assert_eq!(opened.data[4..6], [0x5c, 0xb0]);
}

/// Expedited Courier, version 3: call 0 of the Clearinghouse (program 2)
/// version 3, RetrieveAddresses.
const FIND_CLEARINGHOUSE: [u8; 22] = [0, 9, 0, 9, 0, 2, 0, 3, 0, 3, 0, 0, 0, 0, 0, 0, 0, 2, 0, 3, 0, 0];

#[test]
fn a_workstation_whose_entry_hides_the_clearinghouse_does_not_find_it() {
    let (srv, mut w) = network("hidden", &[Service::Clearinghouse]);
    let dolphin = [0, 0, 0, 0, 0x50, 0x7d];
    let name = Name::parse("Dolphin", &srv.chs.default);
    crate::xns::add_workstation(&srv.chs, &name, "").unwrap();
    let needs = Entry { processor: Some(dolphin), workarounds: vec![Workaround::HideClearinghouse], clock: None };
    srv.chs.set_workstation(&name, srv.here().net, &needs).unwrap();
    let mut finds = |host, socket| {
        let all = Addr { net: [0; 4], host: [0xff; 6], socket };
        w.xns(0, &idp::build(idp::PEX, all, Addr { net: [0; 4], host, socket: 3000 }, &FIND_CLEARINGHOUSE)).is_some()
    };
    assert!(!finds(dolphin, 20) && !finds(dolphin, 21));
    assert!(finds([0, 0, 0, 0, 0x50, 0x7e], 20), "everyone else does");
}

/// The Star of `a_workstations_offset…`: its clock is 28 years back.
const YEARS: u32 = 10_227 * 86_400;

fn offset_back_28_years(srv: &Server, name: &str, processor: [u8; 6]) {
    let name = Name::parse(name, &srv.chs.default);
    crate::xns::add_workstation(&srv.chs, &name, "").unwrap();
    let mut entry = Entry { processor: Some(processor), workarounds: vec![Workaround::ClockOffset], clock: None };
    assert!(entry.set_offset(crate::time::ClockOffset::Y2K, crate::store::now_unix()));
    srv.chs.set_workstation(&name, srv.here().net, &entry).unwrap();
}

fn now_1901() -> u32 {
    (crate::store::now_unix() + crate::SECONDS_1901_TO_1970) as u32
}

#[test]
fn a_workstation_with_a_clock_offset_is_told_the_time_by_it_in_xns_and_pup() {
    let (srv, mut w) = network("offset", &[Service::Pup, Service::Time, Service::Clearinghouse]);
    let (star, other) = ([0, 0, 0xaa, 0, 0x10, 0x20], [0, 0, 0xaa, 0, 0x10, 0x21]);
    offset_back_28_years(&srv, "Star", star);
    let mut xns_time = |host| {
        let all = Addr { net: [0; 4], host: [0xff; 6], socket: 8 };
        let ask = [0, 9, 0, 9, 0, 1, 0, 2, 0, 1];
        let (_, p) = w.xns(0, &idp::build(idp::PEX, all, Addr { net: [0; 4], host, socket: 3000 }, &ask)).expect("the time");
        u32::from_be_bytes(p[40..44].try_into().unwrap())
    };
    assert!(xns_time(other).abs_diff(now_1901()) < 5);
    assert!(xns_time(star).abs_diff(now_1901() - YEARS) < 5);
    // Its XNS packets said which machine has this Pup host number.
    let mut pup_time = |host| {
        w.host = host;
        let (_, p) = w.pup(TIME_REQUEST, TIME_ANSWER, MISC, &[]).expect("the time");
        u32::from_be_bytes(p.data[..4].try_into().unwrap())
    };
    assert!(pup_time(0o105).abs_diff(now_1901() - YEARS) < 5);
    // One that has sent none is known by its processor number's last byte.
    assert!(pup_time(0x20).abs_diff(now_1901() - YEARS) < 5);
    assert!(pup_time(0x33).abs_diff(now_1901()) < 5);
}
