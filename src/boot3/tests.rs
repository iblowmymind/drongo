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
    let b = Boot3::new(1, Some(dir.clone()), &files, FileStore::new(vec![share]), 0, Box::new(|_| Shift::NONE));
    assert_eq!(b.file(0o10), Some(vec![0x0102]));
    assert_eq!(b.file(0o200), Some(vec![0x0708]), "the newest version of a boot list file");
    assert_eq!(b.file(0o201), Some(vec![0x0506]));
    let names: Vec<u8> = b.directory(Shift::NONE).into_iter().flatten().flat_map(u16::to_be_bytes).collect();
    let names = String::from_utf8_lossy(&names);
    assert!(names.contains("NetExec.boot") && names.contains("New.boot"));
    assert!(!names.contains("Old.boot") && !names.contains("!1"), "the boot list's entry replaces the folder's");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn microcode_goes_out_in_paced_3n_word_answers_after_its_first_256_words() {
    let dir = folder("microcode");
    // Boot file 3000b + 5: 256 words of header, then 300 words.
    let words: Vec<u8> = (0..556u16).flat_map(u16::to_be_bytes).collect();
    std::fs::write(dir.join("3005.eb"), words).unwrap();
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0, Box::new(|_| Shift::NONE));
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
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0, Box::new(|_| Shift::NONE));
    assert!(b.receive(&request(BOOT_FILE_REQUEST, MISC_SOCKET, [0, 0o10]), 0));
    assert_eq!(b.poll(EFTP_TURNAROUND_NS - 1), None, "a turnaround before the first packet");
    let first = b.poll(EFTP_TURNAROUND_NS).unwrap();
    assert_eq!((first[3], first[5], first.len() - 13), (EFTP_DATA, 0, 256));
    let now = EFTP_TURNAROUND_NS + EFTP_RETRY_NS;
    assert_eq!(b.poll(now).unwrap()[1], BREATH_OF_LIFE, "other machines can start meanwhile");
    let again = b.poll(now).unwrap();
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
    assert!(b.pending.is_empty() && b.eftp.is_empty(), "done, no pending EFTP packet");
    assert_eq!(b.next_event(), EFTP_TURNAROUND_NS + EFTP_RETRY_NS + BOL_PERIOD_NS, "only the periodic Breath of Life remains");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn machines_that_boot_at_the_same_moment_each_get_their_whole_file() {
    let dir = folder("together");
    std::fs::write(dir.join("10.boot"), vec![9u8; 1200]).unwrap();
    std::fs::write(dir.join("11.boot"), vec![8u8; 2000]).unwrap();
    std::fs::write(dir.join("3005.eb"), vec![7u8; 512 + 4 * 2 * CHUNK]).unwrap();
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0, Box::new(|_| Shift::NONE));
    let ask = |from: u16, ptype, n| {
        let mut f = request(ptype, MISC_SOCKET, [0, n]);
        f[0] = (1 << 8) | from;
        f
    };
    b.receive(&ask(0o41, BOOT_FILE_REQUEST, 0o10), 0);
    b.receive(&ask(0o42, MICROCODE_REQUEST, 5), 1_000_000);
    b.receive(&ask(0o44, BOOT_FILE_REQUEST, 0o11), 2_000_000);
    b.receive(&ask(0o43, MICROCODE_REQUEST, 5), 3_000_000);
    let (mut words, mut ended) = (BTreeMap::<u8, usize>::new(), std::collections::BTreeSet::new());
    let mut now = 3_000_000;
    while now < EFTP_RETRY_NS && ended.len() < 4 {
        now += 500_000;
        while let Some(f) = b.poll(now) {
            let to = (f[0] >> 8) as u8;
            *words.entry(to).or_default() += f.len() - 13;
            if f[3] == EFTP_END || f[3] == MICROCODE_ANSWER && f.len() == 13 {
                ended.insert(to);
            }
            if matches!(f[3], EFTP_DATA | EFTP_END) {
                b.receive(&[(1 << 8) | u16::from(to), PUP, 0o26, EFTP_ACK, 0, f[5], 1, 0, EFTP_SOCKET, u16::from(to), 0, 0o777, 0xffff], now);
            }
        }
    }
    assert_eq!(words, BTreeMap::from([(0o41, 600), (0o42, 4 * CHUNK), (0o43, 4 * CHUNK), (0o44, 1000)]), "nobody waits for a resend");
    assert!(b.pending.is_empty() && b.eftp.is_empty());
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
    assert_eq!(p.boot.file(0o3113), Some(vec![0xabcd]));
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
    // String time (200b) is the time of the Time Service's own zone.
    let zone = crate::time::Zone { east_minutes: 12 * 60, dst_start: 0, dst_end: 0 };
    let s = crate::services::Services { pup_time: true, zone: Some(zone), ..Default::default() };
    let mut p = crate::Pup3::new(5, s, 0);
    let string_time = crate::Pup { ptype: 0o200, id: 3, ..old_time };
    let mut tf = vec![0o105, PUP];
    tf.extend(crate::make_pup(&string_time).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
    let before = zone.local(crate::store::now_unix());
    assert!(p.receive(&tf, 0));
    let sreply = p.poll(3_000_000).expect("string time reply");
    let after = zone.local(crate::store::now_unix());
    let sbytes: Vec<u8> = sreply[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
    let sp = crate::parse_pup(&sbytes).unwrap();
    let text = String::from_utf8(sp.data).unwrap();
    assert_eq!(sp.ptype, 0o201);
    assert!((before..=after).any(|t| crate::store::pup_date(t) == text), "{text}");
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
fn the_boot_directory_has_its_dates_by_the_askers_clock() {
    let dir = folder("dates");
    std::fs::write(dir.join("BootDirectory"), "10 NetExec.boot\n").unwrap();
    std::fs::write(dir.join("10.boot"), [1, 2]).unwrap();
    let mut b = Boot3::new(1, Some(dir.clone()), &[], FileStore::new(Vec::new()), 0, Box::new(|host| if host == 0o105 { Shift::seconds(-86_400) } else { Shift::NONE }));
    let real = b.directory(Shift::NONE)[0].clone();
    assert!(b.receive(&request(BOOT_DIRECTORY_REQUEST, MISC_SOCKET, [0, 1]), 0));
    let reply = b.poll(2_000_000).expect("a boot directory reply");
    let time = |w: &[u16]| u32::from(w[1]) << 16 | u32::from(w[2]);
    assert_eq!(time(&reply[12..]), time(&real) - 86_400);
    std::fs::remove_dir_all(dir).unwrap();
}
