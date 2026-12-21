use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::prefix::Prefix;
use crate::server::Server;

#[test]
fn a_profile_entry_naming_a_working_directory_file_is_listed_and_never_served() {
    let d = std::env::temp_dir().join(format!("drongo-bsx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d.join("prefix")).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let _ = srv.run_service(Service::Boot);
    std::fs::write(srv.boot.dir().join("DLion.germ"), [0; 700]).unwrap();
    std::fs::write(srv.boot.dir().join("BootService.profile"), "Key: DLion Germ 25200000030 DLion.germ\nKey: DLion Boot 25200000040 SimpleNetExecDLion.boot\n").unwrap();
    let mut t = Script::typing("list files\r*.germ\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(t.out.contains("File List:  *\x08 \x08*.germ"), "typing replaces the default answer: {:?}", t.out);
    assert!(t.out.contains("DLion.germ ") && !t.out.contains("BootService.profile"), "a pattern limits the listing: {}", t.out);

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
    let mut t = Script::typing("boot service\rlist boot presets\radd boot preset\r1132-cedar61\r\ry\r");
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
    // Files that name no volume are on the one asked for.
    let mut t = Script::typing("boot service\radd boot preset\r8010-netexec\rCyan\ry\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(srv.boot.files().iter().any(|f| f.xns && f.number == 0xAA00_0018 && f.file == "[Cyan]<Boot>DLion.germ"), "{} {:?}", t.out, srv.boot.files());
}
