use super::*;

/// A folder removed when the test is done.
struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn monitor() -> (Dir, Monitor) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("drongo-sms-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let m = Monitor::open(&d).unwrap();
    (Dir(d), m)
}

fn watched(name: &str) -> Watched {
    Watched { name: name.into(), net: 1510, host: [0, 0, 0xAA, 0, 0, 0x86], rate: 15 }
}

const LARK: &str = "Lark:Dunnock:Xerox";

fn at(t: i64) -> String {
    crate::exec::format::local_date(t)
}

#[test]
fn a_server_is_not_sure_after_a_missed_poll_and_down_after_the_next() {
    let (_d, m) = monitor();
    let w = watched(LARK);
    m.add(&w).unwrap();
    assert_eq!(m.polled(&w, Some(0), 60), None, "the first answer is nothing to tell of");
    assert_eq!(m.polled(&w, None, 960), None);
    assert_eq!(m.record(LARK).unwrap().health, Health::NotSure);
    let down = m.polled(&w, None, 1260).unwrap();
    assert_eq!(down.short(), format!("{LARK} is unavailable."));
    assert_eq!(down.long(), format!("{LARK} became unavailable some time between {} and {}.", at(60), at(1260)));
    let back = m.polled(&w, Some(0), 2160).unwrap();
    assert_eq!(back.short(), format!("{LARK} is available."));
    assert_eq!(back.long(), format!("{LARK} became available with same restart time. Server was temporarily not responding to monitor."));
    let r = m.record(LARK).unwrap();
    assert_eq!(r.up_down_count, 1, "going down counts and coming back doesn't");
    assert_eq!((r.up_time, r.down_time), (60, 2100), "up since its start as first polled, down since it last answered");
}

#[test]
fn a_restart_is_told_whether_or_not_the_server_was_seen_down() {
    let (_d, m) = monitor();
    let w = watched(LARK);
    m.polled(&w, Some(0), 1000);
    let restarted = m.polled(&w, Some(1500), 1900).unwrap();
    assert_eq!(restarted.long(), format!("{LARK} was unavailable between {} and {}.", at(1000), at(1500)));
    let r = m.record(LARK).unwrap();
    assert_eq!((r.up_down_count, r.up_time, r.down_time), (1, 1400, 500));
    m.polled(&w, None, 2800);
    m.polled(&w, None, 3100);
    let back = m.polled(&w, Some(3500), 4000).unwrap();
    assert_eq!(back.long(), format!("{LARK} became available with restart time: {}.", at(3500)));
    let r = m.record(LARK).unwrap();
    assert_eq!((r.up_down_count, r.up_time, r.down_time), (2, 1900, 2100), "down from its last answer to its restart, up from then");
}

#[test]
fn the_mail_gives_the_servers_statistics_under_what_happened() {
    let w = watched(LARK);
    let mut r = Record::default();
    r.polled(Some(0), 3600);
    r.polled(None, 7200);
    let news = r.polled(None, 7500).unwrap();
    let c = Change { server: w, news, record: r };
    let text = c.text();
    let lines: Vec<&str> = text.split('\r').collect();
    assert_eq!(lines[0], c.long());
    assert_eq!(lines[1], format!("[{LARK} (Net 1-510,  Processor {})]", crate::exec::format::processor([0, 0, 0xAA, 0, 0, 0x86])));
    let want = [
        format!("Monitoring session start time: {}", at(3600)),
        "Sampling rate (in minutes): 15".into(),
        "Server state: not responding".into(),
        "Down time: 1 hours, 5 minutes".into(),
        "Up-down count: 1".into(),
        "Total up time: 1 hours, 0 minutes".into(),
        "Total down time: 1 hours, 5 minutes".into(),
        format!("Last response: {}", at(3600)),
        format!("Last checked: {}", at(7500)),
        format!("Last restart: {}", at(0)),
    ];
    for (line, want) in lines[2..12].iter().zip(want) {
        assert_eq!(*line, format!("    {want}"));
    }
    let never = notice::statistics(&c.server, &Record::default());
    assert_eq!(never[0], "Monitoring session start time: XXX");
    assert_eq!(never[3], "Down time: since session started");
}

#[test]
fn a_server_is_due_when_its_sampling_period_has_passed_and_after_five_minutes_when_not_sure() {
    let (_d, m) = monitor();
    let w = watched(LARK);
    m.add(&w).unwrap();
    assert_eq!(m.due(0).len(), 1, "never polled");
    m.polled(&w, Some(0), 0);
    assert!(m.due(899).is_empty());
    assert_eq!(m.due(900).len(), 1);
    m.polled(&w, None, 900);
    assert!(m.due(1199).is_empty());
    assert_eq!(m.due(1200).len(), 1, "not sure yet");
    m.set_rate(LARK, 0).unwrap();
    assert_eq!(m.server("lark:dunnock:xerox").unwrap().rate, 15, "a rate is at least 15 minutes");
}

#[test]
fn a_backup_restores_the_servers_and_their_users() {
    let (_d, m) = monitor();
    assert!(m.add(&watched(LARK)).unwrap());
    assert!(!m.add(&watched("lark:Dunnock:Xerox")).unwrap(), "monitored already");
    m.add_notification(&Notification { server: "Lark:Dunnock:Xerox".into(), user: "Ann Admin:Dunnock:Xerox".into(), workstation: None }).unwrap();
    m.add_notification(&Notification { server: LARK.into(), user: "Bob:Dunnock:Xerox".into(), workstation: Some(Workstation { name: "Daybreak:Dunnock:Xerox".into(), net: 1, host: [0, 0, 0xAA, 0, 0, 9] }) }).unwrap();
    let saved = m.backup().unwrap();
    let (_e, other) = monitor();
    other.restore(&saved).unwrap();
    assert_eq!(other.servers().unwrap(), m.servers().unwrap());
    assert_eq!(other.notifications(LARK).unwrap(), m.notifications(LARK).unwrap());
    assert_eq!(other.notifications(LARK).unwrap()[1].workstation.as_ref().map(|w| w.net), Some(1));
    assert!(other.restore(b"nonsense").is_err());
    assert_eq!(other.servers().unwrap().len(), 1, "a bad backup changes nothing");
}

#[test]
fn removing_a_server_removes_its_users() {
    let (_d, m) = monitor();
    m.add(&watched(LARK)).unwrap();
    m.add_notification(&Notification { server: "Lark:Dunnock:Xerox".into(), user: "Ann Admin:Dunnock:Xerox".into(), workstation: None }).unwrap();
    assert!(m.remove("Lark:Dunnock:Xerox").unwrap());
    assert!(m.notifications("Lark:Dunnock:Xerox").unwrap().is_empty());
    assert!(!m.remove("Lark:Dunnock:Xerox").unwrap());
}

#[test]
fn a_first_poll_that_goes_unanswered_is_not_responding_and_a_miss_after_an_answer_not_sure_yet() {
    assert_eq!(Health::Unknown.next(false), Health::NotResponding);
    assert_eq!(Health::Responding.next(false), Health::NotSure);
    assert_eq!(Health::NotSure.next(false), Health::NotResponding);
    assert_eq!(Health::NotResponding.next(true), Health::Responding);
}
