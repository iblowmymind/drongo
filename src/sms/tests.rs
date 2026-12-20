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
    Watched { name: name.into(), net: 1510, host: [0, 0, 0xAA, 0, 0, 0x86], rate: 5 }
}

#[test]
fn a_server_is_not_sure_after_a_missed_poll_and_down_after_the_next() {
    let (_d, m) = monitor();
    m.add(&watched("Lark:Dunnock:Xerox"), 0).unwrap();
    assert_eq!(m.polled("Lark:Dunnock:Xerox", Some(0), 60), None, "the first answer is no change to tell of");
    assert_eq!(m.polled("Lark:Dunnock:Xerox", None, 360), None);
    assert_eq!(m.record("Lark:Dunnock:Xerox").unwrap().health, Health::NotSure);
    let down = m.polled("Lark:Dunnock:Xerox", None, 660).unwrap();
    assert!(!down.up);
    let back = m.polled("Lark:Dunnock:Xerox", Some(0), 960).unwrap();
    assert!(back.up);
    let r = m.record("Lark:Dunnock:Xerox").unwrap();
    assert_eq!(r.up_down_count, 2);
    assert_eq!(r.totals(960), (600, 300), "up from 60 to 660, down from 660 to 960");
}

#[test]
fn a_server_is_due_when_its_sampling_period_has_passed() {
    let (_d, m) = monitor();
    m.add(&watched("Lark:Dunnock:Xerox"), 0).unwrap();
    assert_eq!(m.due(0).len(), 1, "never polled");
    m.polled("Lark:Dunnock:Xerox", Some(0), 0);
    assert!(m.due(299).is_empty());
    assert_eq!(m.due(300).len(), 1);
    m.set_rate("Lark:Dunnock:Xerox", 0).unwrap();
    assert_eq!(m.server("lark:dunnock:xerox").unwrap().rate, 1, "a rate is at least a minute");
}

#[test]
fn a_backup_restores_the_servers_and_their_users() {
    let (_d, m) = monitor();
    assert!(m.add(&watched("Lark:Dunnock:Xerox"), 0).unwrap());
    assert!(!m.add(&watched("lark:Dunnock:Xerox"), 0).unwrap(), "monitored already");
    m.add_notification(&Notification { server: "Lark:Dunnock:Xerox".into(), user: "Ann Admin:Dunnock:Xerox".into(), workstation: String::new() }).unwrap();
    let saved = m.backup().unwrap();
    let (_e, other) = monitor();
    other.restore(&saved, 10).unwrap();
    assert_eq!(other.servers().unwrap(), m.servers().unwrap());
    assert_eq!(other.notifications("Lark:Dunnock:Xerox").unwrap().len(), 1);
    assert!(other.restore(b"nonsense", 10).is_err());
    assert_eq!(other.servers().unwrap().len(), 1, "a bad backup changes nothing");
}

#[test]
fn removing_a_server_removes_its_users() {
    let (_d, m) = monitor();
    m.add(&watched("Lark:Dunnock:Xerox"), 0).unwrap();
    m.add_notification(&Notification { server: "Lark:Dunnock:Xerox".into(), user: "Ann Admin:Dunnock:Xerox".into(), workstation: String::new() }).unwrap();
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
