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
//! volume or drawer to another as PCFA, so nothing is lost on the way.
//! The server reads and writes PCFA. Transfers run one at a time, in the
//! order asked.

use super::super::icons::{self, Icon};
use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::file_types;
use crate::model::{FileData, FileEntry, FileFormat, Stored, Volume};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
}

impl Place {
    /// The place one folder up, where there is one.
    fn parent(&self) -> Option<Place> {
        match self {
            Place::Host(p) => p.parent().map(|p| Place::Host(p.to_path_buf())),
            Place::Server { volume, path } => {
                let (_, up) = path.split_last()?;
                Some(Place::Server { volume: volume.clone(), path: up.to_vec() })
            }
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
        }
    }

    /// Where on the server files can be put: a volume and a folder in one
    /// of its drawers. None for this computer and for a volume's top,
    /// which holds only drawers.
    fn drop_folder(&self) -> Option<(String, String)> {
        match self {
            Place::Server { volume, path } if !path.is_empty() => Some((volume.clone(), path.join("/"))),
            Place::Server { .. } | Place::Host(_) => None,
        }
    }
}

/// An entry's server path, in the folder `path` of its volume.
fn server_path(path: &[String], key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{}/{key}", path.join("/")) }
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
const COLUMNS: [(Column, &str); 5] = [(Column::Name, t_id!("browse-column-name")), (Column::Size, t_id!("browse-column-size")), (Column::Kind, t_id!("browse-column-type")), (Column::Version, t_id!("browse-column-version")), (Column::Date, t_id!("browse-column-modified"))];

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
            Size::Pages(p) => t!("browse-size-pages", count = p, shown = kit::count(p as f64)),
            Size::Items(n) => t!("browse-size-items", count = n),
        }
    }
}

/// Where an entry is.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Host(PathBuf),
    Server(Box<FileEntry>),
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
    pub source: Source,
}

impl Item {
    /// A GlobalView application: a server folder of the Application
    /// Folder type. It acts as a file: it doesn't open, and copies as one
    /// application, except a raw copy to this computer, which makes it a
    /// folder of its files.
    pub fn application(&self) -> bool {
        matches!(&self.source, Source::Server(e) if e.is_directory && e.file_type == Some(file_types::APPLICATION))
    }
}

/// An entry of a server folder; `top` when it is a volume's drawer.
pub fn server_item(e: &FileEntry, top: bool) -> Item {
    let size = match (e.is_directory, e.pages, e.number_of_children, e.size) {
        (_, Some(p), _, _) if top => Size::Pages(p),
        (true, _, Some(n), _) => Size::Items(n),
        (false, _, _, Some(b)) => Size::Bytes(b),
        (true, _, None, _) | (false, _, _, None) => Size::Unknown,
    };
    let application = !top && e.is_directory && e.file_type == Some(file_types::APPLICATION);
    let kind = match (top, e.is_directory, e.file_type) {
        (true, _, _) => t!("browse-kind-drawer"),
        _ if application => t!("browse-kind-application"),
        (false, _, Some(t)) if t != 1 && file_types::is_container(t) => file_types::name(t),
        (false, true, _) => t!("browse-kind-folder"),
        (false, false, t) => t.map_or_else(|| t!("browse-kind-file"), file_types::name),
    };
    Item { key: e.path_name(), name: e.name.clone(), folder: (e.is_directory && !application) || top, size, kind, version: e.version, modified: e.modified_on, source: Source::Server(Box::new(e.clone())) }
}

/// An entry of a folder of this computer; None when it cannot be read.
fn host_item(path: &Path) -> Option<Item> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let folder = meta.is_dir();
    let kind = if folder {
        t!("browse-kind-folder")
    } else {
        match (file_types::for_file_name(&name), path.extension().map(|e| e.to_string_lossy().to_uppercase())) {
            (Some(t), _) => file_types::name(t),
            (None, Some(e)) if !e.is_empty() => t!("browse-kind-suffix-file", suffix = e),
            (None, Some(_) | None) => t!("browse-kind-file"),
        }
    };
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok());
    Some(Item { key: name.clone(), name, folder, size: if folder { Size::Unknown } else { Size::Bytes(meta.len()) }, kind, version: None, modified, source: Source::Host(path.to_path_buf()) })
}

/// The entries of a folder of this computer, hidden ones left out.
fn list_host(dir: &Path) -> Result<Vec<Item>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| t!("browse-cannot-read", path = dir.display().to_string(), error = e.to_string()))?;
    Ok(entries.filter_map(Result::ok).filter(|e| !is_clutter(&e.file_name().to_string_lossy())).filter_map(|e| host_item(&e.path())).collect())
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
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(Result::ok).filter(|e| !is_clutter(&e.file_name().to_string_lossy())).map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    list.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    list
}

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// The folders of this computer a pane can jump to, with their labels.
fn favourites() -> Vec<(Icon, String, PathBuf)> {
    let home = home();
    let mut list = vec![(Icon::Home, t!("browse-favourite-home"), home.clone())];
    for (icon, folder, label) in [(Icon::Download, "Downloads", t!("browse-favourite-downloads")), (Icon::Desktop, "Desktop", t!("browse-favourite-desktop"))] {
        let d = home.join(folder);
        if d.is_dir() {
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
    t!("browse-selection", kind = selection_kind(items), count = items.len())
}

struct Pane {
    place: Place,
    /// A folder of this computer's entries, read when the pane goes there.
    host: Result<Vec<Item>, String>,
    /// A server folder's entries.
    list: Fetch<Vec<FileEntry>>,
    /// The server place `list` was asked for.
    asked: Option<Place>,
    selected: BTreeSet<String>,
    /// The item a Shift-click selects from.
    anchor: Option<String>,
    sort: (Column, bool),
    /// The list's column widths, set by dragging the header dividers; the
    /// name column fills the pane until it is dragged (NaN).
    widths: [f32; 5],
    view: View,
    /// The address bar's text while it is being typed in.
    path_edit: Option<String>,
    error: Option<String>,
}

impl Pane {
    fn new(place: Place) -> Pane {
        let mut p = Pane { place, host: Ok(Vec::new()), list: Fetch::default(), asked: None, selected: BTreeSet::new(), anchor: None, sort: (Column::Name, true), widths: [f32::NAN, 64., 84., 28., 112.], view: View::List, path_edit: None, error: None };
        p.relist();
        p
    }

    fn go(&mut self, place: Place) {
        self.place = place;
        self.selected.clear();
        self.anchor = None;
        self.error = None;
        self.path_edit = None;
        self.relist();
    }

    /// Read a host folder again, or ask the server for its folder again
    /// (keeping what is shown until the answer comes).
    fn relist(&mut self) {
        match &self.place {
            Place::Host(dir) => self.host = list_host(dir),
            Place::Server { .. } => self.list.expire(),
        }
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
            Place::Server { path, .. } => match &self.list.value {
                Some(Ok(list)) => Some(Ok(list.iter().map(|e| server_item(e, path.is_empty())).collect())),
                Some(Err(e)) => Some(Err(e.clone())),
                None => None,
            },
        }
    }
}

/// A transfer: what it moves where.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// A file of this computer into a server folder.
    Import { file: PathBuf, volume: String, folder: String },
    /// A server entry into a folder of this computer.
    Export { volume: String, path: String, format: FileFormat, into: PathBuf },
    /// A server entry into another server folder, as PCFA.
    Copy { volume: String, path: String, to_volume: String, folder: String },
    /// A server entry moved into another server folder (server-side).
    Move { volume: String, path: String, to_volume: String, to_path: String },
    /// A file or folder of this computer copied into another of its folders.
    Local { file: PathBuf, into: PathBuf },
    /// A file or folder of this computer moved into another of its folders.
    MoveLocal { from: PathBuf, into: PathBuf },
    /// A folder of this computer into a server folder: the folder is made
    /// there, then what is in it is queued.
    Folder { dir: PathBuf, volume: String, folder: String },
    /// A server folder (an application copied raw) into a folder of this
    /// computer, as a folder: it is made here, then what is in it is
    /// queued, raw.
    ExportFolder { volume: String, path: String, name: String, into: PathBuf },
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobState {
    Queued,
    Running,
    Done(String),
    Failed(String),
}

pub struct Job {
    pub label: String,
    pub task: Option<Task>,
    pub state: JobState,
}

/// The transfer under way, and the call it waits on.
#[derive(Default)]
enum Running {
    #[default]
    Idle,
    Getting(usize, Fetch<FileData>),
    Putting(usize, Fetch<Stored>),
    Moving(usize, Fetch<Value>),
    Making(usize, Fetch<Value>),
    /// The server folder an `ExportFolder` copies, and the folder of this
    /// computer made for it.
    Listing(usize, Fetch<Vec<FileEntry>>, PathBuf),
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

/// Result sent back from a background parallel import worker.
struct ImportDone {
    index: usize,
    params: Value,
    outcome: Result<Stored, String>,
    dest: Place,
}

/// Background parallel uploader for `Task::Import` jobs.
struct ImportPool {
    tx: std::sync::mpsc::Sender<ImportFile>,
    rx: std::sync::mpsc::Receiver<ImportDone>,
    in_flight: usize,
    last_relist: std::time::Instant,
    dirty_dests: Vec<Place>,
}

/// A file waiting to be imported: its task, where it is on this computer,
/// and the volume and folder it goes to.
type ImportFile = (usize, PathBuf, String, String);

const IMPORT_WORKERS: usize = 6;
const IMPORT_BATCH_MAX_ITEMS: usize = 16;
const IMPORT_BATCH_MAX_RAW: u64 = 4 << 20;
const IMPORT_SINGLE_THRESHOLD: u64 = 2 << 20;

impl ImportPool {
    fn spawn(endpoint: crate::client::Endpoint, wake: crate::fleet::Waker) -> ImportPool {
        let (job_tx, job_rx) = std::sync::mpsc::channel::<ImportFile>();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<ImportDone>();
        let shared_rx = std::sync::Arc::new(std::sync::Mutex::new(job_rx));
        for n in 0..IMPORT_WORKERS {
            let rx = shared_rx.clone();
            let tx = done_tx.clone();
            let ep = endpoint.clone();
            let w = wake.clone();
            let _ = std::thread::Builder::new().name(format!("fs-import-{n}")).spawn(move || {
                let mut client = crate::client::Client::new(ep);
                while let Some((batch, large)) = take_batch(&rx) {
                    send_import_batch(&mut client, &batch, &tx, &w);
                    send_import_batch(&mut client, &large, &tx, &w);
                }
            });
        }
        ImportPool {
            tx: job_tx,
            rx: done_rx,
            in_flight: 0,
            last_relist: std::time::Instant::now(),
            dirty_dests: Vec::new(),
        }
    }
}

/// The next files to send in one request, and a file too large to join
/// them, sent after; None when there will be no more.  Waits for a first
/// file and takes only what is queued behind it, all under one lock: a
/// worker that let go of the lock between files would wait for the queue
/// behind an idle worker, which holds it until another file comes.
fn take_batch(queue: &std::sync::Mutex<std::sync::mpsc::Receiver<ImportFile>>) -> Option<(Vec<ImportFile>, Vec<ImportFile>)> {
    let size = |f: &ImportFile| std::fs::metadata(&f.1).map_or(0, |m| m.len());
    let queue = queue.lock().ok()?;
    let first = queue.recv().ok()?;
    let mut total = size(&first);
    let mut batch = vec![first];
    while total <= IMPORT_SINGLE_THRESHOLD && batch.len() < IMPORT_BATCH_MAX_ITEMS {
        let Ok(next) = queue.try_recv() else { break };
        let bytes = size(&next);
        if bytes > IMPORT_SINGLE_THRESHOLD || total + bytes > IMPORT_BATCH_MAX_RAW {
            return Some((batch, vec![next]));
        }
        total += bytes;
        batch.push(next);
    }
    Some((batch, Vec::new()))
}

fn send_import_batch(
    client: &mut crate::client::Client,
    batch: &[ImportFile],
    tx: &std::sync::mpsc::Sender<ImportDone>,
    wake: &crate::fleet::Waker,
) {
    let mut ready: Vec<(usize, Value, Place)> = Vec::with_capacity(batch.len());
    for (index, file, volume, folder) in batch {
        let dest = Place::Server {
            volume: volume.clone(),
            path: folder.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect(),
        };
        match kit::read_file(file) {
            Ok(bytes) => {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let params = import_params(volume, folder, &name, &bytes);
                ready.push((*index, params, dest));
            }
            Err(e) => {
                let _ = tx.send(ImportDone { index: *index, params: Value::Null, outcome: Err(e), dest });
                (wake)();
            }
        }
    }
    if ready.is_empty() {
        return;
    }
    if ready.len() == 1 {
        if let Some((index, params, dest)) = ready.pop() {
            let log_params = crate::fleet::redact(&params);
            let outcome = client
                .call("fs.file.put", params)
                .map_err(|e| e.to_string())
                .and_then(|v| crate::model::parse::<Stored>("fs.file.put", v));
            let _ = tx.send(ImportDone { index, params: log_params, outcome, dest });
            (wake)();
        }
        return;
    }
    let calls: Vec<(&str, Value)> = ready.iter().map(|(_, p, _)| ("fs.file.put", p.clone())).collect();
    match client.batch(&calls) {
        Ok(answers) => {
            for ((index, params, dest), ans) in ready.into_iter().zip(answers) {
                let log_params = crate::fleet::redact(&params);
                let outcome = ans
                    .map_err(|e| e.to_string())
                    .and_then(|v| crate::model::parse::<Stored>("fs.file.put", v));
                let _ = tx.send(ImportDone { index, params: log_params, outcome, dest });
            }
        }
        Err(e) => {
            let msg = e.to_string();
            for (index, params, dest) in ready {
                let _ = tx.send(ImportDone { index, params: crate::fleet::redact(&params), outcome: Err(msg.clone()), dest });
            }
        }
    }
    (wake)();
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
    /// How files leave the server for this computer.
    export: FileFormat,
    filter: String,
    inspector: bool,
    activity: bool,
    pub jobs: Vec<Job>,
    running: Running,
    imports: Option<ImportPool>,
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
    pane_rects: [egui::Rect; 2],
}

impl Default for State {
    fn default() -> State {
        let start = kit::downloads().unwrap_or_else(home);
        State {
            left: Pane::new(Place::Host(start)),
            right: Pane::new(Place::Server { volume: String::new(), path: Vec::new() }),
            focus: Side::Right,
            split: 0.5,
            export: FileFormat::Raw,
            filter: String::new(),
            inspector: true,
            activity: false,
            jobs: Vec::new(),
            running: Running::Idle,
            imports: None,
            inspecting: None,
            new_folder: None,
            deleting: None,
            clipboard: None,
            reread: false,
            dropped_on_folder: false,
            pane_rects: [egui::Rect::NOTHING; 2],
        }
    }
}

impl State {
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
        if matches!(to, Place::Server { ref path, .. } if path.is_empty()) {
            self.pane_mut(notify_side.other()).error = Some(t!("browse-open-a-drawer"));
            return;
        }
        for item in items {
            let planned = if cut {
                plan_move(&source, &to, &item)
            } else {
                plan(&source, &to, &item, self.export)
            };
            match planned {
                Ok((label, task)) => self.jobs.push(Job { label, task: Some(task), state: JobState::Queued }),
                Err((label, why)) => self.jobs.push(Job { label, task: None, state: JobState::Failed(why) }),
            }
        }
    }

    /// Queue files dropped on the window from this computer into a pane.
    fn take_in(&mut self, side: Side, files: Vec<PathBuf>) {
        let to = self.pane(side).place.clone();
        for file in files {
            let Some(item) = host_item(&file) else { continue };
            let source = Place::Host(file.parent().map(Path::to_path_buf).unwrap_or_default());
            if matches!(to, Place::Server { ref path, .. } if path.is_empty()) {
                self.pane_mut(side).error = Some(t!("browse-open-a-drawer"));
                return;
            }
            match plan(&source, &to, &item, self.export) {
                Ok((label, task)) => self.jobs.push(Job { label, task: Some(task), state: JobState::Queued }),
                Err((label, why)) => self.jobs.push(Job { label, task: None, state: JobState::Failed(why) }),
            }
        }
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

    fn finish(&mut self, n: usize, state: JobState) {
        if let Some(j) = self.jobs.get_mut(n) {
            j.state = state;
        }
    }
}

/// Split a trailing `!1`..`!65534` version suffix from an imported filename.
pub fn split_version_suffix(name: &str) -> (&str, Option<u16>) {
    let Some((base, ver)) = name.rsplit_once('!') else { return (name, None) };
    if base.is_empty() || ver.is_empty() || !ver.bytes().all(|b| b.is_ascii_digit()) {
        return (name, None);
    }
    match ver.parse::<u16>() {
        Ok(v) if (1..=65534).contains(&v) => (base, Some(v)),
        _ => (name, None),
    }
}

/// The transfer that moves `item` from `source` into `to`.
pub fn plan_move(source: &Place, to: &Place, item: &Item) -> Result<(String, Task), (String, String)> {
    match (source, to, &item.source) {
        (Place::Host(_), Place::Host(into), Source::Host(file)) => {
            Ok((t!("browse-job-move", name = item.name), Task::MoveLocal { from: file.clone(), into: into.clone() }))
        }
        (Place::Server { volume, path }, Place::Server { volume: to_volume, path: to_path }, Source::Server(_)) => {
            if to_path.is_empty() {
                return Err((t!("browse-job-move", name = item.name), t!("browse-open-a-drawer")));
            }
            Ok((
                t!("browse-job-move-to", name = item.name, folder = to_path.join(" › ")),
                Task::Move {
                    volume: volume.clone(),
                    path: server_path(path, &item.key),
                    to_volume: to_volume.clone(),
                    to_path: to_path.join("/"),
                },
            ))
        }
        _ => Err((t!("browse-job-move", name = item.name), t!("browse-move-same-side"))),
    }
}

/// The transfer that copies `item` from `source` into `to`, with its label
/// for Activity; or the label and why it cannot be done.
pub fn plan(source: &Place, to: &Place, item: &Item, export: FileFormat) -> Result<(String, Task), (String, String)> {
    match (source, to, &item.source) {
        (Place::Host(_), Place::Host(into), Source::Host(file)) => {
            Ok((t!("browse-job-copy", name = item.name), Task::Local { file: file.clone(), into: into.clone() }))
        }
        (Place::Host(_), Place::Server { volume, path }, Source::Host(file)) => {
            let label = t!("browse-job-copy-to", name = item.name, folder = path.join(" › "));
            let (volume, folder) = (volume.clone(), path.join("/"));
            Ok((label, if item.folder { Task::Folder { dir: file.clone(), volume, folder } } else { Task::Import { file: file.clone(), volume, folder } }))
        }
        (Place::Server { volume, path }, Place::Host(into), Source::Server(_)) if item.application() && export == FileFormat::Raw => {
            Ok((t!("browse-job-save-as-folder", name = item.name), Task::ExportFolder { volume: volume.clone(), path: server_path(path, &item.key), name: item.name.clone(), into: into.clone() }))
        }
        (Place::Server { volume, path }, Place::Host(into), Source::Server(_)) => {
            let format = if item.folder { FileFormat::Pcfa } else { export };
            let label = match format {
                FileFormat::Raw => t!("browse-job-save", name = item.name),
                FileFormat::Pcfa => t!("browse-job-save-as-pcfa", name = item.name),
            };
            Ok((label, Task::Export { volume: volume.clone(), path: server_path(path, &item.key), format, into: into.clone() }))
        }
        (Place::Server { volume, path }, Place::Server { volume: to_volume, path: to_path }, Source::Server(_)) => {
            Ok((t!("browse-job-copy-to", name = item.name, folder = to_path.join(" › ")), Task::Copy { volume: volume.clone(), path: server_path(path, &item.key), to_volume: to_volume.clone(), folder: to_path.join("/") }))
        }
        (Place::Host(_), _, Source::Server(_)) | (Place::Server { .. }, _, Source::Host(_)) => Err((t!("browse-job-copy", name = item.name), t!("browse-not-in-its-pane"))),
    }
}

/// `fs.file.put`'s parameters for a file of this computer: PCFA when it
/// carries the NSInterop seal, else plain under its own name (stripping
/// trailing `!n` into the explicit `version` field), with the type
/// GlobalView gives its suffix.
pub fn import_params(volume: &str, folder: &str, name: &str, bytes: &[u8]) -> Value {
    let format = FileFormat::sniff(bytes);
    let mut p = json!({"volume": volume, "path": folder, "format": format.api(), "data": crate::base64::encode(bytes)});
    if let (FileFormat::Raw, Some(o)) = (format, p.as_object_mut()) {
        let (base, version) = split_version_suffix(name);
        o.insert("name".into(), json!(base));
        if let Some(v) = version {
            o.insert("version".into(), json!(v));
        }
        if let Some(t) = file_types::for_file_name(base) {
            o.insert("type".into(), json!(t));
        }
    }
    p
}

/// What a finished store says in Activity.
fn stored_text(s: &Stored) -> String {
    let text = if s.items > 1 { t!("browse-stored-entries", name = s.name, version = s.version, count = s.items) } else { t!("browse-stored", name = s.name, version = s.version) };
    match &s.not_kept {
        Some(note) => t!("browse-stored-note", stored = text, note = note),
        None => text,
    }
}

/// Drain parallel import completions and dispatch queued `Task::Import` jobs
/// to the background worker pool.
fn pump_imports(here: &mut Here, st: &mut State) {
    let mut finished_any = false;
    let mut completed: Vec<ImportDone> = Vec::new();
    if let Some(pool) = &mut st.imports {
        while let Ok(done) = pool.rx.try_recv() {
            pool.in_flight = pool.in_flight.saturating_sub(1);
            completed.push(done);
        }
    }
    for done in completed {
        finished_any = true;
        let act_outcome = done.outcome.as_ref().map(|_| ()).map_err(Clone::clone);
        here.conn.record_activity("fs.file.put", &done.params, act_outcome);
        let state = match done.outcome {
            Ok(s) => JobState::Done(stored_text(&s)),
            Err(e) => JobState::Failed(e),
        };
        st.finish(done.index, state);
        if let Some(pool) = &mut st.imports {
            if !pool.dirty_dests.contains(&done.dest) {
                pool.dirty_dests.push(done.dest);
            }
        }
    }
    // Dispatch every queued Import job immediately to the background worker pool.
    let to_send: Vec<(usize, PathBuf, String, String)> = st
        .jobs
        .iter()
        .enumerate()
        .filter(|(_, j)| j.state == JobState::Queued)
        .filter_map(|(n, j)| match &j.task {
            Some(Task::Import { file, volume, folder }) => Some((n, file.clone(), volume.clone(), folder.clone())),
            _ => None,
        })
        .collect();
    if !to_send.is_empty() {
        if st.imports.is_none() {
            st.imports = Some(ImportPool::spawn(here.conn.endpoint.clone(), here.conn.wake()));
        }
        if let Some(pool) = &mut st.imports {
            for item in to_send {
                let idx = item.0;
                if pool.tx.send(item).is_ok() {
                    pool.in_flight += 1;
                    if let Some(j) = st.jobs.get_mut(idx) {
                        j.state = JobState::Running;
                    }
                }
            }
        }
    }
    // Relist destinations at most every 400 ms during active import, and once
    // (plus refresh) when the import pool finishes.
    let (should_relist, pool_idle) = match &st.imports {
        Some(pool) => {
            let idle = pool.in_flight == 0;
            let relist = !pool.dirty_dests.is_empty() && (idle || pool.last_relist.elapsed() >= Duration::from_millis(400));
            (relist, idle && finished_any)
        }
        None => (false, false),
    };
    if should_relist {
        let dests = if let Some(pool) = &mut st.imports {
            pool.last_relist = std::time::Instant::now();
            std::mem::take(&mut pool.dirty_dests)
        } else {
            Vec::new()
        };
        for d in &dests {
            st.relist(d);
        }
    }
    if pool_idle {
        st.imports = None;
        here.conn.refresh();
    }
}

/// Move the transfers on: take what the server answered, start the next.
fn pump(here: &mut Here, st: &mut State) {
    pump_imports(here, st);
    match std::mem::take(&mut st.running) {
        Running::Idle => start_next(here, st),
        Running::Getting(n, mut f) => {
            if !f.poll(here.conn) {
                st.running = Running::Getting(n, f);
                return;
            }
            let task = st.jobs.get(n).and_then(|j| j.task.clone());
            match (f.value.take(), task) {
                (Some(Ok(data)), Some(Task::Export { into, .. })) => {
                    let done = kit::save_in(&into, &data.file_name(), &data.data).map(|p| t!("browse-saved-as", file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    st.finish(n, done.map_or_else(JobState::Failed, JobState::Done));
                    st.relist(&Place::Host(into));
                }
                (Some(Ok(data)), Some(Task::Copy { to_volume, folder, .. })) => {
                    let mut put = Fetch::default();
                    put.change(here.conn, "fs.file.put", json!({"volume": to_volume, "path": folder, "format": FileFormat::Pcfa.api(), "data": data.data}));
                    st.running = Running::Putting(n, put);
                }
                (Some(Err(e)), _) => st.finish(n, JobState::Failed(e)),
                (Some(Ok(_)) | None, Some(Task::Import { .. } | Task::Local { .. } | Task::MoveLocal { .. } | Task::Move { .. } | Task::Folder { .. } | Task::ExportFolder { .. }) | None) | (None, Some(Task::Export { .. } | Task::Copy { .. })) => st.finish(n, JobState::Failed(t!("browse-no-answer"))),
            }
        }
        Running::Putting(n, mut f) => {
            if !f.poll(here.conn) {
                st.running = Running::Putting(n, f);
                return;
            }
            let state = match f.value.take() {
                Some(Ok(s)) => JobState::Done(stored_text(&s)),
                Some(Err(e)) => JobState::Failed(e),
                None => JobState::Failed(t!("browse-no-answer")),
            };
            st.finish(n, state);
            let task = st.jobs.get(n).and_then(|j| j.task.clone());
            if let Some(Task::Import { volume, folder, .. } | Task::Copy { to_volume: volume, folder, .. }) = task {
                st.relist(&Place::Server { volume, path: folder.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect() });
            }
        }
        Running::Moving(n, mut f) => {
            if !f.poll(here.conn) {
                st.running = Running::Moving(n, f);
                return;
            }
            let task = st.jobs.get(n).and_then(|j| j.task.clone());
            let state = match f.value.take() {
                Some(Ok(v)) => {
                    let name = v.get("name").and_then(Value::as_str).unwrap_or("");
                    JobState::Done(t!("browse-moved", name = name))
                }
                Some(Err(e)) => JobState::Failed(e),
                None => JobState::Failed(t!("browse-no-answer")),
            };
            st.finish(n, state);
            if let Some(Task::Move { volume, path, to_volume, to_path }) = task {
                let mut src_parts: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect();
                let _ = src_parts.pop();
                st.relist(&Place::Server { volume, path: src_parts });
                st.relist(&Place::Server { volume: to_volume, path: to_path.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect() });
                st.reread = true;
            }
        }
        Running::Listing(n, mut f, made) => {
            if !f.poll(here.conn) {
                st.running = Running::Listing(n, f, made);
                return;
            }
            let task = st.jobs.get(n).and_then(|j| j.task.clone());
            let Some(Task::ExportFolder { volume, path, into, .. }) = task else { return };
            let name = made.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match f.value.take() {
                Some(Ok(entries)) => {
                    for e in &entries {
                        let inside = format!("{path}/{}", e.path_name());
                        let task = if e.is_directory {
                            Task::ExportFolder { volume: volume.clone(), path: inside, name: e.name.clone(), into: made.clone() }
                        } else {
                            Task::Export { volume: volume.clone(), path: inside, format: FileFormat::Raw, into: made.clone() }
                        };
                        st.jobs.push(Job { label: t!("browse-job-save", name = e.name), task: Some(task), state: JobState::Queued });
                    }
                    st.finish(n, JobState::Done(match entries.len() {
                        0 => t!("browse-made-folder-empty", name = name),
                        k => t!("browse-made-folder-queued", name = name, count = k),
                    }));
                }
                Some(Err(e)) => st.finish(n, JobState::Failed(e)),
                None => st.finish(n, JobState::Failed(t!("browse-no-answer"))),
            }
            st.relist(&Place::Host(into));
        }
        Running::Making(n, mut f) => {
            if !f.poll(here.conn) {
                st.running = Running::Making(n, f);
                return;
            }
            let task = st.jobs.get(n).and_then(|j| j.task.clone());
            let Some(Task::Folder { dir, volume, folder }) = task else { return };
            match f.value.take() {
                Some(Ok(made)) => {
                    let name = made.get("name").and_then(Value::as_str).map_or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), str::to_string);
                    let inside = format!("{folder}/{name}");
                    let queued = queue_folder(st, &dir, &volume, &inside);
                    st.finish(n, match queued {
                        Ok(0) => JobState::Done(t!("browse-made-folder-empty", name = name)),
                        Ok(k) => JobState::Done(t!("browse-made-folder-queued", name = name, count = k)),
                        Err(e) => JobState::Failed(e),
                    });
                    st.relist(&Place::Server { volume, path: folder.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect() });
                }
                Some(Err(e)) => st.finish(n, JobState::Failed(e)),
                None => st.finish(n, JobState::Failed(t!("browse-no-answer"))),
            }
        }
    }
}

fn start_next(here: &mut Here, st: &mut State) {
    let Some(n) = st.jobs.iter().position(|j| j.state == JobState::Queued && !matches!(j.task, Some(Task::Import { .. }))) else { return };
    let Some(task) = st.jobs.get(n).and_then(|j| j.task.clone()) else { return };
    st.finish(n, JobState::Running);
    match task {
        Task::Import { .. } => {}
        Task::Export { volume, path, format, .. } => {
            let mut get = Fetch::default();
            get.request(here.conn, "fs.file.get", json!({"volume": volume, "path": path, "format": format.api()}));
            st.running = Running::Getting(n, get);
        }
        Task::Copy { volume, path, .. } => {
            let mut get = Fetch::default();
            get.request(here.conn, "fs.file.get", json!({"volume": volume, "path": path, "format": FileFormat::Pcfa.api()}));
            st.running = Running::Getting(n, get);
        }
        Task::Move { volume, path, to_volume, to_path } => {
            let mut mv = Fetch::default();
            mv.change(here.conn, "fs.file.move", json!({"volume": volume, "path": path, "toVolume": to_volume, "toPath": to_path}));
            st.running = Running::Moving(n, mv);
        }
        Task::Local { file, into } => {
            let done = copy_local(&file, &into).map(|p| t!("browse-saved-as", file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            st.finish(n, done.map_or_else(JobState::Failed, JobState::Done));
            st.relist(&Place::Host(into));
        }
        Task::MoveLocal { from, into } => {
            let parent = from.parent().map(Path::to_path_buf);
            let done = move_local(&from, &into).map(|p| t!("browse-moved", name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            st.finish(n, done.map_or_else(JobState::Failed, JobState::Done));
            if let Some(p) = parent {
                st.relist(&Place::Host(p));
            }
            st.relist(&Place::Host(into));
        }
        Task::ExportFolder { volume, path, name, into } => match make_dir(&into, &name) {
            Ok(made) => {
                let mut list = Fetch::default();
                list.request(here.conn, "fs.browse", json!({"volume": volume, "path": path}));
                st.running = Running::Listing(n, list, made);
            }
            Err(e) => st.finish(n, JobState::Failed(e)),
        },
        Task::Folder { dir, volume, folder } => {
            let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut make = Fetch::default();
            make.change(here.conn, "fs.folder.add", json!({"volume": volume, "path": folder, "name": name}));
            st.running = Running::Making(n, make);
        }
    }
}

/// Move a file or folder of this computer into the folder `into`.
pub fn move_local(from: &Path, into: &Path) -> Result<PathBuf, String> {
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if from.is_dir() && into.starts_with(from) {
        return Err(t!("browse-copy-into-itself", name = name));
    }
    if from.parent() == Some(into) {
        return Ok(from.to_path_buf());
    }
    let dst = into.join(&name);
    match std::fs::rename(from, &dst) {
        Ok(()) => Ok(dst),
        Err(_) => {
            let copied = copy_local(from, into)?;
            let r = if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) };
            r.map_err(|e| t!("browse-not-deleted", name = name, error = e.to_string()))?;
            Ok(copied)
        }
    }
}

/// Queue what is in the folder `dir` of this computer into the server
/// folder `folder`, which was just made for it; how many entries.
fn queue_folder(st: &mut State, dir: &Path, volume: &str, folder: &str) -> Result<usize, String> {
    let mut entries = list_host(dir)?;
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let to = Place::Server { volume: volume.to_string(), path: folder.split('/').map(str::to_string).collect() };
    let source = Place::Host(dir.to_path_buf());
    for item in &entries {
        match plan(&source, &to, item, FileFormat::Raw) {
            Ok((label, task)) => st.jobs.push(Job { label, task: Some(task), state: JobState::Queued }),
            Err((label, why)) => st.jobs.push(Job { label, task: None, state: JobState::Failed(why) }),
        }
    }
    Ok(entries.len())
}

/// Copy a file or a folder of this computer into the folder `into`, under
/// its own name or "name (1)" and on; where it went.
pub fn copy_local(from: &Path, into: &Path) -> Result<PathBuf, String> {
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !from.is_dir() {
        let (path, mut out) = kit::create_new(into, &name)?;
        let mut input = std::fs::File::open(from).map_err(|e| t!("browse-cannot-read", path = from.display().to_string(), error = e.to_string()))?;
        std::io::copy(&mut input, &mut out).map_err(|e| t!("browse-copy-not-written", error = e.to_string()))?;
        return Ok(path);
    }
    if into.starts_with(from) {
        return Err(t!("browse-copy-into-itself", name = name));
    }
    let made = make_dir(into, &name)?;
    let entries = std::fs::read_dir(from).map_err(|e| t!("browse-cannot-read", path = from.display().to_string(), error = e.to_string()))?;
    for e in entries.filter_map(Result::ok) {
        copy_local(&e.path(), &made)?;
    }
    Ok(made)
}

/// Make the folder `name` in `into`, or "name (1)" and on when it is
/// taken; where it was made.
fn make_dir(into: &Path, name: &str) -> Result<PathBuf, String> {
    (0..1000)
        .map(|n| into.join(if n == 0 { name.to_string() } else { format!("{name} ({n})") }))
        .find_map(|p| match std::fs::create_dir(&p) {
            Ok(()) => Some(Ok(p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
            Err(e) => Some(Err(t!("browse-folder-not-made", path = into.display().to_string(), error = e.to_string()))),
        })
        .unwrap_or_else(|| Err(t!("browse-too-many-copies", name = name, path = into.display().to_string())))
}

/// Delete entries of this computer: files, and folders with everything in
/// them. What could not be deleted, and why.
pub fn remove_local(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match &i.source {
            Source::Host(p) => {
                let r = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                r.err().map(|e| t!("browse-not-deleted", name = i.name, error = e.to_string()))
            }
            Source::Server(_) => None,
        })
        .collect()
}

fn job_progress(job: &Job) -> String {
    t!("browse-job-progress", job = job.label)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    match here.allowed("fs.browse") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, kit::Subject::Files, other),
    }
    // A pane on a volume that is gone goes to the first one there is.
    for side in Side::BOTH {
        let pane = st.pane_mut(side);
        if let Place::Server { volume, .. } = &pane.place {
            if !volumes.iter().any(|v| &v.name == volume) {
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
            let params = json!({"volume": volume, "path": path.join("/")});
            pane.list.keep_fresh(here.conn, "fs.browse", params, Duration::from_secs(10));
        }
        pane.drop_gone();
    }
    handle_shortcuts(ui.ctx(), st);
    pump(here, st);
    let import_active = st.imports.as_ref().is_some_and(|p| p.in_flight > 0);
    if import_active || st.jobs.iter().any(|j| matches!(j.state, JobState::Queued | JobState::Running)) {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    let whole = ui.available_rect_before_wrap();
    ui.allocate_rect(whole, egui::Sense::hover());
    let v = ui.visuals().clone();
    ui.painter().rect(whole, style::GROUP_RADIUS, v.panel_fill, style::line(&v), egui::StrokeKind::Inside);
    let toolbar_h = style::CONTROL + 16.;
    let status_h = style::CONTROL + 4.;
    let toolbar = egui::Rect::from_min_max(whole.min, egui::pos2(whole.right(), whole.top() + toolbar_h));
    let status = egui::Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - status_h), whole.max);
    let side_w = if st.inspector || st.activity { 240.0_f32.min(whole.width() * 0.35) } else { 0. };
    let middle = egui::Rect::from_min_max(egui::pos2(whole.left(), toolbar.bottom()), egui::pos2(whole.right() - side_w, status.top()));
    let side = egui::Rect::from_min_max(egui::pos2(middle.right(), toolbar.bottom()), egui::pos2(whole.right(), status.top()));
    ui.painter().hline(whole.x_range(), toolbar.bottom(), style::line(&v));
    ui.painter().hline(whole.x_range(), status.top(), style::line(&v));
    if side_w > 0. {
        ui.painter().vline(side.left(), side.y_range(), style::line(&v));
    }
    let mut child = |rect: egui::Rect, id: &str, layout: egui::Layout| {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("browse", id)).max_rect(rect).layout(layout));
        c.set_clip_rect(rect.intersect(ui.clip_rect()));
        c
    };
    let mut bar = child(toolbar.shrink2(egui::vec2(style::PAD, 8.)), "toolbar", egui::Layout::left_to_right(egui::Align::Center));
    toolbar_ui(&mut bar, st);
    let mut panes = child(middle, "panes", egui::Layout::top_down(egui::Align::Min));
    panes_split(&mut panes, here, st, volumes);
    if side_w > 0. {
        let mut s = child(side.shrink2(egui::vec2(style::PAD, 6.)), "side", egui::Layout::top_down(egui::Align::Min));
        side_panel(&mut s, here, st);
    }
    let mut line = child(status.shrink2(egui::vec2(style::PAD, 0.)), "status", egui::Layout::left_to_right(egui::Align::Center));
    status_line(&mut line, st);
    draw_drag_tooltip(ui.ctx());
    dropped_files(ui.ctx(), st);
    new_folder_dialog(ui.ctx(), here, st);
    delete_dialog(ui.ctx(), st);
}

type Dragged = (Side, Vec<String>);

fn handle_shortcuts(ctx: &egui::Context, st: &mut State) {
    if ctx.egui_wants_keyboard_input() || st.new_folder.is_some() || st.deleting.is_some() {
        return;
    }
    // The window turns Ctrl or Cmd with C, X and V into these events.
    let (mut sel_all, mut copy, mut cut, mut pasted) = (false, false, false, None);
    ctx.input(|i| {
        for ev in &i.events {
            // The key's own modifiers: they may be up again by the frame's end.
            sel_all |= matches!(ev, egui::Event::Key { key: egui::Key::A, pressed: true, modifiers, .. } if modifiers.command);
            copy |= matches!(ev, egui::Event::Copy);
            cut |= matches!(ev, egui::Event::Cut);
            if let egui::Event::Paste(text) = ev {
                pasted = Some(text.clone());
            }
        }
    });
    let side = st.focus;
    if sel_all {
        let keys: BTreeSet<String> = st.visible(side).into_iter().map(|i| i.key).collect();
        let pane = st.pane_mut(side);
        pane.selected = keys;
        pane.anchor = None;
    }
    if copy || cut {
        copy_selected(ctx, st, side, cut);
    }
    if pasted.is_some_and(|text| st.clipboard.as_ref().is_some_and(|cb| cb.is(&text))) {
        paste_clipboard(st, side);
    }
}

/// Copy or cut the files chosen in a pane.  Drawers cannot be cut.
fn copy_selected(ctx: &egui::Context, st: &mut State, side: Side, cut: bool) {
    let items = st.selected_items(side);
    let source = st.pane(side).place.clone();
    let drawers = matches!(source, Place::Server { ref path, .. } if path.is_empty());
    if items.is_empty() || (cut && drawers) {
        return;
    }
    let clipboard = Clipboard { source, items, cut };
    ctx.copy_text(clipboard.text());
    st.clipboard = Some(clipboard);
}

fn paste_clipboard(st: &mut State, side: Side) {
    let Some(cb) = st.clipboard.clone() else { return };
    let to = st.pane(side).place.clone();
    if matches!(to, Place::Server { ref path, .. } if path.is_empty()) {
        st.pane_mut(side).error = Some(t!("browse-open-a-drawer"));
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
        t!("browse-selection", kind = "items", count = count)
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

fn toolbar_ui(ui: &mut egui::Ui, st: &mut State) {
    ui.label(t!("browse-save-as"));
    let name = |f: FileFormat| match f {
        FileFormat::Raw => t!("browse-format-plain"),
        FileFormat::Pcfa => t!("browse-format-pcfa"),
    };
    egui::ComboBox::from_id_salt("browse-export").width(190.).selected_text(name(st.export)).show_ui(ui, |ui| {
        for f in [FileFormat::Raw, FileFormat::Pcfa] {
            ui.selectable_value(&mut st.export, f, name(f));
        }
    })
    .response
    .on_hover_text(t!("browse-format-hint"));
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        if widgets::icon_button(ui, Icon::Info, st.inspector, &t!("browse-inspector")).clicked() {
            st.inspector = !st.inspector;
        }
        let running = st.jobs.iter().filter(|j| j.state == JobState::Running).count();
        let waiting = st.jobs.iter().filter(|j| j.state == JobState::Queued).count();
        let hint = match (running, waiting) {
            (0, 0) => t!("browse-activity"),
            (r, 0) => t!("browse-activity-running", running = r),
            (r, w) => t!("browse-activity-running-waiting", running = r, waiting = w),
        };
        if widgets::icon_button(ui, Icon::Activity, st.activity, &hint).clicked() {
            st.activity = !st.activity;
        }
        ui.add_space(style::GAP);
        let field = ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(t!("browse-filter")).margin(egui::Margin { left: 26, right: 6, top: 4, bottom: 4 }).desired_width(170.));
        icons::paint(ui.painter(), Icon::Search, field.rect.left_center() + egui::vec2(13., 0.), 13., style::secondary(ui.visuals()));
    });
}

fn status_line(ui: &mut egui::Ui, st: &State) {
    let current = st.jobs.iter().rev().find(|j| j.state == JobState::Running);
    match current {
        Some(job) => {
            ui.spinner();
            ui.label(job_progress(job));
            let waiting = st.jobs.iter().filter(|j| j.state == JobState::Queued).count();
            if waiting > 0 {
                widgets::quiet(ui, t!("browse-more-waiting", count = waiting));
            }
        }
        None => {
            let pane = st.pane(st.focus);
            let n = st.visible(st.focus).len();
            widgets::quiet(ui, match pane.selected.len() {
                0 => t!("browse-status-items", count = n),
                s => t!("browse-status-selected", selected = s, count = n),
            });
        }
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
    let halves = [egui::Rect::from_min_max(rect.min, egui::pos2(divider.left(), rect.bottom())), egui::Rect::from_min_max(egui::pos2(divider.right(), rect.top()), rect.max)];
    // The pane with the focus (the one the status line and the Inspector
    // speak of) is lit as a page; the other keeps the tone around it.
    let lit = egui::Rect::from_x_y_ranges(
        match st.focus {
            Side::Left => rect.left()..=divider.center().x,
            Side::Right => divider.center().x..=rect.right(),
        },
        rect.y_range(),
    );
    ui.painter().rect_filled(lit.shrink(1.), 0, style::page_fill(ui.visuals()));
    ui.painter().vline(divider.center().x, rect.y_range(), stroke);
    st.pane_rects = halves;
    for (side, half) in Side::BOTH.into_iter().zip(halves) {
        let inner = half.shrink2(egui::vec2(8., 6.));
        let mut pane = ui.new_child(egui::UiBuilder::new().id_salt(("browse-pane", side)).max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        pane.set_clip_rect(half.intersect(ui.clip_rect()));
        pane_ui(&mut pane, here, st, side, volumes);
    }
}

fn pane_ui(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side, volumes: &[Volume]) {
    // The view controls at the right, then the favourites in the space
    // left, wrapping onto a second line in a narrow pane.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if widgets::icon_button(ui, Icon::Refresh, false, &t!("browse-refresh")).clicked() {
                st.pane_mut(side).relist();
            }
            let pane = st.pane_mut(side);
            if widgets::icon_button(ui, Icon::Grid, pane.view == View::Icons, &t!("browse-view-icons")).clicked() {
                pane.view = View::Icons;
            }
            if widgets::icon_button(ui, Icon::List, pane.view == View::List, &t!("browse-view-list")).clicked() {
                pane.view = View::List;
            }
            ui.add_space(6.);
            let icon = match side {
                Side::Left => Icon::ArrowRight,
                Side::Right => Icon::ArrowLeft,
            };
            let has_sel = !st.pane(side).selected.is_empty();
            let copy = ui.add_enabled_ui(has_sel, |ui| widgets::icon_text_button(ui, icon, &t!("browse-copy"), true, false));
            if copy.inner.on_hover_text(t!("browse-copy-hint")).clicked() {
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
                let r = widgets::icon_text_button(ui, Icon::Disk, &t!("browse-volumes"), false, false);
                egui::Popup::menu(&r).show(|ui| {
                    widgets::caption(ui, &t!("browse-volumes-on", server = here.conn.label));
                    for v in volumes {
                        if widgets::menu_item(ui, v.name.split(':').next().unwrap_or(&v.name), true).clicked() {
                            st.pane_mut(side).go(Place::Server { volume: v.name.clone(), path: Vec::new() });
                        }
                    }
                    if volumes.is_empty() {
                        widgets::menu_item(ui, t!("browse-no-volumes"), false);
                    }
                });
            });
        });
    });
    path_bar(ui, st, side);
    ui.add_space(2.);
    if let Some(e) = st.pane(side).error.clone() {
        ui.colored_label(ui.visuals().error_fg_color, e);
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
        if ui.add_enabled(folder.is_some() && here.may("fs.folder.add"), egui::Button::new(t!("browse-new-folder"))).clicked() {
            st.new_folder = Some(NewFolder { side, name: String::new() });
        }
        let can_paste = st.clipboard.is_some() && !matches!(st.pane(side).place, Place::Server { ref path, .. } if path.is_empty());
        if ui.add_enabled(can_paste, egui::Button::new(t!("browse-paste"))).clicked() {
            paste_clipboard(st, side);
        }
        if ui.button(t!("browse-refresh")).clicked() {
            st.pane_mut(side).relist();
        }
    });
    let frame = egui::Frame::new().fill(style::field_fill(ui.visuals())).stroke(style::field_stroke(ui.visuals())).corner_radius(style::RADIUS).inner_margin(4);
    let zone = frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        match st.pane(side).items() {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    widgets::quiet(ui, t!("browse-asking"));
                });
            }
            Some(Err(e)) => widgets::warning(ui, &e),
            Some(Ok(_)) => match st.pane(side).view {
                View::List => list_view(ui, here, st, side),
                View::Icons => icon_view(ui, here, st, side),
            },
        }
    });
    if !st.dropped_on_folder && zone.response.contains_pointer() && egui::DragAndDrop::payload::<Dragged>(ui.ctx()).is_some_and(|p| p.0 != side) {
        ui.painter().rect_stroke(zone.response.rect, style::RADIUS, egui::Stroke::new(2.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Inside);
    }
    if !st.dropped_on_folder {
        if let Some(payload) = zone.response.dnd_release_payload::<Dragged>() {
            let (from, keys) = (payload.0, payload.1.clone());
            if from != side {
                let source = st.pane(from).place.clone();
                let dest = st.pane(side).place.clone();
                let items: Vec<Item> = st.visible(from).into_iter().filter(|i| keys.contains(&i.key)).collect();
                let shift = ui.input(|i| i.modifiers.shift);
                let is_move = shift && matches!((&source, &dest), (Place::Host(_), Place::Host(_)) | (Place::Server { .. }, Place::Server { .. }));
                st.transfer_to(from, source, dest, items, is_move);
            }
        }
    }
}

/// The address bar, as in a desktop file browser: Up, then the place as a
/// row of folders. Each folder opens itself; on this computer the arrow
/// after it lists its subfolders. A click on the bar's empty part turns
/// it into a field for typing a path, Enter to go, Escape to leave it.
fn path_bar(ui: &mut egui::Ui, st: &mut State, side: Side) {
    let mut go: Option<Place> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let parent = st.pane(side).place.parent();
        let up = ui.add_enabled_ui(parent.is_some(), |ui| widgets::icon_button(ui, Icon::Up, false, &t!("browse-up")));
        if up.inner.clicked() {
            go = parent;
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
            let edit = inner.add(egui::TextEdit::singleline(text).frame(egui::Frame::NONE).desired_width(f32::INFINITY));
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            let (enter, escape) = inner.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if edit.lost_focus() {
                let typed = text.trim().to_string();
                let pane = st.pane_mut(side);
                pane.path_edit = None;
                if enter && !escape {
                    match typed_place(&place, &typed) {
                        Ok(p) => go = Some(p),
                        Err(e) => pane.error = Some(e),
                    }
                }
            }
            return;
        }
        let crumbs = crumbs(&place);
        let icon = match place {
            Place::Host(_) => Icon::Folder,
            Place::Server { .. } => Icon::Disk,
        };
        let (icon_rect, _) = inner.allocate_exact_size(egui::vec2(22., style::CONTROL), egui::Sense::hover());
        icons::paint(inner.painter(), icon, icon_rect.center(), 14., style::secondary(inner.visuals()));
        // Fit from the deepest folder outwards; the rest fold into «.
        let font = egui::TextStyle::Button.resolve(inner.style());
        let crumb_width = |name: &str| inner.painter().layout_no_wrap(name.to_owned(), font.clone(), egui::Color32::WHITE).size().x + 12. + 18.;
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
            let fold = crumb_button(&mut inner, "«", 18., false);
            egui::Popup::menu(&fold).show(|ui| {
                for (name, place) in crumbs.iter().take(first).rev() {
                    if widgets::menu_item(ui, name, true).clicked() {
                        go = Some(place.clone());
                    }
                }
            });
        }
        for (n, (name, target)) in crumbs.iter().enumerate().skip(first) {
            let btn = crumb_button(&mut inner, name, 0., false);
            let is_valid_dest = !matches!(target, Place::Server { path, .. } if path.is_empty());
            if is_valid_dest && btn.contains_pointer() && egui::DragAndDrop::payload::<Dragged>(inner.ctx()).is_some() {
                inner.painter().rect_stroke(btn.rect, style::RADIUS, egui::Stroke::new(1.5_f32, style::accent(inner.visuals())), egui::StrokeKind::Inside);
            }
            if is_valid_dest {
                if let Some(payload) = btn.dnd_release_payload::<Dragged>() {
                    let (from, keys) = (payload.0, payload.1.clone());
                    let source = st.pane(from).place.clone();
                    if source != *target {
                        let items: Vec<Item> = st.visible(from).into_iter().filter(|i| keys.contains(&i.key)).collect();
                        let is_move = !inner.input(|i| i.modifiers.alt) && matches!((&source, target), (Place::Host(_), Place::Host(_)) | (Place::Server { .. }, Place::Server { .. }));
                        st.transfer_to(from, source, target.clone(), items, is_move);
                        st.dropped_on_folder = true;
                    }
                }
            }
            if btn.clicked() {
                go = Some(target.clone());
            }
            // Subfolder lists are for this computer's folders only; a
            // volume's folders are only parted.
            let Place::Host(folder) = target else {
                if n + 1 < crumbs.len() {
                    inner.add_sized(egui::vec2(14., style::CONTROL), egui::Label::new(egui::RichText::new("›").color(style::secondary(inner.visuals()))));
                }
                continue;
            };
            let arrow = crumb_button(&mut inner, "›", 16., true);
            egui::Popup::menu(&arrow).show(|ui| {
                let folders = subfolders(folder);
                if folders.is_empty() {
                    widgets::menu_item(ui, t!("browse-no-folders"), false);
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
                Place::Server { path, .. } => path.join("/"),
            });
        }
    });
    if let Some(p) = go {
        st.pane_mut(side).go(p);
    }
}

/// The place as (name, place) pairs, outermost first.
fn crumbs(place: &Place) -> Vec<(String, Place)> {
    match place {
        Place::Host(path) => {
            let mut list: Vec<_> = path
                .ancestors()
                .map(|a| {
                    let name = a.file_name().map_or_else(|| if a == Path::new("/") { t!("browse-computer") } else { a.display().to_string() }, |n| n.to_string_lossy().into_owned());
                    (name, Place::Host(a.to_path_buf()))
                })
                .collect();
            list.reverse();
            list
        }
        Place::Server { volume, path } => {
            let mut list = vec![(volume.split(':').next().unwrap_or(volume).to_string(), Place::Server { volume: volume.clone(), path: Vec::new() })];
            for n in 1..=path.len() {
                let name = path.get(n - 1).cloned().unwrap_or_default();
                list.push((name, Place::Server { volume: volume.clone(), path: path.iter().take(n).cloned().collect() }));
            }
            list
        }
    }
}

/// The place a path typed in the address bar names: a folder of this
/// computer, or folders of the pane's volume ("Drawer/Folder").
pub fn typed_place(place: &Place, typed: &str) -> Result<Place, String> {
    match place {
        Place::Host(_) => {
            let p = PathBuf::from(typed);
            if p.is_dir() { Ok(Place::Host(p)) } else { Err(t!("browse-no-folder-at", path = typed)) }
        }
        Place::Server { volume, .. } => Ok(Place::Server { volume: volume.clone(), path: typed.split(['/', '>', '›']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect() }),
    }
}

fn crumb_button(ui: &mut egui::Ui, text: &str, min_width: f32, weak: bool) -> egui::Response {
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let size = egui::vec2((galley.size().x + 12.).max(min_width), style::CONTROL - 4.);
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

fn cell<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    ui.allocate_ui_with_layout(egui::vec2(width, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        add(ui)
    })
}

fn date_text(t: Option<i64>) -> String {
    t.map(|t| kit::stamp(t).chars().take(16).collect()).unwrap_or_default()
}

fn list_view(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side) {
    let items = st.visible(side);
    let spacing = 10.;
    let widths = {
        let pane = st.pane_mut(side);
        let [name, rest @ ..] = &mut pane.widths;
        if name.is_nan() {
            let others: f32 = rest.iter().sum();
            *name = (ui.available_width() - others - 4.5 * spacing).max(120.);
        }
        pane.widths
    };
    // Rows are chosen whole: their text is not for selecting.
    ui.style_mut().interaction.selectable_labels = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        for (n, ((column, label), width)) in COLUMNS.into_iter().zip(widths).enumerate() {
            let pane = st.pane_mut(side);
            let mark = (pane.sort.0 == column).then_some(pane.sort.1);
            let header = cell(ui, width, |ui| {
                ui.add_space(5.);
                let color = style::secondary(ui.visuals());
                ui.label(egui::RichText::new(crate::i18n::text(label, None)).small().color(color));
                // The sort's way, drawn: the fonts have no arrows.
                if let Some(ascending) = mark {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(8., 8.), egui::Sense::hover());
                    let c = rect.center();
                    let pts = if ascending { vec![c + egui::vec2(-3.5, 2.), c + egui::vec2(3.5, 2.), c + egui::vec2(0., -2.5)] } else { vec![c + egui::vec2(-3.5, -2.), c + egui::vec2(3.5, -2.), c + egui::vec2(0., 2.5)] };
                    ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
                }
            });
            let rect = header.response.rect.expand2(egui::vec2(2., 0.));
            let whole = ui.interact(rect, ui.scope_id().with(("browse-sort", side, n)), egui::Sense::click());
            if whole.clicked() {
                pane.sort = if pane.sort.0 == column { (column, !pane.sort.1) } else { (column, true) };
            }
            // The divider after each column: drag to resize.
            let x = header.response.rect.right() + spacing / 2.;
            let grip = egui::Rect::from_x_y_ranges(x - 3.0..=x + 3.0, header.response.rect.y_range());
            let grip = ui.interact(grip, ui.scope_id().with(("browse-column", side, n)), egui::Sense::drag());
            if grip.hovered() || grip.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            }
            if grip.dragged() {
                if let Some(w) = pane.widths.get_mut(n) {
                    *w = (*w + grip.drag_delta().x).max(24.);
                }
            }
            let stroke = if grip.hovered() || grip.dragged() { ui.visuals().widgets.hovered.bg_stroke } else { ui.visuals().widgets.noninteractive.bg_stroke };
            ui.painter().vline(x, header.response.rect.y_range().shrink(5.), stroke);
        }
    });
    ui.add_space(2.);
    let row_height = ui.spacing().interact_size.y;
    let right = ui.clip_rect().right();
    egui::ScrollArea::both().id_salt(("browse-list", side)).auto_shrink([false, false]).show_rows(ui, row_height, items.len(), |ui, rows| {
        for row in rows {
            let Some(item) = items.get(row) else { continue };
            let selected = st.pane(side).selected.contains(&item.key);
            let id = ui.scope_id().with(("browse-row", side, &item.key));
            let background = ui.painter().add(egui::Shape::Noop);
            let cut = is_cut(st, side, &item.key);
            let r = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                let [w0, rest @ ..] = widths;
                let first = cell(ui, w0, |ui| {
                    ui.add_space(4.);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                    let tint = if cut { style::secondary(ui.visuals()) } else { ui.visuals().text_color() };
                    icons::paint(ui.painter(), item_icon(item), rect.center(), 14., tint);
                    ui.label(egui::RichText::new(&item.name).color(tint));
                })
                .response
                .rect;
                let version = item.version.map_or_else(String::new, |v| v.to_string());
                let mut last = first;
                for (text, w) in [item.size.text(), item.kind.clone(), version, date_text(item.modified)].into_iter().zip(rest) {
                    last = cell(ui, w, |ui| widgets::quiet(ui, text)).response.rect;
                }
                first.union(last)
            });
            let rect = r.inner.expand2(egui::vec2(2., 0.));
            let response = ui.interact(rect, id, egui::Sense::click_and_drag());
            let whole = rect.with_max_x(rect.right().max(right));
            let shape = if selected {
                egui::Shape::rect_filled(whole, style::RADIUS, ui.visuals().selection.bg_fill)
            } else if response.hovered() {
                egui::Shape::rect_filled(whole, style::RADIUS, ui.visuals().widgets.hovered.weak_bg_fill)
            } else if row % 2 == 1 {
                egui::Shape::rect_filled(whole, 0, style::stripe(ui.visuals()))
            } else {
                egui::Shape::Noop
            };
            ui.painter().set(background, shape);
            item_response(ui, here, st, side, item, &response, whole);
        }
    });
    if items.is_empty() {
        ui.add_space(style::GAP);
        ui.horizontal(|ui| {
            ui.add_space(style::GAP);
            widgets::quiet(ui, if st.filter.trim().is_empty() { t!("browse-empty") } else { t!("browse-nothing-matches") });
        });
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
    egui::ScrollArea::vertical().id_salt(("browse-icons", side)).auto_shrink([false, false]).show_rows(ui, row_height, rows, |ui, range| {
        for row in range {
            ui.horizontal(|ui| {
                for item in items.iter().skip(row * columns).take(columns) {
                    let selected = st.pane(side).selected.contains(&item.key);
                    let cut = is_cut(st, side, &item.key);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, row_height), egui::Sense::hover());
                    let response = ui.interact(rect, ui.scope_id().with(("browse-cell", side, &item.key)), egui::Sense::click_and_drag());
                    let v = ui.visuals();
                    if selected {
                        ui.painter().rect_filled(rect, style::RADIUS, v.selection.bg_fill);
                    } else if response.hovered() {
                        ui.painter().rect_filled(rect, style::RADIUS, v.widgets.hovered.weak_bg_fill);
                    }
                    let tint = if cut { v.weak_text_color() } else { style::secondary(v) };
                    let text_col = if cut { style::secondary(v) } else { v.text_color() };
                    icons::paint(ui.painter(), item_icon(item), rect.center_top() + egui::vec2(0., 34.), 40., tint);
                    let galley = ui.painter().layout(item.name.clone(), egui::TextStyle::Body.resolve(ui.style()), text_col, size - 8.);
                    let at = egui::pos2(rect.center().x - galley.size().x / 2., rect.top() + 64.);
                    ui.painter().with_clip_rect(rect).galley(at, galley, text_col);
                    item_response(ui, here, st, side, item, &response.on_hover_text(&item.name), rect);
                }
            });
        }
    });
}

fn item_response(ui: &mut egui::Ui, here: &mut Here, st: &mut State, side: Side, item: &Item, response: &egui::Response, highlight_rect: egui::Rect) {
    if item.folder {
        if let Some(payload) = egui::DragAndDrop::payload::<Dragged>(ui.ctx()) {
            let self_drop = payload.0 == side && payload.1.contains(&item.key);
            if !self_drop && response.contains_pointer() {
                ui.painter().rect_stroke(highlight_rect, style::RADIUS, egui::Stroke::new(1.5_f32, style::accent(ui.visuals())), egui::StrokeKind::Inside);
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
                let is_move = !alt && matches!((&source, &dest), (Place::Host(_), Place::Host(_)) | (Place::Server { .. }, Place::Server { .. }));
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
    }
    if response.secondary_clicked() || response.drag_started() {
        st.focus = side;
        let pane = st.pane_mut(side);
        if !pane.selected.contains(&item.key) {
            pane.selected = [item.key.clone()].into();
            pane.anchor = Some(item.key.clone());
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
        if ui.add_enabled(item.folder, egui::Button::new(t!("browse-open"))).clicked() {
            open_item(st, side, item);
        }
        ui.separator();
        let can_cut = !matches!(st.pane(side).place, Place::Server { ref path, .. } if path.is_empty());
        if ui.add_enabled(can_cut, egui::Button::new(t!("browse-cut"))).clicked() {
            copy_selected(ui.ctx(), st, side, true);
        }
        if ui.button(t!("browse-copy")).clicked() {
            copy_selected(ui.ctx(), st, side, false);
        }
        let can_paste_into = item.folder && st.clipboard.is_some();
        if ui.add_enabled(can_paste_into, egui::Button::new(t!("browse-paste"))).clicked() {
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
        if ui.button(t!("browse-copy-to-other-side")).clicked() {
            st.transfer(side);
        }
        let other = st.pane(side.other()).place.clone();
        let here_place = st.pane(side).place.clone();
        let can_move_other = matches!((&here_place, &other), (Place::Host(_), Place::Host(_)) | (Place::Server { .. }, Place::Server { .. }));
        if ui.add_enabled(can_move_other && can_cut, egui::Button::new(t!("browse-move-to-other-side"))).clicked() {
            let items = st.selected_items(side);
            st.transfer_to(side, here_place, other, items, true);
        }
        if ui.button(t!("browse-copy-name")).clicked() {
            ui.ctx().copy_text(item.name.clone());
        }
        if let Source::Host(path) = &item.source {
            if ui.button(t!("browse-copy-path")).clicked() {
                ui.ctx().copy_text(path.display().to_string());
            }
        }
        match (st.pane(side).place.clone(), &item.source) {
            (Place::Server { volume, path }, Source::Server(_)) => {
                if ui.add_enabled(!path.is_empty() && here.may("fs.file.delete"), egui::Button::new(t!("browse-delete-menu"))).clicked() {
                    delete(here, st, side, &volume, &path);
                }
            }
            (Place::Host(_), Source::Host(_)) => {
                if ui.button(t!("browse-delete-menu")).clicked() {
                    st.deleting = Some(st.selected_items(side));
                }
            }
            (Place::Host(_), Source::Server(_)) | (Place::Server { .. }, Source::Host(_)) => {}
        }
    });
}

/// Open a folder; copy a file to the other side.
fn open_item(st: &mut State, side: Side, item: &Item) {
    if item.folder {
        let place = st.pane(side).place.inside(&item.key);
        st.pane_mut(side).go(place);
    } else {
        st.pane_mut(side).selected = [item.key.clone()].into();
        st.transfer(side);
    }
}

/// Ask before deleting the selection of a server pane.
fn delete(here: &mut Here, st: &mut State, side: Side, volume: &str, path: &[String]) {
    let items = st.selected_items(side);
    let question = match items.as_slice() {
        [one] if one.folder => t!("browse-delete-server-folder", name = one.name),
        [one] => t!("browse-delete-server-file", name = one.name, version = one.version.unwrap_or(0)),
        many => t!("browse-delete-server-many", kind = selection_kind(many), count = many.len()),
    };
    let calls = items.iter().map(|i| ("fs.file.delete", json!({"volume": volume, "path": server_path(path, &i.key)}))).collect();
    let done = match items.as_slice() {
        [one] => t!("browse-deleted-one", name = one.name),
        many => t!("browse-deleted-many", kind = selection_kind(many), count = many.len()),
    };
    st.reread = true;
    here.confirm(&t!("browse-delete-title"), question, &t!("browse-delete-button"), true, done, calls);
}

/// Files dropped on the window from this computer come into the pane
/// under the pointer, else the one with the focus.
fn dropped_files(ctx: &egui::Context, st: &mut State) {
    let (files, at) = ctx.input(|i| (i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>(), i.pointer.latest_pos()));
    if files.is_empty() || st.new_folder.is_some() {
        return;
    }
    let side = Side::BOTH.into_iter().find(|s| at.is_some_and(|p| st.rect(*s).contains(p))).unwrap_or(st.focus);
    st.take_in(side, files);
}

fn side_panel(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let rect = ui.max_rect();
    let split = st.inspector && st.activity;
    let middle = rect.center().y;
    if st.inspector {
        let mut r = rect;
        if split {
            r.max.y = middle - 6.;
        }
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("inspector").max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        c.set_clip_rect(r.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("inspector-scroll").auto_shrink([false, false]).show(&mut c, |ui| inspector(ui, here, st));
    }
    if st.activity {
        let mut r = rect;
        if split {
            r.min.y = middle + 6.;
            ui.painter().hline(rect.x_range(), middle, style::hairline(ui.visuals()));
        }
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("activity").max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
        c.set_clip_rect(r.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("activity-scroll").auto_shrink([false, false]).show(&mut c, |ui| activity(ui, st));
    }
}

fn activity(ui: &mut egui::Ui, st: &mut State) {
    ui.horizontal(|ui| {
        widgets::title_label(ui, &t!("browse-activity"));
        if !st.jobs.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t!("browse-clear")).clicked() {
                    st.jobs.retain(|j| matches!(j.state, JobState::Queued | JobState::Running));
                }
            });
        }
    });
    ui.add_space(4.);
    if st.jobs.is_empty() {
        widgets::quiet(ui, t!("browse-no-transfers"));
    }
    for (n, job) in st.jobs.iter().rev().enumerate() {
        if n > 0 {
            widgets::divider(ui, 4.);
        }
        ui.horizontal_top(|ui| {
            let (icon, color) = match job.state {
                JobState::Queued => (Icon::Clock, style::secondary(ui.visuals())),
                JobState::Running => (Icon::Clock, ui.visuals().text_color()),
                JobState::Done(_) => (Icon::Check, style::ok(ui.visuals())),
                JobState::Failed(_) => (Icon::Cross, ui.visuals().error_fg_color),
            };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(16., 18.), egui::Sense::hover());
            icons::paint(ui.painter(), icon, rect.center(), 13., color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.add(egui::Label::new(&job.label).wrap());
                let detail = match &job.state {
                    JobState::Queued => t!("browse-job-waiting"),
                    JobState::Running => t!("browse-job-under-way"),
                    JobState::Done(t) | JobState::Failed(t) => t.clone(),
                };
                ui.add(egui::Label::new(egui::RichText::new(detail).small().color(style::secondary(ui.visuals()))).wrap());
            });
        });
    }
}

fn inspector(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    widgets::title_label(ui, &t!("browse-inspector"));
    ui.add_space(4.);
    let chosen = st.selected_items(st.focus);
    let item = match chosen.as_slice() {
        [] => {
            st.inspecting = None;
            widgets::quiet(ui, t!("browse-no-selection"));
            return;
        }
        [one] => one.clone(),
        many => {
            st.inspecting = None;
            ui.add(egui::Label::new(widgets::strong(ui, selection_name(many))).wrap());
            ui.add_space(4.);
            let bytes: Option<u64> = many.iter().map(|i| if let Size::Bytes(b) = i.size { Some(b) } else { None }).sum();
            grid(ui, |row| row(&t!("browse-fact-size"), bytes.map_or_else(|| "—".into(), |b| kit::bytes(b as f64))));
            return;
        }
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(20., 20.), egui::Sense::hover());
        icons::paint(ui.painter(), item_icon(&item), rect.center(), 16., ui.visuals().text_color());
        ui.add(egui::Label::new(widgets::strong(ui, &item.name)).wrap());
    });
    ui.add_space(4.);
    match (&item.source, st.pane(st.focus).place.clone()) {
        (Source::Host(path), _) => {
            grid(ui, |row| {
                row(&t!("browse-fact-kind"), item.kind.clone());
                row(&t!("browse-fact-size"), item.size.text());
                row(&t!("browse-fact-modified"), date_text(item.modified));
            });
            ui.add_space(4.);
            widgets::quiet(ui, t!("browse-fact-where"));
            ui.add(egui::Label::new(path.display().to_string()).wrap());
        }
        (Source::Server(e), Place::Server { volume, path }) => {
            let at = server_path(&path, &item.key);
            if path.is_empty() {
                grid(ui, |row| {
                    row(&t!("browse-fact-kind"), item.kind.clone());
                    row(&t!("browse-fact-size"), item.size.text());
                });
                widgets::hint(ui, &t!("browse-drawer-hint"));
                return;
            }
            if st.inspecting.as_ref().is_none_or(|a| a.path != at || a.was != **e) {
                st.inspecting = Some(Attributes::new(at, e));
            }
            let Some(a) = &mut st.inspecting else { return };
            let may = here.may("fs.file.attributes.set");
            ui.add_enabled_ui(may, |ui| {
                let wide = (ui.available_width() - 80.).max(80.);
                egui::Grid::new("browse-attrs").num_columns(2).spacing([style::GAP, 4.]).show(ui, |ui| {
                    let edit = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
                        widgets::quiet(ui, label);
                        ui.add(widgets::text_edit(text).hint_text(hint).desired_width(wide));
                        ui.end_row();
                    };
                    edit(ui, &t!("browse-attr-name"), &mut a.name, "");
                    widgets::quiet(ui, t!("browse-attr-type"));
                    ui.horizontal(|ui| {
                        let num_text = parse_type(&a.file_type).ok().flatten().map(|t| format!("[{t}]"));
                        let box_w = if num_text.is_some() { (wide - 56.).max(60.) } else { wide };
                        ui.add(widgets::text_edit(&mut a.file_type).hint_text(t!("browse-attr-type-hint")).desired_width(box_w));
                        if let Some(num) = num_text {
                            widgets::quiet(ui, egui::RichText::new(num).monospace());
                        }
                    });
                    ui.end_row();
                    edit(ui, &t!("browse-attr-created"), &mut a.created_on, &t!("browse-attr-time-hint"));
                    edit(ui, &t!("browse-attr-modified"), &mut a.modified_on, &t!("browse-attr-time-hint"));
                });
            });
            if let Some(err) = &a.error {
                widgets::warning(ui, err);
            }
            let changed = matches!(a.params(&volume), Ok(Some(_)) | Err(_));
            ui.horizontal(|ui| {
                let save_label = t!("browse-save");
                let save = if may && changed { widgets::primary_button(ui, &save_label, false) } else { egui::Button::new(save_label) };
                if ui.add_enabled(may && changed, save).clicked() {
                    match a.params(&volume) {
                        Ok(Some(p)) => {
                            here.change(t!("browse-changed", name = a.was.name), "fs.file.attributes.set", p);
                            st.reread = true;
                            a.error = None;
                        }
                        Ok(None) => {}
                        Err(err) => a.error = Some(err),
                    }
                }
                if ui.add_enabled(changed, egui::Button::new(t!("browse-revert"))).clicked() {
                    *a = Attributes::new(a.path.clone(), &a.was);
                }
            });
            if !may {
                widgets::hint(ui, &t!("browse-attrs-not-allowed"));
            }
            ui.add_space(4.);
            grid(ui, |row| {
                row(&t!("browse-fact-version"), e.version.map_or_else(|| "—".into(), |v| v.to_string()));
                row(&t!("browse-fact-size"), item.size.text());
                row(&t!("browse-fact-created-by"), e.created_by.clone().unwrap_or_else(|| "—".into()));
                row(&t!("browse-fact-modified-by"), e.modified_by.clone().unwrap_or_else(|| "—".into()));
                let read = match (e.read_on, e.read_by.as_deref()) {
                    (None, _) => t!("browse-read-never"),
                    (Some(t), None) => date_text(Some(t)),
                    (Some(t), Some(b)) => t!("browse-read-on-by", date = date_text(Some(t)), who = b),
                };
                row(&t!("browse-fact-read"), read);
            });
            ui.add_space(4.);
            widgets::quiet(ui, t!("browse-fact-where"));
            ui.add(egui::Label::new(format!("{} › {}", volume.split(':').next().unwrap_or(&volume), path.join(" › "))).wrap());
        }
        (Source::Server(_), Place::Host(_)) => {}
    }
}

/// Label and value rows, as the Inspector shows them.
fn grid(ui: &mut egui::Ui, rows: impl FnOnce(&mut dyn FnMut(&str, String))) {
    egui::Grid::new("browse-facts").num_columns(2).spacing([style::GAP, 4.]).show(ui, |ui| {
        rows(&mut |label, value| {
            widgets::quiet(ui, label);
            ui.add(egui::Label::new(value).wrap());
            ui.end_row();
        });
    });
}

/// Ask before deleting entries of this computer, which cannot be undone.
fn delete_dialog(ctx: &egui::Context, st: &mut State) {
    let Some(items) = &st.deleting else { return };
    let question = match items.as_slice() {
        [one] if one.folder => t!("browse-delete-local-folder", name = one.name),
        [one] => t!("browse-delete-local-file", name = one.name),
        many => t!("browse-delete-local-many", kind = selection_kind(many), count = many.len()),
    };
    let mut answer = None;
    egui::Modal::new(egui::Id::unique("browse-delete")).show(ctx, |ui| {
        ui.set_width(360.);
        ui.label(widgets::strong(ui, question));
        ui.add_space(style::GAP);
        widgets::hint(ui, &t!("browse-delete-local-hint"));
        ui.add_space(style::GAP);
        answer = widgets::dialog_buttons_here(ui, &t!("browse-delete-button"), true, true);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(false);
        }
    });
    match answer {
        Some(true) => {
            let items = st.deleting.take().unwrap_or_default();
            for why in remove_local(&items) {
                st.jobs.push(Job { label: t!("browse-job-delete"), task: None, state: JobState::Failed(why) });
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
    widgets::dialog(&t!("browse-new-folder-title"), &mut open).show(ctx, |ui| {
        let mut enter = false;
        widgets::form(ui, "folder", |ui| {
            widgets::row(ui, &t!("browse-new-folder-name"), |ui| {
                let r = ui.add(widgets::text_edit(&mut nf.name).desired_width(260.));
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            })
        });
        let ready = !nf.name.trim().is_empty();
        match widgets::dialog_buttons(ui, &t!("browse-new-folder-make"), ready, false) {
            Some(true) => submitted = true,
            Some(false) => close = true,
            None if enter && ready => submitted = true,
            None => {}
        }
    });
    if submitted {
        here.change(t!("browse-made-folder", name = nf.name.trim()), "fs.folder.add", json!({"volume": volume, "path": folder, "name": nf.name.trim()}));
        st.reread = true;
        close = true;
    }
    if close || !open {
        st.new_folder = None;
    }
}

/// A server entry's attributes: as they were, and as edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Attributes {
    path: String,
    was: FileEntry,
    pub name: String,
    pub file_type: String,
    pub created_on: String,
    pub modified_on: String,
    error: Option<String>,
}

impl Attributes {
    pub fn new(path: String, e: &FileEntry) -> Attributes {
        let time = |t: Option<i64>| t.map(kit::stamp).unwrap_or_default();
        Attributes { path, was: e.clone(), name: e.name.clone(), file_type: e.file_type.map(file_types::name).unwrap_or_default(), created_on: time(e.created_on), modified_on: time(e.modified_on), error: None }
    }

    /// `fs.file.attributes.set`'s parameters: only what changed.  None
    /// when nothing did; Err names a field that does not read.
    pub fn params(&self, volume: &str) -> Result<Option<Value>, String> {
        let mut p = serde_json::Map::new();
        let e = &self.was;
        if self.name.trim() != e.name {
            if self.name.trim().is_empty() {
                return Err(t!("browse-name-needed"));
            }
            p.insert("name".into(), json!(self.name.trim()));
        }
        let t = parse_type(&self.file_type)?;
        if t != e.file_type && t.is_some() {
            p.insert("type".into(), json!(t));
        }
        for (key, text, was) in [("createdOn", &self.created_on, e.created_on), ("modifiedOn", &self.modified_on, e.modified_on)] {
            if text.trim().is_empty() {
                continue;
            }
            let t = kit::parse_stamp(text).ok_or_else(|| t!("browse-not-a-time", text = text))?;
            if Some(t) != was {
                p.insert(key.into(), json!(t));
            }
        }
        if p.is_empty() {
            return Ok(None);
        }
        p.insert("volume".into(), json!(volume));
        p.insert("path".into(), json!(self.path));
        Ok(Some(Value::Object(p)))
    }
}

/// An NSFile type as typed: a number (decimal, or octal with B, hex with
/// H) or one of `file_types::NAMES`; empty is no change.
pub fn parse_type(text: &str) -> Result<Option<u64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Some(n) = file_types::by_name(t) {
        return Ok(Some(n));
    }
    let n = if let Some(h) = t.strip_suffix(['h', 'H']) {
        u64::from_str_radix(h, 16).ok()
    } else if let Some(o) = t.strip_suffix(['b', 'B']) {
        u64::from_str_radix(o, 8).ok()
    } else {
        t.parse().ok()
    };
    n.filter(|&n| n <= u64::from(u32::MAX)).map(Some).ok_or_else(|| t!("browse-not-a-type", text = t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> FileEntry {
        FileEntry {
            name: "Report".into(),
            version: Some(3),
            file_type: Some(2),
            created_on: Some(1_000_000_000),
            modified_on: Some(1_000_000_500),
            created_by: Some("Alice Ames:Engineering:Xerox".into()),
            temporary: Some(false),
            ..FileEntry::default()
        }
    }

    fn server(path: &[&str]) -> Place {
        Place::Server { volume: "Vol".into(), path: path.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn one_file_is_sent_while_the_other_import_workers_wait_for_more() {
        let (tx, rx) = std::sync::mpsc::channel::<ImportFile>();
        let queue = std::sync::Arc::new(std::sync::Mutex::new(rx));
        let (got_tx, got) = std::sync::mpsc::channel();
        for _ in 0..3 {
            let (queue, got_tx) = (queue.clone(), got_tx.clone());
            std::thread::spawn(move || {
                while let Some(b) = take_batch(&queue) {
                    let _ = got_tx.send(b.0.len() + b.1.len());
                }
            });
        }
        tx.send((0, PathBuf::from("/nonexistent"), "Vol".into(), "Plans".into())).expect("the workers wait");
        assert_eq!(got.recv_timeout(Duration::from_secs(10)), Ok(1), "sent without waiting for another file");
    }

    #[test]
    fn a_file_type_is_read_as_a_number_in_any_xerox_base_or_by_name() {
        assert_eq!(parse_type("4353"), Ok(Some(4353)));
        assert_eq!(parse_type("10401B"), Ok(Some(4353)));
        assert_eq!(parse_type("1101H"), Ok(Some(4353)));
        assert_eq!(parse_type("text"), Ok(Some(2)));
        assert_eq!(parse_type(""), Ok(None));
        assert!(parse_type("9B").is_err());
    }

    #[test]
    fn saving_attributes_sends_only_what_changed() {
        let mut a = Attributes::new("Plans/Report!3".into(), &entry());
        assert_eq!(a.params("Vol"), Ok(None), "nothing changed, nothing sent");
        a.name = "Final Report".into();
        a.modified_on = kit::stamp(1_100_000_000);
        a.file_type = "Unspecified".into();
        let p = a.params("Vol").unwrap().unwrap();
        assert_eq!(p, json!({"volume": "Vol", "path": "Plans/Report!3", "name": "Final Report", "modifiedOn": 1_100_000_000, "type": 0}));
        a.created_on = "last week".into();
        assert!(a.params("Vol").is_err(), "a time that does not read is refused, not sent");
    }

    #[test]
    fn a_pcfa_file_goes_in_with_its_own_attributes_and_a_plain_one_under_its_name() {
        let pcfa = import_params("Vol", "Plans", "Memo.pcfa", &[0x17, 0xEE, 0, 1]);
        assert_eq!(pcfa["format"], "pcfa");
        assert!(pcfa.get("name").is_none(), "a PCFA file names itself");
        let plain = import_params("Vol", "Plans", "Memo.txt", b"%!PS");
        assert_eq!((plain["format"].as_str(), plain["name"].as_str(), plain["path"].as_str()), (Some("raw"), Some("Memo.txt"), Some("Plans")));
    }

    #[test]
    fn a_plain_file_takes_the_type_its_suffix_has_in_globalview() {
        assert_eq!(import_params("Vol", "Plans", "Memo.txt", b"hi")["type"], 2);
        assert_eq!(import_params("Vol", "Plans", "Sheet.XLS", b"hi")["type"], 257_034);
        assert!(import_params("Vol", "Plans", "Notes", b"hi").get("type").is_none(), "no suffix, no type");
        assert!(import_params("Vol", "Plans", "Memo.txt", &[0x17, 0xEE, 0, 1]).get("type").is_none(), "a PCFA file keeps its own type");
    }

    #[test]
    fn trailing_bang_version_suffix_is_split_on_import() {
        assert_eq!(split_version_suffix("test.txt!1"), ("test.txt", Some(1)));
        assert_eq!(split_version_suffix("test.txt!2"), ("test.txt", Some(2)));
        assert_eq!(split_version_suffix("test.txt!65534"), ("test.txt", Some(65534)));
        assert_eq!(split_version_suffix("test.txt!0"), ("test.txt!0", None));
        assert_eq!(split_version_suffix("test.txt!65535"), ("test.txt!65535", None));
        assert_eq!(split_version_suffix("test.txt!abc"), ("test.txt!abc", None));
        assert_eq!(split_version_suffix("!1"), ("!1", None));
        let p1 = import_params("Vol", "Plans", "test.txt!1", b"one");
        assert_eq!((p1["name"].as_str(), p1["version"].as_u64(), p1["type"].as_u64()), (Some("test.txt"), Some(1), Some(2)));
        let p2 = import_params("Vol", "Plans", "test.txt!2", b"two");
        assert_eq!((p2["name"].as_str(), p2["version"].as_u64(), p2["type"].as_u64()), (Some("test.txt"), Some(2), Some(2)));
    }

    #[test]
    fn moving_items_plans_same_side_moves() {
        let host = Place::Host(PathBuf::from("/tmp/x"));
        let file = Item { key: "a.txt".into(), name: "a.txt".into(), folder: false, size: Size::Bytes(3), kind: "TXT file".into(), version: None, modified: None, source: Source::Host("/tmp/x/a.txt".into()) };
        let remote = server_item(&entry(), false);
        assert!(matches!(plan_move(&host, &Place::Host(PathBuf::from("/tmp/y")), &file), Ok((_, Task::MoveLocal { .. }))));
        assert!(matches!(plan_move(&server(&["Plans"]), &server(&["Plans", "Sub"]), &remote), Ok((_, Task::Move { ref to_path, .. })) if to_path == "Plans/Sub"));
        assert!(plan_move(&server(&["Plans"]), &host, &remote).is_err());
    }

    #[test]
    fn a_folder_of_a_container_type_says_what_it_is() {
        let mut e = entry();
        e.is_directory = true;
        e.file_type = Some(4417);
        let item = server_item(&e, false);
        assert_eq!((item.kind.as_str(), item.folder), ("Mail Folder", true));
        e.file_type = Some(1);
        assert_eq!(server_item(&e, false).kind, "Folder");
        e.is_directory = false;
        e.file_type = Some(4353);
        assert_eq!(server_item(&e, false).kind, "Document");
    }

    #[test]
    fn an_application_acts_as_a_file_and_copies_raw_as_a_folder_or_as_one_pcfa_application() {
        let mut e = entry();
        e.is_directory = true;
        e.name = "Calculator".into();
        e.file_type = Some(crate::file_types::APPLICATION);
        let app = server_item(&e, false);
        assert_eq!((app.kind.as_str(), app.folder, app.application()), ("Application", false, true), "it shows as an Application and doesn't open");
        let host = Place::Host(PathBuf::from("/tmp/x"));
        assert!(matches!(plan(&server(&["Plans"]), &host, &app, FileFormat::Raw), Ok((_, Task::ExportFolder { ref path, ref name, .. })) if *path == format!("Plans/{}", app.key) && name == "Calculator"), "raw: a folder of its files");
        assert!(matches!(plan(&server(&["Plans"]), &host, &app, FileFormat::Pcfa), Ok((_, Task::Export { format: FileFormat::Pcfa, .. }))), "NSInterop: one application");
        assert!(matches!(plan(&server(&["Plans"]), &server(&["Other"]), &app, FileFormat::Raw), Ok((_, Task::Copy { .. }))), "between volumes it stays an application");
    }

    #[test]
    fn copies_between_the_panes_become_the_right_transfer() {
        let host = Place::Host(PathBuf::from("/tmp/x"));
        let file = Item { key: "a.txt".into(), name: "a.txt".into(), folder: false, size: Size::Bytes(3), kind: "TXT file".into(), version: None, modified: None, source: Source::Host("/tmp/x/a.txt".into()) };
        let remote = server_item(&entry(), false);
        let mut folder = entry();
        folder.is_directory = true;
        folder.name = "Reports".into();
        let remote_folder = server_item(&folder, false);
        assert!(matches!(plan(&host, &server(&["Plans"]), &file, FileFormat::Raw), Ok((_, Task::Import { ref folder, .. })) if folder == "Plans"));
        assert!(matches!(plan(&server(&["Plans"]), &host, &remote, FileFormat::Raw), Ok((_, Task::Export { ref path, format: FileFormat::Raw, .. })) if path == "Plans/Report!3"));
        assert!(matches!(plan(&server(&["Plans"]), &host, &remote_folder, FileFormat::Raw), Ok((_, Task::Export { format: FileFormat::Pcfa, .. }))), "a folder always leaves as PCFA");
        assert!(matches!(plan(&server(&["Plans"]), &server(&["Other", "Sub"]), &remote, FileFormat::Raw), Ok((_, Task::Copy { ref folder, .. })) if folder == "Other/Sub"));
        assert!(matches!(plan(&host, &host, &file, FileFormat::Raw), Ok((_, Task::Local { .. }))));
        let mut host_folder = file.clone();
        host_folder.folder = true;
        assert!(matches!(plan(&host, &server(&["Plans"]), &host_folder, FileFormat::Raw), Ok((_, Task::Folder { ref folder, .. })) if folder == "Plans"), "a folder of this computer is made on the server, then filled");
    }

    #[test]
    fn a_copy_into_a_volumes_top_is_refused_in_that_pane() {
        let mut st = State::default();
        let dir = std::env::temp_dir().join(format!("browse-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"abc").unwrap();
        st.left.go(Place::Host(dir.clone()));
        st.right.go(server(&[]));
        st.left.selected.insert("a.txt".into());
        st.transfer(Side::Left);
        assert!(st.jobs.is_empty());
        assert!(st.right.error.is_some());
        st.right.go(server(&["Plans"]));
        st.transfer(Side::Left);
        assert_eq!(st.jobs.len(), 1);
        assert_eq!(st.jobs[0].state, JobState::Queued);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clicks_select_as_finder_and_explorer_do() {
        let order: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let (mut sel, mut anchor) = (BTreeSet::new(), None);
        click_select(&mut sel, &mut anchor, &order, "b", false, false);
        click_select(&mut sel, &mut anchor, &order, "d", false, true);
        assert_eq!(sel.iter().map(String::as_str).collect::<Vec<_>>(), ["b", "c", "d"]);
        click_select(&mut sel, &mut anchor, &order, "c", true, false);
        assert_eq!(sel.iter().map(String::as_str).collect::<Vec<_>>(), ["b", "d"]);
    }

    #[test]
    fn the_address_bar_and_up_walk_a_volume_folder_by_folder() {
        let at = typed_place(&server(&["X"]), "Plans/Reports").unwrap();
        assert_eq!(at, server(&["Plans", "Reports"]));
        assert_eq!(at.parent(), Some(server(&["Plans"])));
        assert_eq!(server(&[]).parent(), None);
        assert_eq!(crumbs(&at).len(), 3, "the volume, then each folder");
        assert_eq!(at.drop_folder(), Some(("Vol".into(), "Plans/Reports".into())));
        assert_eq!(server(&[]).drop_folder(), None);
    }

    #[test]
    fn a_pcfa_file_is_told_from_a_plain_one_by_its_seal() {
        assert_eq!(FileFormat::sniff(&[0x17, 0xEE]), FileFormat::Pcfa);
        assert_eq!(FileFormat::sniff(b"%!PS"), FileFormat::Raw);
        assert_eq!(entry().path_name(), "Report!3");
    }

    #[test]
    fn folders_of_this_computer_copy_whole_and_delete_whole() {
        let root = std::env::temp_dir().join(format!("browse-local-{}", std::process::id()));
        let (from, into) = (root.join("Plans"), root.join("Out"));
        std::fs::create_dir_all(from.join("Sub")).unwrap();
        std::fs::create_dir_all(&into).unwrap();
        std::fs::write(from.join("a.txt"), b"abc").unwrap();
        std::fs::write(from.join("Sub").join("b.txt"), b"de").unwrap();
        let made = copy_local(&from, &into).unwrap();
        assert_eq!(std::fs::read(made.join("Sub").join("b.txt")).unwrap(), b"de");
        let again = copy_local(&from, &into).unwrap();
        assert_eq!(again.file_name().unwrap(), "Plans (1)", "a second copy never lands on the first");
        assert!(copy_local(&from, &from.join("Sub")).is_err(), "a folder is not copied into itself");
        let items: Vec<Item> = [made.clone(), again.clone()].iter().filter_map(|p| host_item(p)).collect();
        assert!(remove_local(&items).is_empty());
        assert!(!made.exists() && !again.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_folder_made_on_the_server_queues_what_is_in_it() {
        let dir = std::env::temp_dir().join(format!("browse-queue-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"abc").unwrap();
        let mut st = State::default();
        assert_eq!(queue_folder(&mut st, &dir, "Vol", "Plans/Reports"), Ok(2));
        let tasks: Vec<_> = st.jobs.iter().filter_map(|j| j.task.clone()).collect();
        assert!(tasks.iter().any(|t| matches!(t, Task::Folder { folder, .. } if folder == "Plans/Reports")), "the subfolder is made inside the new folder");
        assert!(tasks.iter().any(|t| matches!(t, Task::Import { folder, .. } if folder == "Plans/Reports")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
