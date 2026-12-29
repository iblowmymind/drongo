//! The File Service's Browse tab, laid out as VSEmu's File Manager (after
//! Panic's Transmit), inside the page rather than in a window of its own:
//! a toolbar with the export format, the filter and the Inspector and
//! Activity switches; two panes, each showing a folder of this computer or
//! a volume of the server, with favourites, an address bar and a list or
//! icon view; the Inspector and Activity at the right; and a status line
//! with the current transfer.
//!
//! Copying between the panes moves files: from this computer to the
//! server as they are or, for PCFA (GlobalView PC File Access, NSInterop)
//! files, with their attributes and everything in a folder; from the
//! server as plain files or PCFA, as the toolbar says; and from one
//! volume or drawer to another on the server itself, with every
//! attribute. The server reads and writes PCFA. `transfer` does all of
//! it.
//!
//! A Xerox floppy image, on either side, opens like a folder that nothing
//! can be put in (`floppy`). A file of which only some pages are there
//! shows them beside its name; an incomplete one is greyed, and only this
//! page ever asks the server for those.

mod drop;
mod floppy;
mod inspector;
mod keys;
mod preview;
mod transfer;

pub use inspector::{parse_type, Attributes};

use super::super::icons::{self, Icon};
use super::super::kit::{self, Fetch, Here};
use super::super::{frame, grid, style, widgets};
use crate::fleet::Allowed;
use crate::file_types;
use crate::host::{self, home};
use crate::model::{split_version, FileData, FileEntry, FileFormat, Stored, Volume};
use crate::xerox_path;
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use transfer::{modified_on, plan, plan_move, remove_local, Transfers};

/// One of the two panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    const BOTH: [Side; 2] = [Side::Left, Side::Right];

    fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

/// What a pane shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A folder of this computer.
    Host(PathBuf),
    /// A volume of the server, and the folders below it: the drawer first.
    Server { volume: String, path: Vec<String> },
    /// A floppy image opened as a folder, and the folders below it.
    /// Nothing in it changes.
    Floppy { image: floppy::Image, path: Vec<String> },
}

impl Place {
    /// The server folder `folder`, its parts separated by slashes.
    #[cfg(test)]
    fn on_server(volume: &str, folder: &str) -> Place {
        Place::Server { volume: volume.to_string(), path: folder.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect() }
    }

    /// The folder's name in full, as labels give it.
    fn folder_text(&self) -> String {
        match self {
            Place::Host(dir) => dir.display().to_string(),
            Place::Server { volume, path } => xerox_path::folder(xerox_path::short(volume), path),
            Place::Floppy { image: floppy::Image::Host(file), path } => path.iter().fold(file.clone(), |p, f| p.join(f)).display().to_string(),
            Place::Floppy { image: image @ floppy::Image::Server { .. }, path } => image.folder().folder_text() + &image.name() + &path.iter().map(|f| format!(">{f}")).collect::<String>(),
        }
    }

    /// The place one folder up, where there is one.
    fn parent(&self) -> Option<Place> {
        match self {
            Place::Host(p) => p.parent().map(|p| Place::Host(p.to_path_buf())),
            Place::Server { volume, path } => {
                let (_, up) = path.split_last()?;
                Some(Place::Server { volume: volume.clone(), path: up.to_vec() })
            }
            Place::Floppy { image, path } => Some(match path.split_last() {
                Some((_, up)) => Place::Floppy { image: image.clone(), path: up.to_vec() },
                None => image.folder(),
            }),
        }
    }

    /// The place inside this one's folder `name`.
    fn inside(&self, name: &str) -> Place {
        match self {
            Place::Host(p) => Place::Host(p.join(name)),
            Place::Server { volume, path } => {
                let mut path = path.clone();
                path.push(name.to_string());
                Place::Server { volume: volume.clone(), path }
            }
            Place::Floppy { image, path } => {
                let mut path = path.clone();
                path.push(name.to_string());
                Place::Floppy { image: image.clone(), path }
            }
        }
    }

    /// Where opening `item`, one of this place's, leads: into a folder or
    /// a floppy image.  None for other files.
    fn opened(&self, item: &Item) -> Option<Place> {
        if item.folder {
            return Some(self.inside(&item.key));
        }
        if item.pages.is_some() || !floppy::is_image(&item.name) {
            return None;
        }
        let image = match (&item.source, self) {
            (Source::Host(file), _) => floppy::Image::Host(file.clone()),
            (Source::Server(_), Place::Server { volume, path }) => floppy::Image::Server { volume: volume.clone(), path: path.clone(), key: item.key.clone() },
            (Source::Server(_) | Source::Floppy(..), _) => return None,
        };
        Some(Place::Floppy { image, path: Vec::new() })
    }

    /// Why nothing can be put in this place or taken away from it, if so.
    fn fixed(&self) -> Option<String> {
        match self {
            Place::Server { path, .. } if path.is_empty() => Some(t!("file-manager-open-a-drawer")),
            Place::Floppy { .. } => Some(t!("file-manager-floppy-read-only")),
            Place::Host(_) | Place::Server { .. } => None,
        }
    }

    /// Whether files can be moved, not only copied, from here to `to`.
    fn moves_to(&self, to: &Place) -> bool {
        matches!((self, to), (Place::Host(_), Place::Host(_)) | (Place::Server { .. }, Place::Server { .. }))
    }

    /// The volume it is in, if any.
    fn volume(&self) -> Option<&str> {
        match self {
            Place::Server { volume, .. } | Place::Floppy { image: floppy::Image::Server { volume, .. }, .. } => Some(volume),
            Place::Host(_) | Place::Floppy { image: floppy::Image::Host(_), .. } => None,
        }
    }

    /// Where on the server files can be put: a volume and a folder in one
    /// of its drawers. None for this computer, for a volume's top, which
    /// holds only drawers, and for a floppy.
    fn drop_folder(&self) -> Option<(String, Vec<String>)> {
        match self {
            Place::Server { volume, path } if !path.is_empty() => Some((volume.clone(), path.clone())),
            Place::Server { .. } | Place::Host(_) | Place::Floppy { .. } => None,
        }
    }
}

/// An entry's server path, in the folder `path` of its volume.
fn server_path(path: &[String], key: &str) -> Vec<String> {
    let mut out = path.to_vec();
    out.push(key.to_string());
    out
}

/// What names `item`, in the folder `path` of `volume`, to the server.
fn server_params(volume: &str, path: &[String], item: &Item) -> Value {
    match &item.source {
        Source::Server(e) if e.incomplete.is_some() => json!({"volume": volume, "path": path, "incomplete": e.incomplete.as_ref().map(|i| i.number)}),
        Source::Server(_) | Source::Host(_) | Source::Floppy(..) => json!({"volume": volume, "path": server_path(path, &item.key)}),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    List,
    Icons,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Name,
    Size,
    Kind,
    Version,
    Date,
}

/// The list's columns, with their headings' message ids.
const COLUMNS: [(Column, &str); 5] = [(Column::Name, t_id!("file-manager-column-name")), (Column::Size, t_id!("file-manager-column-size")), (Column::Kind, t_id!("file-manager-column-type")), (Column::Version, t_id!("file-manager-column-version")), (Column::Date, t_id!("file-manager-column-modified"))];

/// How big an entry is: bytes for a file, pages for a drawer, entries for
/// a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Unknown,
    Bytes(u64),
    Pages(u64),
    Items(u64),
}

impl Size {
    fn text(self) -> String {
        match self {
            Size::Unknown => "—".into(),
            Size::Bytes(b) => kit::bytes(b as f64),
            Size::Pages(p) => t!("file-manager-size-pages", count = p, shown = kit::count(p as f64)),
            Size::Items(n) => t!("file-manager-size-items", count = n),
        }
    }
}

/// Where an entry is.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Host(PathBuf),
    Server(Box<FileEntry>),
    /// On a floppy, with its facts as the server would give them.
    Floppy(Box<FileEntry>, std::sync::Arc<floppy::OnFloppy>),
}

/// An entry of a pane, from either side.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What names it in its folder: the file name on this computer, the
    /// name with its version on the server ("Report!3").
    pub key: String,
    pub name: String,
    pub folder: bool,
    pub size: Size,
    pub kind: String,
    pub version: Option<u32>,
    pub modified: Option<i64>,
    /// The pages there are of a file that is not whole.
    pub pages: Option<floppy::Pages>,
    pub source: Source,
}

impl Item {
    /// The name, and beside it the pages there are of a file that is not
    /// whole.
    fn shown_name(&self) -> String {
        self.pages.as_ref().map_or_else(|| self.name.clone(), |p| format!("{} {}", self.name, p.text()))
    }

    /// Whether it is an incomplete file, put together from floppies: on
    /// this computer or in a volume.  A part on its own floppy is all that
    /// is to be there.
    fn incomplete(&self) -> bool {
        self.pages.is_some() && !matches!(self.source, Source::Floppy(..))
    }

    /// A GlobalView application: a server folder of the Application or
    /// System Application type. It acts as a file: it doesn't open on
    /// double-click, and copies as one application, except a raw copy to
    /// this computer, which makes it a folder of its files.
    pub fn application(&self) -> bool {
        matches!(&self.source, Source::Server(e) | Source::Floppy(e, _) if e.is_directory && e.file_type.is_some_and(file_types::is_application))
    }

    /// The type of a folder of a volume.
    fn folder_type(&self) -> Option<u64> {
        match &self.source {
            Source::Server(e) if e.is_directory => e.file_type,
            Source::Server(_) | Source::Host(_) | Source::Floppy(..) => None,
        }
    }

    /// A book of a volume.
    pub fn book(&self) -> bool {
        self.folder_type().is_some_and(|t| file_types::BOOKS.contains(&t))
    }

    /// A folder that is read as a whole.
    fn whole(&self) -> bool {
        self.book() || self.folder_type() == Some(file_types::STACK)
    }
}

/// An entry of a server folder; `top` when it is a volume's drawer.
pub fn server_item(e: &FileEntry, top: bool) -> Item {
    let pages = e.incomplete.as_ref().map(|i| floppy::Pages { runs: i.runs.clone(), total: i.last_part.then_some(i.pages) });
    let size = match (e.is_directory, e.pages, e.number_of_children, e.size) {
        _ if pages.is_some() => pages.as_ref().map_or(Size::Unknown, |p| Size::Pages(p.count())),
        (_, Some(p), _, _) if top => Size::Pages(p),
        (true, _, Some(n), _) => Size::Items(n),
        (false, _, _, Some(b)) => Size::Bytes(b),
        (true, _, None, _) | (false, _, _, None) => Size::Unknown,
    };
    let application = !top && e.is_directory && e.file_type.is_some_and(file_types::is_application);
    let kind = match (top, e.is_directory, e.file_type) {
        (true, _, _) => t!("file-manager-kind-drawer"),
        _ if pages.is_some() => t!("file-manager-floppy-incomplete"),
        _ if application && e.file_type == Some(file_types::SYSTEM_APPLICATION) => file_types::name(file_types::SYSTEM_APPLICATION),
        _ if application => t!("file-manager-kind-application"),
        (false, _, Some(t)) if t != 1 && file_types::is_container(t) => file_types::name(t),
        (false, true, _) => t!("file-manager-kind-folder"),
        (false, false, t) => t.map_or_else(|| t!("file-manager-kind-file"), file_types::name),
    };
    Item { key: e.path_name(), name: e.name.clone(), folder: (e.is_directory && !application) || top, size, kind, version: e.version, modified: e.modified_on, pages, source: Source::Server(Box::new(e.clone())) }
}

/// An entry of a folder of this computer.  A version at the end of a
/// file's name is shown as one, as the server's are.  One whose facts cannot be read
/// (a link to nothing) is a file of unknown size: it is seen, and copying
/// it says why it can't be.
fn host_item(path: &Path) -> Item {
    let meta = host::fs::metadata(path).ok();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = meta.as_ref().is_some_and(host::fs::Metadata::is_dir);
    let key = name;
    let (name, version) = match split_version(&key) {
        (base, Some(v)) if !folder => (base.to_string(), Some(u32::from(v))),
        (_, Some(_) | None) => (key.clone(), None),
    };
    let pages = if folder { None } else { floppy::pages(path) };
    let kind = if folder {
        t!("file-manager-kind-folder")
    } else if pages.is_some() {
        t!("file-manager-floppy-incomplete")
    } else {
        match (file_types::for_file_name(&name), Path::new(&name).extension().map(|e| e.to_string_lossy().to_uppercase())) {
            (Some(t), _) => file_types::name(t),
            (None, Some(e)) if !e.is_empty() => t!("file-manager-kind-suffix-file", suffix = e),
            (None, Some(_) | None) => t!("file-manager-kind-file"),
        }
    };
    let size = match (&pages, &meta) {
        (Some(p), _) => Size::Pages(p.count()),
        (None, Some(m)) if !folder => Size::Bytes(m.len()),
        (None, Some(_) | None) => Size::Unknown,
    };
    Item { key, name, folder, size, kind, version, modified: meta.as_ref().and_then(modified_on), pages, source: Source::Host(path.to_path_buf()) }
}

/// The entries of a folder of this computer, hidden ones left out.
fn list_host(dir: &Path) -> Result<Vec<Item>, String> {
    let entries = host::fs::read_dir(dir).and_then(Iterator::collect::<Result<Vec<_>, _>>).map_err(|e| t!("file-manager-cannot-read", path = dir.display().to_string(), error = e.to_string()))?;
    Ok(entries.iter().filter(|e| !is_clutter(&e.file_name().to_string_lossy())).map(|e| host_item(&e.path())).collect())
}

/// What the system leaves in a folder, which is not shown or copied:
/// hidden files (.DS_Store, ._ files and the like) and, in any case,
/// Thumbs.db, ehthumbs.db, ehthumbs_vista.db, desktop.ini, $RECYCLE.BIN,
/// System Volume Information, Icon\r, Network Trash Folder, Temporary
/// Items and lost+found, as Drongo's File Service leaves them out.
pub fn is_clutter(name: &str) -> bool {
    const NAMES: [&str; 10] = ["thumbs.db", "ehthumbs.db", "ehthumbs_vista.db", "desktop.ini", "$recycle.bin", "system volume information", "icon\r", "network trash folder", "temporary items", "lost+found"];
    name.starts_with('.') || NAMES.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// The folders directly inside `dir`, by name, hidden ones left out.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = host::fs::read_dir(dir)
        .map(|r| r.filter_map(Result::ok).filter(|e| !is_clutter(&e.file_name().to_string_lossy())).map(|e| e.path()).filter(|p| host::fs::is_dir(p)).collect())
        .unwrap_or_default();
    list.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    list
}

/// The folders of this computer a pane can jump to, with their labels.
fn favourites() -> Vec<(Icon, String, PathBuf)> {
    let home = home();
    let mut list = vec![(Icon::Home, t!("file-manager-favourite-home"), home.clone())];
    for (icon, folder, label) in [(Icon::Download, "Downloads", t!("file-manager-favourite-downloads")), (Icon::Desktop, "Desktop", t!("file-manager-favourite-desktop"))] {
        let d = home.join(folder);
        if host::fs::is_dir(&d) {
            list.push((icon, label, d));
        }
    }
    list
}

fn item_icon(item: &Item) -> Icon {
    if item.folder { Icon::Folder } else { Icon::File }
}

/// What a click on the item `key` does to a pane's selection, as in Finder
/// and Explorer. A plain click selects the item alone, and Command (Control
/// elsewhere) adds or removes it; either makes it the anchor. Shift selects
/// the items from the anchor to it, in the order `order` shows them, in
/// place of the selection, or added to it with Command too. With no anchor
/// shown, Shift selects as a click without it does.
pub fn click_select(selected: &mut BTreeSet<String>, anchor: &mut Option<String>, order: &[String], key: &str, command: bool, shift: bool) {
    let range = shift
        .then(|| {
            let from = order.iter().position(|k| Some(k) == anchor.as_ref())?;
            let to = order.iter().position(|k| k == key)?;
            order.get(from.min(to)..=from.max(to))
        })
        .flatten();
    match range {
        Some(range) => {
            if !command {
                selected.clear();
            }
            selected.extend(range.iter().cloned());
        }
        None => {
            if command {
                if !selected.remove(key) {
                    selected.insert(key.to_owned());
                }
            } else {
                *selected = [key.to_owned()].into();
            }
            *anchor = Some(key.to_owned());
        }
    }
}

/// What several items are: "files", "folders" or "items" of both. A
/// selector for the messages that name them, never shown.
fn selection_kind(items: &[Item]) -> &'static str {
    let folders = items.iter().filter(|i| i.folder).count();
    match (items.len(), folders) {
        (_, 0) => "files",
        (n, f) if f == n => "folders",
        _ => "items",
    }
}

/// The Inspector's name for several items: "3 files", "2 folders" or
/// "5 items" of both.
fn selection_name(items: &[Item]) -> String {
    t!("file-manager-selection", kind = selection_kind(items), count = items.len())
}

struct Pane {
    place: Place,
    /// The entries of a folder of this computer or of a floppy, read when
    /// the pane goes there.
    host: Result<Vec<Item>, String>,
    /// The floppy open, or being opened.
    disk: Option<floppy::Disk>,
    /// A server folder's entries.
    list: Fetch<Vec<FileEntry>>,
    /// The server place `list` was asked for.
    asked: Option<Place>,
    selected: BTreeSet<String>,
    /// The item a Shift-click selects from.
    anchor: Option<String>,
    /// The item last clicked or reached by a key, which the arrows leave
    /// from.
    lead: Option<String>,
    scroll: Scroll,
    /// How far the pane is scrolled, and how much of it shows.
    view_at: (f32, f32),
    /// The items side by side, and the rows that show, for the arrows.
    columns: usize,
    rows: usize,
    sort: (Column, bool),
    /// The list's column widths, set by dragging the header dividers; the
    /// name column fills the pane until it is dragged (NaN).
    widths: [f32; 5],
    view: View,
    /// The address bar's text while it is being typed in.
    path_edit: Option<String>,
    error: Option<String>,
}

/// Where a pane scrolls to when it is next drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scroll {
    Stay,
    Top,
    /// To where `lead` shows.
    Lead,
}

impl Pane {
    fn new(place: Place) -> Pane {
        let mut p = Pane { place, host: Ok(Vec::new()), disk: None, list: Fetch::default(), asked: None, selected: BTreeSet::new(), anchor: None, lead: None, scroll: Scroll::Top, view_at: (0., 0.), columns: 1, rows: 1, sort: (Column::Name, true), widths: [f32::NAN, 72., 92., 40., 76.], view: View::List, path_edit: None, error: None };
        p.relist();
        p
    }

    fn go(&mut self, place: Place) {
        self.place = place;
        self.list = Fetch::default();
        self.asked = None;
        self.selected.clear();
        self.anchor = None;
        self.lead = None;
        self.scroll = Scroll::Top;
        self.error = None;
        self.path_edit = None;
        // Another folder of the floppy open.
        if let (Place::Floppy { image, path }, Some(floppy::Disk { image: open, floppy: Some(f), .. })) = (&self.place, &self.disk) {
            if image == open {
                self.host = Ok(floppy::list(f, path));
                return;
            }
        }
        self.relist();
    }

    /// Read a host folder again, or ask the server for its folder again
    /// (keeping what is shown until the answer comes).
    fn relist(&mut self) {
        match &self.place {
            Place::Host(dir) => self.host = list_host(dir),
            Place::Server { .. } => self.list.expire(),
            Place::Floppy { .. } => self.disk = None,
        }
    }

    /// Open the floppy the pane is on.  A file that is no Xerox floppy is
    /// left again, with the reason.
    fn open_floppy(&mut self, conn: &mut crate::fleet::Connection) {
        let Place::Floppy { image, path } = &self.place else {
            self.disk = None;
            return;
        };
        let disk = match &mut self.disk {
            Some(d) if &d.image == image => d,
            other => other.insert(floppy::Disk::new(image.clone())),
        };
        if disk.floppy.is_some() {
            return;
        }
        match disk.read(conn) {
            Ok(()) => {
                if let Some(f) = &disk.floppy {
                    self.host = Ok(floppy::list(f, path));
                }
            }
            Err(why) => {
                while matches!(self.place, Place::Floppy { .. }) {
                    self.go_up();
                }
                self.error = Some(why);
            }
        }
    }

    /// Where to scroll to for `row` rows of the list, each `height` tall,
    /// if anywhere.
    fn scroll_offset(&mut self, items: &[Item], columns: usize, height: f32) -> Option<f32> {
        match self.scroll {
            Scroll::Stay => None,
            Scroll::Top => {
                self.scroll = Scroll::Stay;
                Some(0.)
            }
            Scroll::Lead => {
                // Not listed yet: the server has still to answer.
                let at = items.iter().position(|i| Some(&i.key) == self.lead.as_ref())?;
                self.scroll = Scroll::Stay;
                let top = (at / columns.max(1)) as f32 * height;
                Some(keys::reveal(self.view_at.0, self.view_at.1, top, top + height))
            }
        }
    }

    /// Note how the items were drawn.
    fn drawn<R>(&mut self, out: &egui::scroll_area::ScrollAreaOutput<R>, columns: usize, height: f32) {
        self.view_at = (out.state.clamped_offset().y, out.inner_rect.height());
        self.columns = columns;
        self.rows = (out.inner_rect.height() / height).floor().max(1.) as usize;
    }

    /// Take what is no longer listed (moved, deleted) out of the selection.
    fn drop_gone(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        if let Some(Ok(items)) = self.items() {
            self.selected.retain(|key| items.iter().any(|i| &i.key == key));
        }
    }

    /// The pane's entries; None while the server has not answered.
    fn items(&self) -> Option<Result<Vec<Item>, String>> {
        match &self.place {
            Place::Host(_) => Some(self.host.clone()),
            Place::Floppy { .. } => self.disk.as_ref()?.floppy.as_ref().map(|_| self.host.clone()),
            Place::Server { path, .. } => match &self.list.value {
                Some(Ok(list)) => Some(Ok(list.iter().map(|e| server_item(e, path.is_empty())).collect())),
                Some(Err(e)) => Some(Err(e.clone())),
                None => None,
            },
        }
    }
}

/// The files copied or cut here, to paste.  Their names go to the system's
/// clipboard at the same time: a window hears of Paste only when that holds
/// text, and other text there means that something else was copied since.
#[derive(Clone, Debug)]
struct Clipboard {
    source: Place,
    items: Vec<Item>,
    cut: bool,
}

impl Clipboard {
    fn text(&self) -> String {
        self.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// Whether text pasted is what was put on the system's clipboard for
    /// these files (which may end its lines in its own way).
    fn is(&self, pasted: &str) -> bool {
        self.text().lines().eq(pasted.lines())
    }
}

/// The New Folder dialog: the pane it is for, and the name typed.
struct NewFolder {
    side: Side,
    name: String,
}

pub struct State {
    left: Pane,
    right: Pane,
    focus: Side,
    /// The left pane's share of the width.
    split: f32,
    /// How files leave the server for this computer, as the settings say.
    export: FileFormat,
    filter: String,
    inspector: bool,
    activity: bool,
    transfers: Transfers,
    /// How many transfers had failed at the last look: the first failure
    /// opens Activity.
    failures_seen: usize,
    /// The attributes of the one server entry selected, as edited.
    inspecting: Option<Attributes>,
    new_folder: Option<NewFolder>,
    /// Entries of this computer waiting for the person to confirm their
    /// deletion.
    deleting: Option<Vec<Item>>,
    /// Internal clipboard for Cmd/Ctrl+C, X, V.
    clipboard: Option<Clipboard>,
    /// Read server panes and poll the server again once pending changes settle.
    reread: bool,
    /// True when a folder row handled a drop this frame so the outer pane skips it.
    dropped_on_folder: bool,
    /// Files let go of over the window, until it is known over which pane.
    dropped: Option<drop::Dropped>,
    /// The file open to be read, or being opened.
    reading: Option<preview::Reading>,
    /// The pane files are being picked for.
    picking: Option<(Side, host::Picking)>,
    /// The type typed for several files.
    types: inspector::Types,
    pane_rects: [egui::Rect; 2],
}

impl Default for State {
    fn default() -> State {
        let start = host::downloads().unwrap_or_else(home);
        State {
            left: Pane::new(Place::Host(start)),
            right: Pane::new(Place::Server { volume: String::new(), path: Vec::new() }),
            focus: Side::Right,
            split: 0.5,
            export: FileFormat::default(),
            filter: String::new(),
            inspector: true,
            activity: false,
            transfers: Transfers::default(),
            failures_seen: 0,
            inspecting: None,
            new_folder: None,
            deleting: None,
            clipboard: None,
            reread: false,
            dropped_on_folder: false,
            dropped: None,
            reading: None,
            picking: None,
            types: inspector::Types::default(),
            pane_rects: [egui::Rect::NOTHING; 2],
        }
    }
}

/// The commands that ask for files to put in a pane; what to ask for.
fn add_buttons(ui: &mut egui::Ui, may: bool) -> Option<host::Pick> {
    let mut asked = None;
    for (label, what) in [(t!("file-manager-add-files"), host::Pick::Files), (t!("file-manager-add-folder"), host::Pick::Folders)] {
        if ui.add_enabled(may, egui::Button::new(label)).clicked() {
            asked = Some(what);
        }
    }
    asked
}

/// How an item stands in its pane's selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection {
    Not,
    /// Selected in the pane the keys act on.
    Active,
    Inactive,
}

impl State {
    fn selection(&self, side: Side, key: &str) -> Selection {
        match self.pane(side).selected.contains(key) {
            false => Selection::Not,
            true if side == self.focus => Selection::Active,
            true => Selection::Inactive,
        }
    }

    /// Show a drawer's files in the right pane.
    pub fn open(&mut self, volume: &str, drawer: &str) {
        self.right.go(Place::Server { volume: volume.to_string(), path: vec![drawer.to_string()] });
        self.focus = Side::Right;
    }

    fn pane(&self, side: Side) -> &Pane {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    fn pane_mut(&mut self, side: Side) -> &mut Pane {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    fn rect(&self, side: Side) -> egui::Rect {
        let [l, r] = self.pane_rects;
        match side {
            Side::Left => l,
            Side::Right => r,
        }
    }

    /// The pane's entries as shown: filtered, then sorted with folders
    /// first.
    fn visible(&self, side: Side) -> Vec<Item> {
        let pane = self.pane(side);
        let Some(Ok(mut items)) = pane.items() else { return Vec::new() };
        items.retain(|i| kit::matches(&self.filter, &i.name) || kit::matches(&self.filter, &i.kind));
        let (column, ascending) = pane.sort;
        items.sort_by(|a, b| {
            let order = match column {
                Column::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.version.cmp(&b.version)),
                Column::Size => a.size.cmp(&b.size),
                Column::Kind => a.kind.cmp(&b.kind),
                Column::Version => a.version.cmp(&b.version),
                Column::Date => a.modified.cmp(&b.modified),
            };
            b.folder.cmp(&a.folder).then(if ascending { order } else { order.reverse() })
        });
        items
    }

    fn selected_items(&self, side: Side) -> Vec<Item> {
        let pane = self.pane(side);
        self.visible(side).into_iter().filter(|i| pane.selected.contains(&i.key)).collect()
    }

    /// Queue copies of the selection of `from` into the other pane's
    /// place. Says in the other pane when it cannot take them.
    pub fn transfer(&mut self, from: Side) {
        let items = self.selected_items(from);
        let source = self.pane(from).place.clone();
        let to = self.pane(from.other()).place.clone();
        self.transfer_to(from, source, to, items, false);
    }

    /// Queue copies or moves of `items` from `source` into `to`.
    fn transfer_to(&mut self, notify_side: Side, source: Place, to: Place, items: Vec<Item>, cut: bool) {
        if items.is_empty() {
            return;
        }
        if let Some(why) = to.fixed() {
            self.pane_mut(notify_side.other()).error = Some(why);
            return;
        }
        if cut {
            for item in &items {
                self.transfers.queue(plan_move(&source, &to, item, self.export));
            }
            return;
        }
        let (items, archive) = match &to {
            Place::Server { .. } => self.transfers.archive_among(items, None),
            Place::Host(_) | Place::Floppy { .. } => (items, None),
        };
        for item in &items {
            self.transfers.queue(plan(&source, &to, item, self.export).map(|(label, task)| (label, task.of(&archive))));
        }
    }

    /// Queue files dropped on the window from this computer into a pane.
    fn take_in(&mut self, side: Side, files: &[PathBuf]) {
        let Some(from) = files.first().and_then(|f| f.parent()) else { return };
        let to = self.pane(side).place.clone();
        // Already there, as what is dropped on a page is.
        if to == Place::Host(from.to_path_buf()) {
            return self.relist(&to);
        }
        self.transfer_to(side.other(), Place::Host(from.to_path_buf()), to, files.iter().map(|f| host_item(f)).collect(), false);
    }

    /// Ask for files to put in a pane.
    fn pick(&mut self, side: Side, what: host::Pick) {
        let title = if what == host::Pick::Folders { t!("file-manager-add-folder-title") } else { t!("file-manager-add-files-title") };
        self.picking = Some((side, host::pick(&title, what)));
    }

    /// Take in what was picked.
    fn picked(&mut self) {
        let Some((side, files)) = self.picking.as_mut().and_then(|(side, p)| Some((*side, p.take()?))) else { return };
        self.picking = None;
        self.take_in(side, &files);
    }

    /// List again every pane showing `place`.
    fn relist(&mut self, place: &Place) {
        for side in Side::BOTH {
            let pane = self.pane_mut(side);
            if &pane.place == place {
                pane.relist();
            }
        }
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    match here.allowed("fs.browse") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, other),
    }
    // A pane on a volume that is gone goes to the first one there is.
    for side in Side::BOTH {
        let pane = st.pane_mut(side);
        if let Some(volume) = pane.place.volume() {
            if !volumes.iter().any(|v| v.name == volume) {
                match volumes.first() {
                    Some(v) => pane.go(Place::Server { volume: v.name.clone(), path: Vec::new() }),
                    None => pane.go(Place::Host(home())),
                }
            }
        }
    }
    if st.reread && here.settled() {
        st.reread = false;
        for side in Side::BOTH {
            if matches!(st.pane(side).place, Place::Server { .. }) {
                st.pane_mut(side).relist();
            }
        }
        here.conn.refresh();
    }
    st.dropped_on_folder = false;
    for side in Side::BOTH {
        let pane = st.pane_mut(side);
        if let Place::Server { volume, path } = &pane.place {
            if pane.asked.as_ref() != Some(&pane.place) {
                pane.list = Fetch::default();
                pane.asked = Some(pane.place.clone());
            }
            let params = json!({"volume": volume, "path": path, "incomplete": true});
            pane.list.keep_fresh(here.conn, "fs.browse", params, Duration::from_secs(10));
        }
        pane.open_floppy(here.conn);
        pane.drop_gone();
    }
    if !here.confirming() && st.reading.is_none() {
        keys::handle(ui.ctx(), st);
    }
    transfer::pump(here, st);
    inspector::pump(here, st);
    if st.transfers.under_way() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    let whole = ui.available_rect_before_wrap();
    ui.allocate_rect(whole, egui::Sense::hover());
    let v = ui.visuals().clone();
    ui.painter().rect(whole, 0., style::page_fill(&v), egui::Stroke::NONE, egui::StrokeKind::Inside);
    let toolbar_h = frame::BAR;
    let status_h = style::CONTROL + 2.;
    let toolbar = egui::Rect::from_min_max(whole.min, egui::pos2(whole.right(), whole.top() + toolbar_h));
    let status = egui::Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - status_h), whole.max);
    let side_w = if st.inspector || st.activity { 240.0_f32.min(whole.width() * 0.35) } else { 0. };
    let middle = egui::Rect::from_min_max(egui::pos2(whole.left(), toolbar.bottom()), egui::pos2(whole.right() - side_w, status.top()));
    let side = egui::Rect::from_min_max(egui::pos2(middle.right(), toolbar.bottom()), egui::pos2(whole.right(), status.top()));
    if side_w > 0. {
        ui.painter().vline(side.left(), side.y_range(), style::line(&v));
    }
    let mut child = |rect: egui::Rect, id: &str, layout: egui::Layout| {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("browse", id)).max_rect(rect).layout(layout));
        c.set_clip_rect(rect.intersect(ui.clip_rect()));
        c
    };
    let mut bar = child(toolbar, "toolbar", egui::Layout::top_down(egui::Align::Min));
    st.export = here.kept.save_as;
    frame::bar(&mut bar, |ui| toolbar_ui(ui, st));
    here.kept.save_as = st.export;
    let mut panes = child(middle, "panes", egui::Layout::top_down(egui::Align::Min));
    panes_split(&mut panes, here, st, volumes);
    if side_w > 0. {
        let mut s = child(side.with_min_x(side.left() + 1.), "side", egui::Layout::top_down(egui::Align::Min));
        side_panel(&mut s, here, st, volumes);
    }
    ui.painter().rect_filled(status, 0., style::head_fill(&v));
    ui.painter().hline(status.x_range(), status.top() + 0.5, style::line(&v));
    let mut line = ui.new_child(egui::UiBuilder::new().id_salt(("browse", "status")).max_rect(status.shrink2(egui::vec2(style::PAD, 0.))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    status_line(&mut line, st);
    draw_drag_tooltip(ui.ctx());
    drop::dropped_files(ui.ctx(), st);
    st.picked();
    preview::show(ui.ctx(), here, st);
    new_folder_dialog(ui.ctx(), here, st);
    delete_dialog(ui.ctx(), st);
}

type Dragged = (Side, Vec<String>);

/// Copy or cut the files chosen in a pane.  Drawers and what is on a floppy
/// cannot be cut.
fn copy_selected(ctx: &egui::Context, st: &mut State, side: Side, cut: bool) {
    let items = st.selected_items(side);
    let source = st.pane(side).place.clone();
    if items.is_empty() || (cut && source.fixed().is_some()) {
        return;
    }
    let clipboard = Clipboard { source, items, cut };
    ctx.copy_text(clipboard.text());
    st.clipboard = Some(clipboard);
}

fn paste_clipboard(st: &mut State, side: Side) {
    let Some(cb) = st.clipboard.clone() else { return };
    let to = st.pane(side).place.clone();
    if let Some(why) = to.fixed() {
        st.pane_mut(side).error = Some(why);
        return;
    }
    let cut = cb.cut;
    st.transfer_to(side, cb.source, to, cb.items, cut);
    if cut {
        st.clipboard = None;
    }
}

fn is_cut(st: &State, side: Side, key: &str) -> bool {
    st.clipboard.as_ref().is_some_and(|cb| cb.cut && cb.source == st.pane(side).place && cb.items.iter().any(|i| i.key == key))
}

fn draw_drag_tooltip(ctx: &egui::Context) {
    let Some(payload) = egui::DragAndDrop::payload::<Dragged>(ctx) else { return };
    let Some(pos) = ctx.pointer_latest_pos() else { return };
    let count = payload.1.len();
    let label = if count == 1 {
        payload.1.first().cloned().unwrap_or_default()
    } else {
        t!("file-manager-selection", kind = "items", count = count)
    };
    egui::Area::new(egui::Id::unique("browse-drag-tip"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos + egui::vec2(14., 14.))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.label(label);
            });
        });
}

/// The choice of how files leave a server, here and in the settings.
pub fn save_as(ui: &mut egui::Ui, format: &mut FileFormat) {
    let formats = [(FileFormat::Pcfa, t!("file-manager-format-pcfa")), (FileFormat::Raw, t!("file-manager-format-plain"))];
    frame::choice(ui, "browse-export", 150., format, &formats);
}

fn toolbar_ui(ui: &mut egui::Ui, st: &mut State) {
    ui.label(t!("file-manager-save-as"));
    save_as(ui, &mut st.export);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        if widgets::icon_button(ui, Icon::Info, st.inspector, &t!("file-manager-inspector")).clicked() {
            st.inspector = !st.inspector;
        }
        let hint = match (st.transfers.running(), st.transfers.waiting()) {
            (0, 0) => t!("file-manager-activity"),
            (r, 0) => t!("file-manager-activity-running", running = r),
            (r, w) => t!("file-manager-activity-running-waiting", running = r, waiting = w),
        };
        if widgets::icon_button(ui, Icon::Activity, st.activity, &hint).clicked() {
            st.activity = !st.activity;
        }
        ui.add_space(style::GAP);
        kit::filter(ui, &mut st.filter, &t!("file-manager-filter"), 200.);
    });
}

fn status_line(ui: &mut egui::Ui, st: &State) {
    match st.transfers.current() {
        Some(job) => {
            ui.spinner();
            ui.label(t!("file-manager-job-progress", job = job.label));
            let waiting = st.transfers.waiting();
            if waiting > 0 {
                widgets::quiet(ui, t!("file-manager-more-waiting", count = waiting));
            }
        }
        None if st.reading.as_ref().is_some_and(|r| r.opening().is_some()) => {
            ui.spinner();
            ui.label(t!("file-manager-opening", name = st.reading.as_ref().and_then(preview::Reading::opening).unwrap_or_default()));
        }
        None => {
            let pane = st.pane(st.focus);
            let n = st.visible(st.focus).len();
            widgets::quiet(ui, match pane.selected.len() {
                0 => t!("file-manager-status-items", count = n),
                s => t!("file-manager-status-selected", selected = s, count = n),
            });
        }
    }
    let failed = st.transfers.failed();
    if failed > 0 {
        ui.colored_label(ui.visuals().error_fg_color, t!("file-manager-status-failed", count = failed));
    }
}

/// The two panes side by side, split by `st.split` of the width; drag the
/// divider to move it, double-click it for an even split.
fn panes_split(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    const HANDLE: f32 = 7.;
    const MIN_PANE: f32 = 240.;
    let rect = ui.max_rect();
    let width = (rect.width() - HANDLE).max(0.);
    let min = MIN_PANE.min(width / 2.);
    let left = (width * st.split).clamp(min, width - min);
    let divider = egui::Rect::from_x_y_ranges(rect.left() + left..=rect.left() + left + HANDLE, rect.y_range());
    let response = ui.interact(divider, ui.scope_id().with("browse-split"), egui::Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let left = (pointer.x - rect.left() - HANDLE / 2.).clamp(min, width - min);
            st.split = if width > 0. { left / width } else { 0.5 };
        }
    }
    if response.double_clicked() {
        st.split = 0.5;
    }
    let stroke = if response.dragged() {
        ui.visuals().widgets.active.bg_stroke
    } else if response.hovered() {
        ui.visuals().widgets.hovered.bg_stroke
    } else {
        style::line(ui.visuals())
    };
    let middle = divider.center().x;
    let halves = [egui::Rect::from_min_max(rect.min, egui::pos2(middle - 0.5, rect.bottom())), egui::Rect::from_min_max(egui::pos2(middle + 0.5, rect.top()), rect.max)];
    st.pane_rects = halves;
    // A press anywhere in a pane makes it the one the keys act on.
    let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    if let Some(at) = pressed.filter(|p| ui.layer_id() == ui.ctx().layer_id_at(*p).unwrap_or(ui.layer_id())) {
        st.focus = Side::BOTH.into_iter().find(|s| st.rect(*s).contains(at)).unwrap_or(st.focus);
    }
    for (side, half) in Side::BOTH.into_iter().zip(halves) {
        let mut pane = ui.new_child(egui::UiBuilder::new().id_salt(("browse-pane", side)).max_rect(half).layout(egui::Layout::top_down(egui::Align::Min)));
        pane.set_clip_rect(half.intersect(ui.clip_rect()));
        pane_ui(&mut pane, here, st, side, volumes);
    }
    ui.painter().vline(middle, rect.y_range(), stroke);
}

/// What is over a pane's files: its places, how it shows them, Copy, and
/// the address bar.
fn pane_head(ui: &mut egui::Ui, here: &Here, st: &mut State, side: Side, volumes: &[Volume]) {
    let head = egui::Frame::new().fill(style::head_fill(ui.visuals())).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.;
        places(ui, here, st, side, volumes);
        path_bar(ui, st, side, volumes);
    });
    let rect = head.response.rect;
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::line(ui.visuals()));
}

fn places(ui: &mut egui::Ui, here: &Here, st: &mut State, side: Side, volumes: &[Volume]) {
    // The view controls at the right, then the favourites in the space
    // left, wrapping onto a second line in a narrow pane.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if widgets::icon_button(ui, Icon::Refresh, false, &t!("file-manager-refresh")).clicked() {
                st.pane_mut(side).relist();
            }
            let pane = st.pane_mut(side);
            if widgets::icon_button(ui, Icon::Grid, pane.view == View::Icons, &t!("file-manager-view-icons")).clicked() {
                pane.view = View::Icons;
            }
            if widgets::icon_button(ui, Icon::List, pane.view == View::List, &t!("file-manager-view-list")).clicked() {
                pane.view = View::List;
            }
            ui.add_space(6.);
            let icon = match side {
                Side::Left => Icon::ArrowRight,
                Side::Right => Icon::ArrowLeft,
            };
            let has_sel = !st.pane(side).selected.is_empty();
            let copy = ui.add_enabled_ui(has_sel, |ui| widgets::icon_text_button(ui, icon, &t!("file-manager-copy"), true, false));
            if copy.inner.clicked() {
                st.focus = side;
                st.transfer(side);
            }
            ui.add_space(6.);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                for (icon, label, path) in favourites() {
                    if widgets::icon_text_button(ui, icon, &label, false, false).clicked() {
                        st.pane_mut(side).go(Place::Host(path));
                    }
                }
                let r = widgets::icon_text_button(ui, Icon::Disk, &t!("file-manager-volumes"), false, false);
                egui::Popup::menu(&r).show(|ui| {
                    widgets::caption(ui, &t!("file-manager-volumes-on", server = here.conn.label));
                    for v in volumes {
                        if widgets::menu_item(ui, volume_name(&v.name, volumes), true).clicked() {
                            st.pane_mut(side).go(Place::Server { volume: v.name.clone(), path: Vec::new() });
                        }
                    }
                    if volumes.is_empty() {
                        widgets::menu_item(ui, t!("file-manager-no-volumes"), false);
                    }
                });
            });
        });
    });
}

fn pane_ui(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side, volumes: &[Volume]) {
    ui.spacing_mut().item_spacing.y = 0.;
    pane_head(ui, here, st, side, volumes);
    if let Some(e) = st.pane(side).error.clone() {
        frame::padded(ui, |ui| widgets::warning(ui, &e));
    }
    // The pane's own menu, beside its items (which have their own).
    let background = ui.interact(ui.available_rect_before_wrap(), ui.scope_id().with(("browse-background", side)), egui::Sense::click());
    if background.clicked() || background.secondary_clicked() {
        st.focus = side;
    }
    if background.clicked() && !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
        let pane = st.pane_mut(side);
        pane.selected.clear();
        pane.anchor = None;
    }
    background.context_menu(|ui| {
        let folder = st.pane(side).place.drop_folder();
        if ui.add_enabled(folder.is_some() && here.may("fs.folder.add"), egui::Button::new(t!("file-manager-new-folder"))).clicked() {
            st.new_folder = Some(NewFolder { side, name: String::new() });
        }
        let takes = st.pane(side).place.fixed().is_none();
        if let Some(what) = add_buttons(ui, takes) {
            st.pick(side, what);
        }
        let can_paste = st.clipboard.is_some() && st.pane(side).place.fixed().is_none();
        if ui.add_enabled(can_paste, egui::Button::new(t!("file-manager-paste"))).clicked() {
            paste_clipboard(st, side);
        }
        if ui.button(t!("file-manager-refresh")).clicked() {
            st.pane_mut(side).relist();
        }
    });
    let zone = ui.scope(|ui| {
        ui.set_min_size(ui.available_size());
        match st.pane(side).items() {
            None => frame::padded(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    widgets::quiet(ui, t!("file-manager-asking"));
                });
            }),
            Some(Err(e)) => frame::padded(ui, |ui| widgets::warning(ui, &e)),
            Some(Ok(_)) => match st.pane(side).view {
                View::List => list_view(ui, here, st, side),
                View::Icons => icon_view(ui, here, st, side),
            },
        }
    });
    if !st.dropped_on_folder && zone.response.contains_pointer() && egui::DragAndDrop::payload::<Dragged>(ui.ctx()).is_some_and(|p| p.0 != side) {
        ui.painter().rect_stroke(zone.response.rect, 0., egui::Stroke::new(2.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Inside);
    }
    if !st.dropped_on_folder {
        if let Some(payload) = zone.response.dnd_release_payload::<Dragged>() {
            let (from, keys) = (payload.0, payload.1.clone());
            if from != side {
                let source = st.pane(from).place.clone();
                let dest = st.pane(side).place.clone();
                let items: Vec<Item> = st.visible(from).into_iter().filter(|i| keys.contains(&i.key)).collect();
                let shift = ui.input(|i| i.modifiers.shift);
                let is_move = shift && source.moves_to(&dest);
                st.transfer_to(from, source, dest, items, is_move);
            }
        }
    }
}

/// The address bar, as in a desktop file browser: Up, then the place as a
/// row of folders. Each folder opens itself; on this computer the arrow
/// after it lists its subfolders. A click on the bar's empty part turns
/// it into a field for typing a path, Enter to go, Escape to leave it.
fn path_bar(ui: &mut egui::Ui, st: &mut State, side: Side, volumes: &[Volume]) {
    let mut go: Option<Place> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let parent = st.pane(side).place.parent();
        let up = ui.add_enabled_ui(parent.is_some(), |ui| widgets::icon_button(ui, Icon::Up, false, &t!("file-manager-up")));
        if up.inner.clicked() {
            st.pane_mut(side).go_up();
        }
        let (rect, bar) = ui.allocate_exact_size(egui::vec2(ui.available_width(), style::CONTROL), egui::Sense::click());
        let editing = st.pane(side).path_edit.is_some();
        let visuals = ui.visuals();
        let stroke = if editing {
            visuals.selection.stroke
        } else if bar.hovered() {
            visuals.widgets.hovered.bg_stroke
        } else {
            style::field_stroke(visuals)
        };
        ui.painter().rect(rect, style::RADIUS, style::field_fill(visuals), stroke, egui::StrokeKind::Inside);
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(("browse-address", side)).max_rect(rect.shrink2(egui::vec2(4., 0.))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        inner.set_clip_rect(rect.intersect(ui.clip_rect()));
        inner.spacing_mut().item_spacing.x = 0.;
        let place = st.pane(side).place.clone();
        if let Some(text) = &mut st.pane_mut(side).path_edit {
            let edit = inner.add(widgets::text_edit(text).frame(egui::Frame::NONE).desired_width(f32::INFINITY));
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            let (enter, escape) = inner.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if edit.lost_focus() {
                let typed = text.trim().to_string();
                let pane = st.pane_mut(side);
                pane.path_edit = None;
                if enter && !escape {
                    match typed_place(&place, &typed, volumes) {
                        Ok(p) => go = Some(p),
                        Err(e) => pane.error = Some(e),
                    }
                }
            }
            return;
        }
        let crumbs = crumbs(&place, volumes);
        // A volume's path is written as one text.
        let (padding, arrow) = if place.volume().is_some() { (0., 0.) } else { (12., 18.) };
        let icon = match place {
            Place::Host(_) => Icon::Folder,
            Place::Server { .. } | Place::Floppy { .. } => Icon::Disk,
        };
        let (icon_rect, _) = inner.allocate_exact_size(egui::vec2(22., style::CONTROL), egui::Sense::hover());
        icons::paint(inner.painter(), icon, icon_rect.center(), 14., style::secondary(inner.visuals()));
        // Fit from the deepest folder outwards; the rest fold into «.
        let font = egui::TextStyle::Button.resolve(inner.style());
        let crumb_width = |name: &str| inner.painter().layout_no_wrap(name.to_owned(), font.clone(), egui::Color32::WHITE).size().x + padding + arrow;
        let mut room = inner.available_width() - 24.;
        let mut first = crumbs.len();
        while let Some((name, _)) = first.checked_sub(1).and_then(|i| crumbs.get(i)) {
            let width = crumb_width(name);
            if width > room && first < crumbs.len() {
                break;
            }
            room -= width;
            first -= 1;
        }
        if first > 0 {
            let fold = crumb_button(&mut inner, "«", 12., 18., false);
            egui::Popup::menu(&fold).show(|ui| {
                for (name, place) in crumbs.iter().take(first).rev() {
                    if widgets::menu_item(ui, name, true).clicked() {
                        go = Some(place.clone());
                    }
                }
            });
        }
        for (name, target) in crumbs.iter().skip(first) {
            let btn = crumb_button(&mut inner, name, padding, 0., false);
            let is_valid_dest = target.fixed().is_none();
            if is_valid_dest && btn.contains_pointer() && egui::DragAndDrop::payload::<Dragged>(inner.ctx()).is_some() {
                inner.painter().rect_stroke(btn.rect, style::RADIUS, egui::Stroke::new(1.5_f32, style::accent(inner.visuals())), egui::StrokeKind::Inside);
            }
            if is_valid_dest {
                if let Some(payload) = btn.dnd_release_payload::<Dragged>() {
                    let (from, keys) = (payload.0, payload.1.clone());
                    let source = st.pane(from).place.clone();
                    if source != *target {
                        let items: Vec<Item> = st.visible(from).into_iter().filter(|i| keys.contains(&i.key)).collect();
                        let is_move = !inner.input(|i| i.modifiers.alt) && source.moves_to(target);
                        st.transfer_to(from, source, target.clone(), items, is_move);
                        st.dropped_on_folder = true;
                    }
                }
            }
            if btn.clicked() {
                go = Some(target.clone());
            }
            // Subfolder lists are for this computer's folders only.
            let Place::Host(folder) = target else { continue };
            let arrow = crumb_button(&mut inner, "›", 12., 16., true);
            egui::Popup::menu(&arrow).show(|ui| {
                let folders = subfolders(folder);
                if folders.is_empty() {
                    widgets::menu_item(ui, t!("file-manager-no-folders"), false);
                }
                egui::ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                    for sub in folders {
                        let name = sub.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if widgets::menu_item(ui, name, true).clicked() {
                            go = Some(Place::Host(sub));
                        }
                    }
                });
            });
        }
        if bar.clicked() {
            st.pane_mut(side).path_edit = Some(match &place {
                Place::Host(p) => p.display().to_string(),
                Place::Server { volume, path } => xerox_path::folder(volume_name(volume, volumes), path),
                Place::Floppy { .. } => place.folder_text(),
            });
        }
    });
    if let Some(p) = go {
        st.pane_mut(side).go(p);
    }
}

/// The place as (name, place) pairs, outermost first.
fn crumbs(place: &Place, volumes: &[Volume]) -> Vec<(String, Place)> {
    match place {
        Place::Host(path) => {
            let mut list: Vec<_> = path
                .ancestors()
                .map(|a| {
                    let name = a.file_name().map_or_else(|| if a == Path::new("/") { t!("file-manager-computer") } else { a.display().to_string() }, |n| n.to_string_lossy().into_owned());
                    (name, Place::Host(a.to_path_buf()))
                })
                .collect();
            list.reverse();
            list
        }
        Place::Server { volume, path } => {
            let mut list = vec![(xerox_path::volume(volume_name(volume, volumes)), Place::Server { volume: volume.clone(), path: Vec::new() })];
            for (depth, part) in path.iter().enumerate() {
                list.push((xerox_path::part(depth, part), Place::Server { volume: volume.clone(), path: path.iter().take(depth + 1).cloned().collect() }));
            }
            list
        }
        Place::Floppy { image, path } => {
            let mut list = crumbs(&image.folder(), volumes);
            // Beside the volume's, written as one text.
            let before = if place.volume().is_some() { ">" } else { "" };
            list.push((image.name(), Place::Floppy { image: image.clone(), path: Vec::new() }));
            for (depth, part) in path.iter().enumerate() {
                list.push((format!("{before}{part}"), Place::Floppy { image: image.clone(), path: path.iter().take(depth + 1).cloned().collect() }));
            }
            list
        }
    }
}

/// A volume's name as shown: without its domain, unless another volume has
/// the same.
fn volume_name<'a>(volume: &'a str, volumes: &[Volume]) -> &'a str {
    let short = xerox_path::short(volume);
    if volumes.iter().any(|v| v.name != volume && xerox_path::short(&v.name).eq_ignore_ascii_case(short)) { volume } else { short }
}

/// The place a path typed in the address bar names: a folder of this
/// computer, or one of a volume (`[Volume]<Drawer>Folder>`), the pane's own
/// when it names none.
pub fn typed_place(place: &Place, typed: &str, volumes: &[Volume]) -> Result<Place, String> {
    if typed == place.folder_text() {
        return Ok(place.clone());
    }
    if let Place::Floppy { image, .. } = place {
        return typed_place(&image.folder(), typed, volumes);
    }
    let (named, path) = xerox_path::read(typed);
    if let Some(named) = named {
        let here = if let Place::Server { volume, .. } = place { Some(volume.as_str()) } else { None };
        let names = || volumes.iter().map(|v| v.name.as_str());
        let short = |v: &&str| xerox_path::short(v).eq_ignore_ascii_case(named);
        let volume = names().find(|v| v.eq_ignore_ascii_case(named)).or(here.filter(short)).or_else(|| names().find(short));
        return volume.map(|v| Place::Server { volume: v.to_string(), path }).ok_or_else(|| t!("file-manager-no-volume", volume = named));
    }
    match place {
        Place::Host(_) => {
            let p = PathBuf::from(typed);
            if host::fs::is_dir(&p) {
                Ok(Place::Host(p))
            } else if host::fs::is_file(&p) && floppy::is_image(typed) {
                Ok(Place::Floppy { image: floppy::Image::Host(p), path: Vec::new() })
            } else {
                Err(t!("file-manager-no-folder-at", path = typed))
            }
        }
        Place::Server { volume, .. } => Ok(Place::Server { volume: volume.clone(), path }),
        Place::Floppy { .. } => Err(t!("file-manager-no-folder-at", path = typed)),
    }
}

fn crumb_button(ui: &mut egui::Ui, text: &str, padding: f32, min_width: f32, weak: bool) -> egui::Response {
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let size = egui::vec2((galley.size().x + padding).max(min_width), style::CONTROL - 4.);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let fill = if response.is_pointer_button_down_on() {
            visuals.widgets.active.bg_fill
        } else if response.hovered() {
            visuals.widgets.hovered.bg_fill
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, style::RADIUS, fill);
        let color = if weak && !response.hovered() { style::secondary(visuals) } else { visuals.text_color() };
        ui.painter().galley(rect.center() - galley.size() / 2., galley, color);
    }
    response
}

fn date_text(t: Option<i64>) -> String {
    t.map(|t| kit::stamp(t).chars().take(16).collect()).unwrap_or_default()
}

/// The space at each side of a cell, as in the other tables.
const CELL: f32 = 8.;

/// The list: the headings and rows of the manager's other tables, with
/// rows that can be dragged and dropped on. It scrolls sideways once its
/// columns no longer fit the pane.
fn list_view(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side) {
    let items = st.visible(side);
    let room = ui.available_width();
    let mut widths = st.pane(side).widths;
    let [name, rest @ ..] = &mut widths;
    if name.is_nan() {
        *name = (room - rest.iter().sum::<f32>()).max(120.);
    }
    let all = widths.iter().sum::<f32>().max(room);
    // Rows are chosen whole: their text is not for selecting.
    ui.style_mut().interaction.selectable_labels = false;
    egui::ScrollArea::horizontal().id_salt(("browse-across", side)).auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(all);
        ui.spacing_mut().item_spacing.y = 0.;
        list_headings(ui, st.pane_mut(side), side, widths);
        if items.is_empty() && !host::SEES_DISKS && st.pane(side).place == Place::Host(home()) {
            let asked = frame::padded(ui, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                add_buttons(ui, true)
            }).inner);
            if let Some(what) = asked {
                st.pick(side, what);
            }
        } else if items.is_empty() {
            frame::padded(ui, |ui| widgets::quiet(ui, if st.filter.trim().is_empty() { t!("file-manager-empty") } else { t!("file-manager-nothing-matches") }));
        }
        let mut area = egui::ScrollArea::vertical().id_salt(("browse-list", side)).auto_shrink([false, false]);
        if let Some(offset) = st.pane_mut(side).scroll_offset(&items, 1, grid::ROW) {
            area = area.vertical_scroll_offset(offset);
        }
        let out = area.show_rows(ui, grid::ROW, items.len(), |ui, rows| {
            for item in items.get(rows).unwrap_or_default() {
                list_row(ui, here, st, side, item, widths);
            }
        });
        st.pane_mut(side).drawn(&out, 1, grid::ROW);
    });
}

/// The columns' names: a click sorts, their edges drag.
fn list_headings(ui: &mut egui::Ui, pane: &mut Pane, side: Side, widths: [f32; 5]) {
    let (band, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), grid::HEAD), egui::Sense::hover());
    let v = ui.visuals().clone();
    ui.painter().rect_filled(band, 0., style::head_fill(&v));
    ui.painter().hline(band.x_range(), band.bottom() - 0.5, style::line(&v));
    let mut x = band.left();
    for (n, ((column, label), width)) in COLUMNS.into_iter().zip(widths).enumerate() {
        let rect = egui::Rect::from_min_size(egui::pos2(x, band.top()), egui::vec2(width, grid::HEAD - 1.));
        x += width;
        let label = crate::i18n::text(label, None);
        let r = ui.interact(rect.shrink2(egui::vec2(3., 0.)), ui.scope_id().with(("browse-sort", side, n)), egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, &label));
        if r.clicked() {
            pane.sort = if pane.sort.0 == column { (column, !pane.sort.1) } else { (column, true) };
        }
        let sorted = (pane.sort.0 == column).then_some(pane.sort.1);
        let color = if sorted.is_some() || r.hovered() { v.strong_text_color() } else { style::secondary(&v) };
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let text = p.text(rect.left_center() + egui::vec2(CELL, 0.), egui::Align2::LEFT_CENTER, label, egui::TextStyle::Body.resolve(ui.style()), color);
        // The sort's way, drawn: the fonts have no arrows.
        if let Some(ascending) = sorted {
            let m = egui::pos2(text.right() + 8., rect.center().y);
            let tip = if ascending { -2.5 } else { 2.5 };
            p.add(egui::Shape::convex_polygon(vec![m + egui::vec2(-3.5, -tip), m + egui::vec2(3.5, -tip), m + egui::vec2(0., tip)], color, egui::Stroke::NONE));
        }
        if n + 1 == widths.len() {
            continue;
        }
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), style::line(&v));
        let grip = egui::Rect::from_center_size(egui::pos2(rect.right(), rect.center().y), egui::vec2(6., grid::HEAD));
        let grip = ui.interact(grip, ui.scope_id().with(("browse-column", side, n)), egui::Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if grip.dragged() {
            if let Some(w) = pane.widths.get_mut(n) {
                *w = (width + grip.drag_delta().x).max(30.);
            }
        }
    }
}

fn list_row(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side, item: &Item, widths: [f32; 5]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), grid::ROW), egui::Sense::hover());
    let r = ui.interact(rect, ui.scope_id().with(("browse-row", side, &item.key)), egui::Sense::click_and_drag());
    let v = ui.visuals().clone();
    let inside = rect.with_max_y(rect.bottom() - 1.);
    ui.painter().rect_filled(inside, 0., item_fill(&v, st.selection(side, &item.key), r.hovered()));
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::hairline(&v));
    let quiet = style::secondary(&v);
    let tint = if item.incomplete() || is_cut(st, side, &item.key) { quiet } else { v.text_color() };
    let version = item.version.map_or_else(String::new, |v| v.to_string());
    let texts = [item.name.clone(), item.size.text(), item.kind.clone(), version, item.modified.map(kit::when).unwrap_or_default()];
    let mut x = rect.left();
    for (n, (text, width)) in texts.into_iter().zip(widths).enumerate() {
        let mut left = x + CELL;
        if n == 0 {
            icons::paint(ui.painter(), item_icon(item), egui::pos2(left + 8., inside.center().y), 14., tint);
            left += 24.;
        }
        let mut room = (x + width - CELL - left).max(0.);
        // The pages there are of a file show whole beside a long name.
        let pages = item.pages.as_ref().filter(|_| n == 0).map(|p| egui::WidgetText::from(p.text()).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body));
        if let Some(p) = &pages {
            room = (room - p.size().x - CELL).max(0.);
        }
        let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Body);
        let at = egui::pos2(left, inside.center().y - galley.size().y / 2.);
        if let Some(p) = pages {
            ui.painter().galley(at + egui::vec2(galley.size().x + CELL, 0.), p, quiet);
        }
        ui.painter().galley(at, galley, if n == 0 { tint } else { quiet });
        x += width;
    }
    item_response(ui, here, st, side, item, &r, inside);
}

/// What is behind an item, as behind a row of any table.
fn item_fill(v: &egui::Visuals, selection: Selection, over: bool) -> egui::Color32 {
    match (selection, over) {
        (Selection::Active, _) => v.selection.bg_fill,
        (Selection::Inactive, _) => style::secondary(v).gamma_multiply(0.25),
        (Selection::Not, true) => v.selection.bg_fill.gamma_multiply(0.35),
        (Selection::Not, false) => egui::Color32::TRANSPARENT,
    }
}

fn icon_view(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side) {
    let items = st.visible(side);
    let size = 96.0;
    let row_height = size + 8.;
    let pitch = size + ui.spacing().item_spacing.x;
    let columns = ((ui.available_width() / pitch).floor().max(1.)) as usize;
    let rows = items.len().div_ceil(columns);
    ui.style_mut().interaction.selectable_labels = false;
    let mut area = egui::ScrollArea::vertical().id_salt(("browse-icons", side)).auto_shrink([false, false]);
    if let Some(offset) = st.pane_mut(side).scroll_offset(&items, columns, row_height) {
        area = area.vertical_scroll_offset(offset);
    }
    let out = area.show_rows(ui, row_height, rows, |ui, range| {
        for row in range {
            ui.horizontal(|ui| {
                for item in items.iter().skip(row * columns).take(columns) {
                    let selected = st.selection(side, &item.key);
                    let cut = item.incomplete() || is_cut(st, side, &item.key);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, row_height), egui::Sense::hover());
                    let response = ui.interact(rect, ui.scope_id().with(("browse-cell", side, &item.key)), egui::Sense::click_and_drag());
                    let v = ui.visuals();
                    ui.painter().rect_filled(rect, style::RADIUS, item_fill(v, selected, response.hovered()));
                    let tint = if cut { v.weak_text_color() } else { style::secondary(v) };
                    let text_col = if cut { style::secondary(v) } else { v.text_color() };
                    icons::paint(ui.painter(), item_icon(item), rect.center_top() + egui::vec2(0., 34.), 40., tint);
                    let galley = ui.painter().layout(item.shown_name(), egui::TextStyle::Body.resolve(ui.style()), text_col, size - 8.);
                    let at = egui::pos2(rect.center().x - galley.size().x / 2., rect.top() + 64.);
                    ui.painter().with_clip_rect(rect).galley(at, galley, text_col);
                    item_response(ui, here, st, side, item, &response.on_hover_text(item.shown_name()), rect);
                }
            });
        }
    });
    st.pane_mut(side).drawn(&out, columns, row_height);
}

fn item_response(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side, item: &Item, response: &egui::Response, highlight_rect: egui::Rect) {
    if item.folder {
        if let Some(payload) = egui::DragAndDrop::payload::<Dragged>(ui.ctx()) {
            let self_drop = payload.0 == side && payload.1.contains(&item.key);
            if !self_drop && response.contains_pointer() {
                ui.painter().rect_stroke(highlight_rect, 0., egui::Stroke::new(1.5_f32, style::accent(ui.visuals())), egui::StrokeKind::Inside);
            }
        }
        if let Some(payload) = response.dnd_release_payload::<Dragged>() {
            let (from, keys) = (payload.0, payload.1.clone());
            let self_drop = from == side && keys.contains(&item.key);
            if !self_drop {
                let source = st.pane(from).place.clone();
                let dest = st.pane(side).place.inside(&item.key);
                let items: Vec<Item> = st.visible(from).into_iter().filter(|i| keys.contains(&i.key)).collect();
                let alt = ui.input(|i| i.modifiers.alt);
                let is_move = !alt && source.moves_to(&dest);
                st.transfer_to(from, source, dest, items, is_move);
                st.dropped_on_folder = true;
            }
        }
    }
    if response.clicked() {
        st.focus = side;
        let m = ui.input(|i| i.modifiers);
        let order: Vec<String> = if m.shift { st.visible(side).into_iter().map(|i| i.key).collect() } else { Vec::new() };
        let pane = st.pane_mut(side);
        click_select(&mut pane.selected, &mut pane.anchor, &order, &item.key, m.command, m.shift);
        pane.lead = Some(item.key.clone());
    }
    if response.secondary_clicked() || response.drag_started() {
        st.focus = side;
        let pane = st.pane_mut(side);
        if !pane.selected.contains(&item.key) {
            pane.selected = [item.key.clone()].into();
            pane.anchor = Some(item.key.clone());
            pane.lead = Some(item.key.clone());
        }
    }
    if response.double_clicked() {
        open_item(st, side, item);
    }
    if response.dragged() {
        let keys: Vec<String> = st.pane(side).selected.iter().cloned().collect();
        response.dnd_set_drag_payload((side, keys));
    }
    response.context_menu(|ui| {
        if ui.add_enabled(item.folder || preview::readable(item), egui::Button::new(t!("file-manager-open"))).clicked() {
            open_item(st, side, item);
        }
        if item.application() && item.pages.is_none() && ui.button(t!("file-manager-open-as-folder")).clicked() {
            let next = st.pane(side).place.inside(&item.key);
            st.pane_mut(side).go(next);
        }
        if item.whole() && ui.button(t!("file-manager-read")).clicked() {
            read_item(st, side, item);
        }
        ui.separator();
        let can_cut = st.pane(side).place.fixed().is_none();
        if ui.add_enabled(can_cut, egui::Button::new(t!("file-manager-cut"))).clicked() {
            copy_selected(ui.ctx(), st, side, true);
        }
        if ui.button(t!("file-manager-copy")).clicked() {
            copy_selected(ui.ctx(), st, side, false);
        }
        let can_paste_into = item.folder && st.clipboard.is_some() && st.pane(side).place.inside(&item.key).fixed().is_none();
        if ui.add_enabled(can_paste_into, egui::Button::new(t!("file-manager-paste"))).clicked() {
            if let Some(cb) = st.clipboard.clone() {
                let dest = st.pane(side).place.inside(&item.key);
                let cut = cb.cut;
                st.transfer_to(side, cb.source, dest, cb.items, cut);
                if cut {
                    st.clipboard = None;
                }
            }
        }
        ui.separator();
        if ui.button(t!("file-manager-copy-to-other-side")).clicked() {
            st.transfer(side);
        }
        let other = st.pane(side.other()).place.clone();
        let here_place = st.pane(side).place.clone();
        let can_move_other = here_place.moves_to(&other);
        if ui.add_enabled(can_move_other && can_cut, egui::Button::new(t!("file-manager-move-to-other-side"))).clicked() {
            let items = st.selected_items(side);
            st.transfer_to(side, here_place, other, items, true);
        }
        if ui.button(t!("file-manager-copy-name")).clicked() {
            ui.ctx().copy_text(item.name.clone());
        }
        if ui.button(t!("file-manager-copy-path")).clicked() {
            ui.ctx().copy_text(item_path(&st.pane(side).place, item));
        }
        match (st.pane(side).place.clone(), &item.source) {
            (Place::Server { volume, path }, Source::Server(_)) => {
                if ui.add_enabled(!path.is_empty() && here.may("fs.file.delete"), egui::Button::new(t!("file-manager-delete-menu"))).clicked() {
                    delete(here, st, side, &volume, &path);
                }
            }
            (Place::Host(_), Source::Host(_)) => {
                if ui.button(t!("file-manager-delete-menu")).clicked() {
                    st.deleting = Some(st.selected_items(side));
                }
            }
            (Place::Host(_), Source::Server(_)) | (Place::Server { .. }, Source::Host(_)) | (Place::Floppy { .. }, _) | (_, Source::Floppy(..)) => {}
        }
    });
}

/// An entry's whole path, as its own system writes it.
fn item_path(place: &Place, item: &Item) -> String {
    match (&item.source, place) {
        (Source::Host(path), _) => path.display().to_string(),
        (Source::Server(e) | Source::Floppy(e, _), _) if e.is_directory => place.inside(&item.key).folder_text(),
        (Source::Server(_), _) => place.folder_text() + &item.name,
        (Source::Floppy(..), _) => place.inside(&item.name).folder_text(),
    }
}

/// Open a folder or a floppy, or another file to be read.
fn open_item(st: &mut State, side: Side, item: &Item) {
    let place = st.pane(side).place.clone();
    if let Some(place) = place.opened(item) {
        st.pane_mut(side).go(place);
    } else if preview::readable(item) {
        read_item(st, side, item);
    }
}

fn read_item(st: &mut State, side: Side, item: &Item) {
    let reading = preview::Reading::new(side, st.pane(side).place.clone(), item);
    st.pane_mut(side).error = reading.as_ref().err().cloned();
    st.reading = reading.ok();
}

/// Ask before deleting the selection of a server pane.
fn delete(here: &mut Here, st: &mut State, side: Side, volume: &str, path: &[String]) {
    let items = st.selected_items(side);
    let question = match items.as_slice() {
        [one] if one.folder => t!("file-manager-delete-server-folder", name = one.name),
        [one] if one.incomplete() => t!("file-manager-floppy-delete-incomplete", name = one.name),
        [one] => t!("file-manager-delete-server-file", name = one.name, version = one.version.unwrap_or(0)),
        many => t!("file-manager-delete-server-many", kind = selection_kind(many), count = many.len()),
    };
    let calls = items.iter().map(|i| ("fs.file.delete", server_params(volume, path, i))).collect();
    let done = match items.as_slice() {
        [one] => t!("file-manager-deleted-one", name = one.name),
        many => t!("file-manager-deleted-many", kind = selection_kind(many), count = many.len()),
    };
    st.reread = true;
    here.confirm(&t!("file-manager-delete-title"), question, &t!("file-manager-delete-button"), true, done, calls);
}

fn side_panel(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    let rect = ui.max_rect();
    let split = st.inspector && st.activity;
    let middle = rect.center().y;
    if st.inspector {
        let mut r = rect;
        if split {
            r.max.y = middle;
        }
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("inspector").max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        c.set_clip_rect(r.intersect(ui.clip_rect()));
        frame::band(&mut c, &t!("file-manager-inspector"), |_| {});
        egui::ScrollArea::vertical().id_salt("inspector-scroll").auto_shrink([false, false]).show(&mut c, |ui| frame::padded(ui, |ui| inspector::show(ui, here, st, volumes)));
    }
    if st.activity {
        let mut r = rect;
        if split {
            r.min.y = middle;
            ui.painter().hline(rect.x_range(), middle, style::line(ui.visuals()));
        }
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("activity").max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        c.set_clip_rect(r.intersect(ui.clip_rect()));
        frame::band(&mut c, &t!("file-manager-activity"), |ui| {
            frame::right(ui, |ui| {
                transfer::activity_buttons(ui, &mut st.transfers);
            });
        });
        egui::ScrollArea::vertical().id_salt("activity-scroll").auto_shrink([false, false]).show(&mut c, |ui| frame::padded(ui, |ui| transfer::activity(ui, &st.transfers)));
    }
}


/// Ask before deleting entries of this computer, which cannot be undone.
fn delete_dialog(ctx: &egui::Context, st: &mut State) {
    let Some(items) = &st.deleting else { return };
    let question = match items.as_slice() {
        [one] if one.folder => t!("file-manager-delete-local-folder", name = one.name),
        [one] => t!("file-manager-delete-local-file", name = one.name),
        many => t!("file-manager-delete-local-many", kind = selection_kind(many), count = many.len()),
    };
    let mut answer = None;
    egui::Modal::new(egui::Id::unique("browse-delete")).show(ctx, |ui| {
        ui.set_width(360.);
        ui.label(widgets::strong(ui, question));
        ui.add_space(style::GAP);
        widgets::hint(ui, &t!("file-manager-delete-local-hint"));
        ui.add_space(style::GAP);
        answer = widgets::dialog_buttons_here(ui, &t!("file-manager-delete-button"), true, true);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(false);
        }
    });
    match answer {
        Some(true) => {
            let items = st.deleting.take().unwrap_or_default();
            for why in remove_local(&items) {
                st.transfers.queue(Err((t!("file-manager-job-delete"), why)));
                st.activity = true;
            }
            for side in Side::BOTH {
                if matches!(st.pane(side).place, Place::Host(_)) {
                    let pane = st.pane_mut(side);
                    pane.selected.clear();
                    pane.relist();
                }
            }
        }
        Some(false) => st.deleting = None,
        None => {}
    }
}

fn new_folder_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(side) = st.new_folder.as_ref().map(|n| n.side) else { return };
    let Some((volume, folder)) = st.pane(side).place.drop_folder() else {
        st.new_folder = None;
        return;
    };
    let Some(nf) = &mut st.new_folder else { return };
    let mut open = true;
    let mut close = false;
    let mut submitted = false;
    widgets::dialog(&t!("file-manager-new-folder-title"), &mut open).show(ctx, |ui| {
        let mut enter = false;
        widgets::form(ui, "folder", |ui| {
            widgets::row(ui, &t!("file-manager-new-folder-name"), |ui| {
                let r = ui.add(widgets::text_edit(&mut nf.name).desired_width(260.));
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            })
        });
        let ready = !nf.name.trim().is_empty();
        match widgets::dialog_buttons(ui, &t!("file-manager-new-folder-make"), ready, false) {
            Some(true) => submitted = true,
            Some(false) => close = true,
            None if enter && ready => submitted = true,
            None => {}
        }
    });
    if submitted {
        here.change(t!("file-manager-made-folder", name = nf.name.trim()), "fs.folder.add", json!({"volume": volume, "path": folder, "name": nf.name.trim()}));
        st.reread = true;
        close = true;
    }
    if close || !open {
        st.new_folder = None;
    }
}

#[cfg(test)]
pub(super) mod tests;
