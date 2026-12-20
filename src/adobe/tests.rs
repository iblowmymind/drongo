use super::*;

/// The administrator's guide's example (2.3.4), its OCR slips mended.
pub const PERSONNEL: &str = r#"[SystemParams]
SystemName: "Personnel Records:Domain:Organization"
Host: "FS:Domain:Organization"
Directory: "PersonnelRecords/ARs"
Version: 1
NumberOfFields: 14

[Number]
Type: ARid

[Last Name]
Type: BoundedString
MaxLength: 30

[First Name]
Type: BoundedString
MaxLength: 15

[Middle Initial]
Type: BoundedString
MaxLength: 1

[SSN]
Type: Numeric

[Hire Date]
Type: DateTime

[Section]
Type: Enumerated
DependsOn: [field: NIL, item: NIL]
EnumeratedItem: [name: "Advanced Development", key: 1]
EnumeratedItem: [name: "Services Software", key: 2]
EnumeratedItem: [name: "System Software", key: 3]
EnumeratedItem: [name: "Workstation Software", key: 4]
EnumeratedItem: [name: Other, key: 5]

[Area]
Type: Enumerated
DependsOn: [field: Section, item: "Advanced Development"]
EnumeratedItem: [name: "Graphics & Printing", key: 11]
EnumeratedItem: [name: International, key: 12]

[Area]
Type: Enumerated
DependsOn: [field: Section, item: "Services Software"]
EnumeratedItem: [name: "Communication Services", key: 21]
EnumeratedItem: [name: Other, key: 24]

[Area]
Type: Enumerated
DependsOn: [field: Section, item: Other]
EnumeratedItem: [name: Other, key: 51]

[Current Status]
Type: Enumerated
DependsOn: [field: NIL, item: NIL]
EnumeratedItem: [name: Active, key: 61]
EnumeratedItem: [name: Retired, key: 62]

[Job Title]
Type: BoundedString
MaxLength: 40

[Grade]
Type: Numeric

[Other Notes]
Type: UnboundedString

[Edited-By]
Type: BoundedString
Max Length : 30
Default: [tool: submit, default: LoginName]
Default: [tool: edit, default: LoginName]

[Edit-Date]
Type: DateTime
Default: [tool: submit, default: CurrentTOD]
Default: [tool: edit, default: CurrentTOD]
"#;

#[test]
fn the_guides_personnel_records_description_parses_with_its_dependent_areas() {
    let d = parse_description(PERSONNEL).unwrap();
    assert_eq!((d.name.as_str(), d.host.as_str(), d.directory.as_str(), d.version), ("Personnel Records:Domain:Organization", "FS:Domain:Organization", "PersonnelRecords/ARs", 1));
    assert_eq!(d.fields.len(), 14);
    assert_eq!(d.fields[0].kind, Kind::ArId);
    assert_eq!(d.fields[1].kind, Kind::Bounded(30));
    let Kind::Enumerated { depends_on, possibilities } = &d.fields[7].kind else { panic!("Area is enumerated") };
    // Area depends on Section, the seventh field; each set is keyed by a
    // Section item.
    assert_eq!(*depends_on, 7);
    assert_eq!(possibilities.iter().map(|p| p.key).collect::<Vec<_>>(), [1, 2, 5]);
    assert_eq!(possibilities[1].items[0], Item { name: "Communication Services".into(), key: 21 });
    let edited = &d.fields[12];
    assert_eq!(edited.kind, Kind::Bounded(30));
    assert_eq!(edited.tools[Tool::Submit as usize], Info { default: "LoginName".into(), required: true, ..Info::default() });
    assert_eq!(edited.tools[Tool::Query as usize], Info::default());
    // Written out and read back, it is the same description.
    assert_eq!(parse_description(&render_description(&d)).unwrap(), d);
}

#[test]
fn a_bad_description_gets_the_parser_message_for_its_fault() {
    let fault = |from: &str, to: &str| parse_description(&PERSONNEL.replacen(from, to, 1)).unwrap_err();
    assert_eq!(parse_description("").unwrap_err(), "Error - Empty Description!");
    assert_eq!(fault("NumberOfFields: 14", "NumberOfFields: 13"), "Error - Not as many fields as described!");
    assert_eq!(fault("Type: ARid", "Type: Numeric"), "Error - No ARId field specified!");
    assert_eq!(fault("[SSN]\nType: Numeric", "[SSN]\nType: ARid"), "Error - More than one ARId field specified!");
    assert_eq!(fault("item: Other]", "item: Nobody]"), "Error - Dependent item not found for section Area");
    assert_eq!(fault("[Grade]", "[Job Title]"), "Error - Job Title is duplicated!");
    assert_eq!(fault("MaxLength: 40", "MaxLength: 600"), "Error - Missing or bad attribute value for Job Title");
    assert_eq!(fault("Type: UnboundedString", "Colour: Blue"), "Error - Missing or bad attribute  Other Notes");
    assert_eq!(fault("Type: UnboundedString\n", ""), "Error - Other Notes has an empty description!");
}

#[test]
fn an_ar_file_reads_and_writes_as_field_value_lines_with_quotes() {
    let text = b"Number: 7\rSubject: It's broken:\r badly\rStatus: Open\r";
    // A quote mark quotes the character after it.
    let quoted = b"Number: 7\rSubject: It''s broken:'\r badly\rStatus: Open\r";
    // An apostrophe not doubled quotes the letter after it.
    assert_eq!(parse_ar(text)[1], ("Subject".into(), "Its broken:".into()));
    let pairs = parse_ar(quoted);
    assert_eq!(pairs, [("Number".into(), "7".into()), ("Subject".into(), "It's broken:\r badly".into()), ("Status".into(), "Open".into())]);
    assert_eq!(parse_ar(&write_ar(&pairs)), pairs);
    assert_eq!(ar_file(42), "00042.AR");
}

#[test]
fn field_values_come_from_ar_text_by_the_fields_type() {
    let d = parse_description(PERSONNEL).unwrap();
    let kind = |i: usize| &d.fields[i].kind;
    assert_eq!(Value::parse(kind(1), "Smithsonian-Waterhouse-Jones-Barrington"), Some(Value::Bounded("Smithsonian-Waterhouse-Jones-B".into())));
    assert_eq!(Value::parse(kind(6), "services software"), Some(Value::Enumerated(2)));
    assert_eq!(Value::parse(kind(6), "NIL"), None);
    assert_eq!(Value::parse(kind(4), "12345"), Some(Value::Numeric(12345)));
    let t = Value::parse(kind(5), "6-Apr-87").unwrap();
    assert_eq!(Value::parse(kind(5), "6-Apr-87 00:00:00"), Some(t.clone()));
    assert_eq!(t.text(kind(5)), "6-Apr-87 00:00:00");
    assert_eq!(Value::Enumerated(62).text(kind(8)), "Retired");
    assert_eq!(Value::parse(kind(11), "unbounded strings have no accelerator"), None);
}

#[test]
fn update_times_and_lists_show_as_the_executive_writes_them() {
    assert_eq!(parse_clock("23:00"), Some(23 * 3600));
    assert_eq!(parse_clock("4:00:30"), Some(4 * 3600 + 30));
    assert_eq!(parse_clock("24:00"), None);
    assert_eq!(show_clock(22 * 3600), "22:00:00");
    assert_eq!(show_runs(&[4, 5, 6, 7, 50]), "4-7,50");
    assert_eq!(expand(&runs(&[1, 2, 9]), 10), [1, 2, 9]);
}

#[test]
fn a_system_keeps_its_parameters_accelerators_and_update_list() {
    let dir = std::env::temp_dir().join(format!("drongo-adobe-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::open(&dir).unwrap();
    let d = parse_description(PERSONNEL).unwrap();
    assert!(store.put(&d).unwrap());
    assert!(!store.put(&d).unwrap(), "a second system of the same name");
    // Found by its full name or its first part.
    let s = store.system("personnel records").unwrap();
    assert_eq!((s.version, s.next_submit, s.last_ar), (1, 1, 0));
    assert_eq!(s.fields, d.fields);
    assert_eq!(store.take_submit(&s.name).unwrap(), Some(1));
    assert_eq!(store.take_submit(&s.name).unwrap(), Some(2));
    store.set_location(&s.name, "FS2:Domain:Organization", "ARs").unwrap();
    let s = store.system(&s.name).unwrap();
    assert_eq!((s.host.as_str(), s.version), ("FS2:Domain:Organization", 2));

    // An AR announced and not completed goes on the update list after
    // five minutes; a completed one does not.
    store.about_to_store(&s.name, 1, 1000);
    store.about_to_store(&s.name, 2, 1000);
    store.completed(&s.name, 2).unwrap();
    store.lost_updates(1000 + LOST_UPDATE - 1).unwrap();
    assert!(store.update_list(&s.name).is_empty());
    store.lost_updates(1000 + LOST_UPDATE).unwrap();
    assert_eq!(store.update_list(&s.name), [1]);
    assert_eq!(store.system(&s.name).unwrap().last_ar, 2);

    store.set_value(&s.name, 1, "Last Name", Some(&Value::Bounded("Smith".into()))).unwrap();
    store.set_value(&s.name, 2, "last name", Some(&Value::Bounded("Jones".into()))).unwrap();
    assert_eq!(store.values(&s, "Last Name"), [(1, Value::Bounded("Smith".into())), (2, Value::Bounded("Jones".into()))]);
    let dump = store.dump_accelerators(&s);
    store.rename_values(&s.name, "Last Name", None).unwrap();
    assert!(store.values(&s, "Last Name").is_empty());
    store.load_accelerators(&s, &dump).unwrap();
    assert_eq!(store.value(&s, 2, "Last Name"), Some(Value::Bounded("Jones".into())));

    // The daily window may run past midnight, and runs once a day.
    store.set_time(&s.name, true, Some(23 * 3600)).unwrap();
    store.set_time(&s.name, false, Some(4 * 3600)).unwrap();
    let s = store.system(&s.name).unwrap();
    assert!(store.update_due(&s, 10, 3600) && !store.update_due(&s, 10, 12 * 3600));
    store.set_updated_day(&s.name, 10).unwrap();
    assert!(!store.update_due(&s, 10, 3600));
    store.destroy(&s.name).unwrap();
    assert!(store.systems().is_empty() && store.update_list(&s.name).is_empty());
}
