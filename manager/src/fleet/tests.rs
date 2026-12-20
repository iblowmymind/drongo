use super::*;

#[test]
fn metrics_are_flattened_to_service_dot_counter_at_any_depth() {
    let m = flatten_metrics(&json!({"fs": {"sessions": 3, "bytes": 10.5}, "print": {"pages": 2, "name": "x"}}));
    assert_eq!(m.get("fs.sessions"), Some(&3.));
    assert_eq!(m.get("fs.bytes"), Some(&10.5));
    assert_eq!(m.get("print.pages"), Some(&2.));
    assert_eq!(m.len(), 3, "a counter that is not a number is left out");
    let m = flatten_metrics(&json!({"print": {"Raven": {"printed": {"total": 4}}}, "executives": 1}));
    assert_eq!(m.get("print.Raven.printed.total"), Some(&4.));
    assert_eq!(m.get("executives"), Some(&1.));
}

#[test]
fn activity_never_shows_a_secret() {
    let r = redact(&json!({"name": "alice", "password": "hunter2", "port": {"newToken": "x"}}));
    assert_eq!(r, json!({"name": "alice", "password": "•••", "port": {"newToken": "•••"}}));
}

#[test]
fn gauges_sum_what_the_dashboard_graphs() {
    let s = Snapshot {
        printers: Some(vec![
            Printer { name: "A".into(), queuing: Switch::Started, printing: Switch::Started, paper: "Letter".into(), substitution: "Modern".into(), model: "4045".into(), banner: Some("set".into()), pending: 2 },
            Printer { name: "B".into(), queuing: Switch::Started, printing: Switch::Started, paper: "A4".into(), substitution: "Modern".into(), model: "4045".into(), banner: Some("set".into()), pending: 3 },
        ]),
        ..Snapshot::default()
    };
    let g = s.gauges();
    assert_eq!(g.get("print.pending"), Some(&5.));
    assert_eq!(g.get("mail.messages"), None, "what was not polled is not zero");
}

#[test]
fn activity_keeps_the_size_of_a_file_sent_not_its_contents() {
    let r = redact(&json!({"name": "Rubicon.boot", "data": "A".repeat(5000)}));
    assert_eq!(r["data"], "(5000 characters)");
    assert_eq!(r["name"], "Rubicon.boot");
}
