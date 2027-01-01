//! Xerox floppy images opened in a pane, and files split over several
//! floppies.
//!
//! An image is read here, by Drongo's own reader (`drongo::floppy`), and is
//! never written.  A file copied from it goes on with every attribute the
//! floppy keeps.  One that is only partly there is kept as what there is of
//! it, in a volume (by the server) or in a folder of this computer as
//! `<name>.incomplete`, until the other floppies' parts have joined it.

use super::transfer::make_dir;
use super::*;
use drongo::floppy::parts::{Head, Mismatch, Parts};
use drongo::floppy::{BootRole, File, Floppy, Unreadable, PAGE};
use drongo::pcfa::{self, Item as Contents};
use drongo::xns::filing::tree::XEROX_EPOCH;
use std::collections::VecDeque;
use std::io::Read;
use std::sync::Arc;
use crate::host::{SystemTime, UNIX_EPOCH};

/// What an incomplete file's name ends in on this computer.
const SUFFIX: &str = ".incomplete";
/// The most of an incomplete file read for what it says of itself.
const MAX_HEAD: u64 = 1 << 20;

/// Whether a file of this name may be a floppy image.
pub fn is_image(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| ["img", "imd", "raw", "dmk"].iter().any(|k| e.eq_ignore_ascii_case(k)))
}

/// An image file: on this computer, or in a folder of a volume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Image {
    Host(PathBuf),
    Server { volume: String, path: Vec<String>, key: String },
}

impl Image {
    /// The folder it is in.
    pub fn folder(&self) -> Place {
        match self {
            Image::Host(file) => Place::Host(file.parent().map(Path::to_path_buf).unwrap_or_default()),
            Image::Server { volume, path, .. } => Place::Server { volume: volume.clone(), path: path.clone() },
        }
    }

    /// What names it there.
    pub fn key(&self) -> String {
        match self {
            Image::Host(file) => file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            Image::Server { key, .. } => key.clone(),
        }
    }

    pub fn name(&self) -> String {
        split_version(&self.key()).0.to_string()
    }
}

/// The floppy a pane has open, or is opening.
pub struct Disk {
    pub image: Image,
    /// The image, while it comes from the server.
    asked: Fetch<FileData>,
    pub floppy: Option<Floppy>,
}

impl Disk {
    pub fn new(image: Image) -> Disk {
        Disk { image, asked: Fetch::default(), floppy: None }
    }

    /// Read the image, or take it once the server has sent it; an error
    /// when it cannot be read or is no Xerox floppy.
    pub fn read(&mut self, conn: &mut crate::fleet::Connection) -> Result<(), String> {
        let bytes = match &self.image {
            Image::Host(file) => kit::read_file(file)?,
            Image::Server { volume, path, key } => {
                self.asked.poll(conn);
                let Some(answer) = self.asked.value.take() else {
                    if !self.asked.loading() {
                        self.asked.request(conn, "fs.file.get", json!({"volume": volume, "path": server_path(path, key), "format": FileFormat::Raw.api()}));
                    }
                    return Ok(());
                };
                crate::base64::decode(&answer?.data).ok_or_else(|| t!("shared-damaged-file"))?
            }
        };
        self.floppy = Some(open(&self.image.name(), &bytes)?);
        Ok(())
    }
}

/// The floppy in the image `name`.
pub fn open(name: &str, image: &[u8]) -> Result<Floppy, String> {
    drongo::floppy::open(image).map_err(|e| match e {
        Unreadable::NotXerox => t!("file-manager-floppy-not-xerox", name = name),
        Unreadable::Damaged => t!("file-manager-floppy-damaged", name = name),
    })
}

/// What a file without a name is called, by what the workstation uses it
/// for.
pub fn boot_name(role: BootRole) -> String {
    match role {
        BootRole::InitialMicrocode => t!("file-manager-floppy-initial-microcode"),
        BootRole::PilotMicrocode => t!("file-manager-floppy-pilot-microcode"),
        BootRole::DiagnosticMicrocode => t!("file-manager-floppy-diagnostic-microcode"),
        BootRole::Germ => t!("file-manager-floppy-germ"),
        BootRole::BootFile => t!("file-manager-floppy-boot-file"),
        BootRole::Other(n) => t!("file-manager-floppy-unnamed", number = n),
    }
}

/// A file of a floppy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnFloppy {
    /// One with a name, there or in a folder there, or the part of it that
    /// is there.
    Named(Parts),
    Boot { name: String, data: Vec<u8> },
}

/// An entry of a floppy or of a folder there.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    File(Arc<OnFloppy>),
    /// A folder that is only in its files' names, and what is in it.
    Folder(Arc<Vec<Item>>),
}

/// A file, and the folders its name puts it in, the outermost first.
type Placed = (VecDeque<String>, Item);

/// The entries of the folder `path` of a floppy; the floppy's files when
/// it is empty.
pub fn list(floppy: &Floppy, path: &[String]) -> Vec<Item> {
    let files = floppy.files.iter().map(|f| -> Placed { match f {
        File::Named(parts) => (parts.file.place().folders.into_iter().map(drongo::client::letters::file_name).collect(), named_item(parts.clone())),
        File::Boot { role, data } => (VecDeque::new(), boot_item(*role, data)),
    }});
    let mut items = in_folders(files.collect());
    for key in path {
        let folder = items.iter().find(|i| &i.key == key).and_then(|i| if let Source::Floppy(_, entry) = &i.source { Some(entry.clone()) } else { None });
        items = match folder {
            Some(Entry::Folder(inside)) => inside.to_vec(),
            Some(Entry::File(file)) => match file.as_ref() {
                OnFloppy::Named(parts) => numbered(parts.children().into_iter().map(named_item).collect()),
                OnFloppy::Boot { .. } => Vec::new(),
            },
            None => Vec::new(),
        };
    }
    items
}

/// Files as the folders they are in and what is beside them.
fn in_folders(files: Vec<Placed>) -> Vec<Item> {
    let mut items = Vec::new();
    let mut folders: Vec<(String, Vec<Placed>)> = Vec::new();
    for (mut path, file) in files {
        match path.pop_front() {
            None => items.push(file),
            Some(folder) => match folders.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(&folder)) {
                Some((_, inside)) => inside.push((path, file)),
                None => folders.push((folder, vec![(path, file)])),
            },
        }
    }
    items.extend(folders.into_iter().map(|(name, files)| {
        let inside = in_folders(files);
        let e = FileEntry { name, is_directory: true, number_of_children: Some(inside.len() as u64), ..FileEntry::default() };
        item(e, Entry::Folder(Arc::new(inside)), None)
    }));
    numbered(items)
}

/// `items`, those of one name and version with keys of their own.
fn numbered(mut items: Vec<Item>) -> Vec<Item> {
    let mut seen = std::collections::BTreeMap::new();
    for i in &mut items {
        let n = seen.entry(i.key.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            i.key = format!("{} ({n})", i.key);
        }
    }
    items
}

fn boot_item(role: BootRole, data: &[u8]) -> Item {
    let name = boot_name(role);
    let e = FileEntry { name: name.clone(), size: Some(data.len() as u64), ..FileEntry::default() };
    item(e, Entry::File(Arc::new(OnFloppy::Boot { name, data: data.to_vec() })), None)
}

fn named_item(parts: Parts) -> Item {
    let mut e = match parts.item() {
        Some(Ok(i)) => entry(&i),
        Some(Err(_)) | None => FileEntry { file_type: Some(parts.file.file_type.into()), created_on: since_1970(parts.file.created), size: Some(parts.held.len() as u64 * PAGE as u64), ..FileEntry::default() },
    };
    let place = parts.file.place();
    e.name = drongo::client::letters::file_name(place.name);
    e.version = place.version.map(u32::from);
    e.modified_on = since_1970(parts.written);
    let missing = Pages::missing_from(&parts);
    item(e, Entry::File(Arc::new(OnFloppy::Named(parts))), missing)
}

/// What the server would say of `i`.
fn entry(i: &Contents) -> FileEntry {
    // Organization, domain, name: written the other way around.
    let by = |u: &Option<[String; 3]>| u.as_ref().filter(|u| u.iter().any(|p| !p.is_empty())).map(|[organization, domain, name]| format!("{name}:{domain}:{organization}").trim_end_matches(':').to_string());
    FileEntry {
        name: drongo::client::letters::file_name(&i.name),
        is_directory: i.is_dir,
        size: Some(i.data.len() as u64),
        file_type: Some(i.file_type.into()),
        created_on: since_1970(i.created),
        created_by: by(&i.created_by),
        modified_on: since_1970(i.modified),
        modified_by: by(&i.modified_by),
        number_of_children: i.is_dir.then_some(i.children.len() as u64),
        ..FileEntry::default()
    }
}

fn item(e: FileEntry, entry: Entry, pages: Option<Pages>) -> Item {
    let mut item = server_item(&e, false);
    if let Some(p) = &pages {
        item.size = Size::Pages(p.count());
    }
    item.pages = pages;
    item.source = Source::Floppy(Box::new(e), entry);
    item
}

fn since_1970(t: u32) -> Option<i64> {
    (t != 0).then(|| i64::from(t) - XEROX_EPOCH)
}

/// `fs.file.put`'s parameters for a file of a floppy.  The parts of one go
/// as they are: the server puts them together.
pub fn put_params(volume: &str, folder: &[String], file: &OnFloppy) -> Value {
    let (format, data, name) = match file {
        OnFloppy::Named(parts) => ("parts", parts.encode(), None),
        OnFloppy::Boot { name, data } => (FileFormat::Raw.api(), data.clone(), Some(name)),
    };
    let mut p = json!({"volume": volume, "path": folder, "format": format, "data": crate::base64::encode(&data)});
    if let (Some(name), Some(o)) = (name, p.as_object_mut()) {
        o.insert("name".into(), json!(name));
    }
    p
}

/// The pages there are of a file that is not whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pages {
    /// The first and last page of each run.
    pub runs: Vec<(u32, u32)>,
    /// How many the file has, once the floppy with its end has said so:
    /// the others may only guess.
    pub total: Option<u32>,
}

impl Pages {
    /// Of `parts`; None when they are the whole file.
    fn missing_from(parts: &Parts) -> Option<Pages> {
        parts.whole().is_none().then(|| Pages::of(parts))
    }

    fn of(parts: &Parts) -> Pages {
        Pages { runs: parts.runs(), total: parts.size.last_part.then_some(parts.size.pages) }
    }

    /// How many there are.
    pub fn count(&self) -> u64 {
        self.runs.iter().map(|(first, last)| u64::from(last.saturating_sub(*first)) + 1).sum()
    }

    /// As GlobalView writes them beside a file: `[0..671]`.
    pub fn text(&self) -> String {
        let runs: Vec<String> = self.runs.iter().map(|(first, last)| format!("{first}..{last}")).collect();
        format!("[{}]", runs.join(", "))
    }

    /// For the Inspector: which pages of how many.
    pub fn of_text(&self) -> String {
        match self.total {
            Some(total) => t!("file-manager-floppy-pages-of", pages = self.text(), total = kit::count(f64::from(total))),
            None => self.text(),
        }
    }
}

/// What the incomplete file at `path` says of itself; None if it is
/// something else.
fn head(path: &Path) -> Option<Head> {
    if !path.to_string_lossy().ends_with(SUFFIX) {
        return None;
    }
    let mut start = Vec::new();
    host::fs::File::open(path).ok()?.take(MAX_HEAD).read_to_end(&mut start).ok()?;
    Some(Head::read(&start)?.0)
}

/// The pages the incomplete file at `path` has; None if it is something
/// else.
pub fn pages(path: &Path) -> Option<Pages> {
    head(path).map(|h| Pages { total: h.size.last_part.then_some(h.size.pages), runs: h.runs })
}

/// Whether `bytes` are an incomplete file.
pub fn is_incomplete(bytes: &[u8]) -> bool {
    Head::read(bytes).is_some()
}

/// Read an incomplete file, called `name`.
pub fn decode(name: &str, bytes: &[u8]) -> Result<Parts, String> {
    Parts::decode(bytes).ok_or_else(|| t!("file-manager-floppy-incomplete-damaged", name = name))
}

/// Put a file in the folder `into` of this computer, as PCFA or plain as
/// `format` says; what to say of it.
pub fn save(into: &Path, file: &OnFloppy, format: FileFormat) -> Result<String, String> {
    match file {
        OnFloppy::Named(parts) => join(into, parts.clone(), format),
        OnFloppy::Boot { name, data } => {
            let now = now();
            let item = Contents { name: name.clone().into_bytes(), created: now, modified: now, data: data.clone(), ..Contents::default() };
            write(into, &item, format).map(|p| saved(&p))
        }
    }
}

/// The folder `name` in the folder `into` of this computer, made if it is
/// not there.
pub fn folder_in(into: &Path, name: &str) -> Result<PathBuf, String> {
    let name = kit::safe_name(name);
    let there = into.join(&name);
    if host::fs::is_dir(&there) { Ok(there) } else { make_dir(into, &name) }
}

fn saved(made: &Path) -> String {
    t!("file-manager-saved-as", file = made.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Put `parts` of a file in the folder `into`, together with those of it
/// already there.  Once none is missing the file is written.
fn join(into: &Path, mut parts: Parts, format: FileFormat) -> Result<String, String> {
    let name = drongo::client::letters::file_name(parts.file.place().name);
    let unreadable = |e: std::io::Error| t!("file-manager-cannot-read", path = into.display().to_string(), error = e.to_string());
    let entries = host::fs::read_dir(into).map_err(unreadable)?.collect::<Result<Vec<_>, _>>().map_err(unreadable)?;
    let there = entries.iter().map(host::fs::DirEntry::path).find(|p| head(p).is_some_and(|h| h.file == parts.file));
    if let Some(path) = &there {
        let before = decode(&path.display().to_string(), &kit::read_file(path)?)?;
        parts.add(before).map_err(|e| match e {
            Mismatch::OtherFile => t!("file-manager-floppy-other-edition", name = name),
            Mismatch::TooLarge => t!("file-manager-floppy-too-large", name = name),
        })?;
    }
    let Some(whole) = parts.item() else {
        let path = match there {
            Some(path) => path,
            None => kit::create_new(into, &kit::safe_name(&format!("{name}{SUFFIX}")))?.0,
        };
        host::fs::replace(&path, &parts.encode()).map_err(|e| t!("shared-cannot-write", error = e.to_string()))?;
        return Ok(t!("file-manager-floppy-saved-incomplete", saved = saved(&path), pages = Pages::of(&parts).of_text()));
    };
    let mut item = whole.map_err(|_| t!("file-manager-floppy-do-not-fit", name = name))?;
    item.modified = parts.written;
    let made = write(into, &item, format)?;
    if let Some(path) = there {
        host::fs::remove_file(&path).map_err(|e| t!("file-manager-not-deleted", name = path.display().to_string(), error = e.to_string()))?;
    }
    Ok(saved(&made))
}

/// Write `item` in the folder `into`: as one PCFA file, or plain.  As from
/// a volume, a folder is always PCFA, but an application saved plain is a
/// folder of its files.
fn write(into: &Path, item: &Contents, format: FileFormat) -> Result<PathBuf, String> {
    let name = drongo::client::letters::file_name(&item.name);
    let application = file_types::is_application(u64::from(item.file_type));
    match (format, item.is_dir) {
        (FileFormat::Raw, true) if application => write_folder(into, item),
        (FileFormat::Raw, false) => kit::save_bytes(into, &name, &item.data, since_1970(item.created)),
        (FileFormat::Pcfa, _) | (FileFormat::Raw, true) => kit::save_bytes(into, &pcfa::file_name(&name), &pcfa::write(item, now()), since_1970(item.created)),
    }
}

/// Seconds since 1901.
fn now() -> u32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    u32::try_from(now.saturating_add_signed(XEROX_EPOCH)).unwrap_or(u32::MAX)
}

fn write_folder(into: &Path, folder: &Contents) -> Result<PathBuf, String> {
    let made = make_dir(into, &kit::safe_name(&drongo::client::letters::file_name(&folder.name)))?;
    for item in &folder.children {
        if item.is_dir {
            write_folder(&made, item)?;
        } else {
            kit::save_bytes(&made, &drongo::client::letters::file_name(&item.name), &item.data, since_1970(item.created))?;
        }
    }
    Ok(made)
}
