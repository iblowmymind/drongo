use super::*;

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("drongo-rbs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap()
}

fn melrose() -> Partner {
    Partner {
        name: "Melrose".into(),
        description: "2770/2780/3780 document interchange".into(),
        modified: 543_000_000,
        file_service: "FS:Calif:USA".into(),
        submission: "Input Bin".into(),
        check: 1,
        output: "Output Bin".into(),
        usage: LineUsage::AutomaticDialing,
        hours: Some((18 * 60, 7 * 60 + 15)),
        recreate: (5, 15),
        inactivity: Some(60),
        phone: "127*0*0*1*3780".into(),
        ids: Some(("TID".into(), "USID".into())),
        station: StationType::Secondary,
        device: Device::D3780,
        peer: Peer::Mainframe,
        spooler: Spooler::Jes,
        signon: Some(("/*SIGNON REMOTE23".into(), "/*SIGNOFF".into())),
        bid: Bid::WackAck,
        block: 512,
        interpretation: Interpretation { default: Interp::Uninterpreted, file_type: FileType::Text, dcn: Some((Interp::Wp, Interp::Xns)), etx: false },
        default_option: true,
    }
}

#[test]
fn a_partner_is_kept_and_read_back_whole() {
    let p = melrose();
    assert_eq!(Partner::parse(&p.text()), p);
    let mut q = Partner { name: "Hawthorne".into(), ..Partner::default() };
    q.interpretation.file_type = FileType::User(4353);
    assert_eq!(Partner::parse(&q.text()), q);
}

#[test]
fn a_damaged_partner_takes_defaults_for_what_is_wrong() {
    let p = Partner::parse("name=X\ncheck=99\nusage=17\nblock=1\ninactivity=3\nhoursStart=2000\nhoursEnd=5\ninterpretation=x\n");
    assert_eq!(p.name, "X");
    assert_eq!(p.check, 1);
    assert_eq!(p.usage, LineUsage::Dedicated);
    assert_eq!(p.block, 512);
    assert_eq!(p.inactivity, None);
    assert_eq!(p.hours, None);
    assert_eq!(p.interpretation.default, Interp::Dp);
}

#[test]
fn only_one_partner_is_the_default_partner() {
    let s = store("default");
    let a = Partner { name: "Hawthorne".into(), default_option: true, ..Partner::default() };
    s.put_partner(None, &a).unwrap();
    s.put_partner(None, &melrose()).unwrap();
    let v = s.partners();
    assert_eq!(v.iter().map(|p| (p.name.as_str(), p.default_option)).collect::<Vec<_>>(), vec![("Hawthorne", false), ("Melrose", true)]);
    let renamed = Partner { name: "Colorado".into(), ..melrose() };
    s.put_partner(Some("Melrose"), &renamed).unwrap();
    assert!(s.partner("Melrose").is_none());
    assert_eq!(s.partners().len(), 2);
    assert!(s.delete_partner("colorado").unwrap());
    assert_eq!(s.partners().len(), 1);
}

#[test]
fn the_port_and_name_are_kept() {
    let s = store("port");
    assert!(s.port().is_none() && s.name().is_none());
    let p = Port { name: "RBSport".into(), description: "2780 document interchange".into(), duplex: Duplex::Half, autodialer: true, speed: Speed::B4800, autostart: true, address: "127.0.0.1:3780".into() };
    s.set_port(Some(&p)).unwrap();
    assert_eq!(s.port(), Some(p));
    s.set_port(None).unwrap();
    assert!(s.port().is_none());
    s.set_name("Pasadena:Calif:USA", "Western region RBS").unwrap();
    assert_eq!(s.name(), Some(("Pasadena:Calif:USA".into(), "Western region RBS".into())));
}

#[test]
fn hours_of_operation_may_run_past_midnight() {
    let h = Some((18 * 60, 7 * 60 + 15));
    assert!(within(h, 23 * 60));
    assert!(within(h, 60));
    assert!(!within(h, 12 * 60));
    assert!(!within(h, 7 * 60 + 15));
    assert!(within(Some((9 * 60, 17 * 60)), 12 * 60));
    assert!(within(None, 0));
    assert_eq!(parse_time("07:15"), Some(435));
    assert_eq!(parse_time("24:00"), None);
    assert_eq!(show_time(435), "7:15");
}

#[test]
fn statistics_since_a_reset_count_only_what_followed_it() {
    let s = store("stats");
    s.starting(1000);
    s.stats().counts.jobs_sent = 3;
    let (c, _) = s.statistics(true, true, 2000);
    assert_eq!(c.jobs_sent, 3);
    s.stats().counts.jobs_sent = 5;
    let (c, st) = s.statistics(true, false, 3000);
    assert_eq!(c.jobs_sent, 2);
    assert_eq!(st.reset_at, 2000);
    let (c, _) = s.statistics(false, false, 3000);
    assert_eq!(c.jobs_sent, 5);
}
