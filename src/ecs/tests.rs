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
        protocol: Protocol::Automatic,
        terminal_type: String::new(),
        ssh_user: String::new(),
        ssh_key: ssh::PrivateKey::None,
        dial_in: String::new(),
        nrzi: false,
        idle_flags: false,
    }
}

fn test_sealer() -> Arc<crate::prefix::Sealer> {
    Arc::new(crate::prefix::Sealer::from_key([7; 32]))
}

#[test]
fn ports_are_kept_by_name_and_line_and_a_line_is_had_once() {
    let d = std::env::temp_dir().join(format!("drongo-ecs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let ports = Ports::open(&d, test_sealer()).unwrap();
    ports.put(None, &port("Vax:Drongo:Xerox", 1, "localhost:23")).unwrap();
    assert!(ports.line_taken(1, None).unwrap());
    assert!(!ports.line_taken(1, Some("vax:drongo:xerox")).unwrap());
    assert!(ports.put(None, &port("Other:Drongo:Xerox", 1, "")).is_err(), "line 1 is taken");
    let mut p = ports.port("VAX:Drongo:Xerox").unwrap().unwrap();
    assert_eq!(p.flow, Some((0o21, 0o23)));
    assert_eq!((p.protocol, p.terminal_type.as_str()), (Protocol::Automatic, ""));
    p.name = "Unix:Drongo:Xerox".into();
    (p.protocol, p.terminal_type) = (Protocol::Telnet, "DEC-VT220".into());
    ports.put(Some("Vax:Drongo:Xerox"), &p).unwrap();
    assert_eq!(ports.by_line(1).unwrap(), Some(p));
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
    let (out, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
    let stats = Arc::new(Statistics::default());
    let s2 = stats.clone();
    let t = std::thread::spawn(move || bridge(&port("Vax", 1, &host), known::Known::default(), key_rx, out, s2, crate::cms::Tap::default()));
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
fn a_port_kept_before_there_were_protocols_is_automatic() {
    let d = std::env::temp_dir().join(format!("drongo-ecs-before-protocols-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let ports = Ports::open(&d, test_sealer()).unwrap();
    ports.put(None, &port("Vax:Drongo:Xerox", 1, "localhost:23")).unwrap();
    ports.db.lock().execute_batch("ALTER TABLE ports DROP COLUMN protocol; ALTER TABLE ports DROP COLUMN terminal_type; ALTER TABLE ports DROP COLUMN ssh_user; ALTER TABLE ports DROP COLUMN ssh_key;").unwrap();
    drop(ports);
    assert_eq!(Ports::open(&d, test_sealer()).unwrap().ports().unwrap(), [port("Vax:Drongo:Xerox", 1, "localhost:23")]);
    let _ = std::fs::remove_dir_all(&d);
}

/// A session with a host through a port of `protocol`: the host's end, the
/// keys, and what is shown.
fn session(protocol: Protocol, terminal_type: &str) -> (std::net::TcpStream, std::sync::mpsc::Sender<u8>, std::sync::mpsc::Receiver<Vec<u8>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let p = Port { protocol, terminal_type: terminal_type.into(), ..port("Vax", 1, &l.local_addr().unwrap().to_string()) };
    let (keys, key_rx) = std::sync::mpsc::channel();
    let (out, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
    std::thread::spawn(move || bridge(&p, known::Known::default(), key_rx, out, Arc::default(), crate::cms::Tap::default()));
    let (c, _) = l.accept().unwrap();
    c.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
    (c, keys, output)
}

fn shown(output: &std::sync::mpsc::Receiver<Vec<u8>>, length: usize) -> Vec<u8> {
    let mut all = Vec::new();
    while all.len() < length {
        all.extend(output.recv_timeout(std::time::Duration::from_secs(3)).unwrap());
    }
    all
}

fn heard<const N: usize>(c: &mut std::net::TcpStream) -> [u8; N] {
    let mut b = [0u8; N];
    c.read_exact(&mut b).unwrap();
    b
}

/// The host sends nothing more: what was not answered is not answered
/// late either.
fn hears_no_more(mut c: std::net::TcpStream) {
    c.set_read_timeout(Some(std::time::Duration::from_millis(300))).unwrap();
    assert!(c.read(&mut [0u8; 1]).is_err(), "nothing more goes to the host");
}

#[test]
fn a_raw_host_sends_and_gets_every_character_as_it_is() {
    let (mut c, keys, output) = session(Protocol::Raw, "VT220");
    // What a Telnet host would mean by an option request.
    let sent = [b'a', IAC, DO, TERMINAL_TYPE, IAC, IAC, IAC, b'z'];
    c.write_all(&sent).unwrap();
    assert_eq!(shown(&output, sent.len()), sent);
    for k in [IAC, b'\r', b'x'] {
        keys.send(k).unwrap();
    }
    assert_eq!(heard(&mut c), [IAC, b'\r', b'x']);
    hears_no_more(c);
}

#[test]
fn a_telnet_host_that_waits_is_spoken_to_first() {
    let (mut c, keys, output) = session(Protocol::Telnet, "DEC-VT220");
    assert_eq!(heard(&mut c), [IAC, WILL, TERMINAL_TYPE, IAC, WILL, SUPPRESS_GO_AHEAD, IAC, DO, SUPPRESS_GO_AHEAD, IAC, DO, ECHO]);
    // Typed before the host has said a word: Telnet data already.
    keys.send(b'\r').unwrap();
    assert_eq!(heard(&mut c), [b'\r', 0]);
    // Its yeses and its no are not answered; a request of its own is.
    c.write_all(&[IAC, DO, TERMINAL_TYPE, IAC, DO, SUPPRESS_GO_AHEAD, IAC, WILL, SUPPRESS_GO_AHEAD, IAC, WONT, ECHO, IAC, DO, 31]).unwrap();
    assert_eq!(heard(&mut c), [IAC, WONT, 31]);
    c.write_all(&[IAC, SB, TERMINAL_TYPE, SEND, IAC, SE, b'%']).unwrap();
    assert_eq!(&heard::<15>(&mut c), b"\xFF\xFA\x18\x00DEC-VT220\xFF\xF0");
    assert_eq!(shown(&output, 1), b"%");
    hears_no_more(c);
}

#[test]
fn a_telnet_port_without_a_terminal_type_offers_and_gives_none() {
    let (mut c, _keys, _output) = session(Protocol::Telnet, "");
    assert_eq!(heard(&mut c), [IAC, WILL, SUPPRESS_GO_AHEAD, IAC, DO, SUPPRESS_GO_AHEAD, IAC, DO, ECHO]);
    c.write_all(&[IAC, DO, TERMINAL_TYPE, IAC, SB, TERMINAL_TYPE, SEND, IAC, SE]).unwrap();
    assert_eq!(heard(&mut c), [IAC, WONT, TERMINAL_TYPE]);
    hears_no_more(c);
}

#[test]
fn an_automatic_port_says_nothing_first_and_gives_its_terminal_type_to_a_host_that_speaks_telnet() {
    let (mut c, keys, _output) = session(Protocol::Automatic, "VT220");
    keys.send(b'\r').unwrap();
    keys.send(IAC).unwrap();
    assert_eq!(heard(&mut c), [b'\r', IAC], "raw until the host sends a command");
    c.write_all(&[IAC, DO, TERMINAL_TYPE]).unwrap();
    assert_eq!(heard(&mut c), [IAC, WILL, TERMINAL_TYPE]);
    // Asked twice, it is the last of a list of one (RFC 1091).
    for _ in 0..2 {
        c.write_all(&[IAC, SB, TERMINAL_TYPE, SEND, IAC, SE]).unwrap();
        assert_eq!(&heard::<11>(&mut c), b"\xFF\xFA\x18\x00VT220\xFF\xF0");
    }
    keys.send(b'\r').unwrap();
    assert_eq!(heard(&mut c), [b'\r', 0]);
    hears_no_more(c);
}

#[test]
fn a_host_that_turns_echo_off_and_on_is_answered_each_time_and_repeats_are_not() {
    let mut t = Telnet::new("");
    let mut said = |verb| t.filter(&[IAC, verb, ECHO]).1;
    assert_eq!(said(WILL), [IAC, DO, ECHO]);
    assert!(said(WILL).is_empty());
    assert_eq!(said(WONT), [IAC, DONT, ECHO]);
    assert!(said(WONT).is_empty());
    assert_eq!(said(WILL), [IAC, DO, ECHO]);
}

#[test]
fn a_terminal_type_is_up_to_forty_characters_without_spaces() {
    for good in ["", "DEC-VT220", "xterm-256color", "vt100+", &"A".repeat(40)] {
        assert!(terminal_type_fits(good), "{good}");
    }
    for bad in ["VT 220", "vt\u{e9}", "VT\r", &"A".repeat(41)] {
        assert!(!terminal_type_fits(bad), "{bad:?}");
    }
}

#[test]
fn an_unreachable_host_is_reported_and_the_session_ends() {
    let (_keys, key_rx) = std::sync::mpsc::channel();
    let (out, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
    bridge(&port("Vax", 1, "127.0.0.1:1"), known::Known::default(), key_rx, out, Arc::default(), crate::cms::Tap::default());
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

#[test]
fn a_private_key_another_secret_sealed_is_told_as_unreadable_and_kept() {
    let d = std::env::temp_dir().join(format!("drongo-ecs-unreadable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let pem = ssh::PrivateKey::Pem(ssh::test_ed25519_pem());
    let p = Port { protocol: Protocol::Ssh, ssh_key: pem.clone(), ..port("Vax:Drongo:Xerox", 1, "vax") };
    Ports::open(&d, test_sealer()).unwrap().put(None, &p).unwrap();
    let other = Ports::open(&d, Arc::new(crate::prefix::Sealer::from_key([8; 32]))).unwrap();
    let read = other.port(&p.name).unwrap().unwrap();
    assert_eq!(read.ssh_key.state(), "unreadable");
    // Changing something else does not lose it.
    other.put(Some(&p.name), &Port { description: "VAX 2".into(), ..read }).unwrap();
    drop(other);
    assert_eq!(Ports::open(&d, test_sealer()).unwrap().port(&p.name).unwrap().unwrap().ssh_key, pem);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_ssh_hosts_key_is_kept_until_it_is_forgotten_or_no_port_reaches_the_host() {
    let d = std::env::temp_dir().join(format!("drongo-ecs-host-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let ports = Ports::open(&d, test_sealer()).unwrap();
    let p = Port { protocol: Protocol::Ssh, ..port("Vax:Drongo:Xerox", 1, "VAX") };
    let k = known::HostKey { key: "ssh-ed25519 AAAA".into(), fingerprint: "SHA256:1".into() };
    ports.put(None, &p).unwrap();
    assert_eq!(ports.host_key(&p), None);
    ports.learn_host_key("vax:22", &k).unwrap();
    assert_eq!(ports.host_key(&p), Some(k.clone()), "the same host, however it is written");
    ports.learn_host_key("vax", &known::HostKey { fingerprint: "SHA256:2".into(), ..k.clone() }).unwrap();
    assert_eq!(ports.host_key(&p), Some(k.clone()), "a key is not replaced by another");
    ports.forget_host_key(&p).unwrap();
    assert_eq!(ports.host_key(&p), None);
    ports.learn_host_key("vax", &k).unwrap();
    ports.put(Some(&p.name), &Port { host: "sun".into(), ..p.clone() }).unwrap();
    ports.put(Some(&p.name), &p).unwrap();
    assert_eq!(ports.host_key(&p), None);
    let _ = std::fs::remove_dir_all(&d);
}
