//! The file manager's transfers: what is copied or moved where, one after
//! another, and Activity, which lists them.
//!
//! Nothing is left out in silence.  An entry that cannot be read, a file
//! the server refuses and one it holds another size of are failed
//! transfers, which open Activity and stay at its top with their reasons,
//! until they are cleared or tried again (Retry Failed).
//!
//! Files of this computer are sent by several workers at once
//! (`ImportPool`); everything else runs one at a time, in the order asked.
//! The server is polled again once they are all through, not after each,
//! which would take longer than most of them.
//! What each kind carries:
//!
//! - into a volume: the bytes, the version in the name, and the time the
//!   file was last changed; a PCFA file brings all its own attributes.
//!   What a PARC archive download records about its files
//!   (`archive_facts`) is applied to those imported with it, and the files
//!   that say it stay behind;
//! - out of a volume: plain files with the time they were created (when
//!   Xerox software made their contents), or PCFA with everything;
//! - between volumes: the server copies, with every attribute;
//! - between folders of this computer: the bytes, times and permissions;
//! - from a floppy: as from a volume, and into one with every attribute;
//! - an incomplete file, from anywhere to anywhere: its pages, which join
//!   those of the file already there.

use super::*;
use crate::archive_facts::{Archive, Facts};
use crate::model::{path_part, PartKind, Put};
use crate::client::{Client, Endpoint};
use crate::fleet::{Connection, Waker};
use crate::host::{Instant, UNIX_EPOCH};
use floppy::{Entry, OnFloppy};
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};

/// A transfer: what it moves where.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// A file of this computer into a server folder, as `version` or, with
    /// none, the version in its name or the next one there, with what the
    /// archive it is from says of it.
    Import { file: PathBuf, volume: String, folder: Vec<String>, version: Option<u16>, archive: Option<Arc<Archive>> },
    /// A server entry into a folder of this computer.
    Export { volume: String, path: Vec<String>, format: FileFormat, into: PathBuf },
    /// A server entry copied into another server folder, by the server.
    Copy { volume: String, path: Vec<String>, to_volume: String, to_path: Vec<String> },
    /// A server entry moved into another server folder, by the server.
    Move { volume: String, path: Vec<String>, to_volume: String, to_path: Vec<String> },
    /// A file or folder of this computer copied into another of its folders.
    Local { file: PathBuf, into: PathBuf },
    /// A file or folder of this computer moved into another of its folders.
    MoveLocal { from: PathBuf, into: PathBuf },
    /// A folder of this computer into a server folder: the folder is made
    /// there, then what is in it is queued.
    Folder { dir: PathBuf, volume: String, folder: Vec<String>, archive: Option<Arc<Archive>> },
    /// A server folder (an application copied raw) into a folder of this
    /// computer, as a folder: it is made here, then what is in it is
    /// queued, raw.
    ExportFolder { volume: String, path: Vec<String>, name: String, into: PathBuf },
    /// A file of a floppy into a server folder.
    Store { file: Arc<OnFloppy>, volume: String, folder: Vec<String> },
    /// A file of a floppy into a folder of this computer.
    Save { file: Arc<OnFloppy>, format: FileFormat, into: PathBuf },
    /// A folder in the names of a floppy's files into a server folder: what
    /// is in it is queued into the one of that name there, or a new one.
    StoreFolder { name: String, inside: Arc<Vec<Item>>, volume: String, folder: Vec<String> },
    /// The same into a folder of this computer.
    SaveFolder { name: String, inside: Arc<Vec<Item>>, format: FileFormat, into: PathBuf },
    /// An incomplete file of this computer into another of its folders.
    JoinLocal { file: PathBuf, how: Relocation, format: FileFormat, into: PathBuf },
    /// A volume's incomplete file, named by `fs.file.get`'s parameters,
    /// from the folder `from` into any other.
    Join { params: Value, from: Place, how: Relocation, format: FileFormat, into: Place },
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobState {
    Queued,
    Running,
    Done(String),
    Failed(String),
}

/// Names a transfer for as long as it is listed, whatever is cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JobId(u64);

pub struct Job {
    id: JobId,
    pub label: String,
    /// None for one that cannot be done, and so not tried again.
    pub task: Option<Task>,
    pub state: JobState,
}

/// Every transfer listed, oldest first, and those under way.
#[derive(Default)]
pub struct Transfers {
    jobs: Vec<Job>,
    asked: u64,
    running: Running,
    imports: Option<ImportPool>,
    /// The folders changed since their panes were listed again, and when
    /// that was.
    touched: Vec<Place>,
    listed: Option<Instant>,
    /// Whether the server changed since it was last polled.
    unpolled: bool,
}

/// The transfer that waits on a call, besides the imports.
#[derive(Default)]
enum Running {
    #[default]
    Idle,
    Getting(JobId, Fetch<FileData>, PathBuf),
    /// A copy or move the server makes, and the folders it changes.
    Relocating(JobId, Relocation, Fetch<Made>, Vec<Place>),
    /// The server folder made for a folder of this computer or of a floppy,
    /// what goes in
    /// it and the archive that is from, and where it is made.
    Making(JobId, Fetch<Made>, Vec<Item>, Option<Arc<Archive>>, Place),
    /// The server folder an `ExportFolder` copies, and the folder of this
    /// computer made for it.
    Listing(JobId, Fetch<Vec<FileEntry>>, ServerFolder, PathBuf),
    /// What there is of an incomplete file, on its way to another place.
    Joining(JobId, Fetch<FileData>, FileFormat, Place, Option<Leaving>),
    /// A file of a floppy or an incomplete one that the server stores.
    Storing(JobId, Fetch<Put>, Place, Option<Leaving>),
    /// The incomplete file moved, and what to say then.
    Removing(JobId, Fetch<Value>, String, Place),
}

/// An incomplete file to delete once it is where it was moved to.
struct Leaving {
    params: Value,
    from: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relocation {
    Copy,
    Move,
}

struct ServerFolder {
    volume: String,
    path: Vec<String>,
}

/// What the server made: a folder, a copy.
#[derive(Clone, Debug, serde::Deserialize)]
struct Made {
    #[serde(default)]
    key: Option<String>,
    name: String,
    version: u32,
}

impl Transfers {
    fn add(&mut self, label: String, task: Option<Task>, state: JobState) {
        self.asked += 1;
        self.jobs.push(Job { id: JobId(self.asked), label, task, state });
    }

    /// Queue what `plan` or `plan_move` made, or list why it cannot be done.
    pub fn queue(&mut self, planned: Result<(String, Task), (String, String)>) {
        match planned {
            Ok((label, task)) => self.add(label, Some(task), JobState::Queued),
            Err((label, why)) => self.add(label, None, JobState::Failed(why)),
        }
    }

    /// Of files of this computer going into a server folder together, those
    /// to send, and the archive that the MANIFEST.tsv or dircase.tsv among
    /// them tells of; without one, the archive `around` them.  The two are
    /// not sent, unless there is nothing else.
    pub fn archive_among(&mut self, items: Vec<Item>, around: Option<Arc<Archive>>) -> (Vec<Item>, Option<Arc<Archive>>) {
        let mut own = Archive::default();
        let mut told = Vec::new();
        let (mut send, mut unread) = (Vec::new(), Vec::new());
        for item in items {
            let read = match &item.source {
                Source::Host(file) if !item.folder => own.read(file),
                Source::Host(_) | Source::Server(_) | Source::Floppy(..) => None,
            };
            match read {
                Some(lines) => {
                    unread.push((item.name.clone(), lines));
                    told.push(item);
                }
                None => send.push(item),
            }
        }
        if told.is_empty() {
            return (send, around);
        }
        if send.is_empty() {
            return (told, around);
        }
        for (name, lines) in unread.into_iter().filter(|(_, lines)| *lines > 0) {
            self.queue(Err((t!("file-manager-job-read", name = name), t!("file-manager-lines-unread", count = lines))));
        }
        (send, Some(Arc::new(own)))
    }

    /// Ids only grow, so the list is in their order.
    fn job(&mut self, id: JobId) -> Option<&mut Job> {
        let n = self.jobs.binary_search_by_key(&id, |j| j.id).ok()?;
        self.jobs.get_mut(n)
    }

    /// `finish` for a change the server was asked for, which the manager's
    /// own Activity lists too.
    fn answered(&mut self, conn: &Connection, id: JobId, outcome: Result<String, String>) {
        let label = self.job(id).map(|j| j.label.clone()).unwrap_or_default();
        conn.record_activity(&label, outcome.as_ref().map(|_| ()).map_err(Clone::clone));
        self.unpolled = true;
        self.finish(id, outcome);
    }

    /// Note a folder whose panes are to be listed again.
    fn touched(&mut self, place: Place) {
        if !self.touched.contains(&place) {
            self.touched.push(place);
        }
    }

    fn finish(&mut self, id: JobId, outcome: Result<String, String>) {
        if let Some(j) = self.job(id) {
            j.state = outcome.map_or_else(JobState::Failed, JobState::Done);
        }
    }

    /// Why each failed one did.
    #[cfg(test)]
    pub fn failures(&self) -> Vec<String> {
        self.jobs.iter().filter_map(|j| if let JobState::Failed(why) = &j.state { Some(format!("{}: {why}", j.label)) } else { None }).collect()
    }

    pub fn failed(&self) -> usize {
        self.jobs.iter().filter(|j| matches!(j.state, JobState::Failed(_))).count()
    }

    pub fn waiting(&self) -> usize {
        self.jobs.iter().filter(|j| j.state == JobState::Queued).count()
    }

    pub fn running(&self) -> usize {
        self.jobs.iter().filter(|j| j.state == JobState::Running).count()
    }

    pub fn current(&self) -> Option<&Job> {
        self.jobs.iter().rev().find(|j| j.state == JobState::Running)
    }

    pub fn under_way(&self) -> bool {
        self.jobs.iter().any(|j| matches!(j.state, JobState::Queued | JobState::Running))
    }

    /// Whether there is a failed transfer that can be tried again.
    fn can_retry(&self) -> bool {
        self.jobs.iter().any(|j| matches!(j.state, JobState::Failed(_)) && j.task.is_some())
    }

    fn retry_failed(&mut self) {
        for j in &mut self.jobs {
            if matches!(j.state, JobState::Failed(_)) && j.task.is_some() {
                j.state = JobState::Queued;
            }
        }
    }

    /// Take the finished ones off the list.
    fn clear(&mut self) {
        self.jobs.retain(|j| matches!(j.state, JobState::Queued | JobState::Running));
    }
}

impl Task {
    /// The same, of files that `from` tells of.
    pub fn of(mut self, from: &Option<Arc<Archive>>) -> Task {
        if let Task::Import { archive, .. } | Task::Folder { archive, .. } = &mut self {
            archive.clone_from(from);
        }
        self
    }
}

/// The transfer that moves `item` from `source` into `to`.
pub fn plan_move(source: &Place, to: &Place, item: &Item, export: FileFormat) -> Result<(String, Task), (String, String)> {
    if item.incomplete() && source.moves_to(to) {
        return plan_join(source, to, item, export, Relocation::Move);
    }
    match (source, to, &item.source) {
        (Place::Host(_), Place::Host(into), Source::Host(file)) => Ok((t!("file-manager-job-move", name = item.name), Task::MoveLocal { from: file.clone(), into: into.clone() })),
        (Place::Server { volume, path }, Place::Server { volume: to_volume, path: to_path }, Source::Server(_)) => {
            if to_path.is_empty() {
                return Err((t!("file-manager-job-move", name = item.name), t!("file-manager-open-a-drawer")));
            }
            Ok((t!("file-manager-job-move-to", name = item.name, folder = to.folder_text()), Task::Move { volume: volume.clone(), path: server_path(path, &item.key), to_volume: to_volume.clone(), to_path: to_path.clone() }))
        }
        _ => Err((t!("file-manager-job-move", name = item.name), t!("file-manager-move-same-side"))),
    }
}

/// The transfer that puts the incomplete file `item` with what `to` has of
/// it.
fn plan_join(source: &Place, to: &Place, item: &Item, format: FileFormat, how: Relocation) -> Result<(String, Task), (String, String)> {
    let label = match how {
        Relocation::Copy => t!("file-manager-job-copy-to", name = item.shown_name(), folder = to.folder_text()),
        Relocation::Move => t!("file-manager-job-move-to", name = item.shown_name(), folder = to.folder_text()),
    };
    if source == to {
        return Err((label, t!("file-manager-floppy-already-there")));
    }
    match (source, to, &item.source) {
        (Place::Host(_), Place::Host(into), Source::Host(file)) => Ok((label, Task::JoinLocal { file: file.clone(), how, format, into: into.clone() })),
        (Place::Server { volume, path }, Place::Host(_) | Place::Server { .. }, Source::Server(_)) => {
            Ok((label, Task::Join { params: server_params(volume, path, item), from: source.clone(), how, format, into: to.clone() }))
        }
        _ => Err((label, t!("file-manager-not-in-its-pane"))),
    }
}

/// The transfer that copies `item` from `source` into `to`, with its label
/// for Activity; or the label and why it cannot be done.
pub fn plan(source: &Place, to: &Place, item: &Item, export: FileFormat) -> Result<(String, Task), (String, String)> {
    match (source, to, &item.source) {
        (_, Place::Floppy { .. }, _) => Err((t!("file-manager-job-copy", name = item.name), t!("file-manager-floppy-read-only"))),
        (Place::Floppy { .. }, Place::Host(into), Source::Floppy(_, entry)) => Ok(save_task(item, entry, export, into)),
        (Place::Floppy { .. }, Place::Server { volume, path }, Source::Floppy(_, entry)) => {
            Ok((t!("file-manager-job-copy-to", name = item.shown_name(), folder = to.folder_text()), store_task(item, entry, volume, path)))
        }
        // One of this computer is stored in a volume as any file is.
        (Place::Host(_), Place::Host(_), _) | (Place::Server { .. }, _, _) if item.incomplete() => plan_join(source, to, item, export, Relocation::Copy),
        (Place::Host(_), Place::Host(into), Source::Host(file)) => Ok((t!("file-manager-job-copy", name = item.name), Task::Local { file: file.clone(), into: into.clone() })),
        (Place::Host(_), Place::Server { volume, path }, Source::Host(file)) => {
            let label = t!("file-manager-job-copy-to", name = item.name, folder = to.folder_text());
            let (volume, folder) = (volume.clone(), path.clone());
            Ok((label, if item.folder { Task::Folder { dir: file.clone(), volume, folder, archive: None } } else { Task::Import { file: file.clone(), volume, folder, version: None, archive: None } }))
        }
        (Place::Server { volume, path }, Place::Host(into), Source::Server(_)) if item.application() && export == FileFormat::Raw => {
            Ok((t!("file-manager-job-save-as-folder", name = item.name), Task::ExportFolder { volume: volume.clone(), path: server_path(path, &item.key), name: item.name.clone(), into: into.clone() }))
        }
        (Place::Server { volume, path }, Place::Host(into), Source::Server(_)) => {
            let format = if item.folder { FileFormat::Pcfa } else { export };
            let label = match format {
                FileFormat::Raw => t!("file-manager-job-save", name = item.name),
                FileFormat::Pcfa => t!("file-manager-job-save-as-pcfa", name = item.name),
            };
            Ok((label, Task::Export { volume: volume.clone(), path: server_path(path, &item.key), format, into: into.clone() }))
        }
        (Place::Server { volume, path }, Place::Server { volume: to_volume, path: to_path }, Source::Server(_)) => {
            Ok((t!("file-manager-job-copy-to", name = item.name, folder = to.folder_text()), Task::Copy { volume: volume.clone(), path: server_path(path, &item.key), to_volume: to_volume.clone(), to_path: to_path.clone() }))
        }
        (Place::Host(_), _, Source::Server(_)) | (Place::Server { .. }, _, Source::Host(_)) | (Place::Floppy { .. }, _, Source::Host(_) | Source::Server(_)) | (_, _, Source::Floppy(..)) => Err((t!("file-manager-job-copy", name = item.name), t!("file-manager-not-in-its-pane"))),
    }
}

/// What puts an entry of a floppy in a server folder.
fn store_task(item: &Item, entry: &Entry, volume: &str, folder: &[String]) -> Task {
    let (volume, folder) = (volume.to_string(), folder.to_vec());
    match entry {
        Entry::File(file) => Task::Store { file: file.clone(), volume, folder },
        Entry::Folder(inside) => Task::StoreFolder { name: item.name.clone(), inside: inside.clone(), volume, folder },
    }
}

/// What puts an entry of a floppy in a folder of this computer, and its
/// label.
fn save_task(item: &Item, entry: &Entry, format: FileFormat, into: &Path) -> (String, Task) {
    let into = into.to_path_buf();
    let task = match entry {
        Entry::File(file) => Task::Save { file: file.clone(), format, into },
        Entry::Folder(inside) => Task::SaveFolder { name: item.name.clone(), inside: inside.clone(), format, into },
    };
    (t!("file-manager-job-copy", name = item.shown_name()), task)
}

/// `fs.file.put`'s parameters for a file of this computer, last changed at
/// `modified`: PCFA when it carries the NSInterop seal, else plain under
/// its own name, as `version` or the one in its name, with the type
/// GlobalView gives its suffix.  An incomplete file joins its other parts.
pub fn import_params(volume: &str, folder: &[String], name: &str, version: Option<u16>, modified: Option<i64>, bytes: &[u8]) -> Value {
    if floppy::is_incomplete(bytes) {
        return json!({"volume": volume, "path": folder, "format": "parts", "data": crate::base64::encode(bytes)});
    }
    let format = FileFormat::sniff(bytes);
    let mut p = json!({"volume": volume, "path": folder, "format": format.api(), "data": crate::base64::encode(bytes)});
    if let (FileFormat::Raw, Some(o)) = (format, p.as_object_mut()) {
        let (base, own) = split_version(name);
        o.insert("name".into(), json!(base));
        if let Some(v) = version.or(own) {
            o.insert("version".into(), json!(v));
        }
        if let Some(t) = file_types::for_file_name(base) {
            o.insert("type".into(), json!(t));
        }
        if let Some(t) = modified {
            o.insert("createdOn".into(), json!(t));
            o.insert("modifiedOn".into(), json!(t));
        }
    }
    p
}

/// Give a plain file's `fs.file.put` what the archive it is from says of
/// it, in place of what its suffix and this computer do.
fn give(params: &mut Value, facts: &Facts) {
    let Some(o) = params.as_object_mut() else { return };
    if let Some(t) = facts.file_type {
        o.insert("type".into(), json!(t));
    }
    if let Some(t) = facts.created {
        o.insert("createdOn".into(), json!(t));
        o.insert("modifiedOn".into(), json!(t));
    }
    if let Some(a) = &facts.author {
        o.insert("createdBy".into(), json!(a));
    }
}

/// What a finished store says in Activity.
fn put_text(p: &Put) -> String {
    match p {
        Put::Incomplete { name, .. } => t!("file-manager-floppy-stored-incomplete", name = name),
        Put::Stored(s) => stored_text(s),
    }
}

fn stored_text(s: &Stored) -> String {
    if s.items > 1 { t!("file-manager-stored-entries", name = s.name, version = s.version, count = s.items) } else { t!("file-manager-stored", name = s.name, version = s.version) }
}

fn unreadable(path: &Path, e: &std::io::Error) -> String {
    t!("file-manager-cannot-read", path = path.display().to_string(), error = e.to_string())
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

// --- imports ---

/// Workers that send files of this computer, several at once.  One starts
/// for each file given until there are enough, and ends when none waits.
struct ImportPool {
    queue: Arc<Mutex<Waiting>>,
    tx: mpsc::Sender<ImportDone>,
    rx: mpsc::Receiver<ImportDone>,
    in_flight: usize,
}

/// The files no worker has taken yet, and how many workers there are.
#[derive(Default)]
struct Waiting {
    files: VecDeque<ImportFile>,
    workers: usize,
}

/// A file waiting to be imported.
struct ImportFile {
    id: JobId,
    file: PathBuf,
    volume: String,
    folder: Vec<String>,
    version: Option<u16>,
    archive: Option<Arc<Archive>>,
}

struct ImportDone {
    id: JobId,
    outcome: Result<Put, String>,
    dest: Place,
}

/// A file read, with the bytes the server must hold after it is stored
/// (None for PCFA and parts, which it unpacks).
struct ImportReady {
    id: JobId,
    params: Value,
    size: Option<u64>,
    dest: Place,
}

const IMPORT_WORKERS: usize = 6;
const IMPORT_BATCH_MAX_ITEMS: usize = 16;
const IMPORT_BATCH_MAX_RAW: u64 = 4 << 20;
const IMPORT_SINGLE_THRESHOLD: u64 = 2 << 20;

impl ImportPool {
    fn new() -> ImportPool {
        let (tx, rx) = mpsc::channel();
        ImportPool { queue: Arc::default(), tx, rx, in_flight: 0 }
    }

    fn send(&mut self, file: ImportFile, conn: &Connection) -> Result<(), String> {
        let mut waiting = lock(&self.queue);
        waiting.files.push_back(file);
        if waiting.workers < IMPORT_WORKERS {
            let (queue, tx, endpoint, wake) = (self.queue.clone(), self.tx.clone(), conn.endpoint.clone(), conn.wake());
            let started = host::spawn(format!("fs-import-{}", waiting.workers), move || Box::pin(import(queue, endpoint, tx, wake)));
            match started {
                Ok(()) => waiting.workers += 1,
                Err(e) if waiting.workers == 0 => {
                    waiting.files.pop_back();
                    return Err(e.to_string());
                }
                Err(_) => {}
            }
        }
        self.in_flight += 1;
        Ok(())
    }
}

fn lock(queue: &Mutex<Waiting>) -> std::sync::MutexGuard<'_, Waiting> {
    queue.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One worker.
async fn import(queue: Arc<Mutex<Waiting>>, endpoint: Endpoint, tx: mpsc::Sender<ImportDone>, wake: Waker) {
    let mut client = Client::new(endpoint);
    while let Some(batch) = take_batch(&queue) {
        send_import_batch(&mut client, batch, &tx, &wake).await;
    }
}

/// The next files to send in one request: small ones together, a large
/// one alone.  None when none waits, which ends the worker: it is counted
/// out under the same lock, so a file that comes later starts another.
fn take_batch(queue: &Mutex<Waiting>) -> Option<Vec<ImportFile>> {
    let size = |f: &ImportFile| host::fs::metadata(&f.file).map_or(0, |m| m.len());
    let mut waiting = lock(queue);
    let Some(first) = waiting.files.pop_front() else {
        waiting.workers -= 1;
        return None;
    };
    let mut total = size(&first);
    let mut batch = vec![first];
    while total <= IMPORT_SINGLE_THRESHOLD && batch.len() < IMPORT_BATCH_MAX_ITEMS {
        let fits = |f: &mut ImportFile| {
            total += size(f);
            total <= IMPORT_BATCH_MAX_RAW
        };
        let Some(next) = waiting.files.pop_front_if(fits) else { break };
        batch.push(next);
    }
    Some(batch)
}

fn read_import(f: &ImportFile) -> Result<(Value, Option<u64>), String> {
    let bytes = kit::read_file(&f.file)?;
    let modified = host::fs::metadata(&f.file).ok().and_then(|m| modified_on(&m));
    let size = (FileFormat::sniff(&bytes) == FileFormat::Raw && !floppy::is_incomplete(&bytes)).then_some(bytes.len() as u64);
    let mut params = import_params(&f.volume, &f.folder, &file_name(&f.file), f.version, modified, &bytes);
    if let (Some(_), Some(facts)) = (size, f.archive.as_ref().and_then(|a| a.file(&f.file))) {
        give(&mut params, facts);
    }
    Ok((params, size))
}

/// The answer to a store, which is a failure when the server holds another
/// size than was sent.
fn import_outcome(answer: Result<Value, String>, sent: Option<u64>) -> Result<Put, String> {
    let put: Put = answer.and_then(|v| crate::model::parse("fs.file.put", v))?;
    match (sent, &put) {
        (Some(sent), Put::Stored(Stored { size: Some(held), .. })) if sent != *held => Err(t!("file-manager-stored-short", held = *held, sent = sent)),
        (Some(_) | None, _) => Ok(put),
    }
}

async fn send_import_batch(client: &mut Client, batch: Vec<ImportFile>, tx: &mpsc::Sender<ImportDone>, wake: &Waker) {
    let mut ready: Vec<ImportReady> = Vec::with_capacity(batch.len());
    for f in batch {
        let dest = Place::Server { volume: f.volume.clone(), path: f.folder.clone() };
        match read_import(&f) {
            Ok((params, size)) => ready.push(ImportReady { id: f.id, params, size, dest }),
            Err(e) => {
                let _ = tx.send(ImportDone { id: f.id, outcome: Err(e), dest });
            }
        }
    }
    let answers: Vec<Result<Value, String>> = if let [one] = ready.as_mut_slice() {
        vec![client.ask("fs.file.put", one.params.take()).await.map_err(|e| e.to_string())]
    } else {
        let calls: Vec<(&str, Value)> = ready.iter_mut().map(|r| ("fs.file.put", r.params.take())).collect();
        match client.ask_all(&calls).await {
            Ok(answers) => answers.into_iter().map(|a| a.map_err(|e| e.to_string())).collect(),
            Err(e) => vec![Err(e.to_string()); calls.len()],
        }
    };
    // One answer each: a file the server said nothing of has failed.
    let answers = answers.into_iter().chain(std::iter::repeat_with(|| Err(t!("file-manager-no-answer"))));
    for (r, answer) in ready.into_iter().zip(answers) {
        let _ = tx.send(ImportDone { id: r.id, outcome: import_outcome(answer, r.size), dest: r.dest });
    }
    (wake)();
}

/// Take in what the workers finished, and give them every queued import.
fn pump_imports(here: &mut Here, st: &mut State) {
    let tr = &mut st.transfers;
    let done: Vec<ImportDone> = tr.imports.iter().flat_map(|p| p.rx.try_iter()).collect();
    if let Some(pool) = &mut tr.imports {
        pool.in_flight = pool.in_flight.saturating_sub(done.len());
    }
    for d in done {
        tr.answered(here.conn, d.id, d.outcome.map(|p| put_text(&p)));
        tr.touched(d.dest);
    }
    for j in &mut tr.jobs {
        let (JobState::Queued, Some(Task::Import { file, volume, folder, version, archive })) = (&j.state, &j.task) else { continue };
        let pool = tr.imports.get_or_insert_with(ImportPool::new);
        let file = ImportFile { id: j.id, file: file.clone(), volume: volume.clone(), folder: folder.clone(), version: *version, archive: archive.clone() };
        j.state = pool.send(file, here.conn).map_or_else(JobState::Failed, |()| JobState::Running);
    }
    if tr.imports.as_ref().is_some_and(|p| p.in_flight == 0) {
        tr.imports = None;
    }
}

// --- the rest, one at a time ---

/// Move the transfers on: take what the server answered, start the next.
/// A failure opens Activity.
pub fn pump(here: &mut Here, st: &mut State) {
    pump_imports(here, st);
    if !matches!(st.transfers.running, Running::Idle) {
        pump_running(here, st);
    }
    if matches!(st.transfers.running, Running::Idle) {
        start_next(here, st);
    }
    let over = !st.transfers.under_way();
    if over {
        host::fs::give_out(|p| p.extension().is_some_and(|e| e == "incomplete"));
    }
    if over && std::mem::take(&mut st.transfers.unpolled) {
        here.conn.refresh();
    }
    // At most every 400 ms while they go on, and once more after the last.
    if !st.transfers.touched.is_empty() && (over || st.transfers.listed.is_none_or(|t| t.elapsed() >= Duration::from_millis(400))) {
        st.transfers.listed = Some(Instant::now());
        for place in std::mem::take(&mut st.transfers.touched) {
            st.relist(&place);
        }
    }
    let failed = st.transfers.failed();
    if failed > 0 && st.failures_seen == 0 {
        st.activity = true;
    }
    st.failures_seen = failed;
}

fn answered<T>(value: Option<Result<T, String>>) -> Result<T, String> {
    value.unwrap_or_else(|| Err(t!("file-manager-no-answer")))
}

fn pump_running(here: &mut Here, st: &mut State) {
    match std::mem::take(&mut st.transfers.running) {
        Running::Idle => {}
        Running::Getting(id, mut f, into) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Getting(id, f, into);
                return;
            }
            let saved = answered(f.value.take()).and_then(|data| kit::save_in(&into, &data.file_name(), &data.data, data.created_on));
            st.transfers.finish(id, saved.map(|p| t!("file-manager-saved-as", file = file_name(&p))));
            st.transfers.touched(Place::Host(into));
        }
        Running::Relocating(id, how, mut f, changed) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Relocating(id, how, f, changed);
                return;
            }
            let done = answered(f.value.take()).map(|made| match how {
                Relocation::Copy => t!("file-manager-stored", name = made.name, version = made.version),
                Relocation::Move => t!("file-manager-moved", name = made.name),
            });
            st.transfers.answered(here.conn, id, done);
            for place in changed {
                st.transfers.touched(place);
            }
        }
        Running::Listing(id, mut f, from, made) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Listing(id, f, from, made);
                return;
            }
            let done = answered(f.value.take()).map(|entries| {
                for e in &entries {
                    let (volume, path) = (from.volume.clone(), server_path(&from.path, &e.path_name()));
                    let task = if e.is_directory {
                        Task::ExportFolder { volume, path, name: e.name.clone(), into: made.clone() }
                    } else {
                        Task::Export { volume, path, format: FileFormat::Raw, into: made.clone() }
                    };
                    st.transfers.queue(Ok((t!("file-manager-job-save", name = e.name), task)));
                }
                made_text(&file_name(&made), entries.len())
            });
            st.transfers.finish(id, done);
            if let Some(into) = made.parent() {
                st.transfers.touched(Place::Host(into.to_path_buf()));
            }
        }
        Running::Making(id, mut f, items, archive, dest) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Making(id, f, items, archive, dest);
                return;
            }
            let done = answered(f.value.take()).map(|made| {
                let key = made.key.unwrap_or_else(|| path_part(PartKind::Folder, &made.name, made.version));
                queue_folder(&mut st.transfers, &items, &archive, &dest.inside(&key));
                made_text(&made.name, items.len())
            });
            st.transfers.answered(here.conn, id, done);
            st.transfers.touched(dest);
        }
        Running::Joining(id, mut f, format, into, leaving) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Joining(id, f, format, into, leaving);
                return;
            }
            let parts = answered(f.value.take()).and_then(|data| {
                let bytes = crate::base64::decode(&data.data).ok_or_else(|| t!("shared-damaged-file"))?;
                floppy::decode(&data.name, &bytes).map(OnFloppy::Named)
            });
            match (parts, &into) {
                (Ok(file), Place::Server { volume, path }) => {
                    let mut put = Fetch::default();
                    put.request(here.conn, "fs.file.put", floppy::put_params(volume, path, &file));
                    st.transfers.running = Running::Storing(id, put, into, leaving);
                }
                (Ok(file), Place::Host(dir)) => {
                    st.transfers.finish(id, floppy::save(dir, &file, format));
                    st.transfers.touched(into);
                }
                (Ok(_), Place::Floppy { .. }) => st.transfers.finish(id, Err(t!("file-manager-floppy-read-only"))),
                (Err(why), _) => st.transfers.finish(id, Err(why)),
            }
        }
        Running::Storing(id, mut f, into, leaving) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Storing(id, f, into, leaving);
                return;
            }
            st.transfers.touched(into);
            match (answered(f.value.take()).map(|p| put_text(&p)), leaving) {
                (Ok(text), Some(l)) => {
                    let mut delete = Fetch::default();
                    delete.request(here.conn, "fs.file.delete", l.params);
                    st.transfers.running = Running::Removing(id, delete, text, l.from);
                }
                (done, _) => st.transfers.answered(here.conn, id, done),
            }
        }
        Running::Removing(id, mut f, text, from) => {
            if !f.poll(here.conn) {
                st.transfers.running = Running::Removing(id, f, text, from);
                return;
            }
            st.transfers.answered(here.conn, id, answered(f.value.take()).map(|_| text));
            st.transfers.touched(from);
        }
    }
}

fn made_text(name: &str, entries: usize) -> String {
    match entries {
        0 => t!("file-manager-made-folder-empty", name = name),
        n => t!("file-manager-made-folder-queued", name = name, count = n),
    }
}

fn start_next(here: &mut Here, st: &mut State) {
    let next = st.transfers.jobs.iter_mut().find(|j| j.state == JobState::Queued && !matches!(j.task, Some(Task::Import { .. })));
    let Some((job, task)) = next.and_then(|j| j.task.clone().map(|t| (j, t))) else { return };
    job.state = JobState::Running;
    let id = job.id;
    match task {
        // The import workers take these.
        Task::Import { .. } => {}
        Task::Export { volume, path, format, into } => {
            let mut get = Fetch::default();
            get.request(here.conn, "fs.file.get", json!({"volume": volume, "path": path, "format": format.api()}));
            st.transfers.running = Running::Getting(id, get, into);
        }
        Task::Copy { volume, path, to_volume, to_path } => {
            let mut copy = Fetch::default();
            copy.request(here.conn, "fs.file.copy", json!({"volume": volume, "path": path, "toVolume": to_volume, "toPath": to_path}));
            st.transfers.running = Running::Relocating(id, Relocation::Copy, copy, vec![Place::Server { volume: to_volume, path: to_path }]);
        }
        Task::Move { volume, path, to_volume, to_path } => {
            let mut mv = Fetch::default();
            mv.request(here.conn, "fs.file.move", json!({"volume": volume, "path": path, "toVolume": to_volume, "toPath": to_path}));
            let from = path.split_last().map_or_else(Vec::new, |(_, up)| up.to_vec());
            st.transfers.running = Running::Relocating(id, Relocation::Move, mv, vec![Place::Server { volume, path: from }, Place::Server { volume: to_volume, path: to_path }]);
        }
        Task::Local { file, into } => {
            let done = copy_local(&file, &into).map(|c| {
                for left in c.left_out {
                    let label = t!("file-manager-job-copy", name = file_name(&left.file));
                    st.transfers.add(label, Some(Task::Local { file: left.file, into: left.into }), JobState::Failed(left.why));
                }
                t!("file-manager-saved-as", file = file_name(&c.made))
            });
            st.transfers.finish(id, done);
            st.transfers.touched(Place::Host(into));
        }
        Task::MoveLocal { from, into } => {
            st.transfers.finish(id, move_local(&from, &into).map(|p| t!("file-manager-moved", name = file_name(&p))));
            if let Some(p) = from.parent() {
                st.transfers.touched(Place::Host(p.to_path_buf()));
            }
            st.transfers.touched(Place::Host(into));
        }
        Task::ExportFolder { volume, path, name, into } => match make_dir(&into, &kit::safe_name(&name)) {
            Ok(made) => {
                let mut list = Fetch::default();
                list.request(here.conn, "fs.browse", json!({"volume": volume, "path": path}));
                st.transfers.running = Running::Listing(id, list, ServerFolder { volume, path }, made);
            }
            Err(e) => st.transfers.finish(id, Err(e)),
        },
        // Read before the folder is made: one that can't be read leaves no
        // empty folder there, and another try makes no second one.
        Task::Folder { dir, volume, folder, archive: around } => match list_host(&dir) {
            Ok(items) => {
                let (items, archive) = st.transfers.archive_among(items, around.clone());
                let named = |a: &Option<Arc<Archive>>| a.as_ref().and_then(|a| a.folder(&dir)).map(str::to_string);
                let name = named(&archive).or_else(|| named(&around)).unwrap_or_else(|| file_name(&dir));
                let mut make = Fetch::default();
                make.request(here.conn, "fs.folder.add", json!({"volume": volume, "path": folder, "name": name}));
                st.transfers.running = Running::Making(id, make, items, archive, Place::Server { volume, path: folder });
            }
            Err(e) => st.transfers.finish(id, Err(e)),
        },
        Task::Store { file, volume, folder } => {
            let mut put = Fetch::default();
            put.request(here.conn, "fs.file.put", floppy::put_params(&volume, &folder, &file));
            st.transfers.running = Running::Storing(id, put, Place::Server { volume, path: folder }, None);
        }
        Task::Save { file, format, into } => {
            st.transfers.finish(id, floppy::save(&into, &file, format));
            st.transfers.touched(Place::Host(into));
        }
        Task::StoreFolder { name, inside, volume, folder } => {
            let mut make = Fetch::default();
            make.request(here.conn, "fs.folder.add", json!({"volume": volume, "path": folder, "name": name, "reuse": true}));
            st.transfers.running = Running::Making(id, make, inside.to_vec(), None, Place::Server { volume, path: folder });
        }
        Task::SaveFolder { name, inside, format, into } => {
            let made = floppy::folder_in(&into, &name).map(|made| {
                for item in inside.iter() {
                    if let Source::Floppy(_, entry) = &item.source {
                        st.transfers.queue(Ok(save_task(item, entry, format, &made)));
                    }
                }
                made_text(&file_name(&made), inside.len())
            });
            st.transfers.finish(id, made);
            st.transfers.touched(Place::Host(into));
        }
        Task::JoinLocal { file, how, format, into } => {
            st.transfers.finish(id, join_local(&file, how, format, &into));
            if let (Relocation::Move, Some(from)) = (how, file.parent()) {
                st.transfers.touched(Place::Host(from.to_path_buf()));
            }
            st.transfers.touched(Place::Host(into));
        }
        Task::Join { params, from, how, format, into } => {
            let mut get = Fetch::default();
            get.request(here.conn, "fs.file.get", params.clone());
            let leaving = (how == Relocation::Move).then_some(Leaving { params, from });
            st.transfers.running = Running::Joining(id, get, format, into, leaving);
        }
    }
}

/// Queue the entries of a folder of this computer, or of one in the names
/// of a floppy's files, into the server folder `to`, made for them.  A file
/// of this computer without a version in its name takes
/// the lowest that none beside it has, so that `Memo` and `Memo!2` keep
/// their versions whichever arrives first.
fn queue_folder(transfers: &mut Transfers, items: &[Item], archive: &Option<Arc<Archive>>, to: &Place) {
    let Place::Server { volume, path } = to else { return };
    let mut items: Vec<&Item> = items.iter().collect();
    items.sort_by(|a, b| a.key.cmp(&b.key));
    let mut taken: BTreeSet<(String, u16)> = items.iter().filter(|i| !i.folder).filter_map(|i| split_version(&i.key).1.map(|v| (i.name.to_lowercase(), v))).collect();
    for item in items {
        let file = match &item.source {
            Source::Host(file) => file,
            Source::Floppy(_, entry) => {
                transfers.queue(Ok((t!("file-manager-job-copy-to", name = item.shown_name(), folder = to.folder_text()), store_task(item, entry, volume, path))));
                continue;
            }
            Source::Server(_) => continue,
        };
        let version = (!item.folder && item.version.is_none()).then(|| (1..=65534).find(|v| taken.insert((item.name.to_lowercase(), *v)))).flatten();
        let (volume, folder) = (volume.clone(), path.clone());
        let task = if item.folder { Task::Folder { dir: file.clone(), volume, folder, archive: archive.clone() } } else { Task::Import { file: file.clone(), volume, folder, version, archive: archive.clone() } };
        transfers.queue(Ok((t!("file-manager-job-copy-to", name = item.name, folder = to.folder_text()), task)));
    }
}

// --- this computer's own files ---

/// Put the incomplete file `file` with what the folder `into` has of it.
fn join_local(file: &Path, how: Relocation, format: FileFormat, into: &Path) -> Result<String, String> {
    let name = file_name(file);
    let parts = floppy::decode(&name, &kit::read_file(file)?)?;
    let done = floppy::save(into, &OnFloppy::Named(parts), format)?;
    match how {
        Relocation::Copy => {}
        Relocation::Move => host::fs::remove_file(file).map_err(|e| t!("file-manager-not-deleted", name = name, error = e.to_string()))?,
    }
    Ok(done)
}

/// Move a file or folder of this computer into the folder `into`, never
/// over what is there.
pub fn move_local(from: &Path, into: &Path) -> Result<PathBuf, String> {
    let name = file_name(from);
    if host::fs::is_dir(from) && into.starts_with(from) {
        return Err(t!("file-manager-copy-into-itself", name = name));
    }
    if from.parent() == Some(into) {
        return Ok(from.to_path_buf());
    }
    let to = into.join(&name);
    if host::fs::symlink_metadata(&to).is_err() && host::fs::rename(from, &to).is_ok() {
        return Ok(to);
    }
    // Taken, or on another disk.
    let copy = copy_local(from, into)?;
    if let Some(left) = copy.left_out.into_iter().next() {
        return Err(left.why);
    }
    let r = if host::fs::is_dir(from) { host::fs::remove_dir_all(from) } else { host::fs::remove_file(from) };
    r.map_err(|e| t!("file-manager-not-deleted", name = name, error = e.to_string()))?;
    Ok(copy.made)
}

/// What `copy_local` made, and what of a folder it could not copy.
#[derive(Debug, PartialEq, Eq)]
pub struct LocalCopy {
    pub made: PathBuf,
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub file: PathBuf,
    /// The folder it was to go into.
    pub into: PathBuf,
    pub why: String,
}

/// Copy a file or a folder of this computer into the folder `into`, with
/// its times and permissions, under its own name or "name (1)" and on.
pub fn copy_local(from: &Path, into: &Path) -> Result<LocalCopy, String> {
    let meta = host::fs::metadata(from).map_err(|e| unreadable(from, &e))?;
    let name = file_name(from);
    if !meta.is_dir() {
        host::fs::File::open(from).map_err(|e| unreadable(from, &e))?;
        let made = kit::write_new(into, &name, |out| host::fs::fill(out, from, &meta))
        .map_err(|e| match e {
            kit::NotWritten::Refused(why) => why,
            kit::NotWritten::Broken(e) => t!("file-manager-copy-not-written", error = e.to_string()),
        })?;
        return Ok(LocalCopy { made, left_out: Vec::new() });
    }
    if into.starts_with(from) {
        return Err(t!("file-manager-copy-into-itself", name = name));
    }
    let entries: Vec<_> = host::fs::read_dir(from).map_err(|e| unreadable(from, &e))?.collect::<Result<_, _>>().map_err(|e| unreadable(from, &e))?;
    let made = make_dir(into, &name)?;
    let mut left_out = Vec::new();
    for e in entries {
        match copy_local(&e.path(), &made) {
            Ok(copy) => left_out.extend(copy.left_out),
            Err(why) => left_out.push(LeftOut { file: e.path(), into: made.clone(), why }),
        }
    }
    // Filling it changed its time.  Not every system opens a folder.
    if let (Ok(time), Ok(dir)) = (meta.modified(), host::fs::File::open(&made)) {
        let _ = dir.set_modified(time);
    }
    Ok(LocalCopy { made, left_out })
}

/// Make the folder `name` in `into`, or "name (1)" and on when it is
/// taken; where it was made.
pub fn make_dir(into: &Path, name: &str) -> Result<PathBuf, String> {
    (0..1000)
        .map(|n| into.join(if n == 0 { name.to_string() } else { format!("{name} ({n})") }))
        .find_map(|p| match host::fs::create_dir(&p) {
            Ok(()) => Some(Ok(p)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
            Err(e) => Some(Err(t!("file-manager-folder-not-made", path = into.display().to_string(), error = e.to_string()))),
        })
        .unwrap_or_else(|| Err(t!("file-manager-too-many-copies", name = name, path = into.display().to_string())))
}

/// Delete entries of this computer: files, and folders with everything in
/// them. What could not be deleted, and why.
pub fn remove_local(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match &i.source {
            Source::Host(p) => {
                let r = if host::fs::is_dir(p) { host::fs::remove_dir_all(p) } else { host::fs::remove_file(p) };
                r.err().map(|e| t!("file-manager-not-deleted", name = i.name, error = e.to_string()))
            }
            Source::Server(_) | Source::Floppy(..) => None,
        })
        .collect()
}

/// When a file was last changed, in seconds since 1970.
pub fn modified_on(meta: &host::fs::Metadata) -> Option<i64> {
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_secs()).ok()
}

// --- Activity ---

/// Activity's buttons.
pub fn activity_buttons(ui: &mut egui::Ui, transfers: &mut Transfers) {
    if !transfers.jobs.is_empty() && ui.button(t!("file-manager-clear")).clicked() {
        transfers.clear();
    }
    if transfers.can_retry() && ui.button(t!("file-manager-retry-failed")).clicked() {
        transfers.retry_failed();
    }
}

/// The transfers, newest first, with the failed ones on top.
pub fn activity(ui: &mut egui::Ui, transfers: &Transfers) {
    if transfers.jobs.is_empty() {
        widgets::quiet(ui, t!("file-manager-no-transfers"));
    }
    let (failed, others): (Vec<&Job>, Vec<&Job>) = transfers.jobs.iter().rev().partition(|j| matches!(j.state, JobState::Failed(_)));
    for (n, job) in failed.into_iter().chain(others).enumerate() {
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
                    JobState::Queued => t!("file-manager-job-waiting"),
                    JobState::Running => t!("file-manager-job-under-way"),
                    JobState::Done(t) | JobState::Failed(t) => t.clone(),
                };
                ui.add(egui::Label::new(egui::RichText::new(detail).small().color(style::secondary(ui.visuals()))).wrap());
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: u64) -> ImportFile {
        ImportFile { id: JobId(id), file: "/nonexistent".into(), volume: "Vol".into(), folder: vec!["Plans".into()], version: None, archive: None }
    }

    #[test]
    fn an_import_worker_ends_when_no_file_waits_and_the_next_file_starts_another() {
        let queue = Mutex::new(Waiting { files: (0..40).map(file).collect(), workers: 1 });
        let sizes: Vec<usize> = std::iter::from_fn(|| take_batch(&queue)).map(|b| b.len()).collect();
        assert_eq!(sizes, [16, 16, 8]);
        assert_eq!(lock(&queue).workers, 0, "so `send` starts one again");
    }

    fn host(name: &str, folder: bool) -> Item {
        let (base, version) = split_version(name);
        Item { key: name.into(), name: base.into(), folder, size: Size::Unknown, kind: String::new(), version: version.map(u32::from), modified: None, pages: None, source: Source::Host(Path::new("/x").join(name)) }
    }

    #[test]
    fn a_folder_made_on_the_server_queues_what_is_in_it() {
        let mut tr = Transfers::default();
        queue_folder(&mut tr, &[host("a.txt", false), host("Sub", true)], &None, &Place::on_server("Vol", "Plans/Reports!2"));
        let tasks: Vec<_> = tr.jobs.iter().filter_map(|j| j.task.clone()).collect();
        let expected = vec!["Plans".to_string(), "Reports!2".to_string()];
        assert!(tasks.iter().any(|t| matches!(t, Task::Folder { folder, .. } if *folder == expected)), "the subfolder is made inside the new folder");
        assert!(tasks.iter().any(|t| matches!(t, Task::Import { folder, .. } if *folder == expected)));
    }

    #[test]
    fn a_folders_files_keep_their_versions_whichever_arrives_first() {
        let mut tr = Transfers::default();
        let names = ["AltoD0.eb", "AltoD0.eb!2", "Memo", "Memo!1", "memo!3", "note", "Note"];
        queue_folder(&mut tr, &names.map(|n| host(n, false)), &None, &Place::on_server("Vol", "Plans"));
        let got: Vec<(String, Option<u16>)> = tr.jobs.iter().filter_map(|j| if let Some(Task::Import { file, version, .. }) = &j.task { Some((file_name(file), *version)) } else { None }).collect();
        let version = |n: &str| got.iter().find(|(name, _)| name == n).unwrap().1;
        assert_eq!((version("AltoD0.eb"), version("AltoD0.eb!2")), (Some(1), None), "the second's is in its name");
        assert_eq!(version("Memo"), Some(2), "1 and 3 are taken");
        assert_eq!((version("Note"), version("note")), (Some(1), Some(2)), "Filing takes them for one name");
    }

    #[test]
    fn a_file_the_server_holds_short_is_a_failed_transfer() {
        let answer = |size: u64| Ok(json!({"name": "Memo", "version": 1, "items": 1, "size": size}));
        assert!(import_outcome(answer(3), Some(3)).is_ok());
        assert!(import_outcome(answer(0), Some(3)).is_err());
        assert!(import_outcome(answer(0), None).is_ok(), "a PCFA file is unpacked");
        assert!(import_outcome(Err("refused".into()), Some(3)).is_err());
    }

    #[test]
    fn clearing_the_list_does_not_mix_up_the_transfers_under_way() {
        let mut tr = Transfers::default();
        let task = Task::Local { file: "/a".into(), into: "/b".into() };
        for n in 0..3 {
            tr.queue(Ok((format!("job {n}"), task.clone())));
        }
        let (first, last) = (tr.jobs[0].id, tr.jobs[2].id);
        tr.finish(first, Ok("done".into()));
        tr.clear();
        tr.finish(last, Err("no".into()));
        assert_eq!(tr.jobs.iter().map(|j| j.state.clone()).collect::<Vec<_>>(), [JobState::Queued, JobState::Failed("no".into())]);
    }

    #[test]
    fn failed_transfers_are_tried_again_and_the_impossible_ones_are_not() {
        let mut tr = Transfers::default();
        tr.queue(Err(("Move".into(), "Not there.".into())));
        assert!(!tr.can_retry());
        tr.queue(Ok(("Copy".into(), Task::Local { file: "/a".into(), into: "/b".into() })));
        let id = tr.jobs[1].id;
        tr.finish(id, Err("no".into()));
        assert_eq!((tr.failed(), tr.can_retry()), (2, true));
        tr.retry_failed();
        assert_eq!((tr.failed(), tr.waiting()), (1, 1));
    }
}
