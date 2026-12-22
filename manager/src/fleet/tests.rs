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
fn gauges_sum_what_the_dashboard_graphs() {
    let s = Snapshot {
        printers: Some(vec![
            Printer { name: "A".into(), queuing: Switch::Started, printing: Switch::Started, power: Power::Full, settings: PrinterSettings::default(), directory: None, target: None, sizes: Vec::new(), families: Vec::new(), pending: 2, oldest: None },
            Printer { name: "B".into(), queuing: Switch::Started, printing: Switch::Started, power: Power::Full, settings: PrinterSettings::default(), directory: None, target: None, sizes: Vec::new(), families: Vec::new(), pending: 3, oldest: None },
        ]),
        ..Snapshot::default()
    };
    let g = s.gauges();
    assert_eq!(g.get("print.pending"), Some(&5.));
    assert_eq!(g.get("mail.messages"), None, "what was not polled is not zero");
}
