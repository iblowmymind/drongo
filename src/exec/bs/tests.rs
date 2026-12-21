use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::prefix::Prefix;
use crate::server::Server;

#[test]
fn boot_files_retrieved_from_a_floppy_are_served_once_the_service_restarts() {
    let d = std::env::temp_dir().join(format!("drongo-bsx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d.join("prefix")).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let _ = srv.run_service(Service::Boot);
    let germ: Vec<u8> = (0..700u32).map(|i| i as u8).collect();
    let img = crate::floppy::tests::image(
        "Standard Etherboot Files #1",
        &[("DLion.germ", 469_972_800, &germ), ("BootService.profile", 0, b"Key: DLion Germ 25200000030 DLion.germ\rKey: DLion Boot 25200000040 SimpleNetExecDLion.boot\r"), ("../evil", 0, b"x")],
    );
    let path = d.join("etherboot1.img");
    std::fs::write(&path, &img).unwrap();
    let typed = format!(
        "boot service\rretrieve floppy files\rinsert floppy\r{}\rlist floppy files\r*.germ\rretrieve floppy files\r\rretrieve floppy files\rdlion.germ\rlist files\r\r",
        path.display()
    );
    let mut t = Script::typing(&typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    let out = t.out.replace('\x07', "");
    assert!(out.contains("Please insert floppy disk into floppy drive."), "{out}");
    assert!(out.contains("Floppy disk \"Standard Etherboot Files #1\" inserted."), "{out}");
    assert!(out.contains("File List:  *\x08 \x08*.germ"), "typing replaces the default answer: {out:?}");
    assert!(out.contains("DLion.germ                      November 22, 1984"), "{out}");
    let listing = out.split("*.germ").nth(1).and_then(|r| r.split("BS>").next()).unwrap_or("");
    assert!(!listing.contains("BootService.profile"), "a pattern limits the listing: {out}");
    assert!(out.contains("DLion.germ... copied to the working directory\nBootService.profile... copied to the working directory\n../evil: Error: file not consistent, NOT copied."), "{out}");
    assert!(out.contains("DLion.germ: A file by that name already exists on the working directory and files must be unique."), "{out}");
    assert!(!d.join("prefix/evil").exists());
    assert_eq!(std::fs::read(srv.boot.dir().join("DLion.germ")).unwrap(), germ);
    assert!(out.contains("DLion.germ                      November 22, 1984"), "the working directory keeps the floppy's date: {out}");

    srv.stop_service(Service::Boot).unwrap();
    srv.start_service(Service::Boot).unwrap();
    let files = srv.boot.files();
    assert!(files.is_empty(), "plain working-directory boot entries are not activated: {files:?}");

    srv.boot.stats.count(true, 0xAA00_0018, true);
    let mut t = Script::typing("boot service\rlist boot statistics\rlist boot files\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(t.out.contains("  Boot files requested: 1\n  Boot files sent: 1\n  Microcode boot files requested: 0"), "{}", t.out);
    assert!(t.out.contains("SimpleNetExecDLion.boot  (not on File Service)"), "{}", t.out);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn add_boot_preset_writes_the_presets_keys_into_the_profile_and_replaces_same_numbers() {
    let d = std::env::temp_dir().join(format!("drongo-bsp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d.join("prefix")).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let _ = srv.run_service(Service::Boot);
    let _ = srv.start_service(Service::Boot);
    let profile = srv.boot.dir().join("BootService.profile");
    std::fs::write(&profile, "-- mine\nKey: Dorado Boot 10 Old.boot\nKey: Alto Boot 777 Keep.boot\n").unwrap();
    let mut t = Script::typing("boot service\rlist boot presets\radd boot preset\r1132-cedar61\ry\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(t.out.contains("1132-cedar61"), "{}", t.out);
    let text = std::fs::read_to_string(&profile).unwrap();
    assert!(text.contains("Key: Alto Boot 777 Keep.boot"), "{text}");
    assert!(!text.contains("Old.boot"), "{text}");
    assert!(text.contains("Key: Dorado Boot 10 [IO]<Murray>NetExec.boot"), "{text}");
    assert!(srv.boot.files().iter().any(|f| !f.xns && f.number == 0o10 && f.file == "[IO]<Murray>NetExec.boot"), "{:?}", srv.boot.files());
    // Files to be supplied are taken from the drawer Boot of a volume asked for.
    let mut t = Script::typing("boot service\radd boot preset\r8010-netexec\rCyan\ry\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(srv.boot.files().iter().any(|f| f.xns && f.number == 0xAA00_0018 && f.file == "[Cyan]<Boot>DLion.germ"), "{} {:?}", t.out, srv.boot.files());
}
