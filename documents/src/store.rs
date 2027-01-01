//! The fonts, dictionaries, icons and points kept in a folder, a file for each
//! as the software had it. Whoever draws documents takes them all from here.
use super::extract::{extract, Kind};
use super::icon::Icons;
use super::accent::Accents;
use super::{Dictionary, Language, Points, Resources, ScreenFonts};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The weight and slant of a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontStyle {
    Light,
    LightItalic,
    Regular,
    Italic,
    Bold,
    BoldItalic,
}

impl std::fmt::Display for FontStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FontStyle::Light => "Light",
            FontStyle::LightItalic => "Light Italic",
            FontStyle::Regular => "Regular",
            FontStyle::Italic => "Italic",
            FontStyle::Bold => "Bold",
            FontStyle::BoldItalic => "Bold Italic",
        })
    }
}

/// The characters a file of fonts is for. The software has the scripts it
/// adds to a family in files of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Latin,
    Arabic,
    Hebrew,
    Chinese,
    /// The Japanese syllables without the kanji.
    Kana,
    Kanji,
}

impl std::fmt::Display for Script {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Script::Latin => "Latin",
            Script::Arabic => "Arabic",
            Script::Hebrew => "Hebrew",
            Script::Chinese => "Chinese",
            Script::Kana => "Kana",
            Script::Kanji => "Kanji",
        })
    }
}

/// What a file of screen fonts has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    pub families: Vec<String>,
    /// In points.
    pub sizes: Vec<u8>,
    pub styles: Vec<FontStyle>,
    pub script: Script,
    pub pictures: Pictures,
}

/// Whether fonts bring pictures of their characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pictures {
    Own,
    /// Only the widths on paper: the workstation shows the pictures of
    /// another font.
    Borrowed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Fonts(Fonts),
    /// A hyphenation dictionary, and its language.
    Dictionary(Language),
    /// Icons, and how many.
    Icons(usize),
    /// The small points of illustrations.
    Points,
    /// Where accents go on letters.
    Accents,
}

/// A file in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// What `Store::remove` takes.
    pub name: String,
    pub content: Content,
}

/// What came of a file given to the store.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Added {
    pub fonts: usize,
    pub dictionaries: usize,
    /// Files of icons.
    pub icons: usize,
    /// Tables of the small points of illustrations.
    pub points: usize,
    /// Files with tables of where accents go on letters.
    pub accents: usize,
    /// Files whose fonts, language or icons the store had already.
    pub known: usize,
}

#[derive(Debug)]
pub enum StoreError {
    /// The file has no screen font, no dictionary and no icons.
    NothingFound,
    /// The store has no file of that name.
    NoSuchFile,
    Io(io::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NothingFound => write!(f, "The file has no screen fonts, dictionaries or icons."),
            StoreError::NoSuchFile => write!(f, "The font is not installed."),
            StoreError::Io(e) => write!(f, "The fonts cannot be saved: {e}."),
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> StoreError {
        StoreError::Io(e)
    }
}

pub struct Store {
    folder: PathBuf,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    files: BTreeMap<String, Content>,
    resources: Arc<Resources>,
}

/// What a file is, from its bytes.
fn read(bytes: &[u8]) -> Option<(Kind, Content)> {
    let mut fonts = ScreenFonts::default();
    if fonts.add(bytes).is_ok_and(|count| count > 0) {
        return Some((Kind::Font, Content::Fonts(fonts.describe())));
    }
    let mut icons = Icons::default();
    if icons.add(bytes).is_ok_and(|count| count > 0) {
        return Some((Kind::Icons, Content::Icons(icons.len())));
    }
    if Points::table(bytes).is_some() {
        return Some((Kind::Points, Content::Points));
    }
    if Accents::file(bytes).is_some() {
        return Some((Kind::Accents, Content::Accents));
    }
    Dictionary::open(bytes).map(|dictionary| (Kind::Dictionary, Content::Dictionary(dictionary.language())))
}

/// The name of a file in the store, without a number.
fn name(content: &Content) -> String {
    match content {
        Content::Dictionary(language) => format!("{} Dictionary", language.name()),
        Content::Icons(_) => "Icons".to_string(),
        Content::Points => "Illustration Points".to_string(),
        Content::Accents => "Accents".to_string(),
        Content::Fonts(Fonts { families, sizes, styles, script, pictures }) => {
            let mut name = match &families[..] {
                [] => "Font".to_string(),
                [one] => one.clone(),
                [first, others @ ..] => format!("{first} and {} more", others.len()),
            };
            match script {
                Script::Latin => {}
                Script::Arabic | Script::Hebrew | Script::Chinese | Script::Kana | Script::Kanji => name += &format!(" {script}"),
            }
            match &styles[..] {
                [FontStyle::Regular] => {}
                [style] => name += &format!(" {style}"),
                _ => {}
            }
            match (pictures, &sizes[..]) {
                (Pictures::Borrowed, _) => name += " Widths",
                (Pictures::Own, [size]) => name += &format!(" {size}"),
                (Pictures::Own, _) => {}
            }
            name
        }
    }
}

impl Store {
    /// The store in a folder, which is made when there is something for it.
    pub fn open(folder: &Path) -> io::Result<Store> {
        let store = Store { folder: folder.to_path_buf(), held: Mutex::default() };
        store.load(&mut store.held())?;
        Ok(store)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the folder again. A file that is none of these stays there and
    /// is left out.
    fn load(&self, held: &mut Held) -> io::Result<()> {
        let mut names = Vec::new();
        match std::fs::read_dir(&self.folder) {
            Ok(entries) => {
                for entry in entries {
                    names.extend(entry?.file_name().into_string());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        names.sort();
        let (mut files, mut resources) = (BTreeMap::new(), Resources::default());
        for name in names.into_iter().filter(|n| !n.starts_with('.')) {
            let path = self.folder.join(&name);
            if !path.is_file() {
                continue;
            }
            let bytes = std::fs::read(path)?;
            if let Some((kind, content)) = read(&bytes) {
                resources.take(kind, &bytes);
                files.insert(name, content);
            }
        }
        *held = Held { files, resources: Arc::new(resources) };
        Ok(())
    }

    /// Adds every font, dictionary and icon file in a file: one of them, or
    /// anything they shipped in.
    pub fn install(&self, bytes: &[u8]) -> Result<Added, StoreError> {
        let found = extract(bytes);
        if found.is_empty() {
            return Err(StoreError::NothingFound);
        }
        let mut held = self.held();
        std::fs::create_dir_all(&self.folder)?;
        let written = self.write(&mut held, found);
        // What was written before a failure is there.
        self.load(&mut held)?;
        written
    }

    fn write(&self, held: &mut Held, found: Vec<(Kind, Vec<u8>)>) -> Result<Added, StoreError> {
        let mut added = Added::default();
        // What this file brought so far.
        let mut new = Resources::default();
        for (kind, file) in found {
            let Some((_, content)) = read(&file) else { continue };
            if held.resources.has(kind, &file) || new.has(kind, &file) {
                added.known += 1;
                continue;
            }
            let first = name(&content);
            let free = (2..).map(|n| format!("{first} ({n})"));
            let Some(name) = std::iter::once(first.clone()).chain(free).find(|n| !held.files.contains_key(n)) else { continue };
            self.save(&name, &file)?;
            new.take(kind, &file);
            held.files.insert(name, content);
            match kind {
                Kind::Font => added.fonts += 1,
                Kind::Dictionary => added.dictionaries += 1,
                Kind::Icons => added.icons += 1,
                Kind::Points => added.points += 1,
                Kind::Accents => added.accents += 1,
            }
        }
        Ok(added)
    }

    /// Writes a file whole or not at all.
    fn save(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let part = self.folder.join(".part");
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(part, self.folder.join(name))
    }

    /// Everything installed, by name.
    pub fn list(&self) -> Vec<Installed> {
        self.held().files.iter().map(|(name, content)| Installed { name: name.clone(), content: content.clone() }).collect()
    }

    /// Removes an installed file by the name `list` gives.
    pub fn remove(&self, name: &str) -> Result<(), StoreError> {
        let mut held = self.held();
        if !held.files.contains_key(name) {
            return Err(StoreError::NoSuchFile);
        }
        std::fs::remove_file(self.folder.join(name))?;
        Ok(self.load(&mut held)?)
    }

    /// Everything installed, to draw documents with.
    pub fn resources(&self) -> Arc<Resources> {
        self.held().resources.clone()
    }
}
