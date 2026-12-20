use super::*;

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("drongo-cms-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap()
}

#[test]
fn ascii_shows_control_characters_by_name_as_the_booklets_sample_log_does() {
    assert_eq!(shown(b"\r\n", Format::Ascii), "CRLF");
    assert_eq!(shown(b"Your name please: ", Format::Ascii), "Your name please: ");
    assert_eq!(shown(&[0x2c, 0x00, 0x02], Format::Hex), "2C0002");
    assert_eq!(shown(&[8, 255], Format::Octal), "010 377");
    // EBCDIC "A" and carriage return.
    assert_eq!(shown(&[0xc1, 0x0d], Format::Ebcdic), "ACR");
}

#[test]
fn a_profile_survives_storage_and_rejects_out_of_range_values() {
    let p = Profile { protocol: Protocol::Rs232c, bytes: 40, entries: 200, comment: "Checking out TTY monitoring".into(), format: Format::Ascii, line: 66, log_name: "TheGreatTTYLog".into(), remote: Some(Remote { dir: "(Paris-FS:)Logs".into(), max_logs: 5, every: 3 }), filed: 2, set_by: "Casey:Alpha:Xerox".into(), ..Profile::default() };
    assert_eq!(Profile::parse(&p.text()), p);
    let bad = Profile::parse("bytes=39\nentries=201\nformat=2\nprotocol=0\n");
    assert_eq!((bad.bytes, bad.entries, bad.format), (100, 100, Format::Hex), "SNA allows only HEX");
    assert_eq!(bad.log_name, "SNALog0");
}

#[test]
fn only_the_monitored_line_is_captured_and_close_transfers_share_an_entry() {
    let s = store("capture");
    s.set_profile(&Profile { bytes: 40, ..Profile::default() }).unwrap();
    s.capture(0, Dir::Get, b"before");
    assert_eq!(s.start_logging(Banner::default()), Ok(0));
    s.capture(3, Dir::Get, b"other line");
    s.capture(0, Dir::Get, b"l");
    s.capture(0, Dir::Get, b"og");
    std::thread::sleep(std::time::Duration::from_millis(40));
    s.capture(0, Dir::Put, &[b'x'; 50]);
    let log = s.log(0);
    assert_eq!(log.len(), 3, "{log:?}");
    assert_eq!((log[0].dir, log[0].data.as_slice()), (Dir::Get, &b"log"[..]));
    assert_eq!((log[1].dir, log[1].data.len(), log[2].data.len()), (Dir::Put, 40, 10), "entries hold at most the bytes per entry");
    assert!(log[1].after_ms >= 40);
    s.stop_logging();
    s.capture(0, Dir::Get, b"after");
    assert_eq!(s.log(0).len(), 3);
    assert_eq!(s.active(), Some((0, false)));
}

#[test]
fn logging_starts_in_the_working_log_not_last_used() {
    let s = store("alternate");
    assert_eq!(s.active(), None);
    assert_eq!(s.start_logging(Banner::default()), Ok(0));
    s.stop_logging();
    assert_eq!(s.start_logging(Banner::default()), Ok(1));
    assert_eq!(s.active(), Some((1, true)));
}

#[test]
fn sna_and_x25_monitoring_need_software_drongo_does_not_have() {
    let s = store("sna");
    s.set_profile(&Profile { protocol: Protocol::Sna, ..Profile::default() }).unwrap();
    assert_eq!(s.start_logging(Banner::default()), Err(NotStarted::SnaSoftware));
    s.set_profile(&Profile { protocol: Protocol::X25, ..Profile::default() }).unwrap();
    assert_eq!(s.start_logging(Banner::default()).map_err(NotStarted::text), Err("X25 software not loaded."));
}

#[test]
fn a_log_file_begins_with_the_banner_of_appendix_c() {
    let b = Banner { version: "V".into(), service: "Pesky-CMS:Alpha:Xerox".into(), server: "Pesky:Alpha:Xerox".into(), network: "0-667".into(), processor: "2-852-127-429".into(), port: "CIUPort CIU659-A3".into() };
    let p = Profile { comment: "Checking out TTY monitoring".into(), line: 66, set_by: "Casey:Alpha:Xerox".into(), ..Profile::default() };
    let t = render(&b, &p, &[Entry { after_ms: 724, dir: Dir::Put, data: b"\r\n".to_vec() }], Format::Ascii, "(Paris-FS:)Logs!TTYLog16-Sep-85 18:17:55");
    assert_eq!(
        t,
        format!("V\nPesky-CMS:Alpha:Xerox RS232C monitor log of:\n    Server Name: Pesky:Alpha:Xerox\n    Network: 0-667, Processor: 2-852-127-429\n    Hardware: Drongo ({} {})\n    Network Administrator: Casey:Alpha:Xerox\nFiled on: (Paris-FS:)Logs!TTYLog16-Sep-85 18:17:55\nChecking out TTY monitoring\nData Collected from RS232C CIUPort CIU659-A3, Line # 66\n[T + 724 mSec] RS232C Transducer Put[status = success] [length = 2] <CRLF>\n", std::env::consts::OS, std::env::consts::ARCH)
    );
}

#[test]
fn a_tapped_bisync_line_logs_what_is_sent_and_received() {
    struct Echo(Vec<u8>);
    impl crate::rbs::bsc::Line for Echo {
        fn send(&mut self, b: &[u8]) -> std::io::Result<()> {
            self.0.extend_from_slice(b);
            Ok(())
        }
        fn next(&mut self, _: std::time::Duration) -> std::io::Result<Option<u8>> {
            Ok((!self.0.is_empty()).then(|| self.0.remove(0)))
        }
    }
    let s = Arc::new(store("tapped"));
    s.start_logging(Banner::default()).unwrap();
    let mut inner = Echo(Vec::new());
    let mut line = TappedLine { inner: &mut inner, tap: Tap::new(s.clone(), LOCAL_LINE) };
    crate::rbs::bsc::Line::send(&mut line, &[0x2d]).unwrap();
    assert_eq!(crate::rbs::bsc::Line::next(&mut line, std::time::Duration::ZERO).unwrap(), Some(0x2d));
    let log = s.log(0);
    assert_eq!(log.iter().map(|e| (e.dir, e.data.clone())).collect::<Vec<_>>(), vec![(Dir::Put, vec![0x2d]), (Dir::Get, vec![0x2d])]);
}
