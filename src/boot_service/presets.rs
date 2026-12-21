//! Boot presets: the boot files each kind of machine needs, numbered as
//! Portola's BootDirectory and the BootFileNumbers interfaces number them
//! (`presets/boot-presets.txt`, which `scripts/parc-mirror.py` also
//! reads to fetch the files).  Add Boot Preset writes a preset's files
//! into the Boot Service profile as `Key:` entries.
//!
//! The catalogue is blocks separated by a blank line: `id label`, then a
//! row per file, `pup <octal> FILE` or `xns <hex> FILE`.  FILE is a
//! file of the File Service, `[Volume]<Drawer>Dir>Name`, or `<Boot>Name`,
//! one to be supplied, in the drawer Boot of a volume chosen when the
//! preset is added.

use crate::BootFile;

const CATALOGUE: &str = include_str!("../../presets/boot-presets.txt");

#[derive(Clone, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub files: Vec<BootFile>,
}

/// Every preset in the catalogue.
pub fn all() -> Vec<Preset> {
    CATALOGUE
        .split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines().filter(|l| !l.trim().is_empty());
            let (id, label) = lines.next()?.trim().split_once(' ')?;
            Some(Preset { id, label: label.trim(), files: lines.filter_map(BootFile::parse).collect() })
        })
        .collect()
}

pub fn find(id: &str) -> Option<Preset> {
    all().into_iter().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

impl Preset {
    /// The profile's type of hardware for this preset's machine.
    pub fn hardware(&self) -> &'static str {
        let id = self.id.to_ascii_lowercase();
        if id.starts_with("alto") {
            "Alto"
        } else if id.starts_with("1100") {
            "Dolphin"
        } else if id.starts_with("1132") {
            "Dorado"
        } else if id.starts_with("8010") {
            "DLion"
        } else if id.starts_with("viewboard") {
            "Bounty"
        } else {
            "Dove"
        }
    }

    /// Whether some of its files are to be supplied, in a drawer Boot.
    pub fn needs_volume(&self) -> bool {
        self.files.iter().any(|f| f.file.starts_with('<'))
    }

    /// The preset's files as `Key:` entries of a Boot Service profile;
    /// `volume` holds the drawer Boot of those to be supplied.
    pub fn profile_entries(&self, volume: &str) -> Vec<String> {
        self.files
            .iter()
            .map(|f| {
                let lower = f.file.to_ascii_lowercase();
                let kind = if [".db", ".eb", ".mb"].iter().any(|e| lower.ends_with(e)) {
                    "Microcode"
                } else if [".germ", ".eg"].iter().any(|e| lower.ends_with(e)) {
                    "Germ"
                } else {
                    "Boot"
                };
                // A Pup file of a Pilot machine's preset is still a Pup entry.
                let hardware = if f.xns == matches!(self.hardware(), "Alto" | "Dolphin" | "Dorado") { if f.xns { "DLion" } else { "Dolphin" } } else { self.hardware() };
                let name = if f.file.starts_with('<') { format!("[{volume}]{}", f.file) } else { f.file.clone() };
                format!("Key: {hardware} {kind} {:o} {name}", f.number)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_service::parse_profile;

    #[test]
    fn every_preset_makes_profile_entries_the_boot_service_accepts() {
        let presets = all();
        assert!(presets.len() > 20, "{}", presets.len());
        for p in &presets {
            assert!(!p.files.is_empty(), "{} has no files", p.id);
            let text = p.profile_entries("Cyan").join("\n");
            let (entries, problems) = parse_profile(&text);
            assert!(problems.is_empty(), "{}: {problems:?}", p.id);
            assert_eq!(entries.len(), p.files.len(), "{}", p.id);
            assert!(entries.iter().all(|e| e.name.starts_with('[')), "{}: every file is a File Service path", p.id);
        }
    }

    #[test]
    fn a_dorado_cedar_preset_numbers_its_files_in_octal_on_their_volumes() {
        let p = find("1132-cedar61").unwrap();
        assert_eq!(p.hardware(), "Dorado");
        let e = p.profile_entries("Cyan");
        assert!(e.iter().any(|l| l == "Key: Dorado Boot 10 [IO]<Murray>NetExec.boot"), "{e:?}");
        let n = find("8010-netexec").unwrap().profile_entries("Cyan");
        assert!(n.iter().any(|l| l == "Key: DLion Microcode 25200000000 [Cyan]<Boot>EtherInitial.db"), "{n:?}");
    }
}
