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
    assert_eq!((d.name.as_str(), d.host.as_str(), d.directory.as_str(), d.version), ("Personnel Records", "FS:Domain:Organization", "PersonnelRecords/ARs", 1));
    assert_eq!(d.fields.len(), 14);
    assert_eq!(d.fields[0].kind, Kind::ArId);
    assert_eq!(d.fields[1].kind, Kind::Bounded(30));
    let Kind::Enumerated { depends_on, possibilities } = &d.fields[7].kind else { panic!("Area is enumerated") };
    // Area depends on Section, the seventh field, counted from 0; each set
    // is keyed by a Section item.
    assert_eq!(*depends_on, Some(6));
    assert_eq!(possibilities.iter().map(|p| p.key).collect::<Vec<_>>(), [1, 2, 5]);
    assert_eq!(possibilities[1].items[0], Item { name: "Communication Services".into(), key: 21 });
    let edited = &d.fields[12];
    assert_eq!(edited.kind, Kind::Bounded(30));
    assert_eq!(edited.tools[Tool::Submit as usize], Info { default: "LoginName".into(), required: true, ..Info::default() });
    assert_eq!(edited.tools[Tool::Query as usize], Info::default());
    let Kind::Enumerated { depends_on: None, possibilities } = &d.fields[6].kind else { panic!("Section depends on nothing") };
    assert_eq!(possibilities[0].key, NIL);
    // Written out and read back, it is the same description.
    assert_eq!(parse_description(&render_description(&d)).unwrap(), d);
}

#[test]
fn a_bad_description_gets_the_parser_message_for_its_fault() {
    let fault = |from: &str, to: &str| parse_description(&PERSONNEL.replacen(from, to, 1)).unwrap_err().to_string();
    assert_eq!(parse_description("").unwrap_err().to_string(), "Error - Empty Description!");
    assert_eq!(fault("NumberOfFields: 14", "NumberOfFields: 13"), "Error - Not as many fields as described!");
    assert_eq!(fault("Type: ARid", "Type: Numeric"), "Error - No ARId field specified!");
    assert_eq!(fault("[SSN]\nType: Numeric", "[SSN]\nType: ARid"), "Error - SSN: has type ARId but an ARId field has already been defined!");
    assert_eq!(fault("item: Other]", "item: Nobody]"), "Error - Dependent item not found for section Area");
    assert_eq!(fault("[Grade]", "[Job Title]"), "Error - Job Title is duplicated!");
    assert_eq!(fault("MaxLength: 40", "MaxLength: 600"), "Error - Missing or bad attribute value for MaxLength in Job Title");
    assert_eq!(fault("Type: UnboundedString", "Colour: Blue"), "Error - Missing or bad attribute  Type in Other Notes");
    assert_eq!(fault("Type: UnboundedString\n", ""), "Error - Missing or bad attribute  Type in Other Notes");
    assert_eq!(fault("Host: ", "Hosts: "), "Error - Missing or bad attribute  Host in SystemParams");
    assert_eq!(fault("key: 12]", "key: twelve]"), "Error - Missing or bad attribute value for EnumeratedItem (1th field) in Area");
    assert_eq!(fault("DependsOn: [field: NIL, item: NIL]\n", ""), "Error - Missing or bad attribute  DependsOn in Section");
}

#[test]
fn a_description_is_read_in_order_with_types_shortened_and_the_rest_of_a_section_passed_over() {
    // The first section is the system's, whatever its name.
    let d = parse_description(&PERSONNEL.replace("[SystemParams]", "[Anything]").replace("Type: DateTime", "Type: date").replace("Type: Numeric", "no attribute\nType: Num\nColour: Blue\nDefault: [tool: edit, default: 1]")).unwrap();
    assert_eq!((&d.fields[4].kind, &d.fields[5].kind), (&Kind::Numeric, &Kind::DateTime));
    assert_eq!(d.fields[4].tools[0], Info::default(), "a default after what is passed over");
    // Values stand in either quotes, and a record's names may be shortened.
    let r = record(r#"[f: 'Section, new', it: "Bob's"]"#).unwrap();
    assert_eq!((of(&r, "field"), of(&r, "item"), unquote("'FS'")), (Some("Section, new"), Some("Bob's"), "FS"));
    assert_eq!(of(&record("[name: Bob's, key: 3]").unwrap(), "key"), Some("3"));
    assert_eq!(Tool::parse("sub"), Tool::Submit);
    assert_eq!(Tool::parse("querylist"), Tool::QueryList);
    // The size of a new field's place is none, two before the first column.
    assert_eq!((Info::default().ord, Info::default().co), (0, -2));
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
    // The service ends each value with two CRs and quotes the colon.
    let written = write_ar(&pairs);
    assert_eq!(written, b"Number: 7\r\rSubject: It''s broken':'\r badly\r\rStatus: Open\r\r");
    assert_eq!(parse_ar(&written), pairs);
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
    assert_eq!(t.text(kind(5)), "06-Apr-87 0:00:00");
    assert_eq!(Value::Enumerated(62).text(kind(8)), "Retired");
    assert_eq!(Value::parse(kind(11), "unbounded strings have no accelerator"), None);
}

#[test]
fn update_times_and_lists_show_as_the_executive_writes_them() {
    assert_eq!(show_clock(22 * 3600), "22:00:00");
    assert_eq!(show_runs(&[4, 5, 6, 7, 50]), "4 - 7, 50");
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
    // Kept, and found, by the first part of its name.
    let s = store.system("personnel records").unwrap();
    assert_eq!((s.name.as_str(), s.version, s.next_submit, s.last_ar()), ("Personnel Records", 1, 1, 0));
    assert_eq!(s.fields, d.fields);
    assert_eq!(store.take_submit(&s.name).unwrap(), Some(1));
    assert_eq!(store.take_submit(&s.name).unwrap(), Some(2));
    // A submit that failed gives its number back if none came after it.
    store.submit_failed(&s.name, 1).unwrap();
    assert_eq!(store.system(&s.name).unwrap().next_submit, 3);
    store.submit_failed(&s.name, 2).unwrap();
    assert_eq!(store.take_submit(&s.name).unwrap(), Some(2));
    assert_eq!(store.system(&s.name).unwrap().last_ar(), 2);
    store.set_location(&s.name, "FS2:Domain:Organization", "ARs").unwrap();
    let s = store.system(&s.name).unwrap();
    assert_eq!((s.host.as_str(), s.version), ("FS2:Domain:Organization", 2));

    // An AR announced is on the update list, to be updated in five
    // minutes; once completed it is off it.
    store.about_to_store(&s.name, 1, 1000).unwrap();
    store.about_to_store(&s.name, 2, 1000).unwrap();
    store.completed(&s.name, 2).unwrap();
    assert_eq!(store.update_list(&s.name), [1]);
    assert!(store.ready_updates(&s.name, 1000 + LOST_UPDATE - 1, 50).is_empty());
    assert_eq!(store.ready_updates(&s.name, 1000 + LOST_UPDATE, 50), [1]);
    store.queue(&s.name, 2..=2).unwrap();
    assert_eq!(store.ready_updates(&s.name, 1000, 50), [2], "asked for, so ready at once");

    store.set_value(&s.name, 1, "Last Name", Some(&Value::Bounded("Smith".into()))).unwrap();
    store.set_value(&s.name, 2, "last name", Some(&Value::Bounded("Jones".into()))).unwrap();
    assert_eq!(store.values(&s, "Last Name"), [(1, Value::Bounded("Smith".into())), (2, Value::Bounded("Jones".into()))]);
    let dump = store.dump_accelerators(&s);
    store.rename_values(&s.name, "Last Name", None).unwrap();
    assert!(store.values(&s, "Last Name").is_empty());
    store.load_accelerators(&s, &dump).unwrap();
    assert_eq!(store.value(&s, 2, "Last Name"), Some(Value::Bounded("Jones".into())));

    // The round's hours may pass midnight; the same time twice is never.
    assert!(!s.updates_at(0));
    store.set_time(&s.name, true, 23 * 3600).unwrap();
    store.set_time(&s.name, false, 4 * 3600).unwrap();
    let s = store.system(&s.name).unwrap();
    assert!(s.updates_at(3600) && s.updates_at(23 * 3600) && !s.updates_at(12 * 3600));
    // It goes over every AR and begins again.
    assert_eq!(store.next_in_round(&s), Some(1));
    store.set_last_updated(&s.name, 1).unwrap();
    assert_eq!(store.next_in_round(&s), Some(2));
    store.set_last_updated(&s.name, 2).unwrap();
    assert_eq!(store.next_in_round(&s), Some(1));
    // A backup brings the next submit number back.
    let text = render_backup(&s);
    assert_eq!((parse_description(&text).unwrap(), next_submit_in(&text)), (s.description(), Some(3)));
    {
        let _changing = store.change(&s.name);
        assert!(store.changing("personnel records:Domain:Organization"));
    }
    assert!(!store.changing(&s.name));
    store.destroy(&s.name).unwrap();
    assert!(store.systems().is_empty() && store.update_list(&s.name).is_empty());
}
