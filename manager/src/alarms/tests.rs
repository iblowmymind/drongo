use super::*;
use crate::model::*;

fn printer(printing: Switch, pending: u64) -> Printer {
    Printer { name: "Raven".into(), queuing: Switch::Started, printing, power: Power::Full, settings: PrinterSettings::default(), directory: None, target: None, sizes: Vec::new(), families: Vec::new(), pending, oldest: None }
}

#[test]
fn a_stopped_printer_and_a_long_queue_raise_alarms_and_a_healthy_server_none() {
    let rules = Rules::default();
    let healthy = Snapshot { printers: Some(vec![printer(Switch::Started, 0)]), ..Snapshot::default() };
    assert_eq!(conditions(&Link::Online, Some(&healthy), &rules), vec![]);
    let sick = Snapshot { printers: Some(vec![printer(Switch::Stopped { by: "blue".into(), reason: "toner".into() }, 25)]), ..Snapshot::default() };
    let c = conditions(&Link::Online, Some(&sick), &rules);
    assert_eq!(c.iter().map(|c| (c.key.as_str(), c.severity)).collect::<Vec<_>>(), vec![("print.printing:Raven", Severity::Major), ("print.queue:Raven", Severity::Warning)]);
    assert_eq!(c[0].text, "Printing stopped by blue: toner");
}

#[test]
fn an_active_service_that_is_not_started_is_major_and_an_inactive_one_is_fine() {
    let s = Snapshot {
        services: vec![
            Service { name: "Mail Service".into(), acronym: "MS".into(), active: true, state: RunState::Stopped },
            Service { name: "Internetwork Routing Service".into(), acronym: "IRS".into(), active: false, state: RunState::NotRun },
        ],
        ..Snapshot::default()
    };
    let c = conditions(&Link::Online, Some(&s), &Rules::default());
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].key.as_str(), c[0].severity), ("service:MS", Severity::Major));
}

#[test]
fn an_unreachable_server_is_major() {
    let c = conditions(&Link::Unreachable("refused".into()), None, &Rules::default());
    assert_eq!(c[0].severity, Severity::Major);
}

#[test]
fn an_alarm_keeps_its_start_and_acknowledgement_until_it_clears() {
    let mut b = Book::default();
    let cond = |text: &str| Condition { key: "k".into(), severity: Severity::Major, source: "s".into(), text: text.into() };
    b.update("A", 10, vec![cond("one")]);
    b.acknowledge("A", "k", 15);
    b.acknowledge("A", "k", 17);
    b.update("A", 20, vec![cond("two")]);
    let open = b.open();
    assert_eq!((open[0].since, open[0].acknowledged, open[0].condition.text.as_str()), (10, Some(15), "two"));
    assert!(b.counts().is_empty(), "acknowledged alarms are not counted");
    b.update("B", 25, vec![cond("other server")]);
    b.update("A", 30, vec![]);
    assert_eq!(b.open().len(), 1, "B's alarm stays when A's clears");
    assert_eq!(b.cleared.len(), 1);
    assert_eq!(b.cleared[0].1, 30);
}

#[test]
fn a_server_on_another_api_version_warns_and_a_new_one_asks_to_be_set_up() {
    let other = Snapshot { version: Some(crate::model::Version { drongo: "9.0".into(), api: crate::model::API_VERSION + 1 }), ..Snapshot::default() };
    let c = conditions(&Link::Online, Some(&other), &Rules::default());
    assert!(c.iter().any(|c| c.key == "api" && c.severity == Severity::Warning));
    let same = Snapshot { version: Some(crate::model::Version { drongo: "0.1".into(), api: crate::model::API_VERSION }), ..Snapshot::default() };
    assert!(conditions(&Link::Online, Some(&same), &Rules::default()).is_empty());
    let c = conditions(&Link::NotSetUp, None, &Rules::default());
    assert!(c.iter().any(|c| c.key == "setup" || c.text == "Not set up"));
}

#[test]
fn offline_volumes_are_counted_in_one_alarm_of_the_file_service() {
    let volume = |name: &str, state| Volume { name: format!("{name}:PARC:Xerox"), state, description: None, drawers: 0, filling: vec![] };
    let s = Snapshot { volumes: Some(vec![volume("One", VolumeState::Online), volume("Two", VolumeState::Closed), volume("Three", VolumeState::Open)]), ..Snapshot::default() };
    let c = conditions(&Link::Online, Some(&s), &Rules::default());
    assert_eq!(c.iter().map(|c| (c.key.as_str(), c.text.as_str())).collect::<Vec<_>>(), [("fs.volumes", "2 of 3 volumes offline")]);
    assert_eq!(c[0].service(), Some("FS"));
}

#[test]
fn databases_raise_alarms_only_for_damage_and_backups_that_keep_failing() {
    use crate::model::{DamagedDatabase, DatabaseStatus, MendedDatabase, Unsaved};
    let of = |d: DatabaseStatus| Snapshot { databases: Some(d), ..Snapshot::default() };
    assert!(conditions(&Link::Online, Some(&of(DatabaseStatus::default())), &Rules::default()).is_empty());
    let damaged = |path: &str, copy, waits| DamagedDatabase { title: path.into(), path: path.into(), copy, waits };
    let s = of(DatabaseStatus {
        damaged: vec![damaged("a", Some(1), false), damaged("b", Some(1), true), damaged("c", None, false)],
        unsaved: Some(Unsaved { why: "disk full".into(), last: None }),
        mended: vec![MendedDatabase { title: "d".into(), path: "d".into(), copy: 1 }],
    });
    let c = conditions(&Link::Online, Some(&s), &Rules::default());
    let seen: Vec<_> = c.iter().map(|c| (c.source.as_str(), c.severity, c.restorable(&s).is_some())).collect();
    assert_eq!(seen, [("a", Severity::Critical, true), ("b", Severity::Critical, false), ("c", Severity::Critical, false), ("Server", Severity::Major, false), ("d", Severity::Warning, false)]);
    assert_eq!(c[3].text, "Databases not backed up: disk full");
}
