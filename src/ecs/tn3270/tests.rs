use super::*;

#[test]
fn the_reader_agrees_to_tn3270_options_says_its_terminal_type_and_takes_records_out() {
    let mut r = Reader::default();
    // DO TERMINAL-TYPE, then SB TERMINAL-TYPE SEND SE.
    let (records, answer) = r.feed(&[IAC, DO, TERMINAL_TYPE, IAC, SB, TERMINAL_TYPE, SEND, IAC, SE]);
    assert!(records.is_empty());
    let mut want = vec![IAC, WILL, TERMINAL_TYPE, IAC, SB, TERMINAL_TYPE, IS];
    want.extend(b"IBM-3278-2");
    want.extend([IAC, SE]);
    assert_eq!(answer, want);
    // EOR and BINARY both ways are agreed to; anything else refused.
    let (_, answer) = r.feed(&[IAC, DO, END_OF_RECORD, IAC, WILL, END_OF_RECORD, IAC, DO, BINARY, IAC, WILL, BINARY, IAC, DO, 40, IAC, WILL, 1]);
    assert_eq!(answer, [IAC, WILL, END_OF_RECORD, IAC, DO, END_OF_RECORD, IAC, WILL, BINARY, IAC, DO, BINARY, IAC, WONT, 40, IAC, DONT, 1]);
    // An Erase/Write record split over two reads, with a doubled IAC in it.
    let (records, _) = r.feed(&[0xF5, 0xC3, IAC]);
    assert!(records.is_empty());
    let (records, _) = r.feed(&[IAC, 0x11, IAC, EOR, 0xF1]);
    assert_eq!(records, [vec![0xF5, 0xC3, 0xFF, 0x11]]);
}

#[test]
fn the_terminal_type_is_the_screen_the_workstation_can_show() {
    for (address, want) in [(0xFFFF, b"IBM-3278-2"), (0x0003, b"IBM-3278-2"), (0x05FF, b"IBM-3278-2"), (0x01FF, b"IBM-3278-3"), (0x0200, b"IBM-3278-4"), (0x03FF, b"IBM-3278-5"), (0x04FF, b"IBM-3278-1")] {
        let (_, answer) = Reader::new(Screen::of(address)).feed(&[IAC, SB, TERMINAL_TYPE, SEND, IAC, SE]);
        assert_eq!(answer[4..14], want[..], "{address:#x}");
    }
}

#[test]
fn a_record_to_the_server_doubles_iac_and_ends_with_eor() {
    assert_eq!(record(&[0x7D, 0xFF, 0x40]), [0x7D, 0xFF, 0xFF, 0x40, IAC, EOR]);
}

#[test]
fn a_session_carries_records_both_ways_and_ends_when_stopped() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let (keys, records) = std::sync::mpsc::channel();
    let (out, from_host) = std::sync::mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let t = std::thread::spawn(move || bridge(&addr, Screen::default(), Link::Bsc, records, out, stop2, Arc::default(), crate::cms::Tap::default()));
    let (mut c, _) = l.accept().unwrap();
    c.write_all(&[IAC, DO, END_OF_RECORD, 0xF5, 0xC3, IAC, EOR]).unwrap();
    assert_eq!(from_host.recv_timeout(Duration::from_secs(3)).unwrap(), [ESC, 0xF5, 0xC3]);
    let mut b = [0u8; 3];
    c.read_exact(&mut b).unwrap();
    assert_eq!(b, [IAC, WILL, END_OF_RECORD]);
    keys.send(vec![0x7D, 0x40, 0x40]).unwrap();
    let mut b = [0u8; 5];
    c.read_exact(&mut b).unwrap();
    assert_eq!(b, [0x7D, 0x40, 0x40, IAC, EOR]);
    stop.store(true, Ordering::Relaxed);
    t.join().unwrap();
    assert!(from_host.recv_timeout(Duration::from_millis(100)).is_err(), "the session is over");
}

#[test]
fn a_command_goes_with_its_remote_code_after_esc_on_a_bsc_link() {
    assert_eq!(command(Link::Bsc, vec![0xF5, 0xC3, 0x05]), [ESC, 0xF5, 0xC3, 0x05]);
    assert_eq!(command(Link::Bsc, vec![0x05, 0xC3]), [ESC, 0xF5, 0xC3]);
    assert_eq!(command(Link::Bsc, vec![0x01]), [ESC, 0xF1]);
    // An SNA session's command has no ESC.
    assert_eq!(command(Link::Sdlc, vec![0x05, 0xC3]), [0xF5, 0xC3]);
    assert_eq!(command(Link::SdlcVersion2, vec![0x05, 0xC3]), [ESC, 0xF5, 0xC3]);
}
