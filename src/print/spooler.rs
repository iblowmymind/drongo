//! The Print Service's printers and queue (`print/config.db`).  A printer
//! keeps its fonts in `print/<printer>/fnt/`, the masters waiting in
//! `spool/` and every document it printed as a PDF in `hist/`.  A master
//! is imaged by the Interpress interpreter for the printer it has: sent
//! to the 4045 Laser CP emulation in its bitmap mode, the 4045's job
//! going in the history, or imaged in every color it asks for on the true
//! color printer.

use super::interpress::CanvasPixels;
use super::Paper;
pub use super::settings::*;
use crate::prefix::{secret::Sealer, Db, Error};
use crate::xns::filing::tree::host_name;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, Weak};
use crate::xns::client::{printing, Endpoint};
use crate::xns::courier::FileSource;
use crate::xns::idp::Addr;
use crate::xns::spool::{self, Spool};
use std::time::Duration;

mod folders;
mod preview;
mod render;

pub use folders::{DataFile, Fetch, Folder, FontKind, RemoteDirectory};
pub(crate) use preview::picture;
pub use preview::{NoPreview, Preview};

pub type Result<T> = std::result::Result<T, Error>;

/// The most bytes one master may have: it comes and goes a piece at a
/// time, but imaging it takes it into memory.
pub const MAX_MASTER: u64 = 1 << 30;
/// The most bytes of a file kept in a printer's folders.
pub const MAX_DATA_FILE: usize = 32 << 20;
/// The most documents a queue holds.
pub const MAX_QUEUE: usize = 500;
/// The most copies of one document printed (Drongo's bound on one
/// output; SDS 14's Print Test Pattern takes up to 100).
const MAX_COPIES: u32 = super::interpress::job::MAX_COPIES as u32;
/// How many finished documents' records are kept per printer.
const HISTORY: i64 = 2000;

/// A document's status, as Printing's InterpressMasterStatus numbers it.
/// 5, rejected, is one no Print Service of SDS gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending = 0,
    InProgress = 1,
    Completed = 2,
    CompletedWithWarning = 3,
    Unknown = 4,
    Aborted = 6,
    Canceled = 7,
    Held = 8,
}

impl Status {
    /// Whether the document is done with: completed, aborted or canceled.
    pub fn is_final(self) -> bool {
        matches!(self, Status::Completed | Status::CompletedWithWarning | Status::Aborted | Status::Canceled)
    }

    fn from_code(c: i64) -> Status {
        match c {
            0 => Status::Pending,
            1 => Status::InProgress,
            2 => Status::Completed,
            3 => Status::CompletedWithWarning,
            6 => Status::Aborted,
            7 => Status::Canceled,
            8 => Status::Held,
            _ => Status::Unknown,
        }
    }

    /// As the Print Service lists documents.
    pub fn text(self) -> &'static str {
        match self {
            Status::Pending => "Queued",
            Status::InProgress => "Formatting",
            Status::Completed => "Completed",
            Status::CompletedWithWarning => "Completed with warnings",
            Status::Unknown => "Unknown",
            Status::Aborted => "Aborted",
            Status::Canceled => "Canceled",
            Status::Held => "Held",
        }
    }
}

/// The Print Service's statistics, as Show Status shows them to an
/// enabled user: each since boot and in all (since Reset Statistics).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    Printed,
    Aborted,
    QueueFailures,
    TestPatterns,
    RecoveryRetries,
    PurgedAtRecovery,
    /// The pages of every copy (Show Statistics gives them).
    Pages,
}

/// A statistic's counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub since_reset: u64,
    pub since_boot: u64,
    pub total: u64,
}

impl Stat {
    /// Those Show Status shows, in its order.
    pub const SHOWN: [Stat; 6] = [Stat::Printed, Stat::Aborted, Stat::QueueFailures, Stat::TestPatterns, Stat::RecoveryRetries, Stat::PurgedAtRecovery];

    pub fn text(self) -> &'static str {
        match self {
            Stat::Printed => "Documents printed",
            Stat::Aborted => "Documents canceled",
            Stat::QueueFailures => "Queue failures",
            Stat::TestPatterns => "Test pattern requests",
            Stat::RecoveryRetries => "Recovery retry requests",
            Stat::PurgedAtRecovery => "Docs purged at recovery",
            Stat::Pages => "Pages printed",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Stat::Printed => "printed",
            Stat::Aborted => "aborted",
            Stat::QueueFailures => "queue_failures",
            Stat::TestPatterns => "test_patterns",
            Stat::RecoveryRetries => "recovery_retries",
            Stat::PurgedAtRecovery => "purged",
            Stat::Pages => "pages",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub id: i64,
    pub printer: String,
    pub name: String,
    pub sender: String,
    pub submitted: i64,
    pub status: Status,
    pub message: String,
    pub pages: u32,
    /// The copies asked for; what the master itself says when none.  Once
    /// it is printed, those there are.
    pub copies: Option<u32>,
    /// When it was completed, aborted or canceled (0 until then).
    pub finished: i64,
    pub options: Options,
}

impl Document {
    /// A test pattern has no banner page and is counted by itself.
    fn is_test_pattern(&self) -> bool {
        self.sender == TEST_PATTERN
    }
}

/// The place behind every other document: SDS 14's
/// `PrintQueueImpl.GetPosition` puts a document that joins the queue, takes
/// another priority, is released or is put back after the last one of its
/// own priority.
const LAST_PLACE: &str = "(SELECT COALESCE(MAX(place), 0) + 1 FROM documents)";

/// A document's priority, higher printing first: Printing's priorityHint
/// gives the middle three, an enabled user the outer two (Change Job
/// Priority), and one put back in the queue while it was printed takes
/// "System Higher", so it is printed next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    SaLow = -1,
    Low = 0,
    #[default]
    Normal = 1,
    High = 2,
    SaHigh = 3,
    SystemHigher = 4,
}

impl Priority {
    /// Those an enabled user may give a document.
    pub const ALL: [Priority; 5] = [Priority::SaLow, Priority::Low, Priority::Normal, Priority::High, Priority::SaHigh];
    /// Those a user may give their own documents.
    pub const USER: [Priority; 3] = [Priority::Low, Priority::Normal, Priority::High];

    pub fn text(self) -> &'static str {
        match self {
            Priority::SaLow => "SALow",
            Priority::Low => "Low",
            Priority::Normal => "Normal",
            Priority::High => "High",
            Priority::SaHigh => "SAHigh",
            Priority::SystemHigher => "System Higher",
        }
    }

    pub fn parse(s: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|p| p.text().eq_ignore_ascii_case(s))
    }

    fn from_code(c: i64) -> Priority {
        match c {
            -1 => Priority::SaLow,
            0 => Priority::Low,
            2 => Priority::High,
            3 => Priority::SaHigh,
            4 => Priority::SystemHigher,
            _ => Priority::Normal,
        }
    }
}

/// What a request asks of its printing beyond the copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    /// The pages to print, first and last, counted from 1 (Printing's
    /// pagesToPrint); all when none.
    pub pages: Option<(u16, u16)>,
    pub priority: Priority,
    /// Whom the output is for, named on the banner page (Printing's
    /// recipientName; the sender when empty).
    pub recipient: String,
    /// The release key (Printing's releaseKey, an Authentication
    /// HashedPassword): a request with one is held until it is released
    /// with the password that hashes to it (SDS 14 `NSPrintImpl.Print` puts
    /// a key other than 177777B on the job; the PS Executive's Release Job
    /// asks for the password).  None for 177777B, the default.
    pub release_key: Option<u16>,
    /// When the document was made, in Courier's time (Printing's
    /// printObjectCreateDate); a Xerox Print Service puts it on the banner.
    pub created: Option<u32>,
    /// What the sender says to go on the banner page (Printing's message;
    /// SDS 14 `NSPrintImpl.Print` makes it the job's comment).
    pub message: String,
    /// Its copies stapled (only a Target Print Service may).
    pub staple: bool,
    /// Printed on both sides, or on one; what the master or the printer says
    /// when none.
    pub two_sided: Option<bool>,
    /// The paper asked for (Printing's mediumHint); the printer's default
    /// when none.
    pub paper: Option<Paper>,
    /// How the workstation it came from sends a color canvas.
    pub canvas: CanvasPixels,
}

/// What Release Job did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    Released,
    WrongPassword,
    NotHeld,
}

/// What became of a request to print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submitted {
    /// It has this document ID.
    Queued(i64),
    /// The queue holds `MAX_QUEUE` documents already.
    QueueFull,
}

/// An Interpress master to queue.
pub enum Master<'a> {
    Bytes(&'a [u8]),
    /// Written to disk as it came (`Spooler::receive`).
    Spool(Spool),
}

impl<'a> From<&'a [u8]> for Master<'a> {
    fn from(b: &'a [u8]) -> Master<'a> {
        Master::Bytes(b)
    }
}

impl From<Spool> for Master<'_> {
    fn from(s: Spool) -> Self {
        Master::Spool(s)
    }
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS printers (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    queuing_by TEXT, queuing_reason TEXT,
    printing_by TEXT, printing_reason TEXT,
    paper TEXT NOT NULL DEFAULT 'Letter',
    substitution TEXT NOT NULL DEFAULT 'Modern'
);
CREATE TABLE IF NOT EXISTS stats (
    printer TEXT NOT NULL COLLATE NOCASE,
    k TEXT NOT NULL,
    total INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (printer, k)
);
CREATE TABLE IF NOT EXISTS directories (
    printer TEXT PRIMARY KEY COLLATE NOCASE,
    path TEXT NOT NULL,
    user TEXT NOT NULL,
    key BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS targets (
    printer TEXT PRIMARY KEY COLLATE NOCASE,
    name TEXT NOT NULL,
    net INTEGER NOT NULL,
    host BLOB NOT NULL,
    papers TEXT NOT NULL DEFAULT '1',
    staple INTEGER NOT NULL DEFAULT 0,
    two_sided INTEGER NOT NULL DEFAULT 0,
    forwarding TEXT NOT NULL DEFAULT 'Okay.'
);
CREATE TABLE IF NOT EXISTS documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    printer TEXT NOT NULL COLLATE NOCASE,
    name TEXT NOT NULL,
    sender TEXT NOT NULL,
    submitted INTEGER NOT NULL,
    status INTEGER NOT NULL,
    message TEXT NOT NULL DEFAULT '',
    pages INTEGER NOT NULL DEFAULT 0,
    copies INTEGER NOT NULL DEFAULT 1
);
";

pub struct Spooler {
    db: Db,
    root: PathBuf,
    /// Statistics since boot, by printer and statistic.
    since_boot: Mutex<std::collections::HashMap<(String, &'static str), u64>>,
    /// Woken when a document is queued or printing starts.
    wake: (Mutex<bool>, Condvar),
    /// Where a Formatting Print Service's connections start.
    client: Mutex<Weak<Endpoint>>,
    /// What becomes of printers and documents, for the server log
    /// (Executives show it).
    log: Mutex<Option<Logger>>,
    /// Fetches a file from a printer's Remote Alternate directory.
    fetch: Mutex<Option<Fetch>>,
    /// Which font files hold their characters encrypted, with the size and
    /// time of the file read.
    encrypted: Mutex<std::collections::HashMap<PathBuf, (u64, i64, bool)>>,
    /// Seals the password keys kept for those directories.
    sealer: Arc<Sealer>,
    /// How far the server's clock is from the host's, in seconds.
    clock_offset: AtomicI64,
}

type Logger = Box<dyn Fn(&str) + Send + Sync>;

/// How long a Formatting Print Service waits before it tries a document
/// its Target Print Service did not take again.
const FORWARD_RETRY: Duration = Duration::from_secs(10);

/// A Formatting Print Service's Target Print Service (Set Target Print
/// Service): where its documents go, and the paper handling it last
/// reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Its Clearinghouse name; empty if it was given as an address.
    pub name: String,
    pub net: u32,
    pub host: [u8; 6],
    /// KnownPaperSize numbers (Printing3.cr): usLetter 1, usLegal 2, A4 7.
    pub papers: Vec<u16>,
    pub staple: bool,
    pub two_sided: bool,
    /// The last forwarding status, as Show Status gives it ("Okay.").
    pub forwarding: String,
}

impl Target {
    /// The Printing program's address: the Courier socket.
    pub fn addr(&self) -> Addr {
        Addr { net: self.net.to_be_bytes(), host: self.host, socket: crate::xns::COURIER_SOCKET }
    }
}

/// The columns added since the tables were first made.
const ADDED: [(&str, &str, &str); 27] = [
    ("printers", "banner", "TEXT NOT NULL DEFAULT 'set'"),
    ("printers", "number", "INTEGER NOT NULL DEFAULT 0"),
    ("printers", "power", "TEXT NOT NULL DEFAULT 'full'"),
    // What a printer added before there were models is; `add_printer` names
    // a new one's.
    ("printers", "model", "TEXT NOT NULL DEFAULT '4045'"),
    ("printers", "papers", "TEXT NOT NULL DEFAULT ''"),
    ("printers", "banner_detail", "TEXT NOT NULL DEFAULT 'verbose'"),
    ("printers", "banner_master", "TEXT NOT NULL DEFAULT ''"),
    ("printers", "banner_paper", "TEXT NOT NULL DEFAULT ''"),
    ("printers", "error_page", "TEXT NOT NULL DEFAULT 'none'"),
    ("printers", "error_paper", "TEXT NOT NULL DEFAULT ''"),
    ("printers", "plex", "TEXT NOT NULL DEFAULT 'simplex'"),
    ("printers", "on_run", "TEXT NOT NULL DEFAULT 'start'"),
    ("stats", "at_reset", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "retried", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "finished", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "first_page", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "last_page", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "priority", "INTEGER NOT NULL DEFAULT 1"),
    ("documents", "recipient", "TEXT NOT NULL DEFAULT ''"),
    ("documents", "release_key", "INTEGER NOT NULL DEFAULT 65535"),
    ("documents", "canvas_exchanged", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "created", "INTEGER"),
    ("documents", "comment", "TEXT NOT NULL DEFAULT ''"),
    ("documents", "staple", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "two_sided", "INTEGER NOT NULL DEFAULT 0"),
    ("documents", "paper", "TEXT NOT NULL DEFAULT ''"),
    ("documents", "place", "INTEGER NOT NULL DEFAULT 0"),
];

/// The Print Service's words for a paper size: "8.5\" x 11\"".
pub fn paper_text(n: u16) -> &'static str {
    match n {
        1 => "8.5\" x 11\"",
        2 => "8.5\" x 14\"",
        7 => "A4",
        _ => "other",
    }
}

/// The sender a test pattern is kept under.
const TEST_PATTERN: &str = "Test Pattern";
/// The row of `stats` that says when they were last reset.
const RESET_AT: &str = "reset_at";

/// The file a queued document's master is in.
fn spool_name(id: i64) -> String {
    format!("{id}.ip")
}

/// "Forwarding status = …" for a failed Print call (Print Service 10.0,
/// Formatting Print Service status messages).
pub fn forwarding_text(f: &printing::Failure) -> &'static str {
    match f {
        printing::Failure::Net(crate::xns::client::Error::Detached) => "Transmission medium problem.",
        printing::Failure::Net(crate::xns::client::Error::NoAnswer) => "Target Print Service not responding.",
        printing::Failure::Net(crate::xns::client::Error::Busy) => "Target Print Service busy.",
        printing::Failure::Net(_) => "Connection error.",
        printing::Failure::Remote(0 | 9) => "Target Print Service busy.",
        printing::Failure::Remote(1) => "Insufficient space on Target Print Service.",
        printing::Failure::Remote(3) => "Document too large.",
        printing::Failure::Remote(4) => "Requested paper size unavailable.",
        printing::Failure::Remote(5) => "Target Print Service unavailable.",
        printing::Failure::Remote(6) => "Queuing disabled at Target Print Service.",
        printing::Failure::Remote(7) => "Target Print Service queue full.",
        printing::Failure::Remote(11) => "Connection error.",
        printing::Failure::Remote(12) => "Transfer error.",
        printing::Failure::Remote(_) | printing::Failure::Protocol => "Unknown problem.",
    }
}

fn switch(by: Option<String>, reason: Option<String>) -> Switch {
    let by = by.unwrap_or_default();
    match reason {
        None => Switch::Started { by },
        Some(reason) => Switch::Stopped { by, reason },
    }
}

impl Spooler {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// Open `print/config.db` under the prefix folder `root` (`print/`).
    pub fn open(root: &Path, sealer: Arc<Sealer>) -> Result<Arc<Spooler>> {
        std::fs::create_dir_all(root)?;
        let db = Db::open(&root.join("config.db"), SCHEMA)?;
        {
            // Prefixes made before these columns lack them.
            let c = db.lock();
            for (table, column, kind) in ADDED {
                let has: bool = c.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = '{column}'"))?.exists([])?;
                if !has {
                    c.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"), [])?;
                }
            }
            c.execute("UPDATE printers SET number = rowid WHERE number = 0", [])?;
        }
        let s = Arc::new(Spooler { db, root: root.to_path_buf(), since_boot: Mutex::new(Default::default()), wake: (Mutex::new(false), Condvar::new()), client: Mutex::new(Weak::new()), log: Mutex::new(None), fetch: Mutex::new(None), encrypted: Mutex::default(), sealer, clock_offset: AtomicI64::new(0) });
        for p in s.printers()? {
            spool::sweep(&s.dir(&p.name).join("spool"));
        }
        // A document found in progress at restart is tried once more, before
        // the others, and one with a release key waits to be released again;
        // one found in progress again is aborted (SDS 14
        // `PrintQueueImpl.Initialize`).
        let found: Vec<(i64, String, bool)> = {
            let c = s.db.lock();
            let mut q = c.prepare("SELECT id, printer, retried FROM documents WHERE status = 1")?;
            let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        for (id, printer, retried) in found {
            if retried {
                s.db.lock().execute("UPDATE documents SET status = 6, message = 'Purged at recovery' WHERE id = ?1", [id])?;
                s.count(&printer, Stat::PurgedAtRecovery);
            } else {
                s.db.lock().execute(&format!("UPDATE documents SET status = CASE release_key WHEN 65535 THEN 0 ELSE 8 END, priority = CASE release_key WHEN 65535 THEN 4 ELSE priority END, place = {LAST_PLACE}, retried = 1 WHERE id = ?1"), [id])?;
                s.count(&printer, Stat::RecoveryRetries);
            }
        }
        for p in s.printers()? {
            s.make_folders(&p.name)?;
        }
        Ok(s)
    }

    /// The printer's folder, and its fonts, spool and history folders.
    pub fn dir(&self, printer: &str) -> PathBuf {
        self.root.join(host_name(printer.as_bytes()))
    }

    /// Count one of a statistic.
    pub fn count(&self, printer: &str, stat: Stat) {
        self.count_all(printer, stat, 1);
    }

    fn count_all(&self, printer: &str, stat: Stat, n: u64) {
        *self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).entry((printer.to_ascii_lowercase(), stat.key())).or_default() += n;
        let _ = self.db.lock().execute("INSERT INTO stats (printer, k, total) VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET total = total + ?3", params![printer, stat.key(), n as i64]);
    }

    /// A statistic's counts.
    pub fn stat(&self, printer: &str, stat: Stat) -> Count {
        let since_boot = self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).get(&(printer.to_ascii_lowercase(), stat.key())).copied().unwrap_or(0);
        let (total, at_reset): (i64, i64) = self.db.lock().query_row("SELECT total, at_reset FROM stats WHERE printer = ?1 AND k = ?2", params![printer, stat.key()], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten().unwrap_or((0, 0));
        Count { since_reset: total.saturating_sub(at_reset) as u64, since_boot, total: total as u64 }
    }

    /// Reset Statistics: every count since boot and since the last reset
    /// back to zero; the totals stay.
    pub fn reset_statistics(&self, printer: &str) -> Result<()> {
        self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).retain(|(p, _), _| !p.eq_ignore_ascii_case(printer));
        let c = self.db.lock();
        c.execute("UPDATE stats SET at_reset = total WHERE printer = ?1", [printer])?;
        c.execute("INSERT INTO stats (printer, k, total) VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET total = ?3", params![printer, RESET_AT, crate::store::now_unix()])?;
        Ok(())
    }

    /// When the statistics were last reset.
    pub fn statistics_reset(&self, printer: &str) -> Option<i64> {
        self.db.lock().query_row("SELECT total FROM stats WHERE printer = ?1 AND k = ?2", params![printer, RESET_AT], |r| r.get(0)).optional().ok().flatten()
    }

    /// When a document was last done with.
    pub fn last_activity(&self, printer: &str) -> Option<i64> {
        self.db.lock().query_row("SELECT max(finished) FROM documents WHERE printer = ?1 AND finished > 0", [printer], |r| r.get(0)).ok().flatten()
    }

    /// Change how a printer is set; what its model cannot do is dropped
    /// (`Settings::fit`).
    pub fn change(&self, name: &str, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let Some(p) = self.printer(name)? else { return Ok(()) };
        let mut s = p.settings;
        change(&mut s);
        s.fit(p.model);
        let code = |p: Option<Paper>| p.map_or(String::new(), |p| p.code());
        let papers: Vec<String> = s.papers.iter().map(Paper::code).collect();
        self.db.lock().execute(
            "UPDATE printers SET paper = ?2, papers = ?3, substitution = ?4, banner = ?5, banner_detail = ?6, banner_master = ?7, banner_paper = ?8, error_page = ?9, error_paper = ?10, plex = ?11, on_run = ?12 WHERE name = ?1",
            params![name, s.paper.code(), papers.join(","), s.substitution, s.banner.code(), s.banner_detail.code(), s.banner_master.unwrap_or_default(), code(s.banner_paper), s.error_page.code(), code(s.error_paper), s.plex.code(), if s.on_run == OnRun::Wait { "wait" } else { "start" }],
        )?;
        Ok(())
    }

    pub fn set_power(&self, name: &str, p: Power) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET power = ?2 WHERE name = ?1", params![name, if p == Power::Low { "low" } else { "full" }])?;
        Ok(())
    }

    /// Rename a printer: its folder, queue and statistics go with it.
    pub fn rename_printer(&self, name: &str, new_name: &str) -> Result<bool> {
        if self.printer(new_name)?.is_some() || self.printer(name)?.is_none() {
            return Ok(false);
        }
        let (from, to) = (self.dir(name), self.dir(new_name));
        if from != to && from.exists() {
            std::fs::rename(&from, &to)?;
        }
        let c = self.db.lock();
        c.execute("UPDATE printers SET name = ?2 WHERE name = ?1", params![name, new_name])?;
        c.execute("UPDATE documents SET printer = ?2 WHERE printer = ?1", params![name, new_name])?;
        c.execute("UPDATE stats SET printer = ?2 WHERE printer = ?1", params![name, new_name])?;
        c.execute("UPDATE targets SET printer = ?2 WHERE printer = ?1", params![name, new_name])?;
        c.execute("UPDATE directories SET printer = ?2 WHERE printer = ?1", params![name, new_name])?;
        Ok(true)
    }

    /// Print a test pattern now, whether or not printing and queuing are
    /// started; the document's ID.
    pub fn print_test_pattern(self: &Arc<Self>, printer: &str, name: &str, copies: u32) -> Result<i64> {
        let master = self.data_file(printer, Folder::TestPatterns, name).ok_or_else(|| Error::Io(std::io::ErrorKind::NotFound.into()))?;
        let id = {
            let c = self.db.lock();
            c.execute(
                "INSERT INTO documents (printer, name, sender, submitted, status, copies) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![printer, name, TEST_PATTERN, crate::store::now_unix(), copies.clamp(1, MAX_COPIES)],
            )?;
            c.last_insert_rowid()
        };
        let d = self.document(id)?.ok_or_else(|| Error::Io(std::io::Error::other("lost")))?;
        std::fs::create_dir_all(self.dir(printer).join("spool"))?;
        crate::fs::write_atomic(&self.spool_file(&d), &master)?;
        self.count(printer, Stat::TestPatterns);
        self.say(printer, "has started printing a test pattern");
        let me = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = me.print(&d) {
                let _ = me.abort(&d, "was completed unsuccessfully", &e.to_string());
            }
            me.say(&d.printer, "has finished printing a test pattern");
        });
        Ok(id)
    }

    pub fn spool_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("spool").join(spool_name(d.id))
    }

    /// The PDF a printed document left.
    pub fn history_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("hist").join(format!("{}.pdf", d.id))
    }

    pub fn printers(&self) -> Result<Vec<Printer>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, queuing_by, queuing_reason, printing_by, printing_reason, paper, substitution, banner, power, model, papers, banner_detail, banner_master, banner_paper, error_page, error_paper, plex, on_run, number FROM printers ORDER BY name")?;
        let v = q
            .query_map([], |r| {
                let text = |i: usize| r.get::<_, String>(i);
                Ok(Printer {
                    name: r.get(0)?,
                    number: r.get(18)?,
                    queuing: switch(r.get(1)?, r.get(2)?),
                    printing: switch(r.get(3)?, r.get(4)?),
                    power: if text(8)? == "low" { Power::Low } else { Power::Full },
                    model: Model::parse(&text(9)?).unwrap_or(Model::Laser4045),
                    settings: Settings {
                        paper: Paper::parse(&text(5)?).unwrap_or(Paper::LETTER),
                        papers: text(10)?.split(',').filter_map(Paper::parse).take(MAX_PAPERS).collect(),
                        substitution: text(6)?,
                        banner: Banner::parse(&text(7)?).unwrap_or(Banner::EverySet),
                        banner_detail: Detail::parse(&text(11)?).unwrap_or(Detail::Verbose),
                        banner_master: Some(text(12)?).filter(|m| !m.is_empty()),
                        banner_paper: Paper::parse(&text(13)?),
                        error_page: ErrorPage::parse(&text(14)?).unwrap_or(ErrorPage::Suppressed),
                        error_paper: Paper::parse(&text(15)?),
                        plex: Plex::parse(&text(16)?).unwrap_or(Plex::Simplex),
                        on_run: if text(17)? == "wait" { OnRun::Wait } else { OnRun::Start },
                    },
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn printer(&self, name: &str) -> Result<Option<Printer>> {
        Ok(self.printers()?.into_iter().find(|p| p.name.eq_ignore_ascii_case(name)))
    }

    /// Add a printer of the default model (queuing and printing started);
    /// false if it exists.
    pub fn add_printer(&self, name: &str) -> Result<bool> {
        if self.printer(name)?.is_some() {
            return Ok(false);
        }
        for d in ["spool", "hist"] {
            std::fs::create_dir_all(self.dir(name).join(d))?;
        }
        // A new Print Service of SDS 14 prints its error page.
        self.db.lock().execute("INSERT INTO printers (name, error_page, model, number) VALUES (?1, 'verbose', ?2, (SELECT ifnull(max(number), 0) + 1 FROM printers))", params![name, Model::default().code()])?;
        self.make_folders(name)?;
        Ok(true)
    }

    /// Delete a printer, its documents, fonts, spool and history; false if
    /// there is none.
    pub fn delete_printer(&self, name: &str) -> Result<bool> {
        let Some(p) = self.printer(name)? else { return Ok(false) };
        {
            let c = self.db.lock();
            c.execute("DELETE FROM documents WHERE printer = ?1", [&p.name])?;
            c.execute("DELETE FROM stats WHERE printer = ?1", [&p.name])?;
            c.execute("DELETE FROM targets WHERE printer = ?1", [&p.name])?;
            c.execute("DELETE FROM directories WHERE printer = ?1", [&p.name])?;
            c.execute("DELETE FROM printers WHERE name = ?1", [&p.name])?;
        }
        let d = self.dir(&p.name);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        Ok(true)
    }

    pub fn set_queuing(&self, name: &str, to: &Switch) -> Result<()> {
        let (by, why) = to.columns();
        self.db.lock().execute("UPDATE printers SET queuing_by = ?2, queuing_reason = ?3 WHERE name = ?1", params![name, by, why])?;
        Ok(())
    }

    pub fn set_printing(&self, name: &str, to: &Switch) -> Result<()> {
        let (by, why) = to.columns();
        self.db.lock().execute("UPDATE printers SET printing_by = ?2, printing_reason = ?3 WHERE name = ?1", params![name, by, why])?;
        match to {
            Switch::Started { .. } => self.say(name, "has started processing jobs"),
            Switch::Stopped { .. } => self.say(name, "has stopped"),
        }
        self.kick();
        Ok(())
    }

    pub fn set_model(&self, name: &str, model: Model) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET model = ?2 WHERE name = ?1", params![name, model.code()])?;
        self.change(name, |_| {})
    }

    /// The Print Service is run: a printer set to wait has queuing and
    /// printing stopped until they are started.
    pub fn on_run(&self) -> Result<()> {
        for p in self.printers()?.iter().filter(|p| p.settings.on_run == OnRun::Wait) {
            for (what, now) in [("queuing", &p.queuing), ("printing", &p.printing)] {
                if now.is_started() {
                    self.db.lock().execute(&format!("UPDATE printers SET {what}_by = 'Print Service', {what}_reason = 'Not started after running' WHERE name = ?1"), [&p.name])?;
                }
            }
        }
        Ok(())
    }

    /// Stop printing without letting the document in hand finish: it goes
    /// back in the queue, before the others (SDS 14
    /// `JCStatusHandlerImpl.JobDoneReport`).
    pub fn stop_printing_now(&self, name: &str, by: Switch) -> Result<()> {
        self.set_printing(name, &by)?;
        self.db.lock().execute(&format!("UPDATE documents SET status = 0, priority = 4, place = {LAST_PLACE} WHERE printer = ?1 AND status = 1 AND sender <> ?2"), [name, TEST_PATTERN])?;
        Ok(())
    }

    fn row(r: &rusqlite::Row) -> rusqlite::Result<Document> {
        Ok(Document {
            id: r.get(0)?,
            printer: r.get(1)?,
            name: r.get(2)?,
            sender: r.get(3)?,
            submitted: r.get(4)?,
            status: Status::from_code(r.get(5)?),
            message: r.get(6)?,
            pages: r.get(7)?,
            copies: Some(r.get(8)?).filter(|&n| n > 0),
            finished: r.get(9)?,
            options: Options {
                pages: match (r.get::<_, i64>(10)?, r.get::<_, i64>(11)?) {
                    (0, 0) => None,
                    (first, last) => Some((first.clamp(0, 0xffff) as u16, last.clamp(0, 0xffff) as u16)),
                },
                priority: Priority::from_code(r.get(12)?),
                recipient: r.get(13)?,
                release_key: match r.get::<_, i64>(14)? {
                    0xffff => None,
                    k => Some(k.clamp(0, 0xfffe) as u16),
                },
                created: r.get(20)?,
                message: r.get(16)?,
                staple: r.get(17)?,
                two_sided: match r.get::<_, i64>(18)? {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                },
                paper: Paper::parse(&r.get::<_, String>(19)?),
                canvas: if r.get(15)? { CanvasPixels::Exchanged } else { CanvasPixels::AsSent },
            },
        })
    }

    const COLUMNS: &'static str = "id, printer, name, sender, submitted, status, message, pages, copies, finished, first_page, last_page, priority, recipient, release_key, canvas_exchanged, comment, staple, two_sided, paper, created";

    pub fn document(&self, id: i64) -> Result<Option<Document>> {
        let c = self.db.lock();
        Ok(c.query_row(&format!("SELECT {} FROM documents WHERE id = ?1", Self::COLUMNS), [id], Self::row).optional()?)
    }

    /// A printer's documents: its queue in the order it is printed (what is
    /// in progress, what waits, what is held), or, with `done`, the newest
    /// finished too, oldest first.
    pub fn documents(&self, printer: &str, done: bool) -> Result<Vec<Document>> {
        let c = self.db.lock();
        let filter = if done { "" } else { "AND status IN (0, 1, 8)" };
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE printer = ?1 {filter} ORDER BY id DESC LIMIT ?2", Self::COLUMNS))?;
        let mut v: Vec<Document> = q.query_map(params![printer, HISTORY], Self::row)?.collect::<std::result::Result<_, _>>()?;
        v.reverse();
        if !done {
            let mut q = c.prepare("SELECT id FROM documents WHERE printer = ?1 AND status IN (0, 1, 8) ORDER BY CASE status WHEN 1 THEN 0 WHEN 0 THEN 1 ELSE 2 END, priority DESC, place, id")?;
            let order: Vec<i64> = q.query_map([printer], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            v.sort_by_key(|d| order.iter().position(|id| *id == d.id));
        }
        Ok(v)
    }

    /// Queue a master; the document's ID.
    pub fn submit(&self, printer: &str, master: &[u8], name: &str, sender: &str, copies: u32) -> Result<i64> {
        match self.submit_with(printer, master, name, sender, Some(copies), &Options::default())? {
            Submitted::Queued(id) => Ok(id),
            Submitted::QueueFull => Err(Error::Io(std::io::Error::other("the queue is full"))),
        }
    }

    /// Where a master for `printer` is written as it comes, beside the
    /// queue's own.
    pub fn receive(&self, printer: &str) -> Result<Spool> {
        let dir = self.dir(printer).join("spool");
        std::fs::create_dir_all(&dir)?;
        Ok(Spool::create(&dir)?)
    }

    /// Queue a master with what its request asks of the printing.
    pub fn submit_with<'a>(&self, printer: &str, master: impl Into<Master<'a>>, name: &str, sender: &str, copies: Option<u32>, o: &Options) -> Result<Submitted> {
        let queued = self.documents(printer, false)?.len();
        if queued >= MAX_QUEUE {
            self.count(printer, Stat::QueueFailures);
            return Ok(Submitted::QueueFull);
        }
        let spool = self.dir(printer).join("spool");
        std::fs::create_dir_all(&spool)?;
        // Queued once its master is there: the printing thread takes a
        // document as soon as it sees it.
        let id = {
            let mut c = self.db.lock();
            let t = c.transaction()?;
            t.execute(
                &format!("INSERT INTO documents (printer, name, sender, submitted, status, copies, first_page, last_page, priority, recipient, release_key, canvas_exchanged, comment, staple, two_sided, paper, created, place) VALUES (?1, ?2, ?3, ?4, ?10, ?5, ?6, ?7, ?8, ?9, ?11, ?12, ?13, ?14, ?15, ?16, ?17, {LAST_PLACE})"),
                params![
                    printer,
                    name,
                    sender,
                    crate::store::now_unix(),
                    copies.map_or(0, |n| n.clamp(1, 999)),
                    o.pages.map_or(0, |p| p.0),
                    o.pages.map_or(0, |p| p.1),
                    o.priority as i64,
                    o.recipient,
                    if o.release_key.is_some() { Status::Held as i64 } else { Status::Pending as i64 },
                    o.release_key.map_or(0xffff, i64::from),
                    o.canvas == CanvasPixels::Exchanged,
                    o.message,
                    o.staple,
                    match o.two_sided {
                        None => 0,
                        Some(true) => 1,
                        Some(false) => 2,
                    },
                    o.paper.map_or(String::new(), |p| p.code()),
                    o.created
                ],
            )?;
            let id = t.last_insert_rowid();
            let file = spool.join(spool_name(id));
            match master.into() {
                Master::Bytes(b) => crate::fs::write_atomic(&file, b)?,
                Master::Spool(s) => s.keep(&file)?,
            }
            t.commit()?;
            id
        };
        self.kick();
        Ok(Submitted::Queued(id))
    }

    /// Release a held document with its password: it joins the queue when
    /// the password hashes to its release key.
    pub fn release(&self, id: i64, password: &str) -> Result<Release> {
        let Some(d) = self.document(id)?.filter(|d| d.status == Status::Held) else { return Ok(Release::NotHeld) };
        if d.options.release_key != Some(crate::xns::authentication::hash(password)) {
            return Ok(Release::WrongPassword);
        }
        self.db.lock().execute(&format!("UPDATE documents SET status = 0, place = {LAST_PLACE} WHERE id = ?1 AND status = 8"), [id])?;
        self.kick();
        Ok(Release::Released)
    }

    /// Cancel a queued document; false if it is not in the queue.
    pub fn cancel(&self, id: i64) -> Result<bool> {
        let n = self.db.lock().execute("UPDATE documents SET status = 7, finished = ?2, message = CASE status WHEN 1 THEN 'Canceled at printer' ELSE 'Canceled in queue' END WHERE id = ?1 AND status IN (0, 1, 8)", params![id, crate::store::now_unix()])?;
        self.kick();
        if let Some(d) = self.document(id)? {
            let _ = std::fs::remove_file(self.spool_file(&d));
            // "The number of documents that users canceled or the Print
            // Service aborted" (Guide to System Administration Activities).
            if n > 0 && !d.is_test_pattern() {
                self.count(&d.printer, Stat::Aborted);
            }
        }
        Ok(n > 0)
    }

    /// Take a finished document out of the history, with its printed copy;
    /// false if it is still in the queue.
    pub fn delete(&self, id: i64) -> Result<bool> {
        let Some(d) = self.document(id)?.filter(|d| d.status.is_final()) else { return Ok(false) };
        self.db.lock().execute("DELETE FROM documents WHERE id = ?1", [id])?;
        let _ = std::fs::remove_file(self.history_file(&d));
        Ok(true)
    }

    /// Give a queued document another priority, after the others that have
    /// it; false if it is no longer waiting.
    pub fn set_priority(&self, id: i64, p: Priority) -> Result<bool> {
        Ok(self.db.lock().execute(&format!("UPDATE documents SET priority = ?2, place = CASE priority WHEN ?2 THEN place ELSE {LAST_PLACE} END WHERE id = ?1 AND status IN (0, 8)"), params![id, p as i64])? > 0)
    }

    fn set_status(&self, id: i64, s: Status, message: &str, pages: u32) -> Result<()> {
        let message: String = message.chars().take(500).collect();
        if let Some(d) = self.document(id)?.filter(|d| !d.is_test_pattern()) {
            match s {
                Status::Completed | Status::CompletedWithWarning => self.count(&d.printer, Stat::Printed),
                Status::Aborted => self.count(&d.printer, Stat::Aborted),
                _ => {}
            }
        }
        let finished = if s.is_final() { crate::store::now_unix() } else { 0 };
        self.db.lock().execute("UPDATE documents SET status = ?2, message = ?3, pages = ?4, finished = ?5 WHERE id = ?1", params![id, s as i64, message, pages, finished])?;
        Ok(())
    }

    /// Where this server's connections to a Target Print Service start,
    /// where what becomes of printers and documents is reported, and how a
    /// Remote Alternate directory is read.
    pub fn set_client(&self, client: &Arc<Endpoint>, log: Logger, fetch: Fetch) {
        *self.client.lock().unwrap_or_else(|p| p.into_inner()) = Arc::downgrade(client);
        *self.log.lock().unwrap_or_else(|p| p.into_inner()) = Some(log);
        *self.fetch.lock().unwrap_or_else(|p| p.into_inner()) = Some(fetch);
    }

    /// Set the server's clock against the host's (Clock Offset).
    pub fn set_clock_offset(&self, seconds: i64) {
        self.clock_offset.store(seconds, Relaxed);
    }

    /// `unix` as local time by the server's clock, for banner pages.
    fn local(&self, unix: i64) -> crate::time::DateTime {
        crate::time::DateTime::from_unix(unix + self.clock_offset.load(Relaxed) + crate::time::host_utc_offset())
    }

    /// The printer's Target Print Service, if it is a Formatting Print
    /// Service.
    pub fn target(&self, printer: &str) -> Result<Option<Target>> {
        let c = self.db.lock();
        let t = c
            .query_row("SELECT name, net, host, papers, staple, two_sided, forwarding FROM targets WHERE printer = ?1", [printer], |r| {
                let host: Vec<u8> = r.get(2)?;
                let papers: String = r.get(3)?;
                Ok(Target {
                    name: r.get(0)?,
                    net: r.get::<_, i64>(1)? as u32,
                    host: host.try_into().unwrap_or([0; 6]),
                    papers: papers.split(',').filter_map(|p| p.parse().ok()).take(16).collect(),
                    staple: r.get::<_, i64>(4)? != 0,
                    two_sided: r.get::<_, i64>(5)? != 0,
                    forwarding: r.get(6)?,
                })
            })
            .optional()?;
        Ok(t)
    }

    /// Make the printer a Formatting Print Service sending to `t`, or
    /// (None) a printer of its own again.
    pub fn set_target(&self, printer: &str, t: Option<&Target>) -> Result<()> {
        let c = self.db.lock();
        match t {
            None => {
                c.execute("DELETE FROM targets WHERE printer = ?1", [printer])?;
            }
            Some(t) => {
                let papers: Vec<String> = t.papers.iter().map(u16::to_string).collect();
                c.execute(
                    "INSERT OR REPLACE INTO targets (printer, name, net, host, papers, staple, two_sided, forwarding) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![printer, t.name, i64::from(t.net), t.host.to_vec(), papers.join(","), i64::from(t.staple), i64::from(t.two_sided), t.forwarding],
                )?;
            }
        }
        drop(c);
        self.kick();
        Ok(())
    }

    /// Ask a Target Print Service for its paper handling, as `t` gives
    /// it.
    pub fn ask_properties(&self, t: &Target) -> std::result::Result<printing::Properties, printing::Failure> {
        let ep = self.client.lock().unwrap_or_else(|p| p.into_inner()).upgrade().ok_or(printing::Failure::Net(crate::xns::client::Error::Detached))?;
        printing::properties(&ep, t.addr())
    }

    /// Query Target Print Service: the target's status, and its paper
    /// handling kept as the printer's.
    pub fn query_target(&self, printer: &str) -> std::result::Result<(Target, printing::Status), printing::Failure> {
        let t = self.target(printer).ok().flatten().ok_or(printing::Failure::Protocol)?;
        let ep = self.client.lock().unwrap_or_else(|p| p.into_inner()).upgrade().ok_or(printing::Failure::Net(crate::xns::client::Error::Detached))?;
        let status = printing::status(&ep, t.addr())?;
        let props = printing::properties(&ep, t.addr())?;
        let t = Target { papers: props.papers, staple: props.staple, two_sided: props.two_sided, ..t };
        // Only the paper handling changes; the forwarding status stays.
        let papers: Vec<String> = t.papers.iter().map(u16::to_string).collect();
        let _ = self.db.lock().execute("UPDATE targets SET papers = ?2, staple = ?3, two_sided = ?4 WHERE printer = ?1", params![printer, papers.join(","), i64::from(t.staple), i64::from(t.two_sided)]);
        Ok((t, status))
    }

    /// Give a document up: `what` became of it goes to the server log, in
    /// the words SDS 14 broadcasts it in (`StatusHandlerMsgUtilityImpl.
    /// GetJobStatusMessage`), and `why` is kept with it.  SDS aborts a
    /// master it cannot read (`NSPrintImpl.InternalGetRequestStatus` never
    /// answers rejected).
    fn abort(&self, d: &Document, what: &str, why: &str) -> Result<()> {
        self.set_status(d.id, Status::Aborted, why, 0)?;
        self.note(&format!("**\"{}\" {what}.", d.name));
        Ok(())
    }

    /// Say in the server log what a printer did, in the words SDS 14's
    /// `StatusHandlerMsgUtilityImpl.GetSvcStatusMessage` tells every
    /// Executive.
    fn say(&self, printer: &str, did: &str) {
        self.note(&format!("**{} {did}.", printer.split(':').next().unwrap_or(printer)));
    }

    /// Put a line in the server log, which the Executives show.
    fn note(&self, line: &str) {
        if let Some(log) = self.log.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            log(line);
        }
    }

    /// Record the forwarding status; a change goes to the server log.
    fn set_forwarding(&self, printer: &str, t: &Target, status: &str) {
        if t.forwarding != status {
            let _ = self.db.lock().execute("UPDATE targets SET forwarding = ?2 WHERE printer = ?1", params![printer, status]);
            self.note(&format!("**Forwarding status = {status}"));
        }
    }

    /// Send a document to the Target Print Service unchanged.  Pending
    /// again, with the reason, if it did not take it: the caller waits
    /// before the next try.
    fn forward(&self, d: &Document, t: &Target) -> Result<bool> {
        let mut master = match FileSource::open(&self.spool_file(d), false) {
            Ok(m) => m,
            Err(e) => {
                self.abort(d, "cannot be processed and has been aborted", &e.to_string())?;
                return Ok(true);
            }
        };
        let client = self.client.lock().unwrap_or_else(|p| p.into_inner()).upgrade();
        let outcome = match client {
            None => Err(printing::Failure::Net(crate::xns::client::Error::Detached)),
            Some(ep) => printing::print(&ep, t.addr(), &mut master, d),
        };
        if self.document(d.id)?.is_some_and(|x| x.status == Status::Canceled) {
            let _ = std::fs::remove_file(self.spool_file(d));
            return Ok(true);
        }
        match outcome {
            Ok(_) => {
                let _ = std::fs::remove_file(self.spool_file(d));
                self.set_forwarding(&d.printer, t, "Okay.");
                self.set_status(d.id, Status::Completed, "Forwarded.", 0)?;
                Ok(true)
            }
            Err(f) => {
                let why = forwarding_text(&f);
                self.set_forwarding(&d.printer, t, why);
                self.set_status(d.id, Status::Pending, why, 0)?;
                Ok(false)
            }
        }
    }

    fn kick(&self) {
        *self.wake.0.lock().unwrap_or_else(|p| p.into_inner()) = true;
        self.wake.1.notify_all();
    }

    /// The next document a printing printer has queued.
    fn next(&self) -> Option<Document> {
        let printing: Vec<String> = self.printers().ok()?.into_iter().filter(|p| p.printing.is_started()).map(|p| p.name).collect();
        let c = self.db.lock();
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE status = 0 ORDER BY priority DESC, place, id", Self::COLUMNS)).ok()?;
        let v: Vec<Document> = q.query_map([], Self::row).ok()?.flatten().collect();
        v.into_iter().find(|d| printing.iter().any(|p| p.eq_ignore_ascii_case(&d.printer)))
    }

    /// Print one document: image it, send it through the 4045 and keep
    /// the PDF.
    pub fn print(&self, d: &Document) -> Result<()> {
        self.print_or_forward(d).map(|_| ())
    }

    /// Print a document, or forward it if the printer is a Formatting
    /// Print Service; false if forwarding failed and is to be tried later.
    fn print_or_forward(&self, d: &Document) -> Result<bool> {
        self.set_status(d.id, Status::InProgress, "", 0)?;
        if let Some(t) = self.target(&d.printer)? {
            return self.forward(d, &t);
        }
        self.render(d).map(|()| true)
    }

    /// Print queued documents on a thread of their own until the spooler
    /// is dropped.
    pub fn run(self: &Arc<Self>) -> std::thread::JoinHandle<()> {
        let weak: Weak<Spooler> = Arc::downgrade(self);
        std::thread::spawn(move || loop {
            let Some(s) = weak.upgrade() else { return };
            match s.next() {
                Some(d) => match s.print_or_forward(&d) {
                    Ok(true) => {}
                    Ok(false) => {
                        // The Target Print Service did not take it: wait,
                        // unless something changes (Set Target Print
                        // Service, Cancel Document).
                        let g = s.wake.0.lock().unwrap_or_else(|p| p.into_inner());
                        let (mut g, _) = s.wake.1.wait_timeout_while(g, FORWARD_RETRY, |w| !*w).unwrap_or_else(|p| p.into_inner());
                        *g = false;
                    }
                    Err(e) => {
                        let _ = s.abort(&d, "was completed unsuccessfully", &e.to_string());
                    }
                },
                None => {
                    let g = s.wake.0.lock().unwrap_or_else(|p| p.into_inner());
                    let (mut g, _) = s.wake.1.wait_timeout_while(g, Duration::from_millis(500), |w| !*w).unwrap_or_else(|p| p.into_inner());
                    *g = false;
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
