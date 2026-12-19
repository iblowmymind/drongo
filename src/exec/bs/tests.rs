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
    assert!(out.contains("File List: *\x08 \x08*.germ"), "typing replaces the default answer: {out:?}");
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
    assert_eq!(files.iter().map(|f| f.number).collect::<Vec<_>>(), [0xAA00_0018]);

    srv.boot.stats.count(true, 0xAA00_0018, true);
    let mut t = Script::typing("boot service\rlist boot statistics\rlist boot files\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    assert!(t.out.contains("  Boot files requested: 1\n  Boot files sent: 1\n  Microcode boot files requested: 0"), "{}", t.out);
    assert!(t.out.contains("SimpleNetExecDLion.boot  (not on this disk)"), "{}", t.out);
    let _ = std::fs::remove_dir_all(&d);
}
