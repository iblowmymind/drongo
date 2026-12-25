use super::*;

#[test]
fn profile_entries_number_boot_files_in_octal_and_bad_lines_are_left_out_with_a_reason() {
    let text = "-- 8010 (DLion)\rKey: DLion Microcode 25200000010 Moonboot.db\rKey: DLionTrident: Germ 25200000031 TriDLion.germ\r\
                Key: Dove Boot 2520000409 Bad.boot\rKey: Alto Boot 10 NetExec.boot\rKey: Vax Boot 1 X\rnonsense\r-- Key: Dove Boot 1 {EMPTY}\r";
    let (e, problems) = parse_profile(text);
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].hardware.as_str(), e[0].file_type, e[0].number, e[0].xns), ("DLion", FileType::Microcode, 0xAA00_0008, true));
    assert_eq!((e[1].hardware.as_str(), e[1].name.as_str()), ("DLionTrident", "TriDLion.germ"));
    assert_eq!((e[2].xns, e[2].number), (false, 8));
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems[0].starts_with("Invalid boot file number format in profile entry."));
}

#[test]
fn the_profiles_section_name_is_not_an_entry_or_a_problem() {
    // The Standard Etherboot floppies' BootService.profile starts so.
    let (e, problems) = parse_profile("[Boot Service]\r-- 6085\rKey: Dove Boot 25200004040 SimpleNetExecDove.boot\r");
    assert_eq!(e.len(), 1);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_file_service_path_may_have_spaces_but_a_plain_name_may_not() {
    let (e, problems) = parse_profile("Key: Dove Boot 25200004040  [Cyan]<Boot Files>Net Exec.boot \rKey: Dove Boot 1 Net Exec.boot\r");
    assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["[Cyan]<Boot Files>Net Exec.boot"]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(parse_profile(&e[0].line()).0, e);
}

#[test]
fn starting_reads_the_profile_and_requires_file_service_paths() {
    let d = std::env::temp_dir().join(format!("drongo-bs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let b = BootService::open(&d).unwrap();
    std::fs::write(d.join("BootService.profile"), "Key: Dove Microcode 25200004000 [Cyan]<Boot>EtherInitialDove.db\rKey: Dove Germ 25200004030 Dove.germ\r").unwrap();
    let log = Mutex::new(Vec::new());
    b.activate(PROFILE_FILE, &|m| log.lock().unwrap().push(m.to_string()));
    let files = b.files();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].number, 0xAA00_0800);
    assert_eq!(files[0].file, "[Cyan]<Boot>EtherInitialDove.db");
    assert!(log.lock().unwrap().contains(&"Dove.germ of (#25200004030) must be a File Service path ([Volume]<Drawer>File).".to_string()));
    b.stats.count(true, 0xAA00_0800, true);
    b.stats.count(true, 0xAA00_0840, false);
    assert_eq!(b.stats.microcode_sent.load(Ordering::Relaxed), 1);
    assert_eq!((b.stats.boot_requested.load(Ordering::Relaxed), b.stats.boot_sent.load(Ordering::Relaxed)), (1, 0));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn any_text_as_a_profile_is_read_without_panicking() {
    let mut seed = 99u32;
    for _ in 0..300 {
        let s: String = (0..200)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let alphabet = b"Key: DLionAlto Germ Boot 0127 \r\n-:x9";
                alphabet[(seed >> 16) as usize % alphabet.len()] as char
            })
            .collect();
        let _ = parse_profile(&s);
    }
    assert_eq!(parse_profile("Key: DLion Boot 7777777777777777777 X").0.len(), 0);
}

/// Rule: what a preset needs of the PARC archive can be mirrored as it is.
#[test]
fn the_parc_archive_paths_of_every_preset_are_ones_the_mirror_takes() {
    for p in presets::all() {
        let paths = p.parc_paths();
        assert_eq!(paths.is_empty(), p.files.iter().all(|f| f.file.starts_with('<')), "{}", p.id);
        assert!(paths.is_empty() || crate::parc::Wanted::parse(&paths.join(", ")).is_ok(), "{paths:?}");
    }
    let alto = presets::find("1100-alto").unwrap().parc_paths();
    assert!(alto.contains(&"[_CD8_]<alto>EXECUTIVE.RUN".to_string()), "what NewOs.boot fetches");
}
