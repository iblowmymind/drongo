//! The Print Service's printers and queue (`print/config.db`).  A printer
//! keeps its fonts in `print/<printer>/fnt/`, the masters waiting in
//! `spool/` and every document it printed as a PDF in `hist/`.  A master
//! is imaged by the Interpress interpreter, sent to the 4045 Laser CP
//! emulation in its bitmap mode, and the 4045's job is what goes in the
//! history.

use super::interpress::{self, font::FontLibrary, Medium};
use super::laser4045::{self, Laser4045};
use crate::prefix::{Db, Error};
use crate::xns::filing::tree::host_name;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

/// The most bytes one master may have, and documents a queue holds.
pub const MAX_MASTER: usize = 32 << 20;
pub const MAX_QUEUE: usize = 500;
/// The most copies of one document.
const MAX_COPIES: u32 = 99;
/// How many finished documents' records are kept per printer.
const HISTORY: i64 = 2000;

/// A document's status, as Printing's InterpressMasterStatus numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending = 0,
    InProgress = 1,
    Completed = 2,
    CompletedWithWarning = 3,
    Unknown = 4,
    Rejected = 5,
    Aborted = 6,
    Canceled = 7,
    Held = 8,
}

impl Status {
    fn from_code(c: i64) -> Status {
        match c {
            0 => Status::Pending,
            1 => Status::InProgress,
            2 => Status::Completed,
            3 => Status::CompletedWithWarning,
            5 => Status::Rejected,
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
            Status::Rejected => "Rejected",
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

    fn code(self) -> &'static str {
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
}

fn switch(by: Option<String>, reason: Option<String>) -> Switch {
    match by {
        None => Switch::Started,
        Some(by) => Switch::Stopped { by, reason: reason.unwrap_or_default() },
    }
}

impl Spooler {
    /// Open `print/config.db` under the prefix folder `root` (`print/`).
    pub fn open(root: &Path) -> Result<Arc<Spooler>> {
        std::fs::create_dir_all(root)?;
        let db = Db::open(&root.join("config.db"), SCHEMA)?;
        {
            // Prefixes made before these columns lack them.
            let c = db.lock();
            for (table, column, kind) in [("printers", "banner", "TEXT NOT NULL DEFAULT 'set'"), ("printers", "power", "TEXT NOT NULL DEFAULT 'full'"), ("documents", "retried", "INTEGER NOT NULL DEFAULT 0")] {
                let has: bool = c.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = '{column}'"))?.exists([])?;
                if !has {
                    c.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"), [])?;
                }
            }
        }
        let s = Arc::new(Spooler { db, root: root.to_path_buf(), since_boot: Mutex::new(Default::default()), wake: (Mutex::new(false), Condvar::new()) });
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
        let me = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = me.print(&d) {
                let _ = me.set_status(d.id, Status::Aborted, &e.to_string(), 0);
            }
        });
        Ok(id)
    }

    pub fn fonts_dir(&self, printer: &str) -> PathBuf {
        self.dir(printer).join("fnt")
    }

    fn spool_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("spool").join(format!("{}.ip", d.id))
    }

    /// The PDF a printed document left.
    pub fn history_file(&self, d: &Document) -> PathBuf {
        self.dir(&d.printer).join("hist").join(format!("{}.pdf", d.id))
    }

    pub fn printers(&self) -> Result<Vec<Printer>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, queuing_by, queuing_reason, printing_by, printing_reason, paper, substitution, banner, power FROM printers ORDER BY name")?;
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
            c.execute("DELETE FROM printers WHERE name = ?1", [&p.name])?;
        }
        let d = self.dir(&p.name);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        Ok(true)
    }

    /// Install an Interpress font master as `name` (`Xerox.XC1-1-1.Modern`)
    /// on a printer; Err says why it was refused.
    pub fn install_font(&self, printer: &str, name: &str, data: &[u8]) -> std::result::Result<(), String> {
        if data.len() > crate::print::interpress::font::MAX_FONT_BYTES {
            return Err("The font file is too large.".into());
        }
        crate::print::interpress::font_vector(data).map_err(|e| format!("Not an Interpress font: {e}"))?;
        let file = if name.to_ascii_lowercase().ends_with(".ip") { name.to_string() } else { format!("{name}.ip") };
        if file.contains(['/', '\\']) || file.starts_with('.') || file.len() > 200 {
            return Err("Malformed font name".into());
        }
        let dir = self.fonts_dir(printer);
        std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(file), data)).map_err(|e| e.to_string())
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
        self.kick();
        Ok(())
    }

    pub fn set_substitution(&self, name: &str, face: &str) -> Result<()> {
        self.db.lock().execute("UPDATE printers SET substitution = ?2 WHERE name = ?1", params![name, face])?;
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
        })
    }

    const COLUMNS: &'static str = "id, printer, name, sender, submitted, status, message, pages, copies";

    pub fn document(&self, id: i64) -> Result<Option<Document>> {
        let c = self.db.lock();
        Ok(c.query_row(&format!("SELECT {} FROM documents WHERE id = ?1", Self::COLUMNS), [id], Self::row).optional()?)
    }

    /// A printer's documents, oldest first: the queue (pending and in
    /// progress) or, with `done`, those finished too.
    pub fn documents(&self, printer: &str, done: bool) -> Result<Vec<Document>> {
        let c = self.db.lock();
        let filter = if done { "" } else { "AND status IN (0, 1)" };
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE printer = ?1 {filter} ORDER BY id LIMIT ?2", Self::COLUMNS))?;
        let v = q.query_map(params![printer, HISTORY], Self::row)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Queue a master; the document's ID.
    pub fn submit(&self, printer: &str, master: &[u8], name: &str, sender: &str, copies: u32) -> Result<i64> {
        let queued = self.documents(printer, false)?.len();
        if queued >= MAX_QUEUE {
            self.count(printer, Stat::QueueFailures);
            return Err(Error::Io(std::io::Error::other("the queue is full")));
        }
        let id = {
            let c = self.db.lock();
            c.execute(
                "INSERT INTO documents (printer, name, sender, submitted, status, copies) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                params![printer, name, sender, crate::store::now_unix(), copies.clamp(1, 999)],
            )?;
            c.last_insert_rowid()
        };
        let d = self.document(id)?.ok_or_else(|| Error::Io(std::io::Error::other("lost")))?;
        std::fs::create_dir_all(self.dir(printer).join("spool"))?;
        crate::fs::write_atomic(&self.spool_file(&d), master)?;
        self.kick();
        Ok(id)
    }

    /// Cancel a queued document; false if it is not in the queue.
    pub fn cancel(&self, id: i64) -> Result<bool> {
        let n = self.db.lock().execute("UPDATE documents SET status = 7 WHERE id = ?1 AND status IN (0, 1)", [id])?;
        if let Some(d) = self.document(id)? {
            let _ = std::fs::remove_file(self.spool_file(&d));
        }
        Ok(n > 0)
    }

    fn set_status(&self, id: i64, s: Status, message: &str, pages: u32) -> Result<()> {
        let message: String = message.chars().take(500).collect();
        if let Some(d) = self.document(id)?.filter(|d| d.sender != "Test Pattern") {
            match s {
                Status::Completed | Status::CompletedWithWarning => self.count(&d.printer, Stat::Printed),
                Status::Aborted | Status::Rejected | Status::Canceled => self.count(&d.printer, Stat::Aborted),
                _ => {}
            }
        }
        self.db.lock().execute("UPDATE documents SET status = ?2, message = ?3, pages = ?4 WHERE id = ?1", params![id, s as i64, message, pages])?;
        Ok(())
    }

    fn kick(&self) {
        *self.wake.0.lock().unwrap_or_else(|p| p.into_inner()) = true;
        self.wake.1.notify_all();
    }

    /// The next document a printing printer has queued.
    fn next(&self) -> Option<Document> {
        let printing: Vec<String> = self.printers().ok()?.into_iter().filter(|p| p.printing == Switch::Started).map(|p| p.name).collect();
        let c = self.db.lock();
        let mut q = c.prepare(&format!("SELECT {} FROM documents WHERE status = 0 ORDER BY id", Self::COLUMNS)).ok()?;
        let v: Vec<Document> = q.query_map([], Self::row).ok()?.flatten().collect();
        v.into_iter().find(|d| printing.iter().any(|p| p.eq_ignore_ascii_case(&d.printer)))
    }

    /// Print one document: image it, send it through the 4045 and keep
    /// the PDF.
    pub fn print(&self, d: &Document) -> Result<()> {
        self.set_status(d.id, Status::InProgress, "", 0)?;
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
        let outcome = match master {
            Err(e) => Err(e.to_string()),
            Ok(m) => interpress::render(&m, &fonts, medium).map_err(|e| e.to_string()),
        };
        let _ = std::fs::remove_file(self.spool_file(d));
        if self.document(d.id)?.is_some_and(|x| x.status == Status::Canceled) {
            return Ok(());
        }
        match outcome {
            Err(e) => self.set_status(d.id, Status::Rejected, &e, 0),
            Ok(r) => {
                let pages: Vec<(usize, usize, &[u8])> = r.pages.iter().map(|p| (p.width, p.height, p.bits.as_slice())).collect();
                let when = crate::time::DateTime::from_unix(crate::store::now_unix() + crate::time::host_utc_offset());
                let banner = match p.banner {
                    _ if d.sender == "Test Pattern" => None,
                    Banner::Suppressed => None,
                    b => {
                        let m = super::pages::banner(&d.name, &d.sender, &when.date_string(), p.name.split(':').next().unwrap_or(""));
                        interpress::render(&m, &fonts, medium).ok().map(|r| (b, r))
                    }
                };
                let banner_pages: Vec<(usize, usize, &[u8])> = banner.as_ref().map(|(_, r)| r.pages.iter().map(|p| (p.width, p.height, p.bits.as_slice())).collect()).unwrap_or_default();
                let mut engine = Laser4045::keeping(&d.name);
                if matches!(banner, Some((Banner::EverySet, _))) {
                    engine.write(&laser4045::bitmap_stream(&banner_pages));
                }
                for _ in 0..d.copies.min(MAX_COPIES) {
                    if matches!(banner, Some((Banner::EveryCopy, _))) {
                        engine.write(&laser4045::bitmap_stream(&banner_pages));
                    }
                    engine.write(&laser4045::bitmap_stream(&pages));
                }
                let jobs = engine.take_jobs();
                let mut pdf = Vec::new();
                if let Some(j) = jobs.first() {
                    let mut all = j.clone();
                    all.pages = jobs.iter().flat_map(|j| j.pages.clone()).collect();
                    pdf = all.to_pdf();
                }
                std::fs::create_dir_all(self.dir(&d.printer).join("hist"))?;
                crate::fs::write_atomic(&self.history_file(d), &pdf)?;
                let (s, m) = if r.warnings.is_empty() { (Status::Completed, String::new()) } else { (Status::CompletedWithWarning, r.warnings.join("; ")) };
                self.set_status(d.id, s, &m, r.pages.len() as u32)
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
                Some(d) => {
                    if let Err(e) = s.print(&d) {
                        let _ = s.set_status(d.id, Status::Aborted, &e.to_string(), 0);
                    }
                }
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
