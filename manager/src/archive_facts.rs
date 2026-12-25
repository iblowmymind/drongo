//! What a download of the PARC archive records about its files
//! (`MANIFEST.tsv` and `dircase.tsv`, as Drongo's `scripts/parc-mirror.py`
//! writes them), to give the files when they are imported.
//!
//! - `MANIFEST.tsv` has a line a file: its path under the folder
//!   (`top/DLion.germ!9`), type, size, creation date, author, size again,
//!   `ok` and a digest, separated by tabs.
//! - `dircase.tsv` has a line a folder: its path (`top`, empty for the
//!   folder itself) and its full name in the archive
//!   (`[Cyan]<Cedar6.1>Top>`), whose last part is the folder's name in its
//!   own upper and lower case.
//!
//! Rules: either file works without the other, their names count in any
//! case, and so do the paths in them.  A file of that name in which no line
//! reads is somebody else's and is not one of these.  They change only what
//! a file or folder is called and its properties, never where it goes.

use crate::host;
use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::Offset;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The most bytes read of either file: ten times what the whole archive's
/// some hundred thousand files would take.
const MAX_BYTES: u64 = 128 << 20;

/// The most characters of a user's name in a Clearinghouse.
const MAX_AUTHOR: usize = 40;

/// The times a Xerox date holds, in seconds since 1970: 1901 to 2037.
const TIMES: std::ops::RangeInclusive<i64> = -2_177_452_800..=2_117_514_495;

/// What the manifest says of one file; None where it says nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub file_type: Option<u64>,
    /// Seconds since 1970.
    pub created: Option<i64>,
    pub author: Option<String>,
}

/// One of the two files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Manifest,
    Dircase,
}

/// Which of the two a file is by its name.
fn kind(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?;
    if name.eq_ignore_ascii_case("MANIFEST.tsv") {
        Some(Kind::Manifest)
    } else if name.eq_ignore_ascii_case("dircase.tsv") {
        Some(Kind::Dircase)
    } else {
        None
    }
}

/// The facts of a folder's files and folders, by their paths under it in
/// lower case.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Archive {
    /// Where the two files are, which their paths start from.
    at: PathBuf,
    files: HashMap<String, Facts>,
    folders: HashMap<String, String>,
}

impl Archive {
    /// Take in one of the two files, and how many of its lines did not
    /// read.  None when it is not one after all, or cannot be read: then it
    /// is a file like any other.
    pub fn read(&mut self, path: &Path) -> Option<usize> {
        let kind = kind(path)?;
        host::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= MAX_BYTES)?;
        let unread = self.take(kind, &String::from_utf8_lossy(&host::fs::read(path).ok()?))?;
        self.at = path.parent()?.to_path_buf();
        Some(unread)
    }

    fn take(&mut self, kind: Kind, text: &str) -> Option<usize> {
        let (mut read, mut unread) = (0_usize, 0_usize);
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let taken = match kind {
                Kind::Manifest => manifest_line(line).map(|(path, facts)| drop(self.files.insert(path, facts))),
                Kind::Dircase => dircase_line(line).map(|(path, name)| drop(self.folders.insert(path, name))),
            };
            match taken {
                Some(()) => read += 1,
                None => unread += 1,
            }
        }
        (read > 0).then_some(unread)
    }

    /// A path of this computer as the two files write it.
    fn key(&self, path: &Path) -> Option<String> {
        let parts: Option<Vec<&str>> = path.strip_prefix(&self.at).ok()?.iter().map(|p| p.to_str()).collect();
        Some(parts?.join("/").to_lowercase())
    }

    /// What the manifest says of the file `path` of this computer.
    pub fn file(&self, path: &Path) -> Option<&Facts> {
        self.files.get(&self.key(path)?)
    }

    /// The name of the folder `path` of this computer, in its own case.  A
    /// name that differs in more than case is not this folder's.
    pub fn folder(&self, path: &Path) -> Option<&str> {
        let name = self.folders.get(&self.key(path)?)?;
        (name.to_lowercase() == path.file_name()?.to_str()?.to_lowercase()).then_some(name)
    }
}

fn manifest_line(line: &str) -> Option<(String, Facts)> {
    let mut fields = line.split('\t');
    let path = fields.next().filter(|p| !p.is_empty())?;
    let label = fields.next()?;
    let _: u64 = fields.next()?.trim().parse().ok()?;
    let created = date(fields.next()?)?;
    let author = fields.next()?.trim();
    // The size again, and how the download of the file ended.
    if fields.nth(1)? != "ok" {
        return None;
    }
    let facts = Facts {
        file_type: file_type(label),
        created: Some(created),
        author: (!author.is_empty() && author.chars().count() <= MAX_AUTHOR && !author.eq_ignore_ascii_case("unknown")).then(|| author.to_string()),
    };
    Some((path.to_lowercase(), facts))
}

fn dircase_line(line: &str) -> Option<(String, String)> {
    let (path, full) = line.split_once('\t')?;
    let (_, parts) = full.trim().strip_prefix('[')?.split_once("]<")?;
    let name = parts.strip_suffix('>')?.rsplit('>').next().filter(|n| !n.is_empty() && !n.contains('/'))?;
    Some((path.to_lowercase(), name.to_string()))
}

/// The file type of a label in the archive's listings.
fn file_type(label: &str) -> Option<u64> {
    match label {
        "Text" => Some(2),
        "Binary" | "Tioga" => Some(4101),
        "Press" => Some(4102),
        "Bravo" => Some(4226),
        _ => None,
    }
}

/// A date of the manifest (`13-Jun-1986 17:55:50 PDT`), in seconds since
/// 1970 and within what a Xerox date holds.
///
/// Years of two digits are right as written, and so parc-mirror.py writes
/// them.  Its older manifests copied the archive's listings (years of four
/// digits), which give standard time an hour early, except between the
/// first Sunday of April and the last of October.  That is close, not
/// exact: files from the oldest tapes are an hour early in April too, and
/// some discs' by eight hours, but a manifest doesn't say which those are.
fn date(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let (day, time, zone) = (parts.next()?, parts.next()?, parts.next()?);
    let mut dmy = day.splitn(3, '-');
    let (d, m, y) = (dmy.next()?, dmy.next()?, dmy.next()?);
    let listed = y.len() == 4;
    let year: i16 = y.parse().ok()?;
    let year = if listed { year } else { year.checked_add(1900)? };
    let local = DateTime::strptime("%Y-%b-%d %H:%M:%S", format!("{year:04}-{m}-{d} {time}")).ok()?;
    let hours = match zone {
        "PST" => -8,
        "PDT" => -7,
        "GMT" | "UTC" => 0,
        _ => return None,
    };
    let unix = Offset::constant(hours).to_timestamp(local).ok()?.as_second();
    let early = listed && (1950..2000).contains(&year) && zone == "PST" && !in_summer(local);
    Some((unix + if early { 3600 } else { 0 }).clamp(*TIMES.start(), *TIMES.end()))
}

/// Between 2 AM on the first Sunday of April and 1 AM on the last of
/// October.
fn in_summer(t: DateTime) -> bool {
    let sunday = |month, nth, hour| Date::new(t.year(), month, 1).and_then(|d| d.nth_weekday_of_month(nth, Weekday::Sunday)).map(|d| d.at(hour, 0, 0, 0));
    matches!((sunday(4, 1, 2), sunday(10, -1, 1)), (Ok(start), Ok(end)) if start <= t && t < end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "top/DLion.germ!9\tBinary\t4\t13-Jun-1986 17:55:50 PDT\tAtkinson.pa\t4\tok\tabc\n\
                            Notes.tioga!1\tTioga\t9\t28-Feb-1985 01:29:27 PST\tUNKNOWN\t9\tok\n";

    fn both() -> Archive {
        let mut a = Archive { at: "/pub/cedar6.1".into(), ..Archive::default() };
        assert_eq!(a.take(Kind::Manifest, MANIFEST), Some(0));
        assert_eq!(a.take(Kind::Dircase, "\t[Cyan]<Cedar6.1>\ntop\t[Cyan]<Cedar6.1>Top>\nfonts/top\t[Cyan]<Fonts>Other>\n"), Some(0));
        a
    }

    #[test]
    fn a_manifest_gives_a_file_its_type_date_and_author_in_any_case() {
        let a = both();
        let germ = Facts { file_type: Some(4101), created: Some(519_094_550), author: Some("Atkinson.pa".into()) };
        assert_eq!(a.file(Path::new("/pub/cedar6.1/Top/dlion.germ!9")), Some(&germ));
        for elsewhere in ["/pub/cedar6.1/DLion.germ!9", "/pub/top/DLion.germ!9", "top/DLion.germ!9"] {
            assert_eq!(a.file(Path::new(elsewhere)), None, "{elsewhere}");
        }
        assert_eq!(a.file(Path::new("/pub/cedar6.1/notes.tioga!1")).unwrap().author, None, "nobody is called UNKNOWN");
    }

    #[test]
    fn dircase_gives_a_folder_its_name_only_where_just_the_case_differs() {
        let a = both();
        let name = |p: &str| a.folder(&Path::new("/pub/cedar6.1").join(p)).map(str::to_string);
        assert_eq!((name("top"), name("TOP"), name("")), (Some("Top".into()), Some("Top".into()), Some("Cedar6.1".into())));
        assert_eq!((name("fonts/top"), name("else")), (None, None));
    }

    /// The offsets the archive's listings have against the DF files of the
    /// same releases.
    #[test]
    fn a_listed_winter_date_is_an_hour_early_and_every_other_date_is_right() {
        let at = |s: &str| date(s).unwrap();
        assert_eq!(at("28-Feb-1985 01:29:27 PST"), at("28-Feb-85 02:29:27 PST"));
        assert_eq!(at("10-Apr-1986 12:00:00 PST"), at("10-Apr-86 12:00:00 PST"));
        assert_eq!(at("26-Aug-1986 15:07:17 PDT"), at("26-Aug-86 15:07:17 PDT"));
        assert_eq!(at("02-Jul-86 13:16:20 PDT"), 520_719_380);
        assert_eq!(at("26-Oct-1986 00:59:59 PST"), at("26-Oct-86 00:59:59 PST"));
        assert_eq!(at("26-Oct-1986 01:00:00 PST"), at("26-Oct-86 02:00:00 PST"));
        // As parc-mirror.py writes a summer date, and one outside the years
        // the archive's files are from.
        assert_eq!(at("02-Jul-86 12:16:20 PST"), 520_719_380);
        assert_eq!(at("01-Jan-2011 00:00:00 PST"), at("01-Jan-2011 08:00:00 GMT"));
        assert_eq!((at("01-Jan-1900 00:00:00 GMT"), at("01-Jan-2068 00:00:00 GMT")), (*TIMES.start(), *TIMES.end()));
    }

    #[test]
    fn bad_lines_are_counted_and_the_good_ones_still_apply() {
        let mut a = Archive::default();
        let text = format!("no tabs\n{MANIFEST}x\tText\tmany\t13-Jun-1986 17:55:50 PDT\tme\t1\tok\ny\tText\t1\t99-Foo-1986 1:2:3 PDT\tme\t1\tok\nz\tText\t1\t13-Jun-1986 17:55:50 PDT\tme\t1\tfailed\n");
        assert_eq!((a.take(Kind::Manifest, &text), a.files.len()), (Some(4), 2));
    }

    #[test]
    fn a_file_of_the_same_name_with_other_contents_is_not_taken_for_one() {
        let mut a = Archive::default();
        for text in ["", "name\tversion\nleft-pad\t1.0\n", "\u{0}\u{1}\t\t\t\t\t\t\t\n", "\t\n\t[\n\t[]<\n\t[]<>\n\t[a]<b/c>\n"] {
            assert_eq!((a.take(Kind::Manifest, text), a.take(Kind::Dircase, text)), (None, None), "{text:?}");
        }
        assert_eq!(a, Archive::default());
    }

    /// Whatever the files hold, reading them ends without a panic.
    #[test]
    fn no_contents_of_either_file_panic() {
        let good = format!("{MANIFEST}\ttop\t[Cyan]<Cedar6.1>Top>\n");
        let bytes = good.as_bytes();
        for at in 0..bytes.len() {
            for b in [0, b'\t', b'\n', b'-', b':', b'9', 0xff] {
                let mut bad = bytes.to_vec();
                bad[at] = b;
                for text in [String::from_utf8_lossy(&bad), String::from_utf8_lossy(&bad[at..]), String::from_utf8_lossy(&bad[..at])] {
                    let mut a = Archive::default();
                    a.take(Kind::Manifest, &text);
                    a.take(Kind::Dircase, &text);
                }
            }
        }
    }
}
