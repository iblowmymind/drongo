use super::*;
use serde_json::json;

#[test]
fn every_state_drongo_sends_parses_to_its_variant() {
    let s: Vec<Service> = parse("services.list", json!([
        {"name": "File Service", "acronym": "FS", "active": true, "state": "started"},
        {"name": "Mail Service", "acronym": "MS", "active": false, "state": "not run"},
        {"name": "Boot Service", "acronym": "BS", "active": true, "state": "stopped"}])).unwrap();
    assert_eq!(s.iter().map(|s| s.state).collect::<Vec<_>>(), vec![RunState::Started, RunState::NotRun, RunState::Stopped]);
    let p: Switch = parse("x", json!({"state": "stopped", "by": "blue", "reason": "toner"})).unwrap();
    assert_eq!(p, Switch::Stopped { by: "blue".into(), reason: "toner".into() });
    let c: CircuitState = parse("x", json!({"state": "up", "router": "R", "address": "a", "network": 7})).unwrap();
    assert!(matches!(c, CircuitState::Up { network: 7, .. }));
    let k: Kind = parse("x", json!({"type": "number", "min": 1, "max": 4294967294u64})).unwrap();
    assert_eq!(k, Kind::Number { min: 1, max: 4294967294 });
    let j: JobStatus = parse("x", json!("Completed with warnings")).unwrap();
    assert_eq!(j, JobStatus::CompletedWithWarnings);
    let p: Property = parse("x", json!({"property": 4, "type": "group", "members": ["a:b:c"]})).unwrap();
    assert_eq!(p.number(), 4);
}

/// A user with a mailbox has an item that is not a string (mailboxes, 31),
/// whose text Drongo sends as null; the object must still be shown.
#[test]
fn an_object_with_an_item_that_is_not_a_string_parses() {
    let o: ChObject = parse("chs.object", json!({
        "name": "Blue:Home:Chaos", "kind": "User", "description": "Blue", "home": null, "memberOf": [], "aliases": [], "password": true,
        "properties": [{"property": 31, "type": "item", "words": [12345, 6789, 1, 5], "text": null}]})).unwrap();
    assert_eq!(o.properties[0], Property::Item { property: 31, words: vec![12345, 6789, 1, 5], text: String::new() });
}

#[test]
fn something_unexpected_is_an_error_that_names_the_method() {
    let e = parse::<Vec<Service>>("services.list", json!([{"name": 1}])).unwrap_err();
    assert!(e.starts_with("services.list:"), "{e}");
}

#[test]
fn rights_read_as_filing_names_them() {
    assert_eq!(Rights(31).text(), "All");
    assert_eq!(Rights(1 | 8).text(), "Read, Add");
    assert_eq!(Rights(0).text(), "None");
}

#[test]
fn a_stations_boot_requests_are_those_of_its_processor_number_or_its_pup_address() {
    let station = |processor: Option<&str>, address: Option<&str>| Station { id: 1, peer: "10.0.0.2:4000".into(), protocol: None, processor: processor.map(Into::into), address: address.map(Into::into), name: None, boot: None };
    let request = |xns, from: &str| BootRequest { first: 1, last: 2, count: 1, from: from.into(), name: None, xns, number: 0o10, file: None, result: BootResult::Sent };
    let (dove, alto) = (station(Some("02-60-8C-01-02-03"), None), station(None, Some("5#146#")));
    assert!(dove.asked(&request(true, "02-60-8C-01-02-03")) && !dove.asked(&request(true, "02-60-8C-01-02-04")));
    assert!(alto.asked(&request(false, "5#146#")) && !alto.asked(&request(false, "5#147#")) && !alto.asked(&request(true, "02-60-8C-01-02-03")) && !dove.asked(&request(false, "5#146#")));
    assert!(!station(None, None).asked(&request(false, "5#146#")), "one that has said nothing");
}
