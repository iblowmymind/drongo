//! A printer's folders (GVX's Printer File Directory): its fonts, test
//! patterns, break page designs, and the forms, logos, images and other
//! masters a document takes in by name (`LIB>ILF`), from here or from the
//! printer's Remote Alternate directory on a File Service.

use super::{Result, Spooler, MAX_DATA_FILE};
use crate::print::interpress::{self, font::font_files};
use crate::print::pages;
use rusqlite::{params, OptionalExtension};
use std::path::PathBuf;

/// The most files a folder holds.
const MAX_FILES: usize = 2000;

/// One of a printer's folders, under the names SDS 14's Print Service gives
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    BreakPages,
    Fonts,
    Forms,
    Images,
    Utilities,
    Logos,
    SequentialMedia,
    SpecialFeatures,
    TestPatterns,
    PrintMasters,
}

impl Folder {
    pub const ALL: [Folder; 10] = [
        Folder::BreakPages,
        Folder::Fonts,
        Folder::Forms,
        Folder::Images,
        Folder::Utilities,
        Folder::Logos,
        Folder::SequentialMedia,
        Folder::SpecialFeatures,
        Folder::TestPatterns,
        Folder::PrintMasters,
    ];
    /// Where a name without a folder is looked for, in the order SDS 14's
    /// decomposer goes.
    const SEARCH: [Folder; 7] = [Folder::PrintMasters, Folder::Utilities, Folder::SpecialFeatures, Folder::SequentialMedia, Folder::Forms, Folder::Logos, Folder::Images];

    /// As the Print Service lists it.
    pub fn text(self) -> &'static str {
        match self {
            Folder::BreakPages => "Break Pages",
            Folder::Fonts => "FNT (Fonts)",
            Folder::Forms => "FRM (Forms)",
            Folder::Images => "IMG (Raster Images)",
            Folder::Utilities => "LIB (Printing Utilities)",
            Folder::Logos => "LGO (Logos)",
            Folder::SequentialMedia => "SEQ (Sequential Media)",
            Folder::SpecialFeatures => "SPL (Special Features)",
            Folder::TestPatterns => "Test Patterns",
            Folder::PrintMasters => "XCS (Print Masters)",
        }
    }

    /// As a master and the management API name it; its folder on the host
    /// is the same in lower case.
    pub fn code(self) -> &'static str {
        match self {
            Folder::BreakPages => "BP",
            Folder::Fonts => "FNT",
            Folder::Forms => "FRM",
            Folder::Images => "IMG",
            Folder::Utilities => "LIB",
            Folder::Logos => "LGO",
            Folder::SequentialMedia => "SEQ",
            Folder::SpecialFeatures => "SPL",
            Folder::TestPatterns => "TP",
            Folder::PrintMasters => "XCS",
        }
    }

    pub fn parse(s: &str) -> Option<Folder> {
        Folder::ALL.into_iter().find(|f| f.code().eq_ignore_ascii_case(s))
    }

    /// The folder's name in a Remote Alternate directory.
    fn remote_name(self) -> &'static str {
        match self {
            Folder::BreakPages => "BreakPages",
            Folder::TestPatterns => "TestPatterns",
            f => f.code(),
        }
    }

    /// Files every printer has in it from the start.
    fn built_in(self) -> Vec<(&'static str, Vec<u8>)> {
        match self {
            Folder::TestPatterns => pages::TEST_PATTERNS.into_iter().filter_map(|n| Some((n, pages::test_pattern(n)?))).collect(),
            Folder::Utilities => vec![("ILF", pages::image_utility())],
            _ => Vec::new(),
        }
    }
}

/// A file in one of a printer's folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFile {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// When it was made, or put there if that is not known (Unix time).
    pub created: i64,
}

impl DataFile {
    fn at(name: String, path: PathBuf) -> Option<DataFile> {
        let m = std::fs::metadata(&path).ok()?;
        let created = DataFile::made(&path);
        m.is_file().then_some(DataFile { name, path, bytes: m.len(), created })
    }

    /// When a file of the host was made or last changed (Unix time).
    pub fn made(path: &std::path::Path) -> i64 {
        std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
    }

    /// Its size as Services counts it.
    pub fn disk_pages(&self) -> u64 {
        self.bytes.div_ceil(512)
    }
}

/// Where a printer looks for the files it lacks (Remote Alternate): a
/// File Service directory holding folders of the same names, and whom it
/// logs on as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteDirectory {
    /// "(Service:Domain:Organization)Drawer/Folder".
    pub path: String,
    /// "object:domain:organization"; empty for no one.
    pub user: String,
    /// The simple key of the user's password.
    pub key: Option<u16>,
}

/// Reads the file `name` in a folder of a Remote Alternate directory.
pub type Fetch = Box<dyn Fn(&RemoteDirectory, &str, &str) -> Option<Vec<u8>> + Send + Sync>;

/// The families in a printer's fonts ("Modern" for
/// "Xerox/XC1-3-3/Modern-Bold-Italic"), each once.  Those of XC1K hold
/// other faces' Japanese characters and substitute for none.
fn families<'a>(fonts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut v = vec!["Modern".to_string(), "Classic".to_string()];
    for name in fonts.filter(|n| !n.to_ascii_lowercase().contains("/xc1k/")) {
        let face = name.rsplit('/').next().unwrap_or(name);
        let mut family = face;
        while let Some(f) = ["-bold", "-italic", "-oblique"].iter().find_map(|x| family.to_ascii_lowercase().ends_with(x).then(|| &family[..family.len() - x.len()])) {
            family = f;
        }
        if !family.is_empty() && !v.iter().any(|x| x.eq_ignore_ascii_case(family)) {
            v.push(family.to_string());
        }
    }
    v[2..].sort_by_key(|f| f.to_ascii_lowercase());
    v
}

impl Spooler {
    pub fn folder_dir(&self, printer: &str, folder: Folder) -> PathBuf {
        self.dir(printer).join(folder.code().to_ascii_lowercase())
    }

    /// Make the folders a printer lacks, with the files built in to them.
    pub(super) fn make_folders(&self, printer: &str) -> Result<()> {
        for folder in Folder::ALL {
            let dir = self.folder_dir(printer, folder);
            if !dir.exists() {
                std::fs::create_dir_all(&dir)?;
                for (name, data) in folder.built_in() {
                    crate::fs::write_atomic(&dir.join(format!("{name}.ip")), &data)?;
                }
            }
        }
        Ok(())
    }

    /// The files in a folder, by name.
    pub fn data_files(&self, printer: &str, folder: Folder) -> Vec<DataFile> {
        if folder == Folder::Fonts {
            return self.fonts(printer).into_iter().filter_map(|(name, path)| DataFile::at(name.replace('/', "."), path)).collect();
        }
        let Ok(dir) = std::fs::read_dir(self.folder_dir(printer, folder)) else { return Vec::new() };
        let mut v: Vec<DataFile> = dir.flatten().take(MAX_FILES).filter_map(|e| DataFile::at(e.file_name().to_str()?.strip_suffix(".ip")?.to_string(), e.path())).collect();
        v.sort_by_key(|f| f.name.to_ascii_lowercase());
        v
    }

    /// Whether a font's characters are encrypted.  Each file is read once,
    /// and again only when it has changed.
    pub fn is_encrypted(&self, font: &DataFile) -> bool {
        let read = self.encrypted.lock().unwrap_or_else(|p| p.into_inner()).get(&font.path).copied();
        match read {
            Some((bytes, created, encrypted)) if (bytes, created) == (font.bytes, font.created) => encrypted,
            _ => {
                let Ok(file) = std::fs::read(&font.path) else { return false };
                let encrypted = interpress::font::is_encrypted(&file);
                self.encrypted.lock().unwrap_or_else(|p| p.into_inner()).insert(font.path.clone(), (font.bytes, font.created, encrypted));
                encrypted
            }
        }
    }

    /// The contents of a file in a folder, its name in any case.
    pub fn data_file(&self, printer: &str, folder: Folder, name: &str) -> Option<Vec<u8>> {
        let f = self.data_files(printer, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(name))?;
        if f.bytes > MAX_DATA_FILE as u64 {
            return None;
        }
        std::fs::read(f.path).ok()
    }

    /// Put a file in a folder (Add Data Files): a font as Install Font
    /// does, anything else under `file_name` less its extension, or under
    /// the name inside an NSInterop (PC File Access) file.  Returns the name
    /// it has there; Err says why it was refused.
    pub fn add_data_file(&self, printer: &str, folder: Folder, file_name: &str, data: &[u8]) -> std::result::Result<String, String> {
        if folder == Folder::Fonts {
            return self.install_font(printer, file_name, data);
        }
        if data.len() > MAX_DATA_FILE {
            return Err("The file is too large.".into());
        }
        let (name, data) = match crate::pcfa::parse(data) {
            Ok(item) if !item.is_dir => (String::from_utf8_lossy(&item.name).into_owned(), item.data),
            Ok(_) => return Err("A folder is not a data file; add the files in it one by one.".into()),
            Err(_) => {
                let stem = [".interpress", ".ip"].iter().find_map(|x| file_name.to_ascii_lowercase().ends_with(x).then(|| &file_name[..file_name.len() - x.len()])).unwrap_or(file_name);
                (stem.trim().to_string(), data.to_vec())
            }
        };
        if interpress::header(&data).is_none() {
            return Err(format!("\"{name}\" is not an Interpress master."));
        }
        if name.is_empty() || name.contains(['/', '\\', '>', '\0']) || name.starts_with('.') || name.len() > 100 {
            return Err(format!("\"{name}\" is not a file name."));
        }
        let dir = self.folder_dir(printer, folder);
        // The same name in another case is the same file.
        let old = self.data_files(printer, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(&name));
        std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&old.map_or_else(|| dir.join(format!("{name}.ip")), |f| f.path), &data)).map_err(|e| e.to_string())?;
        Ok(name)
    }

    /// Keep when a file just added was made, by which Install Fonts And Test
    /// Patterns tells an older file from a newer one.
    pub fn date_data_file(&self, printer: &str, folder: Folder, name: &str, created: i64) {
        let Some(f) = self.data_files(printer, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(name)) else { return };
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(u64::try_from(created).unwrap_or(0));
        let _ = std::fs::File::options().write(true).open(f.path).and_then(|f| f.set_modified(at));
    }

    /// Delete a file from a folder; false if it is not there.
    pub fn delete_data_file(&self, printer: &str, folder: Folder, name: &str) -> Result<bool> {
        match self.data_files(printer, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(name)) {
            None => Ok(false),
            Some(f) => {
                self.encrypted.lock().unwrap_or_else(|p| p.into_inner()).remove(&f.path);
                std::fs::remove_file(f.path)?;
                Ok(true)
            }
        }
    }

    /// The file a master names (`LIB>ILF`; the folder may be left out):
    /// the printer's own, or its Remote Alternate directory's.
    pub(super) fn inserted(&self, printer: &str, remote: Option<&RemoteDirectory>, name: &str) -> Option<Vec<u8>> {
        let (folders, name) = match name.split_once('>') {
            Some((folder, name)) => (vec![Folder::parse(folder.trim())?], name.trim()),
            None => (Folder::SEARCH.to_vec(), name.trim()),
        };
        folders.iter().find_map(|&f| self.data_file(printer, f, name)).or_else(|| folders.iter().find_map(|&f| self.fetched(remote?, f, name)))
    }

    /// A file of a Remote Alternate directory.
    pub(super) fn fetched(&self, remote: &RemoteDirectory, folder: Folder, name: &str) -> Option<Vec<u8>> {
        let g = self.fetch.lock().unwrap_or_else(|p| p.into_inner());
        let data = g.as_ref()?(remote, folder.remote_name(), name)?;
        (data.len() <= MAX_DATA_FILE).then_some(data)
    }

    /// The printer's Remote Alternate directory; None when its files are
    /// Local Only.
    pub fn remote_directory(&self, printer: &str) -> Result<Option<RemoteDirectory>> {
        let row = self.db.lock().query_row("SELECT path, user, key FROM directories WHERE printer = ?1", [printer], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, Vec<u8>>(2)?))).optional()?;
        Ok(row.map(|(path, user, key)| RemoteDirectory { path, user, key: self.sealer.open(&key).and_then(|k| Some(u16::from_be_bytes(k.try_into().ok()?))) }))
    }

    pub fn set_remote_directory(&self, printer: &str, to: Option<&RemoteDirectory>) -> Result<()> {
        let c = self.db.lock();
        match to {
            None => c.execute("DELETE FROM directories WHERE printer = ?1", [printer])?,
            Some(d) => {
                let key = d.key.map_or(Vec::new(), |k| self.sealer.seal(&k.to_be_bytes()));
                c.execute("INSERT OR REPLACE INTO directories (printer, path, user, key) VALUES (?1, ?2, ?3, ?4)", params![printer, d.path, d.user, key])?
            }
        };
        Ok(())
    }

    /// The families a printer can substitute: its fonts' and the two built
    /// in.
    pub fn families(&self, printer: &str) -> Vec<String> {
        families(self.fonts(printer).iter().map(|(n, _)| n.as_str()))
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
        if data.len() > interpress::font::MAX_FONT_BYTES {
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
        let dir = self.folder_dir(printer, Folder::Fonts);
        std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(file), &data)).map_err(|e| e.to_string())?;
        Ok(name)
    }

    /// The fonts installed on a printer: their names (`Xerox/XC1-1-1/Modern`)
    /// and files.
    pub fn fonts(&self, printer: &str) -> Vec<(String, PathBuf)> {
        font_files(&self.folder_dir(printer, Folder::Fonts))
    }
}

/// The fonts a printer takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontKind {
    /// An Interpress font master (`Interpress/Xerox/…`).
    Interpress,
    /// A printer font of character bitmaps (the 0x0C00 header GlobalView's
    /// InterpressPrinterFonts printer fonts carry), drawn as
    /// `interpress::printer_font` reads it.
    Printer,
    /// Where the kanji are in the Japanese fonts (`interpress::kanji`).
    Kanji,
}

impl FontKind {
    pub fn of(data: &[u8]) -> Option<FontKind> {
        if data.starts_with(b"Interpress/") {
            Some(FontKind::Interpress)
        } else if interpress::printer_font::is_printer_font(data) {
            Some(FontKind::Printer)
        } else if interpress::kanji::is_table(data) {
            Some(FontKind::Kanji)
        } else {
            None
        }
    }

    fn extension(self) -> &'static str {
        match self {
            FontKind::Interpress => "ip",
            FontKind::Printer | FontKind::Kanji => "font",
        }
    }
}
