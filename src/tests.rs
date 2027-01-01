//! Tests of the services end to end, as a machine on the Ethernet sees them.

use crate::time_protocol::{INTERNAL_TIME_REQUEST, OLD_PEX as IDP_OLD_PEX, PEX_CLIENT_TIME};
use crate::xns::idp::PEX as IDP_PEX;
use super::boot::*;
use super::*;
use std::time::Duration;

#[test]
fn germ_smash_zeroes_checksum() {
    let data: Vec<u8> = (0..2048u32).map(|k| (k * 31 + 7) as u8).collect();
    let s = smash_checksum(&data);
    assert_eq!(pup_checksum(words(&s), 0), 0);
    assert_eq!(&s[..2046], &data[..2046]);
}

#[test]
fn pup_round_trip() {
    let p = Pup { ptype: 0o220, id: 7, dst: PupAddr { net: 5, host: 1, socket: 4 }, src: PupAddr { net: 5, host: 0o100, socket: 0o1234 }, data: b"Cyan".to_vec() };
    let q = parse_pup(&make_pup(&p)).unwrap();
    assert_eq!((q.ptype, q.id, q.dst, q.src, q.data), (p.ptype, p.id, p.dst, p.src, p.data));
}

#[test]
fn boot_specs() {
    let b = BootFile::parse("xns AA000010 [Cyan]<Cedar6.1>Top>DLion.germ").unwrap();
    assert_eq!((b.xns, b.number), (true, 0xAA00_0010));
    assert_eq!(BootFile::parse(&b.spec()), Some(b));
    let b = BootFile::parse("pup 5060 /tmp/x.pb").unwrap();
    assert_eq!((b.xns, b.number, b.spec().as_str()), (false, 0o5060, "pup 5060 /tmp/x.pb"));
}

/// Name lookup and the time over the 10 Mb Ethernet, as Cedar asks.
/// The SPP variant of the XNS boot protocol, as the XGV-PC germ asks
/// for a boot file: a broadcast sppRequest opens the connection, each
/// acknowledgement pulls the next page (or the last one again), and a
/// close request ends the file.
#[test]
fn xns_boot_over_spp() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppboot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    let data: Vec<u8> = (0..1300u32).map(|i| (i * 7) as u8).collect();
    std::fs::write(&path, &data).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E20 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let me = [0, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(s, 0, me);
    let idp = |dst: [u8; 6], ptype: u8, body: &[u8]| -> Vec<u8> {
        let mut f = dst.to_vec();
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_XNS);
        let mut p = vec![0u8; 30];
        p[0..2].copy_from_slice(&[0xff, 0xff]);
        p[2..4].copy_from_slice(&((30 + body.len()) as u16).to_be_bytes());
        p[5] = ptype;
        p[10..16].copy_from_slice(&dst);
        p[16..18].copy_from_slice(&10u16.to_be_bytes());
        p[22..28].copy_from_slice(&me);
        p[28..30].copy_from_slice(&0x1234u16.to_be_bytes());
        p.extend_from_slice(body);
        f.extend(p);
        f
    };
    let recv = |l: &mut LocalLink| -> Vec<u8> {
        for _ in 0..200 {
            if let Some(r) = l.poll() {
                return r[14..].to_vec();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    };
    let rd = |p: &[u8], i: usize| u16::from_be_bytes([p[i], p[i + 1]]);
    let check = |p: &[u8]| {
        assert_eq!(xns_checksum(&p[2..rd(p, 2) as usize]), rd(p, 0));
        assert_eq!(p[5], 5);
        assert_eq!(&p[10..18], &[0, 0, 0xaa, 1, 2, 3, 0x12, 0x34]);
        assert_eq!(&p[22..30], &[0, 0, 0xaa, 0, 0, 0x86, 0, 10]);
    };
    let req = [0u16, 3, 0, 0xAA00, 0x0E20, 0x4321, 0];
    let req: Vec<u8> = req[1..].iter().flat_map(|w| w.to_be_bytes()).collect();
    l.send(&idp([0xff; 6], 9, &req));
    let open = recv(&mut l);
    check(&open);
    assert_eq!((open[30], open[31], rd(&open, 34), rd(&open, 36)), (SPP_SYSTEM | SPP_SEND_ACK, 0, 0x4321, 0));
    let mine = rd(&open, 32);
    let mut got = Vec::new();
    let ack = |seq: u16| -> Vec<u8> {
        let body: Vec<u8> = [0x8000u16, 0x4321, mine, 0, seq, 4].iter().flat_map(|w| w.to_be_bytes()).collect();
        idp(SERVER_MAC, 5, &body)
    };
    // The requester's acknowledgement of the connection pulls page 0.
    l.send(&ack(0));
    let mut page = recv(&mut l);
    for seq in 0..3u16 {
        check(&page);
        assert_eq!((page[30] & SPP_SEND_ACK, page[31], rd(&page, 36)), (SPP_SEND_ACK, 0, seq));
        let body = page[42..rd(&page, 2) as usize].to_vec();
        if seq == 1 {
            // A lost page: acknowledging the last one again resends it.
            l.send(&ack(seq));
            let again = recv(&mut l);
            assert_eq!((rd(&again, 36), &again[42..rd(&again, 2) as usize]), (seq, &body[..]));
        }
        got.extend(body);
        l.send(&ack(seq + 1));
        page = recv(&mut l);
    }
    // The last page is padded: the germ takes only whole pages.
    assert_eq!(got[..data.len()], data[..]);
    assert_eq!((got.len(), got[data.len()..].iter().all(|&b| b == 0)), (1536, true));
    check(&page);
    assert_eq!((page[31], rd(&page, 36), rd(&page, 2)), (SST_CLOSE_REQUEST, 3, 42));
    // The close followed the last page unasked; asking past the end repeats it.
    let repeat = recv(&mut l);
    assert_eq!((repeat[31], rd(&repeat, 36)), (SST_CLOSE_REQUEST, 3));
    let mut close = ack(4);
    close[14 + 31] = SST_CLOSE_CONFIRM;
    l.send(&close);
    assert_eq!(recv(&mut l)[31], SST_CLOSE_CONFIRM);
    std::fs::remove_dir_all(&dir).ok();
}

/// A server waiting on a connection ends as soon as the machine lets
/// go of its network, not two minutes later.
#[test]
fn servers_stop_with_the_machine() {
    let (tx, _rx) = channel();
    let (net, _) = start_pup_services(Output::Ethernet3(tx), PUP_NET, services::Services::default(), 0, 0, &std::collections::BTreeSet::new());
    let (done_tx, done) = channel();
    let done_tx = Mutex::new(done_tx);
    bsp::listen(&net, 1, 0o777, Arc::new(move |c: &bsp::Conn| {
        let token = c.next_token().map(drop);
        let _ = done_tx.lock().unwrap().send(token.is_err());
        token
    }));
    let rfc = Pup { ptype: bsp::RFC, id: 7, dst: PupAddr { net: 0, host: 1, socket: 0o777 }, src: PupAddr { net: 0, host: 0o100, socket: 0o4000 }, data: Vec::new() };
    let handler = net.st.lock().unwrap().handlers.get(&(1, 0o777)).cloned().unwrap();
    handler(&rfc);
    assert!(done.recv_timeout(Duration::from_millis(300)).is_err(), "the server waits for the user");
    net.hang_up();
    assert_eq!(done.recv_timeout(Duration::from_secs(2)), Ok(true));
}

/// A boot a requester abandons (a reset part-way) holds a copy of the boot
/// file in the table, which must not stay for good.
#[test]
fn an_abandoned_spp_boot_is_forgotten_when_the_requester_starts_another() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppleak-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    std::fs::write(&path, [7u8; 2000]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E20 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, _rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let request = |connection: u16| {
        let mut f = vec![0xff; 6];
        f.extend_from_slice(&[0, 0, 0xaa, 1, 2, 3]);
        f.extend_from_slice(&ET_XNS);
        let mut idp = vec![0u8; 30];
        idp[2..4].copy_from_slice(&42u16.to_be_bytes());
        idp[5] = 9;
        f.extend(idp);
        f.extend([3u16, 0, 0xAA00, 0x0E20, connection, 0].iter().flat_map(|w| w.to_be_bytes()));
        f
    };
    for connection in [0x4321, 0x4322, 0x4323] {
        boot.xns(&net, &request(connection));
    }
    let spp = boot.spp.lock().unwrap();
    assert_eq!(spp.keys().map(|k| k.1).collect::<Vec<_>>(), [0x4323]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn names_and_time() {
    let s = services::Services { grapevine: true, client_name: "Workstation".into(), ..Default::default() };
    let me = [0, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(s, 0, me);
    let p = Pup { ptype: 0o220, id: 9, dst: PupAddr { net: 0, host: 0, socket: 4 }, src: PupAddr { net: 0, host: 0o100, socket: 0o777 }, data: b"GrapevineRServer".to_vec() };
    let mut f = vec![0xff; 6];
    f.extend_from_slice(&me);
    f.extend_from_slice(&ET_PUP);
    f.extend(make_pup(&p));
    l.send(&f);
    let mut got = None;
    for _ in 0..100 {
        if let Some(r) = l.poll() {
            got = Some(r);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let r = got.expect("an answer");
    assert_eq!(&r[0..6], &me);
    let q = parse_pup(&r[14..]).unwrap();
    assert_eq!(q.ptype, 0o221);
    assert_eq!(q.data, [PUP_NET, 1, 0, 0, 0, 0o50]);
}

#[test]
fn pup_time_uses_the_time_servers_own_offset() {
    let s = services::Services { pup_time: true, ..Default::default() };
    let me = [0, 0, 0xaa, 1, 2, 3];
    let told = Arc::new(Mutex::new(Vec::new()));
    let t = told.clone();
    let s = services::Services { logger: Some(Arc::new(move |_: &str, l| t.lock().unwrap().push(l))), ..s };
    let mut link = LocalLink::start_with_time_clock(s, -40 * 365 * 86_400, 3600, me);
    let p = Pup { ptype: 0o206, id: 10, dst: PupAddr { net: 0, host: 0, socket: 4 }, src: PupAddr { net: 0, host: 0o100, socket: 0o777 }, data: Vec::new() };
    let mut f = vec![0xff; 6];
    f.extend_from_slice(&me);
    f.extend_from_slice(&ET_PUP);
    f.extend(make_pup(&p));
    link.send(&f);
    let mut got = None;
    for _ in 0..100 {
        if let Some(r) = link.poll() {
            got = Some(r);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let reply = parse_pup(&got.expect("a time answer")[14..]).unwrap();
    assert_eq!(reply.ptype, 0o207);
    let served = u32::from_be_bytes(reply.data[0..4].try_into().unwrap()) as i64;
    let expected = store::now_unix() + 3600 + SECONDS_1901_TO_1970;
    assert!((served - expected).abs() < 5, "served {served}, expected about {expected}");
    assert!(told.lock().unwrap().is_empty(), "an answer is no event of the log: {told:?}");
}

/// Multi-host Pup FTP over the 3 Mb/s Ethernet bridge: two servers sharing
/// the same volume name (`eris` and `phylum` both publishing `<Lisp>`) get
/// distinct Pup hosts and serve their own files.
#[test]
fn multihost_ftp_over_three_megabit_ethernet() {
    let base = std::env::temp_dir().join(format!("dunnock-pup3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let eris_dir = base.join("eris-lisp");
    let phylum_dir = base.join("phylum-lisp");
    std::fs::create_dir_all(&eris_dir).unwrap();
    std::fs::create_dir_all(&phylum_dir).unwrap();
    std::fs::write(eris_dir.join("Harmony.txt"), b"from-eris").unwrap();
    std::fs::write(phylum_dir.join("Lyric.txt"), b"from-phylum").unwrap();

    let s = services::Services {
        file_server: true,
        shares: vec![
            store::Share { server: "eris".into(), volume: "Lisp".into(), dir: eris_dir },
            store::Share { server: "phylum".into(), volume: "Lisp".into(), dir: phylum_dir },
        ],
        ..Default::default()
    };
    let mut pup3 = Pup3::new(1, s, 0);
    let send_3mb = |pup3: &mut Pup3, dst_host: u8, socket: u32, ptype: u8, id: u32, data: Vec<u8>| {
        let p = Pup {
            ptype, id, data,
            dst: PupAddr { net: 1, host: dst_host, socket },
            src: PupAddr { net: 1, host: 0o100, socket: 0o777 },
        };
        let mut frame = vec![u16::from_be_bytes([dst_host, 0o100]), u16::from_be_bytes(ET_PUP)];
        frame.extend(words(&make_pup(&p)));
        assert!(pup3.receive(&frame, 10_000_000));
    };
    let recv_pup = |pup3: &Pup3| {
        let frame = pup3.replies.recv_timeout(Duration::from_secs(2)).unwrap();
        let bytes: Vec<u8> = frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
        parse_pup(&bytes).unwrap()
    };

    // Gateway reply fills in dst.net (for Alto BCPL Pup) and src.net (for Cedar),
    // and is held for the 2 ms 3 Mb/s turnaround before poll() delivers it.
    let gw_req = Pup {
        ptype: 0o200, id: 0, data: Vec::new(),
        dst: PupAddr { net: 0, host: 0, socket: 2 },
        src: PupAddr { net: 0, host: 0o100, socket: 2 },
    };
    let mut gw_req_frame = vec![u16::from_be_bytes([0, 0o100]), u16::from_be_bytes(ET_PUP)];
    gw_req_frame.extend(words(&make_pup(&gw_req)));
    assert!(pup3.receive(&gw_req_frame, 10_000_000));
    assert!(pup3.poll(10_000_000).is_none());
    let gw_frame = pup3.poll(12_000_000).expect("gateway reply after 2 ms");
    let gw_bytes: Vec<u8> = gw_frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
    let gw = parse_pup(&gw_bytes).unwrap();
    assert_eq!(gw.ptype, 0o201);
    assert_eq!(gw.src.net, 1);
    assert_eq!(gw.dst.net, 1);

    // Name lookup resolves eris and phylum to distinct hosts.
    send_3mb(&mut pup3, 0, 4, 0o220, 1, b"eris".to_vec());
    let eris_addr = recv_pup(&pup3);
    assert_eq!(eris_addr.ptype, 0o221);
    let eris_host = eris_addr.data[1];

    send_3mb(&mut pup3, 0, 4, 0o220, 2, b"phylum".to_vec());
    let phylum_addr = recv_pup(&pup3);
    assert_eq!(phylum_addr.ptype, 0o221);
    let phylum_host = phylum_addr.data[1];
    assert_ne!(eris_host, phylum_host);

    // Retrieve Lyric.txt from phylum over BSP using (Directory Lisp)(Server-Filename Lyric.txt).
    // Like Alto FTP.run, send M_VERSION without an initial ACK first.
    send_3mb(&mut pup3, phylum_host, 3, bsp::RFC, 100, vec![1, 0o100, 0, 0, 0o3, 0o77]);
    let rfc = recv_pup(&pup3);
    assert_eq!(rfc.ptype, bsp::RFC);
    assert_eq!(rfc.src.host, phylum_host);
    let conn_sock = u32::from_be_bytes(rfc.data[2..6].try_into().unwrap());
    // Send M_VERSION (0o10) + version 1 + M_EOC (6) without sending ACK first.
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::MARK, 100, vec![0o10]);
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::DATA, 101, b"\x01Alto FTP".to_vec());
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::AMARK, 110, vec![6]);
    // Server must reply with M_VERSION herald (AMARK 0o10) even before client ACKs.
    let mut saw_version = false;
    for _ in 0..10 {
        let p = recv_pup(&pup3);
        if matches!(p.ptype, bsp::MARK | bsp::AMARK) && p.data == [0o10] {
            saw_version = true;
            let next = p.id.wrapping_add(p.data.len() as u32);
            send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, next, vec![2, 0, 0, 4, 4, 0]);
            break;
        }
    }
    assert!(saw_version);
    // Drain herald text + EOC, ACKing as requested.
    for _ in 0..10 {
        let p = recv_pup(&pup3);
        if matches!(p.ptype, bsp::ADATA | bsp::AMARK) {
            let next = p.id.wrapping_add(p.data.len() as u32);
            send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, next, vec![2, 0, 0, 4, 4, 0]);
        }
        if matches!(p.ptype, bsp::MARK | bsp::AMARK) && p.data == [6] {
            break;
        }
    }
    // Send M_RETRIEVE mark (1) + plist + M_EOC mark (6).
    let plist = b"((Directory Lisp)(Server-Filename Lyric.txt))";
    let base_id = 111u32;
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::MARK, base_id, vec![1]);
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::DATA, base_id + 1, plist.to_vec());
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::AMARK, base_id + 1 + plist.len() as u32, vec![6]);

    // Wait for Here-Is-Property-List (0o13) + EOC (6), then send M_YES (3).
    let mut saw_plist = false;
    for _ in 0..20 {
        let p = recv_pup(&pup3);
        if matches!(p.ptype, bsp::DATA | bsp::ADATA | bsp::MARK | bsp::AMARK) {
            let ack_pos = p.id.wrapping_add(p.data.len() as u32);
            if p.ptype == bsp::MARK || p.ptype == bsp::AMARK {
                if p.data == [0o13] {
                    saw_plist = true;
                }
                if p.data == [6] && saw_plist {
                    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, ack_pos, vec![2, 0, 0, 4, 4, 0]);
                    break;
                }
            }
            if matches!(p.ptype, bsp::ADATA | bsp::AMARK) {
                send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, ack_pos, vec![2, 0, 0, 4, 4, 0]);
            }
        }
    }
    assert!(saw_plist);

    let pos = base_id + 2 + plist.len() as u32;
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::MARK, pos, vec![3]);
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::DATA, pos + 1, vec![0]);
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::AMARK, pos + 2, vec![6]);

    let mut body = Vec::new();
    let mut in_file = false;
    for _ in 0..20 {
        let p = recv_pup(&pup3);
        if matches!(p.ptype, bsp::MARK | bsp::AMARK) {
            if p.data == [5] {
                in_file = true;
            } else if p.data == [3] && in_file {
                break;
            }
        } else if matches!(p.ptype, bsp::DATA | bsp::ADATA) && in_file {
            body.extend_from_slice(&p.data);
        }
        if matches!(p.ptype, bsp::ADATA | bsp::AMARK) {
            let next = p.id.wrapping_add(p.data.len() as u32);
            send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, next, vec![2, 0, 0, 4, 4, 0]);
        }
    }
    assert_eq!(body, b"from-phylum");

    // Store (0o11) two files on the same connection: one ended with Yes (3),
    // one with No (4), which leaves nothing behind.
    let mut pos = pos + 3;
    let mut say = |pup3: &mut Pup3, ptype: u8, data: Vec<u8>| {
        let n = data.len() as u32;
        send_3mb(pup3, phylum_host, conn_sock, ptype, pos, data);
        pos += n;
    };
    for (name, end) in [("Whole.bin", 3u8), ("Half.bin", 4)] {
        say(&mut pup3, bsp::MARK, vec![0o11]);
        say(&mut pup3, bsp::DATA, format!("((Directory Lisp)(Server-Filename {name})(Type Binary))").into_bytes());
        say(&mut pup3, bsp::MARK, vec![6]);
        say(&mut pup3, bsp::MARK, vec![5]);
        for piece in 0..4u8 {
            say(&mut pup3, bsp::DATA, vec![piece; 500]);
        }
        say(&mut pup3, bsp::MARK, vec![end]);
        say(&mut pup3, bsp::DATA, vec![0]);
        say(&mut pup3, bsp::AMARK, vec![6]);
        let mut answers = 0;
        while answers < 2 {
            let p = recv_pup(&pup3);
            if matches!(p.ptype, bsp::ADATA | bsp::AMARK) {
                let next = p.id.wrapping_add(p.data.len() as u32);
                send_3mb(&mut pup3, phylum_host, conn_sock, bsp::ACK, next, vec![2, 0, 0, 4, 4, 0]);
            }
            // The property list's end, then the answer to the file.
            if matches!(p.ptype, bsp::MARK | bsp::AMARK) && (p.data == [0o13] || p.data == [end]) {
                answers += 1;
            }
        }
    }
    let kept: Vec<_> = std::fs::read_dir(base.join("phylum-lisp")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n != "Lyric.txt").collect();
    assert!(kept.iter().any(|n| n.starts_with("Whole.bin")), "{kept:?}");
    assert!(!kept.iter().any(|n| n.contains("Half") || n.contains("spool")), "{kept:?}");
    let whole = kept.iter().find(|n| n.starts_with("Whole.bin")).unwrap();
    assert_eq!(std::fs::read(base.join("phylum-lisp").join(whole)).unwrap(), (0..4u8).flat_map(|b| [b; 500]).collect::<Vec<_>>());
    send_3mb(&mut pup3, phylum_host, conn_sock, bsp::END, 100, Vec::new());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_xns_echo_request_comes_back_as_a_reply_with_its_data() {
    let mut echo = vec![0u8; 36];
    echo[2..4].copy_from_slice(&36u16.to_be_bytes());
    echo[5] = IDP_ECHO;
    echo[16..18].copy_from_slice(&XNS_ECHO_SOCKET.to_be_bytes());
    echo[22..28].copy_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    echo[28..30].copy_from_slice(&0x4000u16.to_be_bytes());
    echo[30..32].copy_from_slice(&ECHO_REQUEST.to_be_bytes());
    echo[32..36].copy_from_slice(b"ping");
    let reply = xns_echo_or_time(&echo, xns::idp::Here::default(), false, 0, None).expect("an echo reply");
    assert_eq!(reply[5], IDP_ECHO);
    assert_eq!(u16::from_be_bytes([reply[30], reply[31]]), ECHO_REPLY);
    assert_eq!(&reply[32..36], b"ping");
    assert_eq!(&reply[10..16], &[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33], "back to the sender");
    // A reply is not answered with another: anything but an echo request
    // on the echo socket goes back as an Error Protocol protocol
    // violation (6) from the echo socket (Services 11.2 Pilot
    // EchoServerImpl.1), as does another packet type there.
    echo[30..32].copy_from_slice(&ECHO_REPLY.to_be_bytes());
    let e = xns_echo_or_time(&echo, xns::idp::Here::default(), false, 0, None).expect("an error packet");
    let p = xns::idp::Packet::parse(&e).unwrap();
    assert_eq!((p.ptype, p.src.socket, &p.data[..4]), (xns::error::ERROR, XNS_ECHO_SOCKET, &[0u8, 6, 0, 0][..]));
    assert_eq!(&p.data[4..], &echo[..]);
    echo[5] = xns::idp::PEX;
    assert_eq!(xns_echo_or_time(&echo, xns::idp::Here::default(), false, 0, None).map(|e| e[5]), Some(xns::error::ERROR));
    // None to a broadcast.
    echo[10..16].copy_from_slice(&[0xff; 6]);
    assert!(xns_echo_or_time(&echo, xns::idp::Here::default(), false, 0, None).is_none());
}

#[test]
fn a_packet_to_this_host_on_a_socket_nobody_serves_gets_a_no_socket_error() {
    // Services 11.2 Pilot RouterImpl.15: no socket takes it, so
    // RouterImpl.2 sends error 2 from the error socket (3).
    let here = xns::idp::Here::default();
    let ws = xns::idp::Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, 9], socket: 0x4001 };
    let to = |socket: u16, host: [u8; 6]| xns::idp::build(xns::idp::PEX, xns::idp::Addr { net: here.net, host, socket }, ws, &[0; 6]);
    let none = |_: u16| false;
    let e = no_socket(&to(77, here.host), here, &none).expect("an error");
    let p = xns::idp::Packet::parse(&e).unwrap();
    assert_eq!((p.ptype, p.dst, p.src.socket, &p.data[..4]), (3, ws, 3, &[0u8, 2, 0, 0][..]));
    assert!(no_socket(&to(77, [0xff; 6]), here, &none).is_none(), "not for a broadcast");
    assert!(no_socket(&to(77, [2, 0, 0, 0, 0, 5]), here, &none).is_none(), "not for another host");
    assert!(no_socket(&to(5, here.host), here, &|s| unclaimed_served(s, true, false)).is_none(), "Courier is served");
    assert!(no_socket(&to(5, here.host), here, &|s| unclaimed_served(s, false, false)).is_some(), "not without the XNS services");
    assert!(no_socket(&to(8, here.host), here, &|s| unclaimed_served(s, true, false)).is_some(), "time only when served");
}

#[test]
fn xns_time_v1_v2_responses() {
    // XNS Time v2 request on socket 8 (PEX client type 1, version 2, type 1)
    let mut t2 = vec![0u8; 40];
    t2[2..4].copy_from_slice(&40u16.to_be_bytes());
    t2[5] = IDP_PEX;
    t2[16..18].copy_from_slice(&XNS_TIME_SOCKET.to_be_bytes());
    t2[22..28].copy_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    t2[28..30].copy_from_slice(&0x4001u16.to_be_bytes());
    t2[30..34].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    t2[34..36].copy_from_slice(&PEX_CLIENT_TIME.to_be_bytes());
    t2[36..38].copy_from_slice(&2u16.to_be_bytes());
    t2[38..40].copy_from_slice(&1u16.to_be_bytes());
    assert!(xns_echo_or_time(&t2, xns::idp::Here::default(), false, 0, None).is_none());
    let reply = xns_echo_or_time(&t2, xns::idp::Here::default(), true, 0, None).expect("XNS Time v2 should reply");
    assert_eq!(reply.len(), 30 + 6 + 24);
    assert_eq!(u16::from_be_bytes([reply[34], reply[35]]), PEX_CLIENT_TIME);
    assert_eq!(u16::from_be_bytes([reply[36], reply[37]]), 2);
    assert_eq!(u16::from_be_bytes([reply[38], reply[39]]), 2);
    assert_eq!(u16::from_be_bytes([reply[0], reply[1]]), xns_checksum(&reply[2..]));
    // The profile's zone: east 1:30, daylight time from day 90 to 300.
    let zone = time::Zone { east_minutes: 90, dst_start: 90, dst_end: 300 };
    let reply = xns_echo_or_time(&t2, xns::idp::Here::default(), true, 0, Some(zone)).unwrap();
    let w = |i: usize| u16::from_be_bytes([reply[i], reply[i + 1]]);
    assert_eq!([w(44), w(46), w(48), w(50), w(52)], [1, 1, 30, 90, 300]);
    assert_eq!(time::Zone::parse("-8:00"), Some(-480));
    assert_eq!(time::Zone::parse("+5:45"), Some(345));
    assert_eq!(time::Zone::parse("east"), None);

    // Legacy Pilot 10 Time v1 request (IDP_OLD_PEX)
    let mut t1 = vec![0u8; 36];
    t1[2..4].copy_from_slice(&36u16.to_be_bytes());
    t1[5] = IDP_OLD_PEX;
    t1[16..18].copy_from_slice(&XNS_TIME_SOCKET.to_be_bytes());
    t1[34..36].copy_from_slice(&PEX_CLIENT_TIME.to_be_bytes());
    let reply = xns_echo_or_time(&t1, xns::idp::Here::default(), true, 0, None).expect("XNS Time v1 should reply");
    assert_eq!(reply.len(), 30 + 6 + 16);
    assert_eq!(u16::from_be_bytes([reply[34], reply[35]]), 2);
}

/// The old form of the time answer has the zone and the daylight time
/// days too, and a packet of today's type that asks nothing beyond its
/// client type wants that form.
#[test]
fn the_old_time_answer_gives_the_zone_and_goes_to_whoever_asks_without_a_version() {
    let zone = time::Zone { east_minutes: 90, dst_start: 90, dst_end: 300 };
    for ptype in [IDP_OLD_PEX, IDP_PEX] {
        let mut p = vec![0u8; 36];
        p[2..4].copy_from_slice(&36u16.to_be_bytes());
        p[5] = ptype;
        p[16..18].copy_from_slice(&XNS_TIME_SOCKET.to_be_bytes());
        p[34..36].copy_from_slice(&PEX_CLIENT_TIME.to_be_bytes());
        let reply = xns_echo_or_time(&p, xns::idp::Here::default(), true, 0, Some(zone)).expect("an answer in the old form");
        let w = |i: usize| u16::from_be_bytes([reply[i], reply[i + 1]]);
        assert_eq!((reply.len(), reply[5], w(34)), (30 + 6 + 16, ptype, 2));
        assert_eq!([w(40), w(42), w(44)], [0x8000 | 1 << 8 | 30, 90, 300]);
    }
}

/// A Services time server whose clock reads before 1968 is wedged: it
/// still answers a workstation that asks it by address, but no longer
/// answers broadcasts, so workstations take their time from a server
/// whose clock is right.
#[test]
fn a_time_server_with_a_clock_before_1968_answers_only_requests_sent_to_it() {
    let mut t2 = vec![0u8; 40];
    t2[2..4].copy_from_slice(&40u16.to_be_bytes());
    t2[5] = IDP_PEX;
    t2[16..18].copy_from_slice(&XNS_TIME_SOCKET.to_be_bytes());
    t2[22..28].copy_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    t2[34..36].copy_from_slice(&PEX_CLIENT_TIME.to_be_bytes());
    t2[36..38].copy_from_slice(&2u16.to_be_bytes());
    t2[38..40].copy_from_slice(&1u16.to_be_bytes());
    let before_1968 = i64::from(WEDGED_BEFORE) - SECONDS_1901_TO_1970 - store::now_unix() - 1;
    let ask = |p: &[u8], offset| xns_echo_or_time(p, xns::idp::Here::default(), true, offset, None);
    assert!(ask(&t2, before_1968).is_some());
    let mut broadcast = t2.clone();
    broadcast[10..16].copy_from_slice(&[0xff; 6]);
    assert!(ask(&broadcast, 0).is_some());
    assert!(ask(&broadcast, before_1968).is_none());
}

/// SDS 14 `TimeServerImpl.HandleInternalTimeRequest`: another time server
/// that surveys the network gets the time with its error and version, so
/// that it can set its clock by this one.
#[test]
fn another_time_server_can_set_its_clock_by_this_one() {
    let mut p = vec![0u8; 40];
    p[2..4].copy_from_slice(&40u16.to_be_bytes());
    p[5] = IDP_PEX;
    p[16..18].copy_from_slice(&XNS_TIME_SOCKET.to_be_bytes());
    p[18..24].copy_from_slice(&[0xff; 6]);
    p[22..28].copy_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    p[34..36].copy_from_slice(&PEX_CLIENT_TIME.to_be_bytes());
    p[36..38].copy_from_slice(&2u16.to_be_bytes());
    p[38..40].copy_from_slice(&INTERNAL_TIME_REQUEST.to_be_bytes());
    let reply = xns_echo_or_time(&p, xns::idp::Here::default(), true, 0, None).expect("a time server answers another");
    let long = |i: usize| i64::from(u32::from_be_bytes([reply[i], reply[i + 1], reply[i + 2], reply[i + 3]]));
    assert_eq!((reply.len(), long(36)), (30 + 6 + 16, 0x0002_000c), "version 2, type 12");
    assert!((long(40) - SECONDS_1901_TO_1970 - store::now_unix()).abs() <= 1);
    assert_eq!((long(44), long(48)), (10, 1), "10 ms off at most, and set once");
    p[39] = 5;
    assert!(xns_echo_or_time(&p, xns::idp::Here::default(), true, 0, None).is_none(), "nobody resets it without credentials");
}

/// Whatever a guest puts on the wire, the servers stay up: a frame that
/// made a server panic would end the thread every later frame goes to,
/// and the machine would be off the network until it was reset.
#[test]
fn no_frame_from_the_guest_stops_the_servers() {
    let dir = std::env::temp_dir().join(format!("dunnock-netfuzz-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Notes.txt"), b"hi").unwrap();
    let share = store::Share { server: "Ivy".into(), volume: "User".into(), dir: dir.clone() };
    let s = services::Services { grapevine: true, file_server: true, xns_boot: true, pup_boot: true, pup_time: true, xns_time: true, shares: vec![share], client_name: "Workstation".into(), ..Default::default() };
    let me = [0, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(s, 0, me);
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 32) as u32
    };
    let frame = |ether_type: [u8; 2], body: &[u8]| [&[0xff; 6][..], &me, &ether_type, body].concat();
    for round in 0..20000 {
        let len = random() as usize % 120;
        let mut body: Vec<u8> = (0..len).map(|_| random() as u8).collect();
        match round % 4 {
            // A well-formed Pup for a socket something listens on, saying anything.
            0 => {
                let socket = [2, 3, 4, 0o43, 0o50, 0o52, 0o61, 0o40000 + random() % 8][random() as usize % 8];
                let ptype = [bsp::RFC, bsp::DATA, bsp::ACK, bsp::MARK, bsp::END, 0o200, 0o220, 0o244, 0o260, random() as u8][random() as usize % 10];
                let p = Pup { ptype, id: random(), dst: PupAddr { net: 0, host: (random() % 3) as u8, socket }, src: PupAddr { net: 0, host: 0o100, socket: random() % 4 }, data: body };
                l.send(&frame(ET_PUP, &make_pup(&p)));
            }
            // An XNS packet with a plausible header: boot, time, routing, SPP.
            1 => {
                body.resize(body.len().max(30), 0);
                body[5] = [1, 4, 5, 9][random() as usize % 4];
                let claimed = if random() % 2 == 0 { body.len() } else { random() as usize % 700 };
                body[2..4].copy_from_slice(&(claimed as u16).to_be_bytes());
                l.send(&frame(ET_XNS, &body));
            }
            2 => l.send(&frame(ET_PUP_TRANS, &body)),
            _ => l.send(&frame([ET_PUP, ET_XNS][random() as usize % 2], &body)),
        }
        while l.poll().is_some() {}
    }
    // Still answering: the name lookup of `names_and_time`.
    let p = Pup { ptype: 0o220, id: 9, dst: PupAddr { net: 0, host: 0, socket: 4 }, src: PupAddr { net: 0, host: 0o100, socket: 0o777 }, data: b"GrapevineRServer".to_vec() };
    l.send(&frame(ET_PUP, &make_pup(&p)));
    let answered = (0..500).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        std::iter::from_fn(|| l.poll()).any(|r| parse_pup(&r[14..]).is_some_and(|q| q.ptype == 0o221 && q.id == 9))
    });
    assert!(answered, "the servers stopped answering");
    let _ = std::fs::remove_dir_all(dir);
}

/// A requester acknowledges a boot page only while it still wants one: the
/// 6085 microcode loader and the Pilot germ take the last page and then
/// wait for the close.  A server that waits to be asked for the page past
/// the end stalls them there.
#[test]
fn an_spp_boot_closes_right_after_its_last_page_without_being_asked() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppclose-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    std::fs::write(&path, [7u8; 1024]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E20 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let me = [0, 0, 0xaa, 1, 2, 3];
    let theirs = 0x4321u16;
    let frame = |idp: Vec<u8>| {
        let mut f = vec![0xff; 6];
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_XNS);
        f.extend(idp);
        f
    };
    let mut request = vec![0u8; 30];
    request[2..4].copy_from_slice(&42u16.to_be_bytes());
    request[5] = 9;
    request.extend([3u16, 0, 0xAA00, 0x0E20, theirs, 0].iter().flat_map(|w| w.to_be_bytes()));
    boot.xns(&net, &frame(request));
    // (cc, sst, seq, data bytes) of each SPP packet sent.
    let sent = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| -> Vec<(u8, u8, u16, usize, u16)> {
        rx.try_iter()
            .map(|f| {
                let idp = &f[14..];
                let rd = |i: usize| u16::from_be_bytes([idp[i], idp[i + 1]]);
                (idp[30], idp[31], rd(36), rd(2) as usize - 42, rd(32))
            })
            .collect()
    };
    let opened = sent(&rx);
    assert_eq!(opened.iter().map(|p| (p.0, p.1, p.2, p.3)).collect::<Vec<_>>(), [(0xC0, 0, 0, 0)]);
    let mine = opened[0].4;
    let ack = |n: u16| {
        let mut ack = vec![0u8; 42];
        ack[2..4].copy_from_slice(&42u16.to_be_bytes());
        ack[5] = 5;
        ack[30] = 0x80;
        ack[32..34].copy_from_slice(&theirs.to_be_bytes());
        ack[34..36].copy_from_slice(&mine.to_be_bytes());
        ack[38..40].copy_from_slice(&n.to_be_bytes());
        ack[40..42].copy_from_slice(&5u16.to_be_bytes());
        frame(ack)
    };
    boot.xns(&net, &ack(0));
    assert_eq!(sent(&rx).iter().map(|p| (p.0, p.1, p.2, p.3)).collect::<Vec<_>>(), [(0x40, 0, 0, 512)]);
    // The requester acknowledges page 0, asking for page 1, the last.
    boot.xns(&net, &ack(1));
    let tail = sent(&rx);
    assert_eq!(tail.iter().map(|p| (p.0, p.1, p.2, p.3)).collect::<Vec<_>>(), [(0x40, 0, 1, 512), (0, 254, 2, 0)]);
    std::fs::remove_dir_all(&dir).ok();
}

/// Xerox's germ (BootChannelSPP) takes one packet at a time, acknowledges what
/// asks for it, passes over a packet beyond the one it wants, and never asks
/// again by itself. This one boots five pages, the first try of page `lose`
/// lost and page 1 acknowledged twice if `repeat`: how often each page came,
/// and whether the boot was closed.
fn germ_boot(lose: Option<u16>, repeat: bool) -> (Vec<u32>, bool) {
    let dir = std::env::temp_dir().join(format!("dunnock-sppgerm-{lose:?}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    std::fs::write(&path, [7u8; 5 * 512]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E20 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let theirs = 0x4321u16;
    let frame = |idp: Vec<u8>| [&[0xff; 6][..], &[0, 0, 0xaa, 1, 2, 3], &ET_XNS, &idp].concat();
    let mut request = vec![0u8; 30];
    request[2..4].copy_from_slice(&42u16.to_be_bytes());
    request[5] = 9;
    request.extend([3u16, 0, 0xAA00, 0x0E20, theirs, 0].iter().flat_map(|w| w.to_be_bytes()));
    boot.xns(&net, &frame(request));
    let (mut wanted, mut lose, mut repeat) = (0u16, lose, repeat);
    let mut pages = vec![0; 5];
    let closed = loop {
        let Ok(f) = rx.recv_timeout(Duration::from_secs(3)) else { break false };
        let idp = &f[14..];
        let rd = |i: usize| u16::from_be_bytes([idp[i], idp[i + 1]]);
        let (cc, sst, mine, seq) = (idp[30], idp[31], rd(32), rd(36));
        let answer = |cc: u8, sst: u8, wanted: u16| {
            let mut p = vec![0u8; 42];
            p[2..4].copy_from_slice(&42u16.to_be_bytes());
            p[5] = 5;
            (p[30], p[31]) = (cc, sst);
            for (at, w) in [(32, theirs), (34, mine), (38, wanted), (40, wanted)] {
                p[at..at + 2].copy_from_slice(&w.to_be_bytes());
            }
            boot.xns(&net, &frame(p));
        };
        if cc & 0x80 == 0 {
            if sst == 0 {
                pages[usize::from(seq)] += 1;
            }
            if lose == Some(seq) {
                lose = None;
                continue;
            }
            if seq > wanted {
                continue;
            }
            if seq == wanted {
                wanted += 1;
                if sst == 254 {
                    answer(0, 255, wanted);
                    break true;
                }
            }
        }
        if cc & 0x40 != 0 {
            answer(0x80, 0, wanted);
            if seq == 1 && std::mem::take(&mut repeat) {
                answer(0x80, 0, wanted);
            }
        }
    };
    net.hang_up();
    std::fs::remove_dir_all(&dir).ok();
    (pages, closed)
}

#[test]
fn an_spp_boot_whose_last_page_is_lost_sends_it_again() {
    assert_eq!(germ_boot(Some(4), false), (vec![1, 1, 1, 1, 2], true));
}

#[test]
fn an_spp_boot_does_not_double_the_pages_after_a_repeated_acknowledgement() {
    assert_eq!(germ_boot(None, true), (vec![1, 1, 1, 1, 1], true));
}

/// The 8010 germ is still turning its receive buffer round when the
/// connection's system packet arrives, so a page sent right behind it is
/// lost and the germ asks again for ever (seen with
/// SimpleNetExecDlion.boot).  The server sends the system packet alone,
/// asking for an acknowledgement, and that acknowledgement pulls page 0.
#[test]
fn an_spp_boot_sends_no_page_until_the_requester_acknowledges_the_connection() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppopen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    std::fs::write(&path, [7u8; 4096]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E20 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let mut f = vec![0xff; 6];
    f.extend_from_slice(&[0, 0, 0xaa, 1, 2, 3]);
    f.extend_from_slice(&ET_XNS);
    let mut request = vec![0u8; 30];
    request[2..4].copy_from_slice(&42u16.to_be_bytes());
    request[5] = 9;
    f.extend(request);
    f.extend([3u16, 0, 0xAA00, 0x0E20, 0x4321, 0].iter().flat_map(|w| w.to_be_bytes()));
    boot.xns(&net, &f);
    std::thread::sleep(Duration::from_millis(50));
    let sent: Vec<(u8, usize)> = rx.try_iter().map(|f| (f[14 + 30], usize::from(u16::from_be_bytes([f[16], f[17]])))).collect();
    assert_eq!(sent, [(SPP_SYSTEM | SPP_SEND_ACK, 42)]);
    std::fs::remove_dir_all(&dir).ok();
}

/// The 6085's boot microcode (EtherInitialDove fetching MesaDaybreak.db)
/// never acknowledges the connection's system packet: it waits for page
/// 0, at maintenance panel 0201.  When nothing has
/// pulled page 0 a moment after the system packet, the server sends it,
/// asking for an acknowledgement.
#[test]
fn an_spp_boot_sends_page_0_unasked_when_the_system_packet_goes_unacknowledged() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppunasked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.db");
    std::fs::write(&path, [7u8; 4096]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E21 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let mut f = vec![0xff; 6];
    f.extend_from_slice(&[0, 0, 0xaa, 1, 2, 4]);
    f.extend_from_slice(&ET_XNS);
    let mut request = vec![0u8; 30];
    request[2..4].copy_from_slice(&42u16.to_be_bytes());
    request[5] = 9;
    f.extend(request);
    f.extend([3u16, 0, 0xAA00, 0x0E21, 0x4321, 0].iter().flat_map(|w| w.to_be_bytes()));
    boot.xns(&net, &f);
    std::thread::sleep(Duration::from_millis(400));
    // (connection control, sequence number, data length) of each packet.
    let sent: Vec<(u8, u16, usize)> = rx
        .try_iter()
        .map(|f| (f[14 + 30], u16::from_be_bytes([f[14 + 36], f[14 + 37]]), f.len().saturating_sub(14 + 42)))
        .collect();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].0, SPP_SYSTEM | SPP_SEND_ACK);
    assert_eq!((sent[1].0, sent[1].1), (SPP_SEND_ACK, 0), "page 0, asking for an acknowledgement");
    assert!(sent[1].2 >= 512, "{sent:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_services_answer_a_frame_without_waiting_for_the_next_one() {
    let link = LocalLink::shared(services::Services::default(), 0);
    let host = link.host();
    let (to_services, rx) = std::sync::mpsc::channel();
    let (tx, from_services) = std::sync::mpsc::channel();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let thread = net::run_services(link, net::Port { tx, rx }, stop.clone());
    let mut frame = host.to_vec();
    frame.extend_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    frame.extend_from_slice(&ET_XNS);
    let mut echo = vec![0u8; 36];
    echo[2..4].copy_from_slice(&36u16.to_be_bytes());
    echo[5] = IDP_ECHO;
    echo[10..16].copy_from_slice(&host);
    echo[16..18].copy_from_slice(&XNS_ECHO_SOCKET.to_be_bytes());
    echo[22..28].copy_from_slice(&[0x00, 0x00, 0xaa, 0x11, 0x22, 0x33]);
    echo[28..30].copy_from_slice(&0x4000u16.to_be_bytes());
    echo[30..32].copy_from_slice(&ECHO_REQUEST.to_be_bytes());
    echo[0..2].copy_from_slice(&[0xff, 0xff]);
    frame.extend_from_slice(&echo);
    // One at a time, as a sender waiting for each acknowledgement does:
    // 200 answers each held until the next frame comes take over a second.
    let started = std::time::Instant::now();
    for _ in 0..200 {
        to_services.send(frame.clone()).unwrap();
        from_services.recv_timeout(std::time::Duration::from_secs(2)).expect("an answer");
    }
    assert!(started.elapsed() < std::time::Duration::from_millis(500), "took {:?}", started.elapsed());
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    thread.join().unwrap();
}

#[test]
fn an_spp_boot_retransmits_an_unacknowledged_page_and_isolates_repeated_requests() {
    let dir = std::env::temp_dir().join(format!("dunnock-sppretx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Test.boot");
    std::fs::write(&path, [0x5Au8; 1024]).unwrap();
    let bf = BootFile::parse(&format!("xns AA000E22 {}", path.display())).unwrap();
    let s = services::Services { xns_boot: true, boot_files: vec![bf], ..Default::default() };
    let (tx, rx) = channel();
    let (net, boot) = start_pup_services(Output::Ethernet10(tx), PUP_NET, s, 0, 0, &std::collections::BTreeSet::new());
    let me = [0, 0, 0xaa, 1, 2, 5];
    let theirs = 0x5555u16;
    let frame = |idp: Vec<u8>| {
        let mut f = vec![0xff; 6];
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_XNS);
        f.extend(idp);
        f
    };
    let make_req = || {
        let mut request = vec![0u8; 30];
        request[2..4].copy_from_slice(&42u16.to_be_bytes());
        request[5] = 9;
        request.extend([3u16, 0, 0xAA00, 0x0E22, theirs, 0].iter().flat_map(|w| w.to_be_bytes()));
        frame(request)
    };
    // Repeated sppRequest must assign a fresh local connection ID so the first
    // attempt's watchdog cannot collide with the second transfer.
    boot.xns(&net, &make_req());
    let open1 = rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let mine1 = u16::from_be_bytes([open1[14 + 32], open1[14 + 33]]);
    boot.xns(&net, &make_req());
    let open2 = rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let mine2 = u16::from_be_bytes([open2[14 + 32], open2[14 + 33]]);
    assert_ne!(mine1, mine2, "repeated sppRequest gets a fresh connection ID");

    // Pull page 0, then simulate page 0 being dropped by sending no ACK:
    // the watchdog must retransmit page 0 after SPP_RETRANSMIT (~500 ms).
    let mut ack0 = vec![0u8; 42];
    ack0[2..4].copy_from_slice(&42u16.to_be_bytes());
    ack0[5] = 5;
    ack0[30] = 0x80;
    ack0[32..34].copy_from_slice(&theirs.to_be_bytes());
    ack0[34..36].copy_from_slice(&mine2.to_be_bytes());
    ack0[38..40].copy_from_slice(&0u16.to_be_bytes());
    ack0[40..42].copy_from_slice(&4u16.to_be_bytes());
    boot.xns(&net, &frame(ack0));
    let page0 = rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(u16::from_be_bytes([page0[14 + 36], page0[14 + 37]]), 0);
    let retx = rx.recv_timeout(Duration::from_secs(2)).expect("watchdog retransmits unacknowledged page 0");
    assert_eq!(u16::from_be_bytes([retx[14 + 32], retx[14 + 33]]), mine2);
    assert_eq!(u16::from_be_bytes([retx[14 + 36], retx[14 + 37]]), 0);
    net.hang_up();
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_courier_and_expedited_sockets_answer_wrong_packets_with_errors() {
    // Services 11.2 Pilot: a Packet Exchange socket answers another
    // packet type with invalidPacketType (PacketExchangeImpl), the SPP
    // listener the same, and a first packet that cannot open a connection
    // with protocolViolation (NetworkStreamMgr.12); each from the socket
    // the packet went to.
    let s = services::Services {
        clearinghouse: true,
        xns_organization: "Xerox".into(),
        xns_domain: "Dunnock".into(),
        ..Default::default()
    };
    let me = [2, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(s, 0, me);
    let here = xns::idp::Here::default();
    let ws = xns::idp::Addr { net: here.net, host: me, socket: 0x4001 };
    let send = |l: &mut LocalLink, ptype: u8, socket: u16, body: &[u8]| -> Vec<u8> {
        let mut f = here.host.to_vec();
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_XNS);
        f.extend(xns::idp::build(ptype, xns::idp::Addr { net: here.net, host: here.host, socket }, ws, body));
        l.send(&f);
        for _ in 0..200 {
            if let Some(r) = l.poll() {
                return r[14..].to_vec();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    };
    let check = |pkt: &[u8], code: u8, socket: u16| {
        let p = xns::idp::Packet::parse(pkt).unwrap();
        assert_eq!((p.ptype, p.src.socket, p.dst, &p.data[..4]), (xns::error::ERROR, socket, ws, &[0u8, code, 0, 0][..]));
    };
    check(&send(&mut l, xns::idp::ROUTING, 20, &[0, 1]), 5, 20);
    check(&send(&mut l, xns::idp::PEX, 5, &[0; 12]), 5, 5);
    // SPP: a packet without a source ID, then one with a destination ID.
    let spp = |cc: u8, ids: (u16, u16), seq: u16| -> Vec<u8> { [vec![cc, 0], ids.0.to_be_bytes().to_vec(), ids.1.to_be_bytes().to_vec(), seq.to_be_bytes().to_vec(), vec![0, 0, 0, 3]].concat() };
    check(&send(&mut l, xns::idp::SPP, 5, &spp(0xc0, (0, 0), 0)), 6, 5);
    check(&send(&mut l, xns::idp::SPP, 5, &spp(0xc0, (0x4321, 0x77), 0)), 6, 5);
    check(&send(&mut l, xns::idp::SPP, 5, &spp(0xc0, (0x4321, 0), 1)), 6, 5);
    // A system packet opens one: answered with SPP.
    let r = send(&mut l, xns::idp::SPP, 5, &spp(0xc0, (0x4321, 0), 0));
    assert_eq!(r[5], xns::idp::SPP);
    // Nobody on socket 77: noSocket from the error socket.
    check(&send(&mut l, xns::idp::PEX, 77, &[0; 6]), 2, 3);
}

#[test]
fn a_connection_to_the_echo_socket_gets_each_of_its_packets_back() {
    // Services 11.2 Pilot EchoServerImpl.2: an echo request in a
    // connection comes back as a reply, any other data as it came, all
    // of subsequence type 0; an end is answered with an end reply.
    let me = [2, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(services::Services::default(), 0, me);
    let here = xns::idp::Here::default();
    let ws = xns::idp::Addr { net: here.net, host: me, socket: 0x4001 };
    let echo = xns::idp::Addr { net: here.net, host: here.host, socket: XNS_ECHO_SOCKET };
    // The packet type, connection control and subsequence type, the
    // server's ID and the data of the answer.
    let mut send = |cc: u8, sst: u8, ours: u16, seq: u16, data: &[u8]| -> (u8, [u8; 2], u16, Vec<u8>) {
        let mut body = vec![cc, sst];
        for w in [0x4321, ours, seq, seq, seq + 3] {
            body.extend_from_slice(&w.to_be_bytes());
        }
        body.extend_from_slice(data);
        let mut f = here.host.to_vec();
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_XNS);
        f.extend(xns::idp::build(xns::idp::SPP, echo, ws, &body));
        l.send(&f);
        for _ in 0..200 {
            if let Some(r) = l.poll() {
                let p = xns::idp::Packet::parse(&r[14..]).unwrap();
                assert_eq!((p.src, p.dst), (echo, ws));
                return (p.ptype, [p.data[0], p.data[1]], u16::from_be_bytes([p.data[2], p.data[3]]), p.data[12..].to_vec());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    };
    let (ptype, _, id, _) = send(0xc0, 0, 0, 0, &[]);
    assert_eq!(ptype, xns::idp::SPP);
    assert_eq!(send(0x10, 7, id, 0, &[0, 1, 9, 8]), (xns::idp::SPP, [0x50, 0], id, vec![0, 2, 9, 8]));
    assert_eq!(send(0, 0, id, 1, &[5, 5]), (xns::idp::SPP, [0x40, 0], id, vec![5, 5]));
    assert_eq!(send(0, 254, id, 2, &[]), (xns::idp::SPP, [0x40, 255], id, Vec::new()));
}

#[test]
fn an_xns_packet_with_a_bad_checksum_or_length_is_dropped() {
    // Services 11.2 Pilot RouterImpl.15 with ChecksumsImpl.2: a packet
    // shorter than its header, or whose checksum is neither right nor
    // FFFFH (none), is thrown away before any socket sees it.
    let a = xns::idp::Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, 9], socket: 2 };
    let mut p = xns::idp::build(IDP_ECHO, a, a, &[0, 1, 9]);
    assert!(xns_checksum_ok(&p), "an odd length, checksummed with its pad byte");
    p.push(0);
    assert!(xns_checksum_ok(&p), "the pad byte as sent");
    p[32] ^= 1;
    assert!(!xns_checksum_ok(&p), "a damaged packet");
    p[0..2].copy_from_slice(&[0xff, 0xff]);
    assert!(xns_checksum_ok(&p), "no checksum");
    p[2..4].copy_from_slice(&29u16.to_be_bytes());
    assert!(!xns_checksum_ok(&p), "a length shorter than the header");
    // On the wire: a damaged echo request gets no answer.
    let me = [2, 0, 0xaa, 1, 2, 3];
    let mut l = LocalLink::start(services::Services::default(), 0, me);
    let here = xns::idp::Here::default();
    let ws = xns::idp::Addr { net: here.net, host: me, socket: 0x4001 };
    let mut echo = xns::idp::build(IDP_ECHO, xns::idp::Addr { net: here.net, host: here.host, socket: 2 }, ws, &[0, 1, 7, 7]);
    let mut f = here.host.to_vec();
    f.extend_from_slice(&me);
    f.extend_from_slice(&ET_XNS);
    let good = [f.clone(), echo.clone()].concat();
    echo[32] ^= 1;
    l.send(&[f, echo].concat());
    l.send(&good);
    let mut answers = 0;
    for _ in 0..60 {
        if l.poll().is_some() {
            answers += 1;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(answers, 1, "only the good request answered");
}

/// LookupFile and FTP's dates for a workstation that has a Clock Offset, on
/// the 10 Mb Ethernet, where its frames say which machine it is.
#[test]
fn a_looked_up_file_has_its_date_by_the_askers_clock() {
    let dir = std::env::temp_dir().join(format!("drongo-lookup-clock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Memo.txt"), b"x").unwrap();
    let db = Arc::new(chs::Database::memory(chs::Name::new("", "Drongo", "Xerox")));
    db.create_organization("Xerox").unwrap();
    db.create_domain("Xerox", "Drongo").unwrap();
    let name = chs::Name::new("Star", "Drongo", "Xerox");
    xns::add_workstation(&db, &name, "").unwrap();
    let (star, other) = ([0, 0, 0xaa, 1, 2, 3], [0, 0, 0xaa, 1, 2, 4]);
    let mut entry = chs::workstation::Workstation { processor: Some(star), workarounds: vec![chs::workstation::Workaround::ClockOffset], clock: None };
    assert!(entry.set_offset(time::ClockOffset::Y2K, store::now_unix()));
    db.set_workstation(&name, [0, 0, 0, 1], &entry).unwrap();
    let share = store::Share { server: String::new(), volume: "Drawer".into(), dir: dir.clone() };
    let s = services::Services { file_server: true, shares: vec![share], directory: Some(db), ..Default::default() };
    let mut l = LocalLink::shared(s, 0);
    let mut date = |me: [u8; 6], host| {
        let p = Pup { ptype: 0o200, id: 9, dst: PupAddr { net: 0, host: 0, socket: 0o61 }, src: PupAddr { net: 0, host, socket: 0o777 }, data: b"<Drawer>Memo.txt".to_vec() };
        let mut f = vec![0xff; 6];
        f.extend_from_slice(&me);
        f.extend_from_slice(&ET_PUP);
        f.extend(make_pup(&p));
        l.send(&f);
        for _ in 0..200 {
            if let Some(q) = l.poll().filter(|r| r[..6] == me).and_then(|r| parse_pup(&r[14..])) {
                assert_eq!(q.ptype, 0o201);
                return u32::from_be_bytes(q.data[2..6].try_into().unwrap());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no answer")
    };
    let now = (store::now_unix() + SECONDS_1901_TO_1970) as u32;
    let (there, here) = (date(star, 0o100), date(other, 0o101));
    assert!(here.abs_diff(now) < 60);
    assert_eq!(there, here - 10_227 * 86_400);
    let _ = std::fs::remove_dir_all(&dir);
}
