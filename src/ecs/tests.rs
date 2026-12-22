use super::*;

pub(crate) fn port(name: &str, line: u16, host: &str) -> Port {
    Port {
        name: name.into(),
        description: "VAX".into(),
        line,
        usage: 0,
        data_bits: 3,
        parity: 0,
        stop_bits: 0,
        speed: 12,
        full_duplex: true,
        flow: Some((0o21, 0o23)),
        dce: false,
        dialer: Dialer::None,
        access: String::new(),
        auto_its: false,
        host: host.into(),
        dial_in: String::new(),
        nrzi: false,
        idle_flags: false,
    }
}

#[test]
fn ports_are_kept_by_name_and_line_and_a_line_is_had_once() {
    let d = std::env::temp_dir().join(format!("drongo-ecs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let ports = Ports::open(&d).unwrap();
    ports.put(None, &port("Vax:Drongo:Xerox", 1, "localhost:23")).unwrap();
    assert!(ports.line_taken(1, None).unwrap());
    assert!(!ports.line_taken(1, Some("vax:drongo:xerox")).unwrap());
    assert!(ports.put(None, &port("Other:Drongo:Xerox", 1, "")).is_err(), "line 1 is taken");
    let mut p = ports.port("VAX:Drongo:Xerox").unwrap().unwrap();
    assert_eq!(p.flow, Some((0o21, 0o23)));
    p.name = "Unix:Drongo:Xerox".into();
    ports.put(Some("Vax:Drongo:Xerox"), &p).unwrap();
    assert_eq!(ports.by_line(1).unwrap().unwrap().name, "Unix:Drongo:Xerox");
    assert!(ports.delete("unix:drongo:xerox").unwrap());
    assert!(ports.ports().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_bridged_session_reaches_its_host_and_telnet_options_are_answered_not_shown() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = l.local_addr().unwrap().to_string();
    let server = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        c.write_all(&[IAC, DO, 24, IAC, WILL, 1, b'l', b'o', b'g', b'i', b'n', b':']).unwrap();
        let mut got = [0u8; 8];
        c.read_exact(&mut got[..6]).unwrap();
        let mut typed = [0u8; 2];
        c.read_exact(&mut typed).unwrap();
        (got[..6].to_vec(), typed)
    });
    let (keys, key_rx) = std::sync::mpsc::channel();
    let (out, output) = std::sync::mpsc::channel();
    let stats = Arc::new(Statistics::default());
    let s2 = stats.clone();
    let t = std::thread::spawn(move || bridge(host, key_rx, out, s2, crate::cms::Tap::default()));
    let shown: Vec<u8> = output.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
    assert_eq!(shown, b"login:");
    keys.send(b'm').unwrap();
    keys.send(b'e').unwrap();
    let (answers, typed) = server.join().unwrap();
    assert_eq!(answers, [IAC, WONT, 24, IAC, DO, 1]);
    assert_eq!(&typed, b"me");
    drop(keys);
    t.join().unwrap();
    assert_eq!(stats.connections.load(Ordering::Relaxed), 1);
    assert_eq!((stats.sent.load(Ordering::Relaxed), stats.received.load(Ordering::Relaxed)), (2, 6));
}

#[test]
fn an_unreachable_host_is_reported_and_the_session_ends() {
    let (_keys, key_rx) = std::sync::mpsc::channel();
    let (out, output) = std::sync::mpsc::channel();
    bridge("127.0.0.1:1".into(), key_rx, out, Arc::default(), crate::cms::Tap::default());
    let said: Vec<u8> = output.iter().flatten().collect();
    assert!(String::from_utf8_lossy(&said).contains("medium connection failed"));
}

#[test]
fn typed_characters_go_to_a_telnet_host_as_telnet_data() {
    assert_eq!(telnet_data(b"ls\r"), b"ls\r\0");
    assert_eq!(telnet_data(b"a\r\nb"), b"a\r\nb");
    assert_eq!(telnet_data(&[1, 255, 2]), [1, 255, 255, 2]);
}

#[test]
fn a_lines_sessions_count_their_characters_and_connect_times() {
    let st = Statistics::default();
    st.sent.store(5, Ordering::Relaxed);
    st.begin("Jones", 1000);
    st.sent.store(12, Ordering::Relaxed);
    st.received.store(30, Ordering::Relaxed);
    st.end(1180);
    st.end(2000);
    let s = st.session.lock().unwrap().clone().unwrap();
    assert_eq!((s.user.as_str(), s.end, s.at_start, s.at_end), ("Jones", Some(1180), (5, 0), Some((12, 30))), "a second end changes nothing");
    st.begin("", 3000);
    st.end(3060);
    assert_eq!(*st.connect.lock().unwrap(), ConnectTimes { total: 240, min: Some(60), max: 180 });
}
