//! The Print Service's printers and queue (`print/config.db`).  A printer
//! keeps its fonts in `print/<printer>/fnt/`, the masters waiting in
//! `spool/` and every document it printed as a PDF in `hist/`.  A master
//! is imaged by the Interpress interpreter for the printer it has: sent
//! to the 4045 Laser CP emulation in its bitmap mode, the 4045's job
//! going in the history, or imaged in every color it asks for on the true
//! color printer.

use super::interpress::{self, font::FontLibrary, raster::Colors, CanvasPixels, Medium};
use super::laser4045::{self, Laser4045};
use super::Page;
use crate::prefix::{Db, Error};
use crate::xns::filing::tree::host_name;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, Weak};
use crate::xns::client::{printing, Endpoint};
use crate::xns::idp::Addr;
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

/// The most bytes one master may have, and documents a queue holds.
pub const MAX_MASTER: usize = 32 << 20;
pub const MAX_QUEUE: usize = 500;
/// The most copies of one document printed (Drongo's bound on one
/// output; SDS 14's Print Test Pattern takes up to 100).
const MAX_COPIES: u32 = 100;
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

/// Whether a printer takes documents (queuing) and prints them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    Started,
    /// Stopped by whom, and why.
    Stopped { by: String, reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    /// "object:domain:organization".
    pub name: String,
    pub queuing: Switch,
    pub printing: Switch,
    /// The paper loaded: "Letter", "Legal" or "A4".
    pub paper: String,
    /// The face for fonts the printer lacks: "Modern" or "Classic".
    pub substitution: String,
    pub banner: Banner,
    pub power: Power,
    pub model: Model,
}

/// The printer a Print Service prints on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// Black only, on the 4045's bitmap mode (as before printers had a
    /// model).
    Laser4045,
    /// Every color a master asks for.  The model is Drongo's own; full
    /// color Interpress printers existed (Pro Illustrator's manual lists
    /// the Versatec 2700 Color Printer).
    TrueColor,
}

impl Model {
    pub const ALL: [Model; 2] = [Model::Laser4045, Model::TrueColor];

    /// As Show Status names the printing option.
    pub fn text(self) -> &'static str {
        match self {
            Model::Laser4045 => "4045 Laser CP",
            Model::TrueColor => "True Color Laser Printer",
        }
    }

    /// Whether it prints in color (its Clearinghouse entry says so).
    pub fn has_color(self) -> bool {
        self.colors() == Colors::Full
    }

    pub fn colors(self) -> Colors {
        match self {
            Model::Laser4045 => Colors::Black,
            Model::TrueColor => Colors::Full,
        }
    }

    /// How config.db keeps it.
    pub fn code(self) -> &'static str {
        match self {
            Model::Laser4045 => "4045",
            Model::TrueColor => "color",
        }
    }

    pub fn parse(s: &str) -> Option<Model> {
        Model::ALL.into_iter().find(|m| m.code().eq_ignore_ascii_case(s.trim()))
    }
}

/// When a banner page goes before a document (Set Banner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banner {
    EveryCopy,
    EverySet,
    Suppressed,
}

impl Banner {
    pub const ALL: [Banner; 3] = [Banner::EveryCopy, Banner::EverySet, Banner::Suppressed];

    pub fn text(self) -> &'static str {
        match self {
            Banner::EveryCopy => "For every copy of a document",
            Banner::EverySet => "For every set of copies of a document",
            Banner::Suppressed => "Suppressed",
        }
    }

    /// As the management API names it.
    pub fn code(self) -> &'static str {
        match self {
            Banner::EveryCopy => "copy",
            Banner::EverySet => "set",
            Banner::Suppressed => "none",
        }
    }

    fn parse(s: &str) -> Banner {
        Banner::ALL.into_iter().find(|b| b.code() == s).unwrap_or(Banner::EverySet)
    }
}

/// The printer's power (Shutdown Printer puts it in low power; Wakeup
/// Printer or the next document brings it back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Full,
    Low,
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
}

impl Stat {
    pub const ALL: [Stat; 6] = [Stat::Printed, Stat::Aborted, Stat::QueueFailures, Stat::TestPatterns, Stat::RecoveryRetries, Stat::PurgedAtRecovery];

    pub fn text(self) -> &'static str {
        match self {
            Stat::Printed => "Documents Printed",
            Stat::Aborted => "Documents Aborted",
            Stat::QueueFailures => "Queue Failures",
            Stat::TestPatterns => "Test Pattern Requests",
            Stat::RecoveryRetries => "Recovery Retry Requests",
            Stat::PurgedAtRecovery => "Documents Purged at Recovery",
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
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub id: i64,
    pub printer: String,
    pub name: String,
    pub sender: String,
    pub submitted: i64,
    pub status: Status,
    pub message: String,
    pub pages: u32,
    pub copies: u32,
    /// When it was completed, aborted or canceled (0 until then).
    pub finished: i64,
    pub options: Options,
}

impl Document {
    /// A test pattern has no banner page and is counted by itself.
    fn is_test_pattern(&self) -> bool {
        self.sender == "Test Pattern"
    }
}

/// A request's priority (Printing's priorityHint): higher prints first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low = 0,
    #[default]
    Normal = 1,
    High = 2,
}

impl Priority {
    fn from_code(c: i64) -> Priority {
        match c {
            0 => Priority::Low,
            2 => Priority::High,
            _ => Priority::Normal,
        }
    }
}

/// What a request asks of its printing beyond the copies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    /// What the sender says to go on the banner page (Printing's message;
    /// SDS 14 `NSPrintImpl.Print` makes it the job's comment).
    pub message: String,
    /// Finishing only a Target Print Service may have: its copies stapled,
    /// and printed on both sides.
    pub staple: bool,
    pub two_sided: bool,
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

/// The Print Service's words for a paper size: "8.5\" x 11\"".
pub fn paper_text(n: u16) -> &'static str {
    match n {
        1 => "8.5\" x 11\"",
        2 => "8.5\" x 14\"",
        7 => "A4",
        _ => "other",
    }
}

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
    match by {
        None => Switch::Started,
        Some(by) => Switch::Stopped { by, reason: reason.unwrap_or_default() },
    }
}

/// The pages a request's pagesToPrint selects of `n`, as indexes: from
/// the first (0 meaning 1) to the last, counted from 1 (SDS 14
/// `NSPrintImpl.ConvertPagesToPrintAndAppend` skips first - 1 pages and
/// prints last - first + 1).
pub fn selected((first, last): (u16, u16), n: usize) -> std::ops::Range<usize> {
    let start = (usize::from(first.max(1)) - 1).min(n);
    start..usize::from(last).clamp(start, n)
}

impl Spooler {
    /// Open `print/config.db` under the prefix folder `root` (`print/`).
    pub fn open(root: &Path) -> Result<Arc<Spooler>> {
        std::fs::create_dir_all(root)?;
        let db = Db::open(&root.join("config.db"), SCHEMA)?;
        {
            // Prefixes made before these columns lack them.
            let c = db.lock();
            for (table, column, kind) in [("printers", "banner", "TEXT NOT NULL DEFAULT 'set'"), ("printers", "power", "TEXT NOT NULL DEFAULT 'full'"), ("printers", "model", "TEXT NOT NULL DEFAULT '4045'"), ("documents", "retried", "INTEGER NOT NULL DEFAULT 0"), ("documents", "finished", "INTEGER NOT NULL DEFAULT 0"), ("documents", "first_page", "INTEGER NOT NULL DEFAULT 0"), ("documents", "last_page", "INTEGER NOT NULL DEFAULT 0"), ("documents", "priority", "INTEGER NOT NULL DEFAULT 1"), ("documents", "recipient", "TEXT NOT NULL DEFAULT ''"), ("documents", "release_key", "INTEGER NOT NULL DEFAULT 65535"), ("documents", "canvas_exchanged", "INTEGER NOT NULL DEFAULT 0"), ("documents", "comment", "TEXT NOT NULL DEFAULT ''"), ("documents", "staple", "INTEGER NOT NULL DEFAULT 0"), ("documents", "two_sided", "INTEGER NOT NULL DEFAULT 0")] {
                let has: bool = c.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = '{column}'"))?.exists([])?;
                if !has {
                    c.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"), [])?;
                }
            }
        }
        let s = Arc::new(Spooler { db, root: root.to_path_buf(), since_boot: Mutex::new(Default::default()), wake: (Mutex::new(false), Condvar::new()), client: Mutex::new(Weak::new()), log: Mutex::new(None), clock_offset: AtomicI64::new(0) });
        // A document found in progress at restart is tried once more; one
        // found in progress again is aborted.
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
                s.db.lock().execute("UPDATE documents SET status = 0, retried = 1 WHERE id = ?1", [id])?;
                s.count(&printer, Stat::RecoveryRetries);
            }
        }
        for p in s.printers()? {
            s.install_test_patterns(&p.name)?;
        }
        Ok(s)
    }

    /// The printer's folder, and its fonts, spool and history folders.
    pub fn dir(&self, printer: &str) -> PathBuf {
        self.root.join(host_name(printer.as_bytes()))
    }

    /// The printer's test patterns: Interpress masters, `<name>.ip`.
    pub fn test_patterns_dir(&self, printer: &str) -> PathBuf {
        self.dir(printer).join("tp")
    }

    /// Give a printer the built-in test patterns the first time.
    fn install_test_patterns(&self, printer: &str) -> Result<()> {
        let dir = self.test_patterns_dir(printer);
        if dir.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(&dir)?;
        for name in super::pages::TEST_PATTERNS {
            if let Some(m) = super::pages::test_pattern(name) {
                crate::fs::write_atomic(&dir.join(format!("{name}.ip")), &m)?;
            }
        }
        Ok(())
    }

    /// The installed test patterns: name and file.
    pub fn test_patterns(&self, printer: &str) -> Vec<(String, PathBuf)> {
        let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(self.test_patterns_dir(printer))
            .map(|r| r.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".ip").map(|n| (n.to_string(), e.path()))).take(500).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    /// Count one of a statistic.
    pub fn count(&self, printer: &str, stat: Stat) {
        *self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).entry((printer.to_ascii_lowercase(), stat.key())).or_default() += 1;
        let _ = self.db.lock().execute("INSERT INTO stats (printer, k, total) VALUES (?1, ?2, 1) ON CONFLICT DO UPDATE SET total = total + 1", params![printer, stat.key()]);
    }

    /// A statistic since boot, and in all.
    pub fn stat(&self, printer: &str, stat: Stat) -> (u64, u64) {
        let boot = self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).get(&(printer.to_ascii_lowercase(), stat.key())).copied().unwrap_or(0);
        let total: i64 = self.db.lock().query_row("SELECT total FROM stats WHERE printer = ?1 AND k = ?2", params![printer, stat.key()], |r| r.get(0)).optional().ok().flatten().unwrap_or(0);
        (boot, total as u64)
    }

    /// Reset Statistics: every count back to zero.
    pub fn reset_statistics(&self, printer: &str) -> Result<()> {
        self.since_boot.lock().unwrap_or_else(|p| p.into_inner()).retain(|(p, _), _| !p.eq_ignore_ascii_case(printer));
        self.db.lock().execute("DELETE FROM stats WHERE printer = ?1", [printer])?;
        Ok(())
    }

    pub fn set_banner(&self, name: &str, b: Banner) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET banner = ?2 WHERE name = ?1", params![name, b.code()])?;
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
        Ok(true)
    }

    /// Print a test pattern now, whether or not printing and queuing are
    /// started; the document's ID.
    pub fn print_test_pattern(self: &Arc<Self>, printer: &str, name: &str, copies: u32) -> Result<i64> {
        let file = self.test_patterns_dir(printer).join(format!("{name}.ip"));
        let master = std::fs::read(&file)?;
        let id = {
            let c = self.db.lock();
            c.execute(
                "INSERT INTO documents (printer, name, sender, submitted, status, copies) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![printer, name, "Test Pattern", crate::store::now_unix(), copies.clamp(1, MAX_COPIES)],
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

    pub fn fonts_dir(&self, printer: &str) -> PathBuf {
        self.dir(printer).join("fnt")
    }

    fn spool_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("spool").join(spool_name(d.id))
    }

    /// The PDF a printed document left.
    pub fn history_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("hist").join(format!("{}.pdf", d.id))
    }

    pub fn printers(&self) -> Result<Vec<Printer>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, queuing_by, queuing_reason, printing_by, printing_reason, paper, substitution, banner, power, model FROM printers ORDER BY name")?;
        let v = q
            .query_map([], |r| {
                Ok(Printer {
                    name: r.get(0)?,
                    queuing: switch(r.get(1)?, r.get(2)?),
                    printing: switch(r.get(3)?, r.get(4)?),
                    paper: r.get(5)?,
                    substitution: r.get(6)?,
                    banner: Banner::parse(&r.get::<_, String>(7)?),
                    power: if r.get::<_, String>(8)? == "low" { Power::Low } else { Power::Full },
                    model: Model::parse(&r.get::<_, String>(9)?).unwrap_or(Model::Laser4045),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn printer(&self, name: &str) -> Result<Option<Printer>> {
        Ok(self.printers()?.into_iter().find(|p| p.name.eq_ignore_ascii_case(name)))
    }

    /// Add a printer (queuing and printing started); false if it exists.
    pub fn add_printer(&self, name: &str) -> Result<bool> {
        if self.printer(name)?.is_some() {
            return Ok(false);
        }
        for d in ["fnt", "spool", "hist"] {
            std::fs::create_dir_all(self.dir(name).join(d))?;
        }
        self.db.lock().execute("INSERT INTO printers (name) VALUES (?1)", [name])?;
        self.install_test_patterns(name)?;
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
            c.execute("DELETE FROM printers WHERE name = ?1", [&p.name])?;
        }
        let d = self.dir(&p.name);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        Ok(true)
    }

    /// Install a font on a printer, as the Print Service's Install Font
    /// does: an NSInterop (PC File Access) file is unwrapped and installed
    /// under the name inside it; any other file under `file_name` (a PC
    /// name such as `Xerox.XC1:e1:e1.Modern` reads `Xerox.XC1-1-1.Modern`).
    /// Like Services, it checks only that the file is a font (an Interpress
    /// font master, NS type 4499, or a printer font, 4298 or 4500) and
    /// stores it.  Returns the name installed; Err says why it was refused.
    pub fn install_font(&self, printer: &str, file_name: &str, data: &[u8]) -> std::result::Result<String, String> {
        const NOT_A_FONT: &str = "Please check if the file is a font file.";
        if data.len() > crate::print::interpress::font::MAX_FONT_BYTES {
            return Err("The font file is too large.".into());
        }
        let (name, data, kind) = match crate::pcfa::parse(data) {
            Ok(item) if !item.is_dir => {
                let kind = match item.file_type {
                    4499 => FontKind::Interpress,
                    4298 | 4500 => FontKind::Printer,
                    _ => return Err(NOT_A_FONT.into()),
                };
                (String::from_utf8_lossy(&item.name).into_owned(), item.data, kind)
            }
            Ok(_) => return Err("A folder is not a font file; install the fonts in it one by one.".into()),
            Err(_) => {
                let kind = FontKind::of(data).ok_or(NOT_A_FONT)?;
                let stem = [".ipfont", ".interpress", ".ip", ".font"].iter().find_map(|x| file_name.to_ascii_lowercase().ends_with(x).then(|| &file_name[..file_name.len() - x.len()])).unwrap_or(file_name);
                (String::from_utf8_lossy(&crate::pcfa::name_from_pc(stem.trim().as_bytes())).into_owned(), data.to_vec(), kind)
            }
        };
        if FontKind::of(&data) != Some(kind) {
            return Err(NOT_A_FONT.into());
        }
        let file = format!("{name}.{}", kind.extension());
        if name.is_empty() || file.contains(['/', '\\']) || file.starts_with('.') || file.len() > 200 {
            return Err(format!("{name} is not a font name."));
        }
        let dir = self.fonts_dir(printer);
        std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(file), &data)).map_err(|e| e.to_string())?;
        Ok(name)
    }

    /// The fonts installed on a printer: their names (`Xerox/XC1-1-1/Modern`)
    /// and files.
    pub fn fonts(&self, printer: &str) -> Vec<(String, PathBuf)> {
        crate::print::interpress::font::font_files(&self.fonts_dir(printer))
    }

    pub fn set_queuing(&self, name: &str, to: &Switch) -> Result<()> {
        let (by, why) = match to {
            Switch::Started => (None, None),
            Switch::Stopped { by, reason } => (Some(by.as_str()), Some(reason.as_str())),
        };
        self.db.lock().execute("UPDATE printers SET queuing_by = ?2, queuing_reason = ?3 WHERE name = ?1", params![name, by, why])?;
        Ok(())
    }

    pub fn set_printing(&self, name: &str, to: &Switch) -> Result<()> {
        let (by, why) = match to {
            Switch::Started => (None, None),
            Switch::Stopped { by, reason } => (Some(by.as_str()), Some(reason.as_str())),
        };
        self.db.lock().execute("UPDATE printers SET printing_by = ?2, printing_reason = ?3 WHERE name = ?1", params![name, by, why])?;
        match to {
            Switch::Started => self.say(name, "has started processing jobs"),
            Switch::Stopped { .. } => self.say(name, "has stopped"),
        }
        self.kick();
        Ok(())
    }

    pub fn set_substitution(&self, name: &str, face: &str) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET substitution = ?2 WHERE name = ?1", params![name, face])?;
        Ok(())
    }

    pub fn set_model(&self, name: &str, model: Model) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET model = ?2 WHERE name = ?1", params![name, model.code()])?;
        Ok(())
    }

    pub fn set_paper(&self, name: &str, paper: &str) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET paper = ?2 WHERE name = ?1", params![name, paper])?;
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
            copies: r.get(8)?,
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
                message: r.get(16)?,
                staple: r.get(17)?,
                two_sided: r.get(18)?,
                canvas: if r.get(15)? { CanvasPixels::Exchanged } else { CanvasPixels::AsSent },
            },
        })
    }

    const COLUMNS: &'static str = "id, printer, name, sender, submitted, status, message, pages, copies, finished, first_page, last_page, priority, recipient, release_key, canvas_exchanged, comment, staple, two_sided";

    pub fn document(&self, id: i64) -> Result<Option<Document>> {
        let c = self.db.lock();
        Ok(c.query_row(&format!("SELECT {} FROM documents WHERE id = ?1", Self::COLUMNS), [id], Self::row).optional()?)
    }

    /// A printer's documents, oldest first: the queue (pending and in
    /// progress) or, with `done`, those finished too.
    pub fn documents(&self, printer: &str, done: bool) -> Result<Vec<Document>> {
        let c = self.db.lock();
        let filter = if done { "" } else { "AND status IN (0, 1, 8)" };
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE printer = ?1 {filter} ORDER BY id LIMIT ?2", Self::COLUMNS))?;
        let v = q.query_map(params![printer, HISTORY], Self::row)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Queue a master; the document's ID.
    pub fn submit(&self, printer: &str, master: &[u8], name: &str, sender: &str, copies: u32) -> Result<i64> {
        match self.submit_with(printer, master, name, sender, copies, &Options::default())? {
            Submitted::Queued(id) => Ok(id),
            Submitted::QueueFull => Err(Error::Io(std::io::Error::other("the queue is full"))),
        }
    }

    /// Queue a master with what its request asks of the printing.
    pub fn submit_with(&self, printer: &str, master: &[u8], name: &str, sender: &str, copies: u32, o: &Options) -> Result<Submitted> {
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
                "INSERT INTO documents (printer, name, sender, submitted, status, copies, first_page, last_page, priority, recipient, release_key, canvas_exchanged, comment, staple, two_sided) VALUES (?1, ?2, ?3, ?4, ?10, ?5, ?6, ?7, ?8, ?9, ?11, ?12, ?13, ?14, ?15)",
                params![
                    printer,
                    name,
                    sender,
                    crate::store::now_unix(),
                    copies.clamp(1, 999),
                    o.pages.map_or(0, |p| p.0),
                    o.pages.map_or(0, |p| p.1),
                    o.priority as i64,
                    o.recipient,
                    if o.release_key.is_some() { Status::Held as i64 } else { Status::Pending as i64 },
                    o.release_key.map_or(0xffff, i64::from),
                    o.canvas == CanvasPixels::Exchanged,
                    o.message,
                    o.staple,
                    o.two_sided
                ],
            )?;
            let id = t.last_insert_rowid();
            crate::fs::write_atomic(&spool.join(spool_name(id)), master)?;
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
        self.db.lock().execute("UPDATE documents SET status = 0 WHERE id = ?1 AND status = 8", [id])?;
        self.kick();
        Ok(Release::Released)
    }

    /// Cancel a queued document; false if it is not in the queue.
    pub fn cancel(&self, id: i64) -> Result<bool> {
        let n = self.db.lock().execute("UPDATE documents SET status = 7, finished = ?2 WHERE id = ?1 AND status IN (0, 1, 8)", params![id, crate::store::now_unix()])?;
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
    /// and where what becomes of printers and documents is reported.
    pub fn set_client(&self, client: &Arc<Endpoint>, log: Logger) {
        *self.client.lock().unwrap_or_else(|p| p.into_inner()) = Arc::downgrade(client);
        *self.log.lock().unwrap_or_else(|p| p.into_inner()) = Some(log);
    }

    /// Set the server's clock against the host's (Clock Offset).
    pub fn set_clock_offset(&self, seconds: i64) {
        self.clock_offset.store(seconds, Relaxed);
    }

    /// The local time by the server's clock, for banner pages.
    fn local_time(&self) -> crate::time::DateTime {
        crate::time::DateTime::from_unix(crate::store::now_unix() + self.clock_offset.load(Relaxed) + crate::time::host_utc_offset())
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
        let master = match std::fs::read(self.spool_file(d)) {
            Ok(m) => m,
            Err(e) => {
                self.abort(d, "cannot be processed and has been aborted", &e.to_string())?;
                return Ok(true);
            }
        };
        let client = self.client.lock().unwrap_or_else(|p| p.into_inner()).upgrade();
        let outcome = match client {
            None => Err(printing::Failure::Net(crate::xns::client::Error::Detached)),
            Some(ep) => printing::print(&ep, t.addr(), &master, d),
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
        let printing: Vec<String> = self.printers().ok()?.into_iter().filter(|p| p.printing == Switch::Started).map(|p| p.name).collect();
        let c = self.db.lock();
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE status = 0 ORDER BY priority DESC, id", Self::COLUMNS)).ok()?;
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

    fn render(&self, d: &Document) -> Result<()> {
        let p = self.printer(&d.printer)?.ok_or_else(|| Error::Io(std::io::Error::other("no such printer")))?;
        if p.power == Power::Low {
            // A printer in low power wakes for the next document.
            self.set_power(&p.name, Power::Full)?;
        }
        let master = std::fs::read(self.spool_file(d));
        let medium = match p.paper.as_str() {
            "Legal" => Medium::LEGAL,
            "A4" => Medium::A4,
            _ => Medium::LETTER,
        };
        let fonts = FontLibrary::load_dir(&self.fonts_dir(&d.printer)).with_substitution(&p.substitution);
        let render = |m: &[u8]| {
            let mut pages = Vec::new();
            interpress::render(m, &fonts, medium, p.model.colors(), d.options.canvas, &mut |r| pages.push(r.into_page(interpress::DPI as f32))).map(|warnings| (pages, warnings))
        };
        let outcome = match master {
            Err(e) => Err(("cannot be processed and has been aborted", e.to_string())),
            Ok(m) => render(&m).map_err(|e: interpress::Error| ("is a badly structured Interpress master and has been aborted", e.to_string())),
        };
        let _ = std::fs::remove_file(self.spool_file(d));
        if self.document(d.id)?.is_some_and(|x| x.status == Status::Canceled) {
            return Ok(());
        }
        match outcome {
            Err((what, why)) => self.abort(d, what, &why),
            Ok((pages, warnings)) => {
                let chosen = d.options.pages.map_or(0..pages.len(), |range| selected(range, pages.len()));
                let when = self.local_time();
                let banner = match p.banner {
                    _ if d.is_test_pattern() => None,
                    Banner::Suppressed => None,
                    b => {
                        let to = if d.options.recipient.is_empty() { &d.sender } else { &d.options.recipient };
                        let m = super::pages::banner(&d.name, to, &d.options.message, &when.date_string(), p.name.split(':').next().unwrap_or(""));
                        render(&m).ok().map(|(pages, _)| (b, pages))
                    }
                };
                // The page sets in the order they print.
                let mut sets: Vec<&[Page]> = Vec::new();
                let banner_set = banner.as_ref().map(|(_, pages)| pages.as_slice());
                if let (Some((Banner::EverySet, _)), Some(b)) = (&banner, banner_set) {
                    sets.push(b);
                }
                for _ in 0..d.copies.min(MAX_COPIES) {
                    if let (Some((Banner::EveryCopy, _)), Some(b)) = (&banner, banner_set) {
                        sets.push(b);
                    }
                    sets.push(&pages[chosen.clone()]);
                }
                let pdf = match p.model {
                    Model::Laser4045 => {
                        let mut engine = Laser4045::keeping(&d.name);
                        for set in &sets {
                            let set: Vec<(usize, usize, &[u8])> = set
                                .iter()
                                .filter_map(|p| if let Page::Raster { width, height, bits, .. } = p { Some((*width as usize, *height as usize, bits.as_slice())) } else { None })
                                .collect();
                            engine.write(&laser4045::bitmap_stream(&set));
                        }
                        let jobs = engine.take_jobs();
                        let mut pdf = Vec::new();
                        if let Some(j) = jobs.first() {
                            let mut all = j.clone();
                            all.pages = jobs.iter().flat_map(|j| j.pages.clone()).collect();
                            pdf = all.to_pdf();
                        }
                        pdf
                    }
                    Model::TrueColor => {
                        let paper = super::Paper::by_name(&p.paper).unwrap_or(super::Paper::LETTER);
                        let pages = sets.concat().into_iter().take(super::MAX_JOB_PAGES).collect();
                        super::Job { title: d.name.clone(), paper, pages }.to_pdf()
                    }
                };
                std::fs::create_dir_all(self.dir(&d.printer).join("hist"))?;
                crate::fs::write_atomic(&self.history_file(d), &pdf)?;
                let (s, m) = if warnings.is_empty() { (Status::Completed, String::new()) } else { (Status::CompletedWithWarning, warnings.join("; ")) };
                self.set_status(d.id, s, &m, chosen.len() as u32)
            }
        }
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

/// The fonts a printer takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontKind {
    /// An Interpress font master (`Interpress/Xerox/…`).
    Interpress,
    /// A printer font of character bitmaps (the 0x0C00 header GlobalView's
    /// InterpressPrinterFonts printer fonts carry), drawn as
    /// `interpress::printer_font` reads it.
    Printer,
}

impl FontKind {
    pub fn of(data: &[u8]) -> Option<FontKind> {
        if data.starts_with(b"Interpress/") {
            Some(FontKind::Interpress)
        } else if matches!(data.get(..4), Some([0x00 | 0x10, 0x0c, 0x00, 0x01])) {
            Some(FontKind::Printer)
        } else {
            None
        }
    }

    fn extension(self) -> &'static str {
        match self {
            FontKind::Interpress => "ip",
            FontKind::Printer => "font",
        }
    }
}
