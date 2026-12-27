use super::*;
use crate::prefix::Prefix;
use crate::server::parc_mirror::{Mirror, Stage};
use crate::server::Server;
use crate::store::Share;
use crate::volumes::{Existing, State};
use crate::xns::filing::tree::{Node, Tree, XEROX_EPOCH};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A file of a museum: volume, folders, name, content, type, date, author.
type File = (&'static str, &'static str, &'static str, &'static [u8], &'static str, &'static str, &'static str);

const GERM: File = ("Cyan", "Cedar6.1>Top", "DLion.germ!9", b"germ", "Binary", "14-Jun-1986 09:15:50 PDT", "Atkinson.pa");
const CYAN: [File; 4] = [
    GERM,
    ("cyan", "Cedar6.1>Top", "Read.me!12", b"text\r", "Text", "28-Feb-1985 01:29:27 PST", "Murray.PA"),
    ("Cyan", "Cedar6.1", ".what?!2", b"odd", "Press", "31-Dec-1900 16:00:50 PST", "UNKNOWN"),
    ("Cyan", "Cedar6.1>Top>Old.dm!1_", "Bravo.State", b"state", "Bravo", "14-Jun-1986 09:15:50 PDT", "A=B"),
];
const BOOT: File = ("IO", "Murray", "DMT.boot!3", b"boot", "Binary", "14-Jun-1986 09:15:50 PDT", "UNKNOWN");

#[derive(Default)]
struct Fake {
    pages: Mutex<HashMap<(Archive, String), Vec<u8>>>,
    /// The files asked for, not the lists.
    asked: Mutex<Vec<String>>,
    /// Asked for a file, it cancels the mirror of this server.
    cancels: Mutex<Option<Arc<Server>>>,
}

fn crc(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

impl Fake {
    fn new(parc: &[File], alto: &[File]) -> Fake {
        let mut pages = HashMap::new();
        for (archive, files) in [(Archive::Parc, parc), (Archive::Alto, alto)] {
            let mut list = String::from("<html>\n");
            for (volume, folders, name, data, kind, date, author) in files {
                let address = format!("{volume}/{}", folders.replace('>', "/")).to_lowercase();
                list.push_str(&format!("          <li><a href=\"{address}/.index.html\">[{volume}]&lt;{folders}&gt;</a>{name} {} {:x} {date} {kind} {author} 86 10200 1</li>\n", data.len(), crc(data)));
                // Only what a dump file unpacked to keeps its case there.
                let at = if address.ends_with('_') { format!("{}/{}", address.rsplit_once('/').unwrap().0, folders.rsplit('>').next().unwrap()) } else { address };
                pages.insert((archive, format!("{at}/{}", name.replace('?', "%3F"))), data.to_vec());
            }
            list.push_str("</html>\n");
            pages.insert((archive, "cross_reference.html".into()), list.into_bytes());
        }
        Fake { pages: Mutex::new(pages), ..Fake::default() }
    }

    fn set(&self, path: &str, data: Option<&[u8]>) {
        let mut pages = self.pages.lock().unwrap();
        let key = (Archive::Parc, path.to_string());
        match data {
            Some(d) => pages.insert(key, d.to_vec()),
            None => pages.remove(&key),
        };
    }

    fn asked(&self) -> Vec<String> {
        let mut a = std::mem::take(&mut *self.asked.lock().unwrap());
        a.sort();
        a
    }
}

impl Museum for Fake {
    fn get(&self, archive: Archive, path: &str) -> Result<Box<dyn Read>, Refused> {
        if !path.ends_with(".html") {
            self.asked.lock().unwrap().push(path.into());
            if let Some(s) = &*self.cancels.lock().unwrap() {
                assert!(s.cancel_parc_mirror());
            }
        }
        // A status no later try changes, so that no test waits.
        let page = self.pages.lock().unwrap().get(&(archive, path.to_string())).cloned().ok_or(Refused::Gone)?;
        if page == b"broken" {
            return Err(Refused::Never("status 400".into()));
        }
        Ok(Box::new(Cursor::new(page)))
    }
}

fn found(museum: &Fake, paths: &str) -> Result<Vec<String>, String> {
    plan(museum, &Wanted::parse(paths)?, &Progress::default()).map(|f| f.iter().map(Entry::shown).collect()).map_err(|e| e.to_string())
}

struct Here {
    server: Arc<Server>,
    dir: PathBuf,
}

impl Drop for Here {
    fn drop(&mut self) {
        self.server.shut_down();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Here {
    /// A server with these volumes.
    fn new(tag: &str, volumes: &[&str]) -> Here {
        let dir = std::env::temp_dir().join(format!("drongo-parc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = Prefix::open(&dir).unwrap();
        crate::genesis::for_tests(&p);
        for (section, entry) in crate::prefix::profile::LISTENS {
            p.set(section, entry, "127.0.0.1:0").unwrap();
        }
        let server = Server::start(p).unwrap();
        for v in volumes {
            server.fs.create(&format!("{v}:D:O")).unwrap();
            server.fs.set_state(&format!("{v}:D:O"), State::Online).unwrap();
        }
        Here { server, dir }
    }

    /// Mirror, and wait for its end.
    fn mirror(&self, museum: &Arc<Fake>, paths: &str, volume: Option<&str>) -> Arc<Mirror> {
        let id = self.server.start_parc_mirror(museum.clone(), paths, volume.map(|v| format!("{v}:D:O")), Existing::KeepNewer).unwrap();
        for _ in 0..1000 {
            let m = self.server.parc_mirror().unwrap();
            assert_eq!(m.id, id);
            match m.stage() {
                Stage::Ended | Stage::Failed(_) => return m,
                Stage::Finding | Stage::Downloading | Stage::Restoring(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        panic!("it did not end")
    }

    fn failure(&self, museum: &Arc<Fake>, paths: &str, volume: Option<&str>) -> String {
        match self.mirror(museum, paths, volume).stage() {
            Stage::Failed(why) => why,
            other => panic!("{other:?}"),
        }
    }

    /// The volumes there are besides the server's own, by name.
    fn volumes(&self) -> Vec<(String, State)> {
        self.server.fs.volumes().unwrap().into_iter().filter(|v| v.name != self.server.name()).map(|v| (v.name, v.state)).collect()
    }

    /// How the restore went: its volumes, files and problem.
    fn restored(&self) -> (String, u64, Option<String>) {
        let r = self.server.last_restore().unwrap();
        (r.volume, r.files, r.problem)
    }

    fn download(&self) -> PathBuf {
        self.dir.join("parc-mirror")
    }

    /// The files of a folder of a drawer: name, version, type, date, author.
    fn files(&self, volume: &str, drawer: &str, folder: &str) -> Vec<(String, u16, Option<u32>, Option<i64>, Option<String>)> {
        let dir = self.server.fs.drawer_dir(&format!("{volume}:D:O"), drawer).join(folder);
        let tree = Tree::of(Share { server: volume.into(), volume: drawer.into(), dir });
        let files = tree.children(&Node::In { share: 0, rel: PathBuf::new() }).into_iter().filter(|c| !c.is_dir);
        files.map(|c| (String::from_utf8(c.name()).unwrap(), c.version(), c.meta.file_type, c.meta.created_on.map(|t| i64::from(t) - XEROX_EPOCH), c.meta.created_by.map(|u| u[2].clone()))).collect()
    }
}

#[test]
fn mirrored_files_have_their_names_versions_types_dates_and_authors_and_the_download_is_deleted() {
    let (museum, h) = (Arc::new(Fake::new(&CYAN, &[])), Here::new("facts", &["Cyan"]));
    assert_eq!(h.mirror(&museum, "[Cyan]", None).stage(), Stage::Ended);
    assert_eq!(h.restored(), ("Cyan".into(), 4, None));
    assert_eq!(h.files("Cyan", "Cedar6.1", ""), [(".what?".into(), 2, Some(4102), Some(50 - XEROX_EPOCH + 3600), None)]);
    assert_eq!(h.files("Cyan", "Cedar6.1", "Top"), [
        ("DLion.germ".into(), 9, Some(4101), Some(519_149_750), Some("Atkinson.pa".into())),
        ("Read.me".into(), 12, Some(2), Some(478_434_567), Some("Murray.PA".into())),
    ]);
    assert_eq!(h.files("Cyan", "Cedar6.1", "Top/Old.dm!1_")[0].4.as_deref(), Some("A=B"));
    assert!(!h.download().exists());
}

#[test]
fn each_file_goes_to_the_volume_named_as_its_own_or_all_to_the_one_chosen() {
    let (museum, h) = (Arc::new(Fake::new(&[GERM, BOOT], &[])), Here::new("targets", &["Cyan", "IO", "Mine"]));
    h.mirror(&museum, "[Cyan]<Cedar6.1>Top>*.germ, [IO]<Murray>", None);
    assert_eq!(h.restored(), ("Cyan, IO".into(), 2, None));
    assert_eq!((h.files("Cyan", "Cedar6.1", "Top").len(), h.files("IO", "Murray", "").len()), (1, 1));
    h.mirror(&museum, "*", Some("Mine"));
    assert_eq!(h.restored(), ("Mine".into(), 2, None));
    assert_eq!((h.files("Mine", "Cedar6.1", "Top").len(), h.files("Mine", "Murray", "").len()), (1, 1));
}

#[test]
fn missing_volumes_are_created_in_the_archives_spelling_and_others_used_whatever_their_case() {
    let (museum, h) = (Arc::new(Fake::new(&[CYAN[0], CYAN[1], CYAN[2], BOOT], &[])), Here::new("creates", &["io"]));
    h.mirror(&museum, "[cyan], [IO]<Murray>", None);
    assert_eq!(h.restored(), ("Cyan, io".into(), 4, None));
    assert_eq!(h.volumes(), [(h.server.qualify("Cyan"), State::Open), ("io:D:O".into(), State::Online)], "open, as Create Volume leaves one");
    h.mirror(&museum, "*", None);
    assert_eq!((h.restored().2, h.volumes().len()), (None, 2));
}

#[test]
fn a_mirror_that_restores_nothing_creates_no_volume() {
    let (museum, h) = (Arc::new(Fake::new(&[GERM, BOOT], &[])), Here::new("creates-none", &["Cyan"]));
    let only = [("Cyan:D:O".to_string(), State::Online)];
    assert!(h.failure(&museum, "[IO]<Murray>, [IO]<Murry>", None).contains("does not have [IO]<Murry>"));
    assert_eq!(h.volumes(), only);

    *museum.cancels.lock().unwrap() = Some(h.server.clone());
    h.mirror(&museum, "[IO]", None);
    assert_eq!(h.volumes(), only, "cancelled as it downloads");
    *museum.cancels.lock().unwrap() = None;

    museum.set("io/murray/DMT.boot!3", Some(b"broken"));
    h.failure(&museum, "[IO]", None);
    assert_eq!(h.volumes(), only, "the download failed");

    museum.set("io/murray/DMT.boot!3", None);
    h.mirror(&museum, "[IO]", None);
    assert_eq!((h.restored().1, h.volumes()), (0, only.to_vec()), "no file of it could be had");

    museum.set("io/murray/DMT.boot!3", Some(b"boot"));
    let held = h.server.hold_volume(crate::volumes::Target::volume("Cyan:D:O"), crate::server::file_backups::Kind::Backup).unwrap();
    h.server.start_parc_mirror(museum.clone(), "*", None, Existing::KeepNewer).unwrap();
    while h.server.parc_mirror().unwrap().stage() != Stage::Restoring(None) {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(h.server.cancel_parc_mirror());
    while h.server.parc_mirror().unwrap().stage() != Stage::Ended {
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(held);
    assert_eq!(h.volumes(), only, "cancelled as it waits for a backup of the first");
}

#[test]
fn nothing_is_downloaded_for_a_volume_that_cannot_be_used_or_over_another_file() {
    let other: File = ("Indigo", "Murray", "dmt.boot!3", b"another", "Binary", "14-Jun-1986 09:15:50 PDT", "UNKNOWN");
    let odd: File = ("It's", "Murray", "DMT.boot!3", b"boot", "Binary", "14-Jun-1986 09:15:50 PDT", "UNKNOWN");
    let (museum, h) = (Arc::new(Fake::new(&[GERM, BOOT, other, odd], &[])), Here::new("nowhere", &["IO", "Mine"]));
    assert_eq!(h.failure(&museum, "*", None), "Volume It's cannot be created: Illegal character.");
    assert!(h.failure(&museum, "[I*]", Some("Mine")).ends_with("would be the same file on one volume."));
    assert_eq!(h.failure(&museum, "[IO]", Some("Gone")), "There is no volume Gone here.");
    h.server.fs.set_state("IO:D:O", State::Closed).unwrap();
    assert_eq!(h.failure(&museum, "[IO], [Cyan]", None), "Volume IO is closed.");
    assert!(museum.asked().is_empty() && !h.download().exists());
    assert_eq!(h.volumes().len(), 2);
}

#[test]
fn paths_the_museum_has_nothing_at_are_named() {
    let museum = Fake::new(&CYAN, &[]);
    assert_eq!(found(&museum, "[Cyan], [IO]<Murray>, [Cyan]<Cedar6.1>Top>*.boot"), Err("The PARC archive does not have [IO]<Murray>, [Cyan]<Cedar6.1>Top>*.boot.".into()));
    assert_eq!(found(&museum, "[cyan]<cedar6.1>top>read.me").unwrap(), ["[Cyan]<Cedar6.1>Top>Read.me!12"], "in the spelling most of its files have");
}

#[test]
fn what_only_the_alto_archive_has_comes_from_there() {
    let only: File = ("Filene", "Smalltalk-76", "user.cm!1", b"cm", "Text", "14-Jun-1980 09:15:50 PDT", "Weyer");
    let museum = Fake::new(&[GERM], &[GERM, only]);
    let files = plan(&museum, &Wanted::parse("*").unwrap(), &Progress::default()).unwrap();
    assert_eq!(files.iter().map(|f| (f.volume.as_str(), f.archive)).collect::<Vec<_>>(), [("Cyan", Archive::Parc), ("Filene", Archive::Alto)]);
}

#[test]
fn files_with_the_same_content_are_fetched_once() {
    let copy: File = ("Cyan", "Cedar7.0", "DLion.germ!1", GERM.3, "Binary", "15-Jun-1986 09:15:50 PDT", "Atkinson.pa");
    let (museum, h) = (Arc::new(Fake::new(&[GERM, copy], &[])), Here::new("alike", &["Cyan"]));
    let m = h.mirror(&museum, "[Cyan]", None);
    assert_eq!((h.restored().1, museum.asked().len()), (2, 1));
    assert_eq!((m.progress.bytes.load(std::sync::atomic::Ordering::Relaxed), m.totals.bytes.load(std::sync::atomic::Ordering::Relaxed)), (8, 8));
    assert_eq!(h.files("Cyan", "Cedar7.0", "")[0].3, Some(519_149_750 + 86_400), "each has its own date");
}

#[test]
fn a_download_that_failed_is_kept_and_goes_on_where_it_ended() {
    let (museum, h) = (Arc::new(Fake::new(&CYAN, &[])), Here::new("again", &["Cyan"]));
    let read_me = "cyan/cedar6.1/top/Read.me!12";
    museum.set(read_me, Some(b"broken"));
    // First what it can fetch, so that this does not hang on which of the
    // four files comes first.
    let why = h.failure(&museum, "[Cyan]<Cedar6.1>Top>Read.me", None);
    assert_eq!(why, format!("xeroxparcarchive.computerhistory.org did not answer: status 400. What was downloaded is kept in {}.", h.download().display()));
    assert!(h.server.last_restore().is_none(), "nothing is restored of it");
    museum.set(read_me, None);
    h.mirror(&museum, "[Cyan]", None);
    let (_, files, problem) = h.restored();
    assert_eq!((files, problem), (3, Some(format!("1 of the files could not be downloaded, such as [Cyan]<Cedar6.1>Top>Read.me!12. The download is kept in {}.", h.download().display()))));
    museum.asked();
    museum.set(read_me, Some(b"text\r"));
    h.mirror(&museum, "[Cyan]", None);
    assert_eq!((h.restored(), museum.asked()), (("Cyan".into(), 1, None), vec![read_me.into()]));
    assert!(!h.download().exists());
}

#[test]
fn a_kept_download_adds_nothing_to_the_next_mirror() {
    let (museum, h) = (Arc::new(Fake::new(&[GERM, BOOT], &[])), Here::new("other", &["Cyan", "IO"]));
    museum.set("io/murray/DMT.boot!3", None);
    h.mirror(&museum, "*", None);
    assert!(h.restored().2.is_some());
    h.server.fs.delete_drawer("Cyan:D:O", "Cedar6.1").unwrap();
    museum.set("io/murray/DMT.boot!3", Some(b"boot"));
    h.mirror(&museum, "[IO]", None);
    assert_eq!(h.restored(), ("IO".into(), 1, None));
    assert!(h.server.fs.drawer("Cyan:D:O", "Cedar6.1").unwrap().is_none());
}

#[test]
fn a_cancelled_mirror_leaves_nothing_and_another_can_start() {
    let (museum, h) = (Arc::new(Fake::new(&CYAN, &[])), Here::new("cancel", &["Cyan"]));
    *museum.cancels.lock().unwrap() = Some(h.server.clone());
    assert_eq!(h.mirror(&museum, "[Cyan]<Cedar6.1>Top>*.germ", None).stage(), Stage::Ended);
    assert!(h.server.last_restore().is_none() && !h.download().exists());
    assert!(!h.server.cancel_parc_mirror());
    *museum.cancels.lock().unwrap() = None;
    h.mirror(&museum, "[Cyan]", None);
    assert_eq!(h.restored().1, 4);
}

#[test]
fn a_mirror_waits_for_a_backup_of_its_volume_and_can_still_be_cancelled() {
    let (museum, h) = (Arc::new(Fake::new(&CYAN, &[])), Here::new("waits", &["Cyan"]));
    let held = h.server.hold_volume(crate::volumes::Target::volume("Cyan:D:O"), crate::server::file_backups::Kind::Backup).unwrap();
    let start = |h: &Here| {
        h.server.start_parc_mirror(museum.clone(), "[Cyan]", None, Existing::KeepNewer).unwrap();
        while h.server.parc_mirror().unwrap().stage() != Stage::Restoring(None) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(h.download().exists() && h.server.start_parc_mirror(museum.clone(), "*", None, Existing::KeepNewer).is_err(), "one at a time");
    };
    start(&h);
    assert!(h.server.cancel_parc_mirror());
    while h.server.parc_mirror().unwrap().stage() != Stage::Ended {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(h.server.last_restore().is_none() && !h.download().exists());
    start(&h);
    drop(held);
    while h.server.parc_mirror().unwrap().stage() != Stage::Ended {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(h.restored(), ("Cyan".into(), 4, None));
}

#[test]
fn of_the_records_of_one_name_the_one_that_fits_the_file_counts() {
    let older: File = (GERM.0, GERM.1, GERM.2, b"older germ", "Text", "14-Jun-1984 09:15:50 PDT", "Other.pa");
    for (n, files) in [[GERM, older], [older, GERM]].iter().enumerate() {
        let (museum, h) = (Arc::new(Fake::new(files, &[])), Here::new(&format!("records{n}"), &["Cyan"]));
        museum.set("cyan/cedar6.1/top/DLion.germ!9", Some(older.3));
        h.mirror(&museum, "[Cyan]", None);
        assert_eq!(h.files("Cyan", "Cedar6.1", "Top")[0].4.as_deref(), Some("Other.pa"));
    }
}

#[test]
fn cyans_font_drawers_are_put_together_when_a_path_names_one() {
    const DATE: &str = "14-Jun-1986 09:15:50 PDT";
    fn df(exports: &'static str) -> &'static [u8] {
        exports.as_bytes()
    }
    let file = |volume, folders, name, data| -> File { (volume, folders, name, data, "Text", DATE, "UNKNOWN") };
    let files = [
        file("Indigo", "Fonts>Top", "TiogaFonts.df!5", df("Exports [Fonts]<Fonts>TiogaFonts>\r  Gacha.ks!3  22-Jun-84 10:00:00 PDT\r")),
        file("Indigo", "Fonts>Top", "PressFonts.df!1", df("-- fonts\rExports [Fonts]<PressFonts>\r\r-- one\r  Logo.ac!2  22-Jun-84 10:00:00 PDT\r")),
        file("Indigo", "Fonts>Top", "FontMetrics.df!2", df("Exports [Fonts]<Fonts>FontMetrics>\r  Gacha.tfm!1  22-Jun-84 10:00:00 PDT\r")),
        file("Indigo", "Fonts>Top", "FontMetrics.df!1", b"earlier"),
        file("Indigo", "PressFonts", "Logo.ac!2", b"logo"),
        file("_CDCSL_93-16_", "1>Cedar>imagerfonts>xerox>tiogafonts", "gacha.ks", b"gacha"),
        file("Cyan", "CedarFonts>FontMetrics", "gacha.tfm", b"metrics"),
    ];
    let museum = Fake::new(&files, &[]);
    assert_eq!(found(&museum, "[Cyan]").unwrap(), ["[Cyan]<CedarFonts>FontMetrics>gacha.tfm!1"]);
    assert_eq!(found(&museum, "[Cyan]<PressFonts>, [Cyan]<Fonts>TiogaFonts>").unwrap(), ["[Cyan]<Fonts>TiogaFonts>Gacha.ks!3", "[Cyan]<PressFonts>Logo.ac!2"]);
    assert_eq!(found(&museum, "[Cyan]<CedarFonts>").unwrap().len(), 5, "the four DF files beside its own");
    let files = plan(&museum, &Wanted::parse("[Cyan]<Fonts>").unwrap(), &Progress::default()).unwrap();
    let gacha = files.iter().find(|f| f.name == "Gacha.ks").unwrap();
    assert_eq!((gacha.records[0].made, gacha.records[0].path.as_str()), (456_771_600, "_cdcsl_93-16_/1/cedar/imagerfonts/xerox/tiogafonts/gacha.ks"));
}

#[test]
fn a_list_that_is_cut_short_or_names_no_plain_file_ends_the_mirror() {
    let list = |line: &str| {
        let museum = Fake::new(&[], &[]);
        museum.set("cross_reference.html", Some(format!("{line}\n</html>").as_bytes()));
        found(&museum, "*")
    };
    let line = |folder: &str, rest: &str| format!("<li><a href=\"cyan/a/.index.html\">{folder}</a>{rest}</li>");
    assert_eq!(list(&line("[Cyan]&lt;A&gt;", "x!1 4 ff 14-Jun-1986 09:15:50 PDT Text UNKNOWN 0 0 0")).unwrap(), ["[Cyan]<A>x!1"]);
    for name in ["../x!1", "a/b!1", "a\\b!1", "..", "&lt;x!1"] {
        assert!(list(&line("[Cyan]&lt;A&gt;", &format!("{name} 4 ff 14-Jun-1986 09:15:50 PDT Text UNKNOWN 0 0 0"))).unwrap_err().contains("cannot read"), "{name}");
    }
    for rest in ["", "x", "x!1 4 ff", "x!1 999999999999 ff 14-Jun-1986 09:15:50 PDT Text UNKNOWN 0 0 0", "x!1 4 ff 14-Jun-1986 09:15:50 PDT Text"] {
        assert!(list(&line("[Cyan]&lt;A&gt;", rest)).is_err(), "{rest}");
    }
    for folder in ["[..]&lt;A&gt;", "[Cyan]&lt;..&gt;", "[Cyan]&lt;A>>B&gt;"] {
        assert!(list(&line(folder, "x!1 4 ff 14-Jun-1986 09:15:50 PDT Text UNKNOWN 0 0 0")).unwrap_err().contains("does not have"), "{folder}");
    }
}

/// The museum itself: `cargo test --lib parc -- --ignored --nocapture`.
#[test]
#[ignore = "asks the museum for its lists and a few small files"]
fn the_museum_answers_as_expected() {
    let site = Arc::new(Site::new());
    let all = plan(&*site, &Wanted::parse("*").unwrap(), &Progress::default()).unwrap();
    let volumes: std::collections::BTreeSet<_> = all.iter().map(|f| f.volume.as_str()).collect();
    println!("{} files on {volumes:?}", all.len());
    assert!(all.len() > 200_000 && volumes.len() == 18);
    let h = Here::new("live", &["Mine"]);
    let paths = "[IO]<Murray>DMT.boot, [Cyan]<D0>Klamath>D0.eg, [Indigo]<Fonts>Top>, [_CD8_]<Dorado>UnBug.bfs!1_>, [Cyan]<PressFonts>";
    h.server.start_parc_mirror(site, paths, Some("Mine:D:O".into()), Existing::KeepNewer).unwrap();
    while matches!(h.server.parc_mirror().unwrap().stage(), Stage::Finding | Stage::Downloading | Stage::Restoring(_)) {
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("{:?} {:?}", h.server.parc_mirror().unwrap().stage(), h.server.last_restore());
    println!("{:?} {:?}", h.files("Mine", "Murray", ""), h.files("Mine", "Fonts", "Top"));
    assert!(h.server.last_restore().is_some_and(|r| r.problem.is_none() && r.files > 40));
}
