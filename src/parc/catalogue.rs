//! The lists of every file that the museum publishes, and the files of
//! them that were asked for.

use super::{dates, fonts, patiently, unreachable, Archive, Museum, Refused, Wanted};
use crate::volumes::{Progress, Stopped};
use crate::xns::filing::tree::split_version;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read};

const LIST: &str = "cross_reference.html";
/// The most bytes of a list read (the PARC archive's is 46 MB), of one of
/// its lines, and the most files taken from both.
const MAX_LIST: u64 = 256 << 20;
const MAX_LINE: u64 = 64 << 10;
const MAX_FILES: usize = 1_000_000;
/// The largest file fetched: files are checked in memory, and the
/// museum's largest is 38 MB.
const MAX_FILE: u64 = 256 << 20;
/// The deepest folder, drawer included.
const MAX_DEPTH: usize = 32;

/// A file as the museum lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Where it is on the museum's site.
    pub path: String,
    /// Its Star file type, for a kind the museum tells.
    pub file_type: Option<u32>,
    pub size: u64,
    pub crc: u32,
    /// Unix seconds.
    pub made: i64,
    /// Empty if it is not known.
    pub author: String,
}

/// A file to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub volume: String,
    /// The file drawer and the folders below it.
    pub folders: Vec<String>,
    pub name: String,
    pub version: u16,
    pub archive: Archive,
    /// What it may be, the latest first: PARC's tapes overlap, and only one
    /// of the files they list under a name is there.
    pub records: Vec<Record>,
}

impl Entry {
    /// Its path as it is typed.
    pub fn shown(&self) -> String {
        format!("[{}]<{}>{}!{}", self.volume, self.folders.join(">"), self.name, self.version)
    }
}

/// A file of a volume whatever its case: volume, folders, name, version.
pub(super) type Key = (String, Vec<String>, String, u16);
pub(super) type Files = BTreeMap<Key, Entry>;

/// A plain name, of a volume, a folder or a file.
fn plain(name: &str) -> Option<&str> {
    let bad = name.is_empty() || name.len() > 100 || name == "." || name == ".." || name.contains(['/', '\\', ':', '<', '>']) || name.contains(char::is_control);
    (!bad).then_some(name)
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// A name in an address.
fn quoted(name: &str) -> String {
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~!$+".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A line of a list that is a file's: its folder's address, its volume and
/// folders, and the text of the rest.
fn folder_of(line: &str) -> Option<(&str, String, Vec<String>, &str)> {
    let (address, rest) = line.trim_start().strip_prefix("<li><a href=\"")?.split_once("/.index.html\">")?;
    let (folder, rest) = rest.split_once("</a>")?;
    let folder = unescape(folder);
    let (volume, folders) = folder.strip_prefix('[')?.split_once("]<")?;
    let folders = folders.trim_end_matches('>');
    // A few files are in no folder: they get a drawer named as their volume.
    let folders: Option<Vec<String>> = if folders.is_empty() { volume } else { folders }.split('>').map(|f| plain(f).map(String::from)).collect();
    Some((address, plain(volume)?.to_string(), folders.filter(|f| f.len() <= MAX_DEPTH)?, rest))
}

/// The rest of a file's line: its name, size, CRC, date, type, author and
/// where it was on tape.
fn file_of(rest: &str, volume: &str, folders: &[String]) -> Option<(String, Record)> {
    let words: Vec<&str> = rest.trim_end().strip_suffix("</li>")?.split(' ').collect();
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let size = (1..words.len().checked_sub(6)?).find(|&i| digits(words[i]) && words[i + 2].contains('-') && words[i + 3].contains(':'))?;
    let (crc, date, kind) = (words[size + 1], &words[size + 2..size + 5], words[size + 5]);
    let after = &words[size + 6..];
    let year = (0..after.len().checked_sub(2)?).find(|&i| i > 0 && digits(after[i]) && digits(after[i + 1]))?;
    let author = unescape(&after[..year].join(" "));
    let name = unescape(&words[..size].join(" "));
    let record = Record {
        path: String::new(),
        // StarFileTypes.mesa.
        file_type: match kind {
            "Text" => Some(2),
            "Binary" | "Tioga" => Some(4101),
            "Press" => Some(4102),
            "Bravo" => Some(4226),
            _ => None,
        },
        size: words[size].parse().ok().filter(|s| *s <= MAX_FILE)?,
        crc: u32::from_str_radix(crc, 16).ok()?,
        made: dates::made(date[0], date[1], date[2], volume, folders, after[year + 1].parse().ok()?)?,
        author: if author == "UNKNOWN" || author.contains(char::is_control) { String::new() } else { author },
    };
    Some((plain(&name)?.to_string(), record))
}

/// The files of a museum's list that `wanted` takes.
fn read(museum: &dyn Museum, archive: Archive, wanted: &Wanted, spelling: &mut Spelling, progress: &Progress) -> Result<Files, Stopped> {
    let list = patiently(progress, || {
        let mut found = Files::new();
        let mut list = BufReader::new(museum.get(archive, LIST)?.take(MAX_LIST));
        let mut line = Vec::new();
        let mut whole = false;
        loop {
            line.clear();
            if (&mut list).take(MAX_LINE).read_until(b'\n', &mut line)? == 0 {
                break;
            }
            if progress.check().is_err() {
                return Err(Refused::Never("stopped".into()));
            }
            let text = String::from_utf8_lossy(&line);
            whole |= text.contains("</html>");
            let Some((address, volume, folders, rest)) = folder_of(&text) else { continue };
            let lower = |s: &String| s.to_ascii_lowercase();
            let (low, below) = (lower(&volume), folders.iter().map(lower).collect::<Vec<_>>());
            spelling.note(&low, &below, &volume, &folders);
            if !wanted.reaches(&low, &below) {
                continue;
            }
            let Some((name, mut record)) = file_of(rest, &low, &below) else { return Err(Refused::Never(format!("it lists a file in a way Drongo cannot read ([{volume}]<{}>)", folders.join(">")))) };
            if !wanted.takes(&low, &below, &lower(&name)) {
                continue;
            }
            // The addresses are in lower case, but folders unpacked from a
            // dump file (`X.dm!1_`) are in their own.
            let address = unescape(address);
            let address = match (address.rsplit_once('/'), folders.last()) {
                (Some((above, _)), Some(last)) if last.ends_with('_') && split_version(last.trim_end_matches('_')).1.is_some() => format!("{above}/{}", quoted(last)),
                _ => address,
            };
            record.path = format!("{address}/{}", quoted(&name));
            let (base, version) = split_version(&name);
            let version = version.unwrap_or(1);
            let entry = found.entry((low, below, base.to_ascii_lowercase(), version)).or_insert_with(|| Entry { volume, folders, name: base.into(), version, archive, records: Vec::new() });
            if !entry.records.contains(&record) {
                entry.records.push(record);
            }
            if found.len() > MAX_FILES {
                return Err(Refused::Never(format!("there are more than {MAX_FILES} files")));
            }
        }
        if !whole {
            return Err(Refused::Later("its list of files came cut short".into()));
        }
        Ok(found)
    })?;
    progress.check()?;
    let mut found = list.map_err(|e| match e {
        Refused::Gone => unreachable(archive, "its list of files is not there"),
        Refused::Later(why) | Refused::Never(why) => unreachable(archive, &why),
    })?;
    for e in found.values_mut() {
        e.records.sort_by_key(|r| std::cmp::Reverse(r.made));
    }
    Ok(found)
}

/// The files of both archives that `wanted` takes, spelled alike.
fn both(museum: &dyn Museum, wanted: &Wanted, progress: &Progress) -> Result<Files, Stopped> {
    let mut spelling = Spelling::default();
    let mut files = read(museum, Archive::Parc, wanted, &mut spelling, progress)?;
    for (key, entry) in read(museum, Archive::Alto, wanted, &mut spelling, progress)? {
        files.entry(key).or_insert(entry);
    }
    spelling.correct(&mut files);
    Ok(files)
}

/// How the lists spell each volume and folder, and how often: some of their
/// lines have a name in another case.
#[derive(Default)]
struct Spelling(HashMap<(String, Vec<String>), HashMap<String, usize>>);

impl Spelling {
    fn note(&mut self, low: &str, below: &[String], volume: &str, folders: &[String]) {
        for n in 0..=folders.len() {
            let name = n.checked_sub(1).map_or(volume, |n| &folders[n]);
            *self.0.entry((low.into(), below[..n].to_vec())).or_default().entry(name.into()).or_default() += 1;
        }
    }

    /// Give each volume and folder of `files` its most common spelling.
    fn correct(&self, files: &mut Files) {
        let best = |volume: &str, folders: &[String]| {
            let names = self.0.get(&(volume.to_string(), folders.to_vec()))?;
            names.iter().max_by(|a, b| (a.1, b.0).cmp(&(b.1, a.0))).map(|(name, _)| name.clone())
        };
        for ((volume, folders, ..), e) in files.iter_mut() {
            if let Some(name) = best(volume, &[]) {
                e.volume = name;
            }
            for (n, folder) in e.folders.iter_mut().enumerate() {
                if let Some(name) = best(volume, &folders[..=n]) {
                    *folder = name;
                }
            }
        }
    }
}

/// The files that the paths of `wanted` take, in order: a volume's
/// together, and a folder's.  An error names the paths that take none.
pub fn plan(museum: &dyn Museum, wanted: &Wanted, progress: &Progress) -> Result<Vec<Entry>, Stopped> {
    let files = match fonts::sources(wanted) {
        None => both(museum, wanted, progress)?,
        Some(sources) => {
            let all = both(museum, &wanted.and(&sources), progress)?;
            let drawers = fonts::drawers(museum, &all, progress)?;
            let mut files = all;
            for (key, entry) in drawers {
                files.entry(key).or_insert(entry);
            }
            files.retain(|k, _| wanted.takes(&k.0, &k.1, &format!("{}!{}", k.2, k.3)));
            files
        }
    };
    let names: Vec<String> = files.keys().map(|k| format!("{}!{}", k.2, k.3)).collect();
    let without = wanted.without(files.keys().zip(&names).map(|(k, n)| (k.0.as_str(), k.1.as_slice(), n.as_str())));
    if !without.is_empty() {
        return Err(Stopped::Failed(format!("The PARC archive does not have {}.", without.join(", "))));
    }
    Ok(files.into_values().collect())
}
