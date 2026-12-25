//! Boot presets: the boot files each kind of machine needs, numbered as
//! Portola's BootDirectory and the BootFileNumbers interfaces number them
//! (`presets/boot-presets.txt`).  Add Boot Preset writes a preset's files
//! into the Boot Service profile as `Key:` entries.
//!
//! The catalogue is blocks separated by a blank line: `id label`, then a
//! row per file, `pup <octal> FILE` or `xns <hex> FILE`.  FILE is
//! `[Volume]<Drawer>Dir>Name`, where PARC kept it and its archive has it,
//! or `<Boot>Name`, one to be supplied; a row `from URL` says where those
//! can be had.  A preset is added with its files on the volumes named, or
//! all on one volume.

use super::{Entry, FileType};
use crate::BootFile;

const CATALOGUE: &str = include_str!("../../presets/boot-presets.txt");

#[derive(Clone, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub files: Vec<BootFile>,
    /// Where the files to be supplied can be had, if anywhere.
    pub from: Option<&'static str>,
}

/// Where a preset's file can be had: its folder there, and the address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub place: String,
    pub url: String,
}

const PARC: &str = "https://xeroxparcarchive.computerhistory.org";
/// The museum's earlier Alto archive, and the one preset file only it has.
const ALTO: (&str, &str) = ("https://xeroxalto.computerhistory.org", "[IO]<Murray>SmalltalkDorado.eb");

/// Every preset in the catalogue.
pub fn all() -> Vec<Preset> {
    parse(CATALOGUE)
}

/// The presets of a catalogue, whichever way its lines end.
fn parse(catalogue: &'static str) -> Vec<Preset> {
    let lines: Vec<&str> = catalogue.lines().collect();
    lines
        .split(|l| l.trim().is_empty())
        .filter_map(|block| {
            let (heading, rows) = block.split_first()?;
            let (id, label) = heading.trim().split_once(' ')?;
            let from = rows.iter().find_map(|l| l.strip_prefix("from "));
            Some(Preset { id, label: label.trim(), files: rows.iter().filter_map(|l| BootFile::parse(l)).collect(), from })
        })
        .collect()
}

pub fn find(id: &str) -> Option<Preset> {
    all().into_iter().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

impl Preset {
    /// The profile's type of hardware for this preset's machine.
    pub fn hardware(&self) -> &'static str {
        match self.machine() {
            "Alto" => "Alto",
            "1100" => "Dolphin",
            "1132" => "Dorado",
            "8010" => "DLion",
            "6085" => "Dove",
            "6085-II" => "Duke",
            _ => "Bounty",
        }
    }

    /// The machine, as its users call it.
    pub fn machine(&self) -> &'static str {
        const MACHINES: [(&str, &str); 9] = [
            ("alto-", "Alto"),
            ("1100-", "1100"),
            ("1132-", "1132"),
            ("8010-", "8010"),
            ("6085-II-", "6085-II"),
            ("6085-", "6085"),
            ("viewboard1-", "ViewBoard I"),
            ("viewboard2-", "ViewBoard II"),
            ("viewboard3-", "ViewBoard III"),
        ];
        MACHINES.iter().find(|(prefix, _)| self.id.starts_with(prefix)).map_or(self.id, |(_, name)| name)
    }

    /// The paths that Mirror from PARC Archive takes for the preset's files
    /// that the archive has, and for what they fetch once they run.
    pub fn parc_paths(&self) -> Vec<String> {
        // NewOs.boot and NewUserDisk.cm fetch Alto programs over Pup FTP,
        // and Othello installs the disk's boot files after AlphaMesa boots.
        let more = match self.id {
            "1132-lisp" | "1100-alto" => ["EXECUTIVE.RUN", "FTP.RUN", "SYSFONT.AL", "INSTALLSWAT.RUN", "SYS.ERRORS", "CreateFile.run"].map(|f| format!("[_CD8_]<alto>{f}")).to_vec(),
            "1100-klamath" => ["D0.germ", "InitialPilotD0.eb", "CoPilotD0.boot", "TajoD0.boot"].map(|f| format!("[_CD8_]<portola>Klamath>{f}")).to_vec(),
            _ => Vec::new(),
        };
        let mut paths: Vec<String> = Vec::new();
        for path in self.files.iter().map(|f| f.file.clone()).filter(|f| f.starts_with('[')).chain(more) {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }

    /// Whether some of its files name no volume, so one must be chosen.
    pub fn needs_volume(&self) -> bool {
        self.files.iter().any(|f| f.file.starts_with('<'))
    }

    /// The preset's files as entries of a Boot Service profile, where the
    /// catalogue has them.
    pub fn entries(&self) -> Vec<Entry> {
        self.files
            .iter()
            .map(|f| {
                let lower = f.file.to_ascii_lowercase();
                let file_type = if [".db", ".eb", ".mb"].iter().any(|e| lower.ends_with(e)) {
                    FileType::Microcode
                } else if [".germ", ".eg"].iter().any(|e| lower.ends_with(e)) {
                    FileType::Germ
                } else {
                    FileType::Boot
                };
                // A Pup file of a Pilot machine's preset is still a Pup entry.
                let hardware = if f.xns == matches!(self.hardware(), "Alto" | "Dolphin" | "Dorado") { if f.xns { "DLion" } else { "Dolphin" } } else { self.hardware() };
                Entry { hardware: hardware.into(), file_type, xns: f.xns, number: f.number, name: f.file.clone() }
            })
            .collect()
    }

    /// Where the file `n` of the preset can be had.
    pub fn source(&self, n: usize) -> Option<Source> {
        let file = &self.files.get(n)?.file;
        let Some((server, path)) = file.strip_prefix('[').and_then(|f| f.split_once("]<")) else {
            return self.from.map(|url| Source { place: "Standard Etherboot Files".into(), url: url.into() });
        };
        let (dirs, _) = path.rsplit_once('>')?;
        let (archive, host) = if file == ALTO.1 { ("Alto archive", ALTO.0) } else { ("PARC archive", PARC) };
        let url = format!("{host}/{server}/{}/.index.html", dirs.replace('>', "/")).to_ascii_lowercase();
        Some(Source { place: format!("{archive}, [{server}]<{dirs}>"), url })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_service::{parse_profile, Place};
    use crate::store::FileStore;

    #[test]
    fn a_catalogue_with_windows_line_endings_has_the_same_presets() {
        let windows: &'static str = CATALOGUE.replace("\r\n", "\n").replace('\n', "\r\n").leak();
        assert_eq!(format!("{:?}", parse(windows)), format!("{:?}", all()));
    }

    #[test]
    fn every_preset_makes_profile_entries_the_boot_service_accepts() {
        let presets = all();
        assert!(presets.len() > 20, "{}", presets.len());
        let (volume, folder) = (Place::parse("Cyan:Home:Xerox").unwrap(), Place::parse("[Cyan]<Boot Files>New>").unwrap());
        let nothing = FileStore::new(Vec::new());
        for p in &presets {
            assert!(!p.files.is_empty(), "{} has no files", p.id);
            let on = |place| {
                let mut entries = p.entries();
                entries.iter_mut().for_each(|e| e.place(place, &nothing));
                entries
            };
            assert!(on(&folder).iter().zip(p.entries()).all(|(e, own)| e.name == format!("[Cyan]<Boot Files>New>{}", own.name.rsplit('>').next().unwrap())), "{}: every file is in the folder chosen", p.id);
            let entries = on(&volume);
            let text: Vec<String> = entries.iter().map(Entry::line).collect();
            assert_eq!(parse_profile(&text.join("\n")), (entries.clone(), Vec::new()), "{}", p.id);
            assert_eq!(entries.len(), p.files.len(), "{}", p.id);
            assert!(entries.iter().all(|e| e.name.starts_with("[Cyan]<")), "{}: every file is on the volume chosen", p.id);
        }
    }

    #[test]
    fn a_dorado_cedar_preset_numbers_its_files_in_octal_on_their_volumes() {
        let p = find("1132-cedar61").unwrap();
        assert_eq!(p.hardware(), "Dorado");
        let e = p.entries();
        assert!(e.iter().any(|l| l.line() == "Key: Dorado Boot 10 [IO]<Murray>NetExec.boot"), "{e:?}");
        let n = find("8010-netexec").unwrap().entries();
        assert!(n.iter().any(|l| l.line() == "Key: DLion Microcode 25200000000 <Boot>EtherInitial.db"), "{n:?}");
        assert_eq!(find("6085-II-diag").unwrap().hardware(), "Duke");
    }

    #[test]
    fn a_preset_says_where_its_files_can_be_had() {
        let p = find("1100-pilot").unwrap();
        let klamath = p.source(4).unwrap();
        assert_eq!((klamath.place.as_str(), klamath.url.as_str()), ("PARC archive, [_CD8_]<portola>Klamath>", "https://xeroxparcarchive.computerhistory.org/_cd8_/portola/klamath/.index.html"));
        for netboot in ["8010-netexec", "viewboard2-installer"] {
            assert!(find(netboot).unwrap().source(0).unwrap().url.contains("Standard_Etherboot_Files"), "{netboot}");
        }
        let smalltalk = find("1132-smalltalk").unwrap();
        assert_eq!((smalltalk.source(0).unwrap().url.as_str(), smalltalk.source(1).unwrap().place.as_str()), ("https://xeroxalto.computerhistory.org/io/murray/.index.html", "PARC archive, [IO]<Murray>"));
        assert_eq!(find("6085-pilot").unwrap().source(0), None);
    }
}
