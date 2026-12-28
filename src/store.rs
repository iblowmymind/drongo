//! The files a Pup file server publishes: shared host folders, each a
//! volume (top-level directory) on a named server.
//!
//! A folder is served as it is on disk: names keep their case, `name!3` is
//! version 3 of `name` (the File Service's rule, `tree::split_version`), and the creation
//! date is the file's modification time.  Its author is the user the File
//! Service recorded as its creator, if it did.  Files can be stored (as the next
//! version, `name!n`) and deleted.
//!
//! No file in a folder changes how the rest of it is read.  A folder
//! copied from the PARC archive may tell its files' facts in `MANIFEST.tsv`
//! and `dircase.tsv`; the Manager applies them when the files are imported,
//! and here they are files like any other.

use crate::time::Shift;
use crate::xns::filing::hold::hold;
use crate::xns::filing::tree::{change_sidecar, split_version, SIDECAR};
use crate::xns::filing::tree::sidecar_of;
use crate::xns::spool::Spool;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A shared folder: published as the volume `<volume>` of the server
/// `server` (empty: the only or default server).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub server: String,
    pub volume: String,
    pub dir: PathBuf,
}

impl Share {
    /// `[SERVER]NAME=folder`, `NAME=folder`, or a bare folder published under
    /// its own name on the default server.
    pub fn parse(spec: &str) -> Option<Share> {
        let spec = spec.trim();
        if spec.is_empty() {
            return None;
        }
        let (server, rest) = match spec.strip_prefix('[') {
            Some(r) => match r.split_once(']') {
                Some((s, tail)) => (s.trim().to_string(), tail.trim()),
                None => (String::new(), spec),
            },
            None => (String::new(), spec),
        };
        match rest.split_once('=') {
            Some((n, d)) if !n.contains(['/', '\\']) && !d.trim().is_empty() => {
                let dir = PathBuf::from(d.trim());
                Some(Share { server, volume: Self::volume_name(n, &dir), dir })
            }
            _ => {
                let dir = PathBuf::from(rest);
                Some(Share { server, volume: Self::default_name(&dir), dir })
            }
        }
    }

    pub fn volume_name(name: &str, dir: &Path) -> String {
        if name.trim().is_empty() { Self::default_name(dir) } else { name.trim().to_string() }
    }

    /// The name a folder is published under when none is given: its own.
    pub fn default_name(dir: &Path) -> String {
        dir.file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).unwrap_or("Files").to_string()
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Lower-case server name ("" when the share names none).
    pub server: String,
    /// Directory path: volume first.
    pub dirs: Vec<String>,
    pub name: String,
    pub version: u32,
    pub path: PathBuf,
    pub size: u64,
    /// Creation date as an FTP date string (`02-Jul-86 13:16:20 PDT`).
    pub date: String,
    pub author: String,
    /// "Text" or "Binary" when recorded; otherwise worked out from the bytes.
    pub ftype: Option<&'static str>,
    /// Index of the share.
    pub share: usize,
}

impl Entry {
    /// `<Vol>sub>name!v`
    pub fn full(&self) -> String {
        format!("<{}>{}!{}", self.dirs.join(">"), self.name, self.version)
    }

    pub fn file_type(&self) -> &'static str {
        if let Some(t) = self.ftype {
            return t;
        }
        match std::fs::read(&self.path) {
            Ok(b) if b.iter().all(|&c| c < 0o200) => "Text",
            _ => "Binary",
        }
    }
}

struct Loaded {
    share: Share,
    entries: Vec<Entry>,
    scanned: Option<std::time::Instant>,
}

pub struct FileStore {
    shares: Mutex<Vec<Loaded>>,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Days since 1970-01-01 of a civil date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date (year, month, day) of a day since 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7) // 0 = Sunday
}

/// Day (since 1970) of the n-th (1-based) Sunday of a month, or the last
/// one for n = 0.
fn sunday(y: i64, m: u32, n: u32) -> i64 {
    if n == 0 {
        let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
        let last = next - 1;
        last - weekday(last)
    } else {
        let first = days_from_civil(y, m, 1);
        first + (7 - weekday(first)) % 7 + 7 * (n as i64 - 1)
    }
}

/// US Pacific daylight time in force at this UTC instant, by the rules of
/// its year (to 1986: last Sunday of April; 1987-2006: first Sunday of
/// April, both to the last Sunday of October; since 2007: second Sunday
/// of March to the first Sunday of November; 2 AM local).
pub fn pacific_dst(unix: i64) -> bool {
    let local = unix - 8 * 3600;
    let (y, _, _) = civil_from_days(local.div_euclid(86_400));
    let (start, end) = if y >= 2007 {
        (sunday(y, 3, 2), sunday(y, 11, 1))
    } else if y >= 1987 {
        (sunday(y, 4, 1), sunday(y, 10, 0))
    } else {
        (sunday(y, 4, 0), sunday(y, 10, 0))
    };
    let t = local;
    t >= start * 86_400 + 2 * 3600 && t < end * 86_400 + 3600
}

/// An FTP date in Pacific time, as an IFS gives it.
pub fn ftp_date(unix: i64) -> String {
    let dst = pacific_dst(unix);
    let local = unix - if dst { 7 } else { 8 } * 3600;
    format!("{} {}", pup_date(local), if dst { "PDT" } else { "PST" })
}

/// `02-Jul-86 13:16:20`, as Pup servers write a date.
pub fn pup_date(local: i64) -> String {
    let (y, m, d) = civil_from_days(local.div_euclid(86_400));
    let r = local.rem_euclid(86_400);
    format!("{:02}-{}-{:02} {:02}:{:02}:{:02}", d, MONTHS[m as usize - 1], y.rem_euclid(100), r / 3600, r / 60 % 60, r % 60)
}

/// Seconds since 1970 of an FTP date (`02-Jul-86 13:16:20 PDT`,
/// `02-Jul-1986 ...`); zone names as an IFS knows them, Pacific if none.
/// Two digits are a year from 1950 to 2049.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.split_whitespace();
    let dmy = it.next()?;
    let hms = it.next()?;
    let zone = it.next().unwrap_or("PST");
    let mut p = dmy.split('-');
    let d: u32 = p.next()?.parse().ok()?;
    let mon = p.next()?;
    // (A guest sends these; nothing says the bytes are a date, or ASCII.)
    let m = MONTHS.iter().position(|x| mon.get(..3).is_some_and(|mon| x.eq_ignore_ascii_case(mon)))? as u32 + 1;
    let mut y: i64 = p.next()?.parse().ok()?;
    if y < 100 {
        y += if y < 50 { 2000 } else { 1900 };
    }
    if !(1..=31).contains(&d) || !(0..=9999).contains(&y) {
        return None;
    }
    let mut t = hms.split(':');
    let field = |v: Option<&str>| v.unwrap_or("0").parse::<u8>().ok().map(i64::from);
    let (hh, mm, ss) = (field(Some(t.next()?))?, field(Some(t.next()?))?, field(t.next())?);
    let off = match zone.to_ascii_uppercase().as_str() {
        "PST" => -8,
        "PDT" | "MST" => -7,
        "MDT" | "CST" => -6,
        "CDT" | "EST" => -5,
        "EDT" => -4,
        "GMT" | "UT" | "UTC" => 0,
        _ => -8,
    };
    Some(days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss - off * 3600)
}

fn mtime(p: &Path) -> i64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// The Pup server name of a share or lookup target: the object part of a
/// three-part XNS volume name (`Cyan:Dunnock:Xerox` -> `Cyan`), or the
/// name as given.
fn pup_server(name: &str) -> &str {
    name.split(':').next().unwrap_or(name).trim()
}

impl Loaded {
    fn scan(&mut self, k: usize) {
        self.entries.clear();
        let server = pup_server(&self.share.server).to_ascii_lowercase();
        let mut stack = vec![(self.share.dir.clone(), vec![self.share.volume.clone()])];
        while let Some((dir, dirs)) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let recorded = sidecar_of(&dir);
            for e in rd.flatten() {
                let Some(n) = e.file_name().to_str().map(str::to_string) else { continue };
                if crate::xns::filing::tree::is_clutter(&n) {
                    continue;
                }
                let p = e.path();
                if p.is_dir() {
                    let mut d = dirs.clone();
                    d.push(n);
                    stack.push((p, d));
                } else if p.is_file() {
                    let author = recorded.get(&n).and_then(|m| m.created_by.as_ref()).map(|[_, _, user]| user.clone()).unwrap_or_default();
                    let (name, version) = split_version(&n);
                    let (name, version) = (name.to_string(), version.unwrap_or(1).into());
                    let size = e.metadata().map_or(0, |m| m.len());
                    self.entries.push(Entry { server: server.clone(), dirs: dirs.clone(), name, version, date: ftp_date(mtime(&p)), path: p, size, author, ftype: None, share: k });
                }
            }
        }
        self.scanned = Some(std::time::Instant::now());
    }
}

/// A file name as a request gives it: directory components (volume first),
/// with `*` and `#` patterns allowed, and the version wanted
/// (`H`, `L`, `*`, a number, or empty for the highest).
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub comps: Vec<String>,
    pub version: String,
}

impl Request {
    /// From `[server]<dir>sub>name!ver` (the server part is dropped), or
    /// from a directory and a name body.  A name with no directory is in
    /// `default_dir` (connect or login directory) when one is given.
    pub fn parse(dir: Option<&str>, body: &str, version: Option<&str>, default_dir: Option<&str>) -> Option<Request> {
        let split = |s: &str| -> Vec<String> { s.trim_start_matches('<').trim_end_matches('>').split('>').map(str::to_string).collect() };
        let body = match body.strip_prefix('[') {
            Some(r) => r.split_once(']').map_or(r, |x| x.1),
            None => body,
        };
        let mut comps = match (dir.filter(|d| !d.trim().is_empty()), body.starts_with('<')) {
            (_, true) => split(body),
            (Some(d), false) => {
                let mut v = split(d);
                v.extend(body.split('>').map(str::to_string));
                v
            }
            (None, false) => {
                let mut v = split(default_dir?);
                v.extend(body.split('>').map(str::to_string));
                v
            }
        };
        let last = comps.last_mut()?;
        let mut ver = version.unwrap_or("").to_string();
        if let Some((n, v)) = last.clone().split_once(['!', ';']) {
            *last = n.to_string();
            if ver.is_empty() {
                ver = v.to_string();
            }
        }
        let bad = |c: &String| c.is_empty() || c == "." || c == ".." || c.contains(['/', '\\', ':', '\0']);
        if comps.len() < 2 || comps.iter().any(bad) {
            return None;
        }
        Some(Request { comps, version: ver.trim().to_ascii_uppercase() })
    }
}

/// IFS pattern match: `*` any run (across `>`), `#` any one character;
/// case is ignored.
pub fn pattern(pat: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some(b'*') => (0..=n.len()).any(|k| go(&p[1..], &n[k..])),
            Some(b'#') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some(&c) => n.first().is_some_and(|&d| d.eq_ignore_ascii_case(&c)) && go(&p[1..], &n[1..]),
        }
    }
    go(pat.as_bytes(), name.as_bytes())
}

impl Loaded {
    /// Whether it is the directory `volume` on `server` (None: any).
    fn is(&self, volume: &str, server: Option<&str>) -> bool {
        self.share.volume.eq_ignore_ascii_case(volume) && server.is_none_or(|s| self.share.server.is_empty() || pup_server(&self.share.server).eq_ignore_ascii_case(s))
    }
}

/// Whether a name can be a pattern.
fn is_wild(name: &str) -> bool {
    name.contains(['*', '#'])
}

impl FileStore {
    pub fn new(shares: Vec<Share>) -> FileStore {
        let loaded: Vec<Loaded> = shares.into_iter().enumerate().map(|(k, share)| {
            let mut l = Loaded { share, entries: Vec::new(), scanned: None };
            l.scan(k);
            l
        }).collect();
        FileStore { shares: Mutex::new(loaded) }
    }

    /// The servers named by the shares, in order, without repeats (as given).
    pub fn servers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for l in self.shares.lock().unwrap().iter() {
            let n = pup_server(&l.share.server);
            if !n.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                out.push(n.to_string());
            }
        }
        out
    }

    fn refresh(&self) {
        let mut sh = self.shares.lock().unwrap();
        for (k, l) in sh.iter_mut().enumerate() {
            if l.scanned.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                l.scan(k);
            }
        }
    }

    /// Files matching a request on `server` (None: any server), each name's
    /// versions chosen as the request says.  Rule: a top directory by the
    /// very name asked for (a drawer `*STAR Samples`) is the one meant, and
    /// its name is then no pattern.
    pub fn lookup(&self, server: Option<&str>, req: &Request) -> Vec<Entry> {
        self.refresh();
        let server = server.map(|s| pup_server(s).to_ascii_lowercase());
        let sh = self.shares.lock().unwrap();
        let top = req.comps.first().filter(|top| is_wild(top) && sh.iter().any(|l| l.is(top, server.as_deref())));
        let pat = req.comps.get(usize::from(top.is_some())..).unwrap_or_default().join(">");
        let mut groups: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for l in sh.iter().filter(|l| top.is_none_or(|top| l.is(top, server.as_deref()))) {
            for e in &l.entries {
                if let Some(s) = &server {
                    if !e.server.is_empty() && e.server != *s {
                        continue;
                    }
                }
                let full = format!("{}>{}", e.dirs.join(">"), e.name);
                let asked = if top.is_some() { full.get(l.share.volume.len() + 1..).unwrap_or_default() } else { &full };
                if pattern(&pat, asked) {
                    groups.entry(full.to_ascii_lowercase()).or_default().push(e.clone());
                }
            }
        }
        let mut out = Vec::new();
        for (_, mut g) in groups {
            g.sort_by_key(|e| e.version);
            match req.version.as_str() {
                "" | "H" | "N" | "0" => out.push(g.pop().unwrap()),
                "L" | "-" => out.push(g.swap_remove(0)),
                "*" => out.extend(g),
                v => {
                    if let Ok(n) = v.parse::<u32>() {
                        out.extend(g.into_iter().filter(|e| e.version == n));
                    }
                }
            }
        }
        out
    }

    /// Whether the top-level directory exists on `server`.
    pub fn volume_exists(&self, server: Option<&str>, vol: &str) -> bool {
        let server = server.map(|s| pup_server(s).to_ascii_lowercase());
        self.shares.lock().unwrap().iter().any(|l| {
            l.entries.iter().any(|e| e.dirs[0].eq_ignore_ascii_case(vol) && server.as_ref().is_none_or(|s| e.server.is_empty() || e.server == *s))
                || l.is(vol, server.as_deref())
        })
    }

    /// Where a stored file goes and the version it becomes: in the
    /// folder whose volume the name starts with, through existing
    /// subfolders (matched without regard to case), as the next version.
    pub fn store_target(&self, server: Option<&str>, req: &Request) -> Option<(PathBuf, Entry)> {
        if req.comps.iter().skip(1).any(|c| is_wild(c)) {
            return None;
        }
        self.refresh();
        let sh = self.shares.lock().unwrap();
        let server = server.map(pup_server);
        let (k, l) = sh.iter().enumerate().find(|(_, l)| l.is(&req.comps[0], server))?;
        let mut p = l.share.dir.clone();
        let mut dirs = vec![l.share.volume.clone()];
        for d in &req.comps[1..req.comps.len() - 1] {
            let existing = std::fs::read_dir(&p).ok().and_then(|rd| {
                rd.flatten().map(|e| e.path()).find(|q| q.is_dir() && q.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(d)))
            });
            p = existing.unwrap_or_else(|| p.join(d));
            dirs.push(p.file_name().unwrap().to_string_lossy().into_owned());
        }
        let name = req.comps.last().unwrap();
        let same: Vec<&Entry> = l.entries.iter().filter(|e| e.name.eq_ignore_ascii_case(name) && e.dirs.len() == dirs.len() && e.dirs.iter().zip(&dirs).all(|(a, b)| a.eq_ignore_ascii_case(b))).collect();
        let version = same.iter().map(|e| e.version).max().unwrap_or(0) + 1;
        let name = same.first().map_or(name.clone(), |e| e.name.clone());
        let path = p.join(format!("{name}!{version}"));
        let e = Entry { server: pup_server(&l.share.server).to_ascii_lowercase(), dirs, name, version, path: path.clone(), size: 0, date: String::new(), author: String::new(), ftype: None, share: k };
        Some((path, e))
    }

    /// Where a file being stored is written as it comes.
    pub fn spool(&self, e: &Entry) -> std::io::Result<Spool> {
        let dir = e.path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        Spool::create(dir)
    }

    pub fn store(&self, e: Entry, data: &[u8], date: &str) -> std::io::Result<Entry> {
        let mut spool = self.spool(&e)?;
        spool.write(data)?;
        self.store_spool(e, spool, date)
    }

    /// Put a stored file in place and record it.
    ///
    /// The version `store_target` proposed may have been taken while the
    /// file was in transit (another connection storing the same name), so
    /// it is settled here, under the lock: the first one still free.
    pub fn store_spool(&self, mut e: Entry, data: Spool, date: &str) -> std::io::Result<Entry> {
        let _held = hold(e.path.parent());
        let mut sh = self.shares.lock().unwrap();
        let known = |e: &Entry| sh.get(e.share).is_some_and(|l| l.entries.iter().any(|x| x.path == e.path));
        while known(&e) || e.path.exists() {
            e.version += 1;
            e.path.set_file_name(format!("{}!{}", e.name, e.version));
        }
        let size = data.len();
        data.keep(&e.path)?;
        if let Some(t) = parse_date(date) {
            if let Ok(f) = std::fs::File::options().write(true).open(&e.path) {
                let _ = f.set_modified(UNIX_EPOCH + Duration::from_secs(t.max(0) as u64));
            }
        }
        e.size = size;
        e.date = date.to_string();
        if let Some(l) = sh.get_mut(e.share) {
            l.entries.push(e.clone());
            l.scanned = Some(std::time::Instant::now());
        }
        Ok(e)
    }

    pub fn delete(&self, e: &Entry) -> std::io::Result<()> {
        let dir = e.path.parent().unwrap_or(Path::new("."));
        let _held = hold([dir]);
        std::fs::remove_file(&e.path)?;
        // The attributes the File Service kept for it go with it.
        if let (true, Some(host)) = (dir.join(SIDECAR).exists(), e.path.file_name().and_then(|n| n.to_str())) {
            change_sidecar(dir, |side| drop(side.remove(host)))?;
        }
        let mut sh = self.shares.lock().unwrap();
        if let Some(l) = sh.get_mut(e.share) {
            l.entries.retain(|x| x.path != e.path);
        }
        Ok(())
    }
}

/// A file's date as a machine whose clock is `clock` from the server's is
/// told it: one that cannot be read, as it is.
pub fn shifted_date(date: &str, clock: Shift) -> String {
    match parse_date(date) {
        Some(t) if !clock.is_none() => ftp_date(clock.unix_out(t)),
        _ => date.to_string(),
    }
}

/// Seconds since 1901-01-01 GMT (the Pup and Alto time base) of an FTP date.
pub fn pup_time(date: &str) -> u32 {
    parse_date(date).map_or(0, |t| (t + 2_177_452_800) as u32)
}

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_date("02-Jul-86 13:16:20 PDT"), Some(520_719_380));
        assert_eq!(ftp_date(520_719_380), "02-Jul-86 13:16:20 PDT");
        assert_eq!(ftp_date(533_000_000), "21-Nov-86 15:33:20 PST");
        assert_eq!(pup_time("01-Jan-1901 00:00:00 GMT"), 0);
        // What a guest sends as a date need not be one (this one panicked).
        for not_a_date in ["5-4@\u{e9}\u{df}y 1:2", "1-Jan-99999999999 0:0", "1-Jan-86 999:0:0", "99-Jan-86 0:0", ""] {
            assert_eq!(parse_date(not_a_date), None, "{not_a_date}");
        }
    }

    #[test]
    fn a_date_is_written_by_another_clock() {
        let back = Shift::seconds(-10_227 * 86_400);
        assert_eq!(shifted_date("14-Jun-25 16:00:00 PDT", back), "14-Jun-97 16:00:00 PDT");
        assert_eq!(shifted_date("14-Jun-97 16:00:00 PDT", back.undone()), "14-Jun-25 16:00:00 PDT");
        assert_eq!(shifted_date("whenever", back), "whenever");
        assert_eq!(shifted_date("14-Jun-1997 1:2:3 GMT", Shift::NONE), "14-Jun-1997 1:2:3 GMT");
    }

    #[test]
    fn requests() {
        let r = Request::parse(None, "[Cyan]<Cedar6.1>Top>DLion.germ!9", None, None).unwrap();
        assert_eq!(r.comps, ["Cedar6.1", "Top", "DLion.germ"]);
        assert_eq!(r.version, "9");
        let r = Request::parse(Some("<CedarUser>6.1"), "CedarUser.profile", Some("H"), None).unwrap();
        assert_eq!(r.comps, ["CedarUser", "6.1", "CedarUser.profile"]);
        assert!(Request::parse(None, "x.txt", None, None).is_none());
        assert_eq!(Request::parse(None, "x.txt", None, Some("Me")).unwrap().comps, ["Me", "x.txt"]);
        assert!(pattern("cedar6.1>top>*.df", "Cedar6.1>Top>BootEssentials.df"));
        assert!(pattern("a>#.c", "A>b.c"));
    }

    #[test]
    fn a_shared_folder_is_found_whatever_the_case_and_a_store_adds_a_version() {
        let plain = std::env::temp_dir().join(format!("drongo-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&plain);
        std::fs::create_dir_all(plain.join("Sub")).unwrap();
        std::fs::write(plain.join("Sub").join("Notes.txt"), b"hi").unwrap();
        let s = FileStore::new(vec![Share { server: "Ivy".into(), volume: "CedarUser".into(), dir: plain.clone() }]);
        assert_eq!(s.servers(), ["Ivy"]);
        let r = |n: &str| Request::parse(None, n, None, None).unwrap();
        assert!(s.lookup(Some("cyan"), &r("<cedaruser>sub>notes.txt")).is_empty());
        let hits = s.lookup(Some("ivy"), &r("<cedaruser>sub>notes.txt"));
        assert_eq!(hits[0].full(), "<CedarUser>Sub>Notes.txt!1");
        let (p, e) = s.store_target(Some("ivy"), &r("<CedarUser>sub>Notes.txt")).unwrap();
        assert_eq!(p, plain.join("Sub").join("Notes.txt!2"));
        s.store(e, b"two", "02-Jul-86 13:16:20 PDT").unwrap();
        let hits = s.lookup(Some("ivy"), &r("<CedarUser>Sub>Notes.txt"));
        assert_eq!((hits[0].version, hits[0].date.as_str()), (2, "02-Jul-86 13:16:20 PDT"));
        assert_eq!(s.lookup(Some("ivy"), &r("<CedarUser>Sub>Notes.txt!*")).len(), 2);
        assert_eq!(s.lookup(Some("ivy"), &r("<CedarUser>Sub>Notes.txt!L"))[0].version, 1);
        let _ = std::fs::remove_dir_all(plain);
    }

    #[test]
    fn a_directory_named_with_an_asterisk_is_that_one_and_no_pattern_for_the_others() {
        let root = std::env::temp_dir().join(format!("drongo-store-asterisk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let share = |volume: &str, dir: &str| {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("Memo"), volume).unwrap();
            Share { server: "Ivy".into(), volume: volume.into(), dir: root.join(dir) }
        };
        let s = FileStore::new(vec![share("STAR Samples", "a"), share("XSTAR Samples", "b"), share("*STAR Samples", "c")]);
        let r = |n: &str| Request::parse(None, n, None, None).unwrap();
        let hits = |n: &str| s.lookup(Some("ivy"), &r(n)).iter().map(Entry::full).collect::<Vec<_>>();
        assert_eq!(hits("<*star Samples>Memo"), ["<*STAR Samples>Memo!1"]);
        assert_eq!(hits("<*STAR Samples>*"), ["<*STAR Samples>Memo!1"]);
        assert_eq!(hits("<*Samples>Memo").len(), 3, "a name no directory has is a pattern");
        let (p, e) = s.store_target(Some("ivy"), &r("<*STAR Samples>Memo")).unwrap();
        assert_eq!(p, root.join("c").join("Memo!2"));
        s.store(e, b"two", "").unwrap();
        assert!(s.store_target(Some("ivy"), &r("<*Samples>Memo")).is_none() && s.store_target(Some("ivy"), &r("<*STAR Samples>M*")).is_none());
        for e in s.lookup(Some("ivy"), &r("<*STAR Samples>*!*")) {
            s.delete(&e).unwrap();
        }
        assert!(root.join("a").join("Memo").exists() && root.join("b").join("Memo").exists() && !root.join("c").join("Memo").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    /// A MANIFEST.tsv once turned its folder into a read-only view of what
    /// it listed, and hid everything else in it.
    #[test]
    fn a_manifest_in_a_shared_folder_hides_nothing_and_stops_no_store() {
        let dir = std::env::temp_dir().join(format!("drongo-store-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Notes.txt"), b"hi").unwrap();
        std::fs::write(dir.join("DLion.germ!9"), b"germ").unwrap();
        std::fs::write(dir.join("MANIFEST.tsv"), "DLion.germ!9\tBinary\t4\t13-Jun-1986 17:55:50 PDT\tAtkinson.pa\t4\tok\n").unwrap();
        let s = FileStore::new(vec![Share { server: "Cyan".into(), volume: "Top".into(), dir: dir.clone() }]);
        let r = |n: &str| Request::parse(None, n, None, None).unwrap();
        assert_eq!(s.lookup(None, &r("<Top>*")).len(), 3);
        assert_eq!(s.lookup(None, &r("<Top>DLion.germ"))[0].version, 9);
        let (_, e) = s.store_target(None, &r("<Top>Notes.txt")).unwrap();
        assert_eq!(s.store(e, b"two", "").unwrap().version, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two connections storing one name are both told the same next
    /// version; the second to finish must not overwrite the first.
    #[test]
    fn stores_in_transit_together_get_versions_of_their_own() {
        let dir = std::env::temp_dir().join(format!("dunnock-store-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = FileStore::new(vec![Share { server: "Ivy".into(), volume: "User".into(), dir: dir.clone() }]);
        let r = Request::parse(None, "<User>Notes.txt", None, None).unwrap();
        let (_, first) = s.store_target(None, &r).unwrap();
        let (_, second) = s.store_target(None, &r).unwrap();
        assert_eq!((first.version, second.version), (1, 1));
        let first = s.store(first, b"first", "").unwrap();
        let second = s.store(second, b"second", "").unwrap();
        assert_eq!((first.version, second.version), (1, 2));
        assert_eq!(std::fs::read(dir.join("Notes.txt!1")).unwrap(), b"first");
        assert_eq!(std::fs::read(dir.join("Notes.txt!2")).unwrap(), b"second");
        let all = s.lookup(None, &Request::parse(None, "<User>Notes.txt!*", None, None).unwrap());
        assert_eq!(all.iter().map(|e| e.version).collect::<Vec<_>>(), [1, 2]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
