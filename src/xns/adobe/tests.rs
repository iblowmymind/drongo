use super::*;
use crate::adobe::{parse_description, Description};

const PERSONNEL: &str = crate::adobe::tests::PERSONNEL;

fn service(tag: &str) -> (Service, Arc<Store>) {
    let d = std::env::temp_dir().join(format!("drongo-xadobe-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store = Arc::new(Store::open(&d).unwrap());
    (Service::new(store.clone()), store)
}

fn call(s: &Service, procedure: u16, args: impl FnOnce(&mut Writer)) -> Outcome {
    let mut w = Writer::default();
    args(&mut w);
    s.call(Shift::NONE, 2, procedure, &w.done())
}

fn call_1(s: &Service, procedure: u16, args: impl FnOnce(&mut Writer)) -> Outcome {
    let mut w = Writer::default();
    args(&mut w);
    s.call(Shift::NONE, 1, procedure, &w.done())
}

fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(r) => r,
        other => panic!("not a return: {other:?}"),
    }
}

/// PARC's client stub reading a field list (AdobeP75V2ClientImpl's UProc1,
/// UProc25 and UProc40, line for line).
fn client_fields(r: &mut Reader) -> Vec<Field> {
    let n = r.word().unwrap();
    (0..n)
        .map(|_| {
            let tag = r.word().unwrap();
            let name = r.string().unwrap();
            let mut tools: [Info; 6] = Default::default();
            let mut length44a = 0;
            for t in &mut tools {
                t.default = r.string().unwrap();
                length44a = r.word().unwrap();
                t.required = length44a != 0;
                t.ord = r.word().unwrap() as i16;
                t.co = r.word().unwrap() as i16;
                t.width = r.word().unwrap();
            }
            let kind = match tag {
                0 => Kind::ArId,
                1 => Kind::DateTime,
                2 => Kind::Numeric,
                3 => Kind::Bounded(r.word().unwrap()),
                4 => {
                    // The stub takes the words from the last tool's
                    // `required` on for the ones before them: each is one
                    // later than it says, so the width is here.
                    let width = r.word().unwrap();
                    let last = &mut tools[5];
                    (last.required, last.ord, last.co, last.width) = (last.ord != 0, last.co, last.width as i16, width);
                    let depends_on = dependency(r.word().unwrap());
                    let length44 = length44a;
                    let mut misplaced = r.word().unwrap();
                    let mut possibilities = Vec::new();
                    for i43 in 0..length44 {
                        let key = r.word().unwrap();
                        let length47 = misplaced;
                        let mut items = Vec::new();
                        for i46 in 0..length47 {
                            let tag = r.string().unwrap();
                            if i46 == length47 - 1 && i43 != length44 - 1 {
                                misplaced = r.word().unwrap();
                            }
                            items.push(Item { name: tag, key: r.word().unwrap() });
                        }
                        let nil = items.pop();
                        assert_eq!(nil, Some(Item { name: "Nil".into(), key: 0xFFFF }), "the last value of each set");
                        possibilities.push(Possibility { key, items });
                    }
                    Kind::Enumerated { depends_on, possibilities }
                }
                _ => Kind::Unbounded,
            };
            Field { name, tools, kind }
        })
        .collect()
}

fn personnel() -> Description {
    parse_description(PERSONNEL).unwrap()
}

/// PutSystemDescription in the standard representation (as PARC's stub
/// sends it).
fn put(s: &Service, d: &Description) -> Outcome {
    call(s, 13, |w| {
        w.string(&d.name).string(&d.name).string(&d.host).string(&d.directory).word(0).long(d.version);
        w.bytes(&standard_fields(&d.fields));
    })
}

#[test]
fn a_description_put_in_either_layout_reads_back_as_parcs_client_reads_it() {
    let (s, _) = service("describe");
    let d = personnel();
    assert_eq!(put(&s, &d), Outcome::Return(Vec::new()));
    assert_eq!(put(&s, &d), fail(problem::SYSTEM_ALREADY_EXISTS));
    let r = returned(call(&s, 14, |w| {
        w.string("Personnel Records:Domain:Organization");
    }));
    let mut r = Reader::new(&r);
    assert_eq!(r.string().unwrap(), "Personnel Records");
    assert_eq!(r.string().unwrap(), d.host);
    assert_eq!(r.string().unwrap(), d.directory);
    let _refs = r.word().unwrap();
    assert_eq!(r.long().unwrap(), 1);
    let got = client_fields(&mut r);
    assert!(r.rest().is_empty());
    assert_eq!(got, d.fields);

    // The service's own layout is taken too.
    let (s2, store2) = service("describe2");
    let mut other = d.clone();
    other.name = "Bugs:Domain:Organization".into();
    let out = call(&s2, 13, |w| {
        w.string(&other.name).string(&other.name).string(&other.host).string(&other.directory).word(0).long(1);
        w.bytes(&service_fields(&other.fields));
    });
    assert_eq!(out, Outcome::Return(Vec::new()));
    assert_eq!(store2.system("Bugs").unwrap().fields, other.fields);
}

#[test]
fn submit_numbers_versions_and_locations_answer_as_adobe2_says() {
    let (s, store) = service("params");
    put(&s, &personnel());
    let sys = "Personnel Records:Domain:Organization";
    let long = |o: Outcome| Reader::new(&returned(o)).long().unwrap();
    assert_eq!(long(call(&s, 0, |w| {
        w.string(sys);
    })), 1);
    assert_eq!(long(call(&s, 0, |w| {
        w.string(sys);
    })), 2);
    call(&s, 1, |w| {
        w.string(sys).long(500);
    });
    assert_eq!(store.system(sys).unwrap().next_submit, 500);
    assert_eq!(long(call(&s, 12, |w| {
        w.string(sys);
    })), 1);
    assert_eq!(call(&s, 10, |w| {
        w.string(sys).string("FS3:Domain:Organization").string("ARDrawer/Personnel");
    }), Outcome::Return(Vec::new()));
    assert_eq!(long(call(&s, 12, |w| {
        w.string(sys);
    })), 2, "a new location is a new version");
    assert_eq!(returned(call(&s, 18, |w| {
        w.string(sys).long(1);
    })), Writer::default().bool(false).done());
    // GetLocationOfARs: a file ID, then the host's name, organization
    // first.
    let r = returned(call(&s, 9, |w| {
        w.string(sys);
    }));
    let mut r = Reader::new(&r);
    let _id = (r.long().unwrap(), r.long().unwrap(), r.word().unwrap());
    assert_eq!([r.string().unwrap(), r.string().unwrap(), r.string().unwrap()], ["Organization", "Domain", "FS3"]);
    assert_eq!(call(&s, 12, |w| {
        w.string("Nothing:Domain:Organization");
    }), Outcome::Abort { error: 99, args: vec![0, 1] });
    let r = returned(call(&s, 17, |_| {}));
    let mut r = Reader::new(&r);
    assert_eq!((r.word().unwrap(), r.string().unwrap()), (1, "Personnel Records".to_string()));
    assert_eq!(s.call(Shift::NONE, 3, 12, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 }));
}

#[test]
fn stored_ars_update_accelerators_that_lookups_and_reports_read() {
    let (s, store) = service("lookup");
    put(&s, &personnel());
    let sys = "Personnel Records:Domain:Organization";
    // As the tools store an AR: AboutToStore (AR before version), each
    // changed field, CompletedUpdate (and two more words).
    call(&s, 1, |w| {
        w.string(sys).long(5);
    });
    for (ar, name, section) in [(1u32, "Smith", 1u16), (2, "Jones", 2), (3, "Smythe", 2)] {
        assert_eq!(call(&s, 6, |w| {
            w.string(sys).long(ar).long(1);
        }), Outcome::Return(Vec::new()));
        assert_eq!(call(&s, 7, |w| {
            w.string(sys).long(ar).long(1).string("Last Name").word(3).string(name).word(30);
        }), Outcome::Return(Vec::new()));
        call(&s, 7, |w| {
            w.string(sys).long(ar).long(1).string("Section").word(4).word(section);
        });
        call(&s, 7, |w| {
            w.string(sys).long(ar).long(1).string("SSN").word(2).long(70_000 + ar);
        });
        assert_eq!(call(&s, 8, |w| {
            w.string(sys).long(ar).long(0);
        }), Outcome::Return(Vec::new()));
    }
    let r = returned(call(&s, 2, |w| {
        w.string(sys);
    }));
    assert_eq!(Reader::new(&r).long().unwrap(), 4);
    // A field of the wrong type, or an old version, is refused.
    assert_eq!(call(&s, 7, |w| {
        w.string(sys).long(1).long(1).string("Section").word(3).string("x").word(1);
    }), fail(problem::PARAMETER_INCONSISTENCY));
    assert_eq!(call(&s, 6, |w| {
        w.string(sys).long(4).long(7);
    }), fail(problem::OBSOLETE_VERSION));

    // LookupARs as PARC's stub sends it: the relation twice, the type,
    // the value with the bound set's length, the bound set, a zero.
    let lookup = |field: &str, op: u16, value: &dyn Fn(&mut Writer), bound: &[(u32, u16)]| {
        let r = returned(call(&s, 4, |w| {
            w.string(sys).long(1).string(field).word(op).word(op);
            value(w);
            w.word(bound.len() as u16).word(bound.len() as u16);
            for &(a, n) in bound {
                w.long(a).word(n).word(n).word(0);
            }
            w.word(0);
        }));
        let mut r = Reader::new(&r);
        let n = r.word().unwrap();
        assert_eq!((r.word().unwrap(), r.word().unwrap()), (n, n));
        (0..n)
            .flat_map(|_| {
                let a = r.long().unwrap();
                let k = r.word().unwrap();
                assert_eq!((r.word().unwrap(), r.word().unwrap()), (k, 0), "the length's low word twice, then the high");
                a..a + u32::from(k)
            })
            .collect::<Vec<u32>>()
    };
    let section = |key: u16| move |w: &mut Writer| {
        w.word(4).word(0).word(key);
    };
    assert_eq!(lookup("Section", 0, &section(2), &[]), [2, 3]);
    assert_eq!(lookup("Section", 1, &section(2), &[]), [1, 4], "an AR with no values is among those not equal");
    assert_eq!(lookup("Section", 1, &section(2), &[(9, 0)]), [0u32; 0], "a bound of no ARs");
    assert_eq!(lookup("Section", 0, &section(2), &[(3, 1)]), [3]);
    let starts = |w: &mut Writer| {
        w.word(3).string("sm").word(0).word(30);
    };
    assert_eq!(lookup("Last Name", 6, &starts, &[]), [1, 3]);
    let named = |name: &'static str| move |w: &mut Writer| {
        w.word(3).string(name).word(0).word(30);
    };
    assert_eq!(lookup("Last Name", 0, &named("smith"), &[]), [0u32; 0], "equal only in the same case");
    assert_eq!(lookup("Last Name", 0, &named("Smith"), &[]), [1]);
    // A numeric value's two words, low first.
    let ssn = |w: &mut Writer| {
        w.word(2).word(0).word((70_002u32 & 0xFFFF) as u16).word((70_002u32 >> 16) as u16);
    };
    assert_eq!(lookup("SSN", 5, &ssn, &[]), [2, 3]);

    // GetAcceleratorInfo: the ARs and field names in the client's layout,
    // no sink descriptor; the bulk data is each AR's values.
    let out = call(&s, 21, |w| {
        w.string(sys).long(1);
        w.word(2).word(2).word(2);
        w.long(1).word(1).word(1).word(0);
        w.long(3).word(1);
        w.word(2).word(1).word(0).word(2).word(2).string("Last Name").string("Section");
    });
    let Outcome::ReturnWithBulk { bulk, results } = out else { panic!("bulk data expected: {out:?}") };
    assert!(results.is_empty());
    let mut r = Reader::new(&bulk);
    let strings: Vec<String> = std::iter::from_fn(|| r.string().ok()).collect();
    assert_eq!(strings, ["Smith", "Advanced Development", "Smythe", "Services Software"]);

    // UpdateAccelerators puts ARs on the update list.
    call(&s, 5, |w| {
        w.string(sys).word(1).word(1).long(2).word(2).word(2).word(0);
    });
    assert_eq!(store.update_list("Personnel Records"), [2, 3]);
}

#[test]
fn field_list_changes_rename_add_and_remove_fields_at_the_right_version() {
    let (s, store) = service("change");
    put(&s, &personnel());
    let sys = "Personnel Records:Domain:Organization";
    store.set_value("Personnel Records", 1, "Grade", Some(&Value::Numeric(9))).unwrap();
    let mut grade = store.system(sys).unwrap().field("Grade").unwrap().clone();
    grade.name = "Level".into();
    let added = Field::new("Due", Kind::DateTime);
    let out = call(&s, 11, |w| {
        w.string(sys).long(1).word(3);
        w.string("Grade").word(0);
        write_field(w, &grade);
        w.string("").word(1);
        write_field(w, &added);
        w.string("Other Notes").word(2);
    });
    assert_eq!(out, Outcome::Return(Vec::new()));
    let sys2 = store.system(sys).unwrap();
    assert_eq!(sys2.version, 2);
    assert!(sys2.field("Grade").is_none() && sys2.field("Other Notes").is_none());
    assert_eq!(sys2.field("Due").unwrap().kind, Kind::DateTime);
    assert_eq!(store.value(&sys2, 1, "Level"), Some(Value::Numeric(9)));
    // The ARId field cannot go, nor a field another depends on.
    assert_eq!(apply(&sys2.fields, &[Change::Remove("Number".into())]), None);
    assert_eq!(apply(&sys2.fields, &[Change::Remove("Section".into())]), None);
    let at_old = call(&s, 11, |w| {
        w.string(sys).long(1).word(0);
    });
    assert_eq!(at_old, fail(problem::OBSOLETE_VERSION));
}

#[test]
fn the_default_user_file_goes_out_without_a_sink_descriptor() {
    let (s, store) = service("user");
    put(&s, &personnel());
    let sys = "Personnel Records:Domain:Organization";
    assert_eq!(call(&s, 16, |w| {
        w.string(sys);
    }), fail(problem::FILE_NOT_FOUND));
    let Outcome::ReceiveBulk(finish) = call(&s, 15, |w| {
        w.string(sys).word(1);
    }) else {
        panic!("bulk data expected")
    };
    assert_eq!((finish.0)(Ok(b"[Adobe]\nTool: Query\n".to_vec())), Outcome::Return(Vec::new()));
    assert_eq!(store.default_user("Personnel Records").unwrap(), b"[Adobe]\nTool: Query\n");
    for args in [&b""[..], &[0, 1][..]] {
        let out = call(&s, 16, |w| {
            w.string(sys).bytes(args);
        });
        assert_eq!(out, Outcome::ReturnWithBulk { bulk: b"[Adobe]\nTool: Query\n".to_vec(), results: vec![0, 20] });
    }
}

/// What the XDE 5.0 client sends and reads (AdobeCourierClientImplA and B
/// in Adobe.bcd): numbers and times low word first, errors by number.
#[test]
fn xde_5s_tools_are_answered_at_version_1_in_their_own_layouts() {
    let (s, store) = service("version1");
    put(&s, &personnel());
    let sys = "Personnel Records";
    store.set_next_submit(sys, 3).unwrap();
    for (ar, ssn, hired) in [(1u32, 70_001u32, 0x9000_1234u32), (2, 70_002, 0x9000_5678)] {
        for (field, tag, value) in [("SSN", 2, ssn), ("Hire Date", 1, hired)] {
            assert_eq!(call_1(&s, 7, |w| {
                w.string(sys).long(ar).long(1).string(field).word(tag).word(value as u16).word((value >> 16) as u16);
            }), Outcome::Return(Vec::new()));
        }
        // An ARId is high word first.
        call_1(&s, 7, |w| {
            w.string(sys).long(ar).long(1).string("Number").word(0).long(ar);
        });
    }
    let x = store.system(sys).unwrap();
    assert_eq!(store.value(&x, 2, "Hire Date"), Some(Value::Time(0x9000_5678)));
    let later = |field: &str, tag: u16, value: u32| {
        let r = returned(call_1(&s, 4, |w| {
            w.string(sys).long(1).string(field).word(4).word(4).word(tag).word(0).word(value as u16).word((value >> 16) as u16).word(0).word(0).word(0);
        }));
        r.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()
    };
    assert_eq!(later("Hire Date", 1, 0x9000_1234), [1, 1, 1, 0, 2, 1, 1, 0]);
    assert_eq!(later("SSN", 2, 80_000), [1, 1, 1, 0, 0, 0, 0, 0], "nothing found is one run of none");
    // The set's length three times.
    assert_eq!(call_1(&s, 5, |w| {
        w.string(sys).word(1).word(1).word(1).long(1).word(2).word(2).word(0);
    }), Outcome::Return(Vec::new()));
    assert_eq!(store.update_list("Personnel Records"), [1, 2]);
    assert_eq!(returned(call_1(&s, 18, |w| {
        w.string(sys).long(1);
    })), [0, 1, 0, 1]);
    // The default user file is the results themselves.
    assert_eq!(call_1(&s, 16, |w| {
        w.string(sys);
    }), Outcome::Abort { error: problem::FILE_NOT_FOUND, args: Vec::new() });
    store.set_default_user(sys, b"[Adobe]").unwrap();
    assert_eq!(returned(call_1(&s, 16, |w| {
        w.string(sys);
    })), b"[Adobe]\0");
    assert_eq!(call_1(&s, 12, |w| {
        w.string("Nothing");
    }), Outcome::Abort { error: problem::UNKNOWN_SYSTEM, args: Vec::new() });
    // It changes no system over the network.
    for procedure in [10, 11, 13, 15, 19, 20, 23] {
        assert_eq!(s.call(Shift::NONE, 1, procedure, &[]), Outcome::Reject(Reject::NoSuchProcedure), "{procedure}");
    }
}

#[test]
fn a_system_whose_field_list_is_changing_is_not_described_looked_up_or_stored_in() {
    let (s, store) = service("changing");
    put(&s, &personnel());
    let _changing = store.change("Personnel Records");
    let described = call_1(&s, 14, |w| {
        w.string("Personnel Records");
    });
    assert_eq!(described, Outcome::Abort { error: problem::SYSTEM_CHANGING, args: Vec::new() });
    let storing = |version: u32| call(&s, 6, |w| {
        w.string("Personnel Records").long(1).long(version);
    });
    assert_eq!((storing(1), storing(2)), (fail(problem::SYSTEM_CHANGING), fail(problem::OBSOLETE_VERSION)));
}

#[test]
fn relations_a_field_type_does_not_have_and_unbounded_fields_are_refused() {
    let (s, _) = service("relations");
    put(&s, &personnel());
    let lookup = |field: &str, op: u16, value: &dyn Fn(&mut Writer)| call(&s, 4, |w| {
        w.string("Personnel Records").long(1).string(field).word(op).word(op);
        value(w);
        w.word(0).word(0).word(0);
    });
    let refused = fail(problem::PARAMETER_INCONSISTENCY);
    assert_eq!(lookup("SSN", 6, &|w| {
        w.word(2).word(0).long(1);
    }), refused);
    assert_eq!(lookup("Last Name", 2, &|w| {
        w.word(3).string("x").word(0).word(30);
    }), refused);
    assert_eq!(lookup("Section", 3, &|w| {
        w.word(4).word(0).word(1);
    }), refused);
    for field in ["Other Notes", "Nobody's"] {
        let out = call(&s, 21, |w| {
            w.string("Personnel Records").long(1).word(1).word(1).word(1).long(1).word(1).word(1).word(0).word(0).word(1).word(1).string(field);
        });
        assert_eq!(out, refused, "{field}");
    }
}

#[test]
fn a_systems_start_time_is_kept_by_the_servers_clock_and_told_by_the_callers() {
    let (s, _) = service("star-clock");
    put(&s, &personnel());
    let sys = "Personnel Records:Domain:Organization";
    let star = Shift::seconds(-3600);
    let call = |clock, procedure, t: Option<u32>| {
        let mut w = Writer::default();
        w.string(sys).word(0);
        if let Some(t) = t {
            w.long(t);
        }
        returned(s.call(clock, 2, procedure, &w.done()))
    };
    let t = 3_900_000_000 / 86_400 * 86_400 + 43_200;
    call(star, 19, Some(t));
    let told = |clock| Reader::new(&call(clock, 20, None)).long().unwrap();
    assert_eq!(told(star) % 86_400, t % 86_400);
    assert_eq!(told(Shift::NONE), told(star) + 3600);
}
