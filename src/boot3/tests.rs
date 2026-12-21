use super::*;
use crate::store::Share;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("drongo-boot3-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Pup from host 0o105, socket 0o777, to the boot server's `socket`.
fn request(ptype: u16, socket: u16, id: [u16; 2]) -> Frame {
    vec![(1 << 8) | 0o105, PUP, 0o26, ptype, id[0], id[1], 1, 0, socket, 0o105, 0, 0o777, 0xffff]
}

#[test]
fn boot_list_files_coexist_with_folder_files_and_resolve_versions() {
    let dir = folder("list");
    std::fs::write(dir.join("BootDirectory"), "10 NetExec.boot\n200 Old.boot\n").unwrap();
    std::fs::write(dir.join("10.boot"), [1, 2]).unwrap();
    std::fs::write(dir.join("200.boot"), [3, 4]).unwrap();
    std::fs::write(dir.join("New.boot!1"), [5, 6]).unwrap();
    std::fs::write(dir.join("New.boot!2"), [7, 8]).unwrap();
    let share = Share::parse(&format!("TEST={}", dir.display())).unwrap();
    let files = [
        BootFile::parse("pup 200 [Cyan]<TEST>New.boot").unwrap(),
        BootFile::parse("xns 10 missing").unwrap(),
        BootFile::parse(&format!("pup 201 {}", dir.join("New.boot!1").display())).unwrap(),
    ];
    let b = Boot3::new(1, Some(dir.clone()), &files, FileStore::new(vec![share]), 0);
    assert_eq!(b.file(0o10), Some(vec![0x0102]));
    assert_eq!(b.file(0o200), Some(vec![0x0708]), "the newest version of a boot list file");
    assert_eq!(b.file(0o201), Some(vec![0x0506]));
    let names: Vec<u8> = b.directory().into_iter().flatten().flat_map(u16::to_be_bytes).collect();
    let names = String::from_utf8_lossy(&names);
    assert!(names.contains("NetExec.boot") && names.contains("New.boot"));
    assert!(!names.contains("Old.boot") && !names.contains("!1"), "the boot list's entry replaces the folder's");
    assert_eq!(ether_boot(b"-- 31 -- 0B\n-- 33 -- 1B\n"), None, "a gap in the loader's addresses");
    assert_eq!(ether_boot(&[0xff, 0, b'-', b'-']), None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn microcode_goes_out_in_paced_3n_word_answers_after_its_first_256_words() {
    let dir = folder("microcode");
    // Boot file 3000b + 5: 256 words of header, then 300 words.
    let words: Vec<u8> = (0..556u16).flat_map(u16::to_be_bytes).collect();
    std::fs::write(dir.join("3005.eb"), words).unwrap();
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0);
    assert!(b.receive(&request(MICROCODE_REQUEST, MISC_SOCKET, [7, 5]), 0));
    let mut answers = Vec::new();
    let mut now = 0;
    while answers.len() < 3 {
        now += 100_000;
        assert!(now < 1_000_000_000, "the answers never came");
        if let Some(f) = b.poll(now) {
            answers.push((now, f));
        }
    }
    let (t0, a) = &answers[0];
    assert_eq!((a[3], a[4], a[5]), (MICROCODE_ANSWER, 7, 0), "PupID is the request's id,,packet number");
    assert_eq!(a[12], 256, "the first data word is word 256");
    assert_eq!(a.len() - 13, CHUNK);
    let (t1, a) = &answers[1];
    assert_eq!((a[5], a.len() - 13), (1, 300 - CHUNK));
    assert!(t1 - t0 >= (CHUNK as u64 + 20) * WORD_NS + 2_000_000, "answers are paced for the 3 Mb Ethernet");
    assert_eq!((answers[2].1[5], answers[2].1.len() - 13), (2, 0), "an empty answer ends it");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn eftp_sends_each_packet_after_the_last_is_acknowledged_and_resends_when_it_is_not() {
    let dir = folder("eftp");
    std::fs::write(dir.join("10.boot"), vec![9u8; 600]).unwrap();
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0);
    assert!(b.receive(&request(BOOT_FILE_REQUEST, MISC_SOCKET, [0, 0o10]), 0));
    assert_eq!(b.poll(EFTP_TURNAROUND_NS - 1), None, "a turnaround before the first packet");
    let first = b.poll(EFTP_TURNAROUND_NS).unwrap();
    assert_eq!((first[3], first[5], first.len() - 13), (EFTP_DATA, 0, 256));
    let again = b.poll(EFTP_TURNAROUND_NS + EFTP_RETRY_NS).unwrap();
    assert_eq!(again, first, "unacknowledged, it is sent again");
    let ack = |seq| vec![(1 << 8) | 0o105, PUP, 0o26, EFTP_ACK, 0, seq, 1, 0, EFTP_SOCKET, 0o105, 0, 0o777, 0xffff];
    let t = 2 * EFTP_RETRY_NS;
    assert!(b.receive(&ack(0), t));
    let second = b.poll(t + EFTP_TURNAROUND_NS).unwrap();
    assert_eq!((second[3], second[5], second.len() - 13), (EFTP_DATA, 1, 44));
    assert!(b.receive(&ack(1), t + EFTP_RETRY_NS / 2));
    let end = b.poll(t + EFTP_RETRY_NS).unwrap();
    assert_eq!((end[3], end[5]), (EFTP_END, 2));
    assert!(b.receive(&ack(2), t + EFTP_RETRY_NS + 1));
    assert!(b.pending.is_empty() && b.eftp.is_none(), "done, no pending EFTP packet");
    assert_eq!(b.next_event(), EFTP_TURNAROUND_NS + EFTP_RETRY_NS + BOL_PERIOD_NS, "only the periodic Breath of Life remains");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_dolphin_gets_the_boot_directory_and_breath_of_life_through_pup3() {
    let dir = folder("pup3");
    std::fs::write(dir.join("BootDirectory"), "10 NetExec.boot\n").unwrap();
    std::fs::write(dir.join("10.boot"), [1, 2]).unwrap();
    let mut loader = vec![0u8, 0, 0o1, 0o202];
    loader.extend(vec![0o17u8; 508]);
    std::fs::write(dir.join("BreathOfLife"), &loader).unwrap();
    let s = crate::services::Services { pup_boot: true, boot_dir: Some(dir.clone()), ..Default::default() };
    let mut p = crate::Pup3::new(1, s, 0);
    assert!(p.receive(&request(BOOT_DIRECTORY_REQUEST, MISC_SOCKET, [0, 1]), 0));
    let mut now = 0;
    let mut got = Vec::new();
    while now < BOL_INITIAL_NS + 1_000_000 {
        now += 1_000_000;
        if let Some(f) = p.poll(now) {
            got.push(f);
        }
    }
    let dir_reply = got.iter().find(|f| f[1] == PUP && f[3] == BOOT_DIRECTORY_REPLY).expect("a boot directory reply");
    assert_eq!(dir_reply[12], 0o10);
    let name: Vec<u8> = dir_reply[15..dir_reply.len() - 1].iter().flat_map(|w| w.to_be_bytes()).collect();
    assert_eq!(&name[..13], b"\x0cNetExec.boot");
    let bol = got.iter().find(|f| f[1] == BREATH_OF_LIFE).expect("Breath of Life");
    assert_eq!(bol[0] >> 8, 0o377, "BOL destination byte is 0o377 per IFS");
    assert_eq!((bol.len(), bol[2]), (256, 0x0F0F), "the loader after its two encapsulation words");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn built_in_breath_of_life_works_without_a_folder_file() {
    let s = crate::services::Services { pup_boot: true, ..Default::default() };
    let mut p = crate::Pup3::new(5, s, 0);
    let bol = p.poll(BOL_INITIAL_NS).expect("built-in Breath of Life at 1s");
    assert_eq!(bol[0] >> 8, 0o377);
    assert_eq!(bol[1], BREATH_OF_LIFE);
    assert_eq!(bol.len(), 256);
    assert_eq!(bol[2], DEFAULT_BREATH_OF_LIFE[2]);
}

#[test]
fn xns_qualified_volumes_resolve_for_pup_boot_and_name_lookup() {
    let dir = folder("qualified");
    std::fs::write(dir.join("CedarDorado.eb!1"), [0xab, 0xcd]).unwrap();
    let share = Share { server: "Cyan:Dunnock:Xerox".into(), volume: "Cedar6.1".into(), dir: dir.clone() };
    let files = vec![BootFile::parse("pup 3113 [Cyan]<Cedar6.1>CedarDorado.eb").unwrap()];
    let s = crate::services::Services {
        pup_boot: true,
        file_server: true,
        pup_time: true,
        boot_files: files,
        shares: vec![share],
        ..Default::default()
    };
    let mut p = crate::Pup3::new(5, s, 0);
    assert_eq!(p.boot.as_ref().unwrap().file(0o3113), Some(vec![0xabcd]));
    // Pup name lookup for "Cyan" resolves to the short server name.
    let lookup = crate::Pup {
        ptype: 0o220,
        id: 1,
        dst: crate::PupAddr { net: 0, host: 0, socket: 4 },
        src: crate::PupAddr { net: 0, host: 0o105, socket: 0o777 },
        data: b"Cyan".to_vec(),
    };
    let mut frame = vec![0o105, PUP];
    frame.extend(crate::make_pup(&lookup).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
    assert!(p.receive(&frame, 0));
    let reply = p.poll(3_000_000).expect("name lookup reply");
    let bytes: Vec<u8> = reply[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
    let rp = crate::parse_pup(&bytes).unwrap();
    assert_eq!(rp.ptype, 0o221);
    assert_eq!(rp.dst.net, 5, "fills dst.net on name lookup reply when src.net is 0");
    assert_eq!(rp.data[..2], [5, 1]);
    // Old Alto time (204b) answers with 205b (4-byte timestamp).
    let old_time = crate::Pup {
        ptype: 0o204,
        id: 2,
        dst: crate::PupAddr { net: 0, host: 0, socket: 4 },
        src: crate::PupAddr { net: 0, host: 0o105, socket: 0o777 },
        data: Vec::new(),
    };
    let mut tf = vec![0o105, PUP];
    tf.extend(crate::make_pup(&old_time).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
    assert!(p.receive(&tf, 5_000_000));
    let treply = p.poll(8_000_000).expect("old alto time reply");
    let tbytes: Vec<u8> = treply[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
    let tp = crate::parse_pup(&tbytes).unwrap();
    assert_eq!((tp.ptype, tp.data.len()), (0o205, 4));
    assert_eq!(tp.dst.net, 5);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_link_bridges_ether3_beef_frames_only_when_pup_is_enabled() {
    let dir = folder("beef");
    std::fs::write(dir.join("10.boot"), vec![0x12u8; 600]).unwrap();
    let make_req = |ptype: u8, id: u32, socket: u32, data: &[u8]| {
        let p = crate::Pup {
            ptype,
            id,
            dst: crate::PupAddr { net: 0, host: 0, socket },
            src: crate::PupAddr { net: 0, host: 0o105, socket: 0o777 },
            data: data.to_vec(),
        };
        let mut words = vec![0o105u16, PUP];
        words.extend(crate::make_pup(&p).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
        crate::encapsulate_ether3(0o105, &words)
    };
    let wait_pup = |link: &mut crate::LocalLink, want: u8| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            if let Some(f) = link.wait(std::time::Duration::from_millis(50)) {
                if let Some(w) = crate::decapsulate_ether3(&f) {
                    if w.get(1) == Some(&PUP) {
                        let b: Vec<u8> = w[2..].iter().flat_map(|x| x.to_be_bytes()).collect();
                        if let Some(p) = crate::parse_pup(&b) {
                            if p.ptype == want {
                                return p;
                            }
                        }
                    }
                }
            }
        }
        panic!("timed out waiting for Pup type {want:o} over 0xBEEF");
    };

    // With Pup enabled, Time / Name / Gateway Info / EFTP boot all answer over 0xBEEF.
    let s = crate::services::Services {
        pup: true,
        pup_time: true,
        pup_boot: true,
        boot_dir: Some(dir.clone()),
        pup_net: 5,
        ..Default::default()
    };
    let mut link = crate::LocalLink::shared(s, 0);
    link.send(&make_req(0o200, 1, 2, &[]));
    let gw = wait_pup(&mut link, 0o201);
    assert_eq!(gw.dst.net, 5);
    assert_eq!(gw.data[..3], [5, 5, 1]);

    link.send(&make_req(0o206, 2, 4, &[]));
    let tm = wait_pup(&mut link, 0o207);
    assert_eq!(tm.dst.net, 5);
    assert_eq!(tm.data.len(), 10);

    link.send(&make_req(0o220, 3, 4, b"Dunnock"));
    let nm = wait_pup(&mut link, 0o221);
    assert_eq!(nm.dst.net, 5);
    assert_eq!(nm.data[..2], [5, 1]);

    link.send(&make_req(0o244, 0o10, 4, &[]));
    let d0 = wait_pup(&mut link, 0o30);
    assert_eq!(d0.id, 0);
    assert_eq!(d0.data.len(), 512);
    drop(link);

    // Without any Pup service, XNS-only LocalLink ignores 0xBEEF completely.
    let xns_only = crate::services::Services { xns_time: true, ..Default::default() };
    let mut quiet = crate::LocalLink::shared(xns_only, 0);
    quiet.send(&make_req(0o206, 9, 4, &[]));
    assert!(quiet.wait(std::time::Duration::from_millis(80)).is_none(), "XNS-only link must ignore 0xBEEF");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn live_attach3_picks_up_services_and_boot_files_started_later() {
    let dir = folder("live-attach3");
    let prefix = crate::prefix::Prefix::open(&dir).unwrap();
    crate::genesis::run(&prefix, &crate::genesis::Genesis {
        network: 1,
        server: "Dunnock:Test:Xerox".into(),
        description: String::new(),
        admin: crate::genesis::Admin { name: "Admin".into(), password: "secret123".into(), description: String::new() },
        file_service: "Files".into(),
    }).unwrap();
    for (s, e) in [(crate::prefix::profile::NETWORK, "NetHub Address"), (crate::prefix::profile::SERVER, "Executive Address"), (crate::prefix::profile::SERVER, "Management Address")] {
        prefix.set(s, e, "127.0.0.1:0").unwrap();
    }
    let srv = crate::server::Server::start(prefix).unwrap();
    // Attach BEFORE enabling Pup/Time/Boot (as happens on a fresh prefix).
    let mut pup = srv.attach3();
    let time_req = crate::Pup {
        ptype: 0o206,
        id: 7,
        dst: crate::PupAddr { net: 0, host: 0, socket: 4 },
        src: crate::PupAddr { net: 0, host: 0o105, socket: 0o777 },
        data: Vec::new(),
    };
    let mut tf = vec![0o105, PUP];
    tf.extend(crate::make_pup(&time_req).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
    assert!(pup.receive(&tf, 0));
    assert!(pup.poll(3_000_000).is_none(), "Time/Pup are off initially");
    // Now enable Pup and Time on the running server.
    srv.enable_service(crate::catalog::Service::Pup).unwrap();
    srv.enable_service(crate::catalog::Service::Time).unwrap();
    assert!(pup.receive(&tf, 10_000_000));
    let reply = pup.poll(13_000_000).expect("live Pup3 now answers time requests");
    let bytes: Vec<u8> = reply[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
    assert_eq!(crate::parse_pup(&bytes).unwrap().ptype, 0o207);
    // Network events are recorded in the server log without any environment variable.
    let rows: Vec<(String, String)> = {
        let c = srv.prefix.config.lock();
        let mut q = c.prepare("SELECT source, message FROM log").unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect()
    };
    assert!(rows.iter().any(|(src, msg)| src == "Time Service" && msg.contains("time to 0#105#")), "{rows:?}");
    let _ = std::fs::remove_dir_all(dir);
}
