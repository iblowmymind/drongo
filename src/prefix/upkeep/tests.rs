use super::*;
use std::path::PathBuf;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, name TEXT COLLATE XEROX UNIQUE, body BLOB);";

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("drongo-upkeep-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fill(c: &Connection, rows: i64) {
    c.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1) INSERT INTO t SELECT i, 'row ' || i, zeroblob(4000) FROM n", [rows]).unwrap();
}

fn rows(path: &Path) -> i64 {
    reader(path).unwrap().query_row("SELECT count(*) FROM t", [], |r| r.get(0)).unwrap()
}

/// How many commits are in the write-ahead log of the database `path`: its
/// frames that say how many pages the database then has.
fn commits(path: &Path) -> usize {
    const HEADER: usize = 32;
    const FRAME: usize = 24 + 4096;
    let log = std::fs::read(path.with_extension("db-wal")).unwrap();
    log.get(HEADER..).unwrap_or_default().as_chunks::<FRAME>().0.iter().filter(|f| f[4..8] != [0; 4]).count()
}

#[test]
fn opening_a_new_database_waits_for_the_disk_once_and_an_unchanged_one_never() {
    let p = temp("commits").join("a.db");
    let many: String = (0..20).map(|i| format!("CREATE TABLE IF NOT EXISTS t{i} (id INTEGER PRIMARY KEY);")).collect();
    let first = Db::open(&p, &many).unwrap();
    assert_eq!(commits(&p), 1, "all of its tables in one commit");
    // `first` stays open, or closing it would empty the log.
    let again = Db::open(&p, &many).unwrap();
    assert_eq!(commits(&p), 1, "nothing to write");
    drop((first, again));
}

#[test]
fn a_database_waits_for_the_disk_at_each_commit_except_while_it_repeats_a_start() {
    const NORMAL: i64 = 1;
    const FULL: i64 = 2;
    let db = Db::open(&temp("waits").join("a.db"), TABLE).unwrap();
    let waits = || number(&db.lock(), "synchronous").unwrap();
    assert_eq!(waits(), FULL);
    assert_eq!(db.repeatable(waits), NORMAL);
    assert_eq!(waits(), FULL);
}

#[test]
fn a_new_prefixs_whole_profile_is_written_in_one_commit() {
    let d = temp("profile");
    let p = super::super::Prefix::open(&d).unwrap();
    assert!(p.config.at_once(|c| c.query_row("SELECT count(*) FROM profile", [], |r| r.get::<_, i64>(0))).unwrap() > 20);
    assert_eq!(commits(&d.join("config.db")), 2, "its tables, then its entries");
}

#[test]
fn compacting_gives_deleted_rows_space_back_and_empties_the_write_ahead_log() {
    let p = temp("compact").join("a.db");
    let db = Db::open(&p, TABLE).unwrap();
    fill(&db.lock(), 2000);
    db.lock().execute("DELETE FROM t WHERE id > 10", []).unwrap();
    let go = AtomicBool::new(false);
    let freed = db.compact(&go).unwrap();
    assert!(freed > 1900 * 4000, "{freed}");
    assert!(std::fs::metadata(&p).unwrap().len() < 100_000);
    assert_eq!(std::fs::metadata(p.with_file_name("a.db-wal")).unwrap().len(), 0);
    assert_eq!(rows(&p), 10);
    assert_eq!(db.compact(&go).unwrap(), 0, "nothing is left to give back");
}

#[test]
fn a_database_made_before_compacting_was_known_is_compacted_too() {
    let p = temp("old").join("a.db");
    let c = Connection::open(&p).unwrap();
    c.create_collation(c"XEROX", crate::xns::xchar::compare).unwrap();
    c.execute_batch(TABLE).unwrap();
    fill(&c, 500);
    drop(c);
    let db = Db::open(&p, TABLE).unwrap();
    db.lock().execute("DELETE FROM t", []).unwrap();
    assert!(db.compact(&AtomicBool::new(false)).unwrap() > 490 * 4000);
}

#[test]
fn a_copy_and_a_check_wait_for_nobody_who_has_the_database() {
    let d = temp("copy");
    let db = Db::open(&d.join("a.db"), TABLE).unwrap();
    fill(&db.lock(), 100);
    let held = db.lock();
    held.execute_batch("BEGIN IMMEDIATE; DELETE FROM t;").unwrap();
    check(&d.join("a.db")).unwrap();
    db.copy_to(&d.join("b.db")).unwrap();
    held.execute_batch("COMMIT;").unwrap();
    assert_eq!((rows(&d.join("a.db")), rows(&d.join("b.db"))), (0, 100), "the copy is of the moment before the change");
    check(&d.join("b.db")).unwrap();
}

#[test]
fn a_damaged_database_and_a_newer_one_do_not_pass_the_check() {
    let d = temp("check");
    let p = d.join("a.db");
    let db = Db::open(&p, TABLE).unwrap();
    fill(&db.lock(), 200);
    drop(db);
    let mut b = std::fs::read(&p).unwrap();
    let at = b.len() / 2 / 4096 * 4096;
    b[at..at + 4096].fill(0x55);
    std::fs::write(d.join("bad.db"), b).unwrap();
    assert!(matches!(check(&d.join("bad.db")), Err(Error::Damaged(_))));
    std::fs::write(d.join("text.db"), "not a database, though it is long enough to have been one, or nearly").unwrap();
    assert!(matches!(check(&d.join("text.db")), Err(Error::Damaged(_))));
    let db = Db::open(&p, TABLE).unwrap();
    db.lock().execute("UPDATE meta SET value = '99' WHERE key = 'schema'", []).unwrap();
    assert!(matches!(check(&p), Err(Error::Newer(99))));
}
