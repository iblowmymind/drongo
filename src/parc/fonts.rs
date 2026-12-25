//! Cyan's file drawers Fonts and PressFonts, and CedarFonts>Top: what the
//! installation of Cedar 6.1 reads its fonts from.  No tape at the museum
//! has them.  They are put together from the last font DF files, which are on
//! Indigo, and the files these list, which are there under other names or in
//! other folders.  Only a path that names one of the drawers gets them.

use super::catalogue::{Entry, Files};
use super::{dates, download::contents, Museum, Wanted};
use crate::volumes::{Progress, Stopped};
use crate::xns::filing::tree::split_version;

const VOLUME: &str = "Cyan";
const DRAWERS: [&str; 3] = ["cedarfonts", "fonts", "pressfonts"];

/// A DF file, the folder of [Fonts] it exports, and where the files are.
struct Export {
    df: (&'static str, u16),
    folder: &'static str,
    source: (&'static str, &'static [&'static str]),
}

const TOP: (&str, &[&str]) = ("indigo", &["fonts", "top"]);
const EXPORTS: [Export; 3] = [
    Export { df: ("tiogafonts.df", 5), folder: "Fonts>TiogaFonts", source: ("_cdcsl_93-16_", &["1", "cedar", "imagerfonts", "xerox", "tiogafonts"]) },
    Export { df: ("pressfonts.df", 1), folder: "PressFonts", source: ("indigo", &["pressfonts"]) },
    Export { df: ("fontmetrics.df", 2), folder: "Fonts>FontMetrics", source: ("cyan", &["cedarfonts", "fontmetrics"]) },
];
/// It is read by the installer beside the others.
const EARLIER: (&str, u16) = ("fontmetrics.df", 1);

/// The files to put the drawers together from, if `wanted` names one.
pub fn sources(wanted: &Wanted) -> Option<Wanted> {
    if !DRAWERS.iter().any(|d| wanted.names("cyan", d)) {
        return None;
    }
    let paths: Vec<String> = EXPORTS.iter().map(|e| e.source).chain([TOP]).map(|(volume, folders)| format!("[{volume}]<{}>", folders.join(">"))).collect();
    Wanted::parse(&paths.join(",")).ok()
}

fn find<'a>(files: &'a Files, (volume, folders): (&str, &[&str]), name: &str, version: u16) -> Option<&'a Entry> {
    files.get(&(volume.into(), folders.iter().map(ToString::to_string).collect(), name.to_ascii_lowercase(), version))
}

/// The drawers' files, of those of `sources`.
pub fn drawers(museum: &dyn Museum, files: &Files, progress: &Progress) -> Result<Files, Stopped> {
    let mut out = Files::new();
    let mut put = |folders: Vec<String>, name: &str, version: u16, from: &Entry, made: Option<i64>| {
        let mut e = Entry { volume: VOLUME.into(), folders, name: name.into(), version, ..from.clone() };
        for r in &mut e.records {
            r.made = made.unwrap_or(r.made);
        }
        let key = (VOLUME.to_ascii_lowercase(), e.folders.iter().map(|f| f.to_ascii_lowercase()).collect(), name.to_ascii_lowercase(), version);
        out.insert(key, e);
    };
    let lost = |what: &str| Stopped::Failed(format!("The PARC archive does not have {what}, which Cyan's font drawers need."));
    for (name, version) in EXPORTS.iter().map(|e| e.df).chain([EARLIER]) {
        let df = find(files, TOP, name, version).ok_or_else(|| lost(name))?;
        // The installer starts in <CedarFonts>, and the DF files name
        // themselves in <Fonts>.
        for drawer in ["CedarFonts", "Fonts"] {
            put(vec![drawer.into(), "Top".into()], &df.name, version, df, None);
        }
    }
    for e in &EXPORTS {
        let df = find(files, TOP, e.df.0, e.df.1).ok_or_else(|| lost(e.df.0))?;
        let text = contents(museum, df, progress)?.ok_or_else(|| lost(e.df.0))?.0;
        let text = String::from_utf8_lossy(&text).into_owned();
        let (_, listed) = text.split_once(&format!("Exports [Fonts]<{}>", e.folder)).ok_or_else(|| lost(e.folder))?;
        for line in listed.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("--")) {
            let mut words = line.split_whitespace();
            let mut word = || words.next().unwrap_or_default();
            let (name, day, clock, zone) = (word(), word(), word(), word());
            let (base, version) = split_version(name);
            let version = version.ok_or_else(|| lost(name))?;
            let (made, _) = dates::stamp(day, clock, zone).ok_or_else(|| lost(name))?;
            // On the CD the files have no versions.
            let from = find(files, e.source, base, version).or_else(|| find(files, e.source, base, 1)).ok_or_else(|| lost(name))?;
            put(e.folder.split('>').map(String::from).collect(), base, version, from, Some(made));
        }
    }
    Ok(out)
}
