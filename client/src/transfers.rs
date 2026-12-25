//! Files on their way between this computer and the server, and from one
//! folder of the server to another: one after the other, in the order
//! asked for, whatever page is shown.

use crate::link::{add, Ask, Link, Problem};
use crate::model::{Entry, EntryKind, Form, Part, Place};
use drongo_manager::ui::kit;
use drongo_manager::{base64, file_types, host};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Something of the server's that is saved here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    File(Place),
    Attached { letter: u32, part: usize },
    /// A printed document, as a PDF.
    Printed(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    Upload { from: PathBuf, into: Place },
    Download { what: What, folder: bool, form: Form, to: PathBuf },
    /// Within the server.
    Copy { from: Place, into: Place },
    Move { from: Place, into: Place },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    /// How many bytes of how many are here, when that is known.
    Running { done: u64, size: u64 },
    /// What came of it.
    Done(String),
    Failed(String),
}

pub struct Job {
    pub name: String,
    pub work: Work,
    pub stage: Stage,
    /// Made by a folder's job, for something in it.
    of_folder: bool,
}

impl Job {
    /// "Upload Memo".
    pub fn title(&self) -> String {
        let name = &self.name;
        match self.work {
            Work::Upload { .. } => t!("transfer-upload", name = name),
            Work::Download { .. } => t!("transfer-download", name = name),
            Work::Copy { .. } => t!("transfer-copy", name = name),
            Work::Move { .. } => t!("transfer-move", name = name),
        }
    }
}

#[derive(Default)]
pub struct Transfers {
    pub jobs: Vec<Job>,
    ask: Ask<Value>,
    /// The part of a download that is here.
    bytes: Vec<u8>,
    /// Grows whenever something changed on the server.
    pub changes: u64,
    /// What became of the downloads since somebody last looked.
    pub news: Vec<Result<String, String>>,
    /// Something was saved that a browser has still to hand over.
    saved: bool,
}

/// The largest file sent up, as the server takes it.
const MOST: u64 = kit::MAX_PAYLOAD;

impl Transfers {
    pub fn add(&mut self, name: impl Into<String>, work: Work) {
        self.push(name.into(), work, false);
    }

    fn push(&mut self, name: String, work: Work, of_folder: bool) {
        self.jobs.push(Job { name, work, stage: Stage::Waiting, of_folder });
    }

    /// Something that never became a job.
    pub fn failed(&mut self, name: String, why: String) {
        self.jobs.push(Job { name, work: Work::Upload { from: PathBuf::new(), into: Place::default() }, stage: Stage::Failed(why), of_folder: false });
    }

    /// Save `entry` of the folder `place` in the downloads folder.
    pub fn download(&mut self, place: &Place, entry: &Entry, form: Form) {
        self.save(&entry.name, What::File(place.child(&entry.key)), entry.kind != EntryKind::File, form);
    }

    /// Save something in the downloads folder.
    pub fn save(&mut self, name: &str, what: What, folder: bool, form: Form) {
        let to = host::downloads().unwrap_or_else(host::home);
        self.add(name, Work::Download { what, folder, form, to });
    }

    pub fn busy(&self) -> bool {
        self.jobs.iter().any(|j| matches!(j.stage, Stage::Waiting | Stage::Running { .. }))
    }

    pub fn failures(&self) -> usize {
        self.jobs.iter().filter(|j| matches!(j.stage, Stage::Failed(_))).count()
    }

    /// Forget those that are over.
    pub fn clear(&mut self) {
        self.jobs.retain(|j| matches!(j.stage, Stage::Waiting | Stage::Running { .. }));
    }

    /// Move on; call in every frame.
    pub fn work(&mut self, link: &mut Link) {
        let running = |j: &Job| matches!(j.stage, Stage::Running { .. });
        if let Some(n) = self.jobs.iter().position(running) {
            if self.ask.poll(link) {
                match self.ask.value.take() {
                    Some(Ok(v)) => self.came(link, n, v),
                    Some(Err(p)) => self.over(n, Err(p.words())),
                    None => {}
                }
            }
        } else if let Some(n) = self.jobs.iter().position(|j| j.stage == Stage::Waiting) {
            self.bytes.clear();
            if let Some(j) = self.jobs.get_mut(n) {
                j.stage = Stage::Running { done: 0, size: 0 };
            }
            self.start(link, n);
        } else if std::mem::take(&mut self.saved) {
            host::fs::give_out(|_| false);
        }
    }

    fn over(&mut self, n: usize, end: Result<String, String>) {
        if let Some(j) = self.jobs.get_mut(n) {
            if !j.of_folder && matches!(j.work, Work::Download { .. }) {
                self.news.push(end.clone().map_err(|why| format!("{}: {why}", j.name)));
            }
            j.stage = match end {
                Ok(said) => Stage::Done(said),
                Err(why) => Stage::Failed(why),
            };
        }
        // Of a folder only what went wrong is told apart.
        if self.jobs.get(n).is_some_and(|j| j.of_folder && matches!(j.stage, Stage::Done(_))) {
            self.jobs.remove(n);
        }
    }

    fn start(&mut self, link: &mut Link, n: usize) {
        let Some(work) = self.jobs.get(n).map(|j| j.work.clone()) else { return };
        match work {
            Work::Upload { from, into } => {
                if let Err(why) = self.send_up(link, &from, &into) {
                    self.over(n, Err(why));
                }
            }
            Work::Download { what: What::File(place), folder: true, form: Form::Raw, .. } => self.ask.method(link, "files.list", json!({"place": place})),
            Work::Download { what, form, .. } => self.part(link, &what, form),
            Work::Copy { from, into } => self.ask.method(link, "files.copy", json!({"place": from, "into": into})),
            Work::Move { from, into } => self.ask.method(link, "files.move", json!({"place": from, "into": into})),
        }
    }

    fn part(&mut self, link: &mut Link, what: &What, form: Form) {
        let (form, at) = (form.code(), self.bytes.len());
        match what {
            What::File(place) => self.ask.method(link, "files.download", json!({"place": place, "form": form, "at": at})),
            What::Attached { letter, part } => self.ask.method(link, "mail.attachment", json!({"index": letter, "part": part, "form": form, "at": at})),
            What::Printed(id) => self.ask.method(link, "print.copy", json!({"id": id, "at": at})),
        }
    }

    fn send_up(&mut self, link: &mut Link, from: &Path, into: &Place) -> Result<(), String> {
        let name = kit::file_name(from);
        let facts = host::fs::metadata(from).map_err(|e| e.to_string())?;
        if facts.is_dir() {
            self.ask.method(link, "files.addFolder", json!({"place": into, "name": name}));
            return Ok(());
        }
        if facts.len() > MOST {
            return Err(Problem::Refused("tooLarge".into()).words());
        }
        let bytes = host::fs::read(from).map_err(|e| e.to_string())?;
        // What PC File Access wrapped says itself what it is.
        let wrapped = bytes.starts_with(&drongo::pcfa::SEAL.to_be_bytes()) && drongo::pcfa::parse(&bytes).is_ok();
        let mut call = json!({"place": into, "form": if wrapped { "pcfa" } else { "raw" }, "data": base64::encode(&bytes)});
        if !wrapped {
            add(&mut call, "name", json!(name));
            add(&mut call, "type", json!(file_types::for_file_name(&name).unwrap_or(0)));
        }
        self.ask.method(link, "files.upload", call);
        Ok(())
    }

    /// The answer to what job `n` asked.
    fn came(&mut self, link: &mut Link, n: usize, v: Value) {
        let Some(work) = self.jobs.get(n).map(|j| j.work.clone()) else { return };
        let end = match work {
            Work::Upload { from, into } => {
                self.changes += 1;
                self.sent_up(n, &from, &into, v)
            }
            Work::Copy { .. } | Work::Move { .. } => {
                self.changes += 1;
                stored(v)
            }
            Work::Download { what: What::File(place), folder: true, form: Form::Raw, to } => self.folder(n, &place, &to, v),
            Work::Download { what, form, to, .. } => {
                let Some((part, bytes)) = serde_json::from_value::<Part>(v).ok().and_then(|p| Some((base64::decode(&p.data)?, p))).map(|(b, p)| (p, b)) else {
                    return self.over(n, Err(Problem::NotUnderstood.words()));
                };
                self.bytes.extend_from_slice(&bytes);
                let done = self.bytes.len() as u64;
                if done < part.size && !bytes.is_empty() {
                    if let Some(j) = self.jobs.get_mut(n) {
                        j.stage = Stage::Running { done, size: part.size };
                    }
                    return self.part(link, &what, form);
                }
                let name = match (&what, form) {
                    (What::Printed(_), _) => format!("{}.pdf", part.name),
                    (_, Form::Pcfa) => drongo::pcfa::file_name(&part.name),
                    (_, Form::Raw) => part.name,
                };
                self.saved = true;
                let saved = kit::save_bytes(&to, &name, &std::mem::take(&mut self.bytes), None);
                saved.map(|p| t!("transfer-saved", name = kit::file_name(&p)))
            }
        };
        self.over(n, end);
    }

    /// A folder of this computer's was made there: what is in it follows.
    fn sent_up(&mut self, n: usize, from: &Path, into: &Place, v: Value) -> Result<String, String> {
        let made: Entry = serde_json::from_value(v.clone()).map_err(|_| Problem::NotUnderstood.words())?;
        if host::fs::is_dir(from) {
            let within = into.child(&made.key);
            let mut inside: Vec<PathBuf> = host::fs::read_dir(from).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
            inside.sort();
            self.follow(n, inside.into_iter().map(|p| (kit::file_name(&p), Work::Upload { from: p, into: within.clone() })));
        }
        stored(v)
    }

    /// The entries of a folder that is saved file by file.
    fn folder(&mut self, n: usize, place: &Place, to: &Path, v: Value) -> Result<String, String> {
        let list: Vec<Entry> = serde_json::from_value(v).map_err(|_| Problem::NotUnderstood.words())?;
        let name = self.jobs.get(n).map(|j| kit::safe_name(&j.name)).unwrap_or_default();
        let made = (0..1000).map(|k| to.join(kit::nth_name(&name, k))).find(|p| host::fs::symlink_metadata(p).is_err()).ok_or_else(|| Problem::Refused("failed".into()).words())?;
        host::fs::create_dir(&made).map_err(|e| e.to_string())?;
        self.follow(n, list.into_iter().map(|e| {
            let folder = e.kind != EntryKind::File;
            (e.name, Work::Download { what: What::File(place.child(&e.key)), folder, form: Form::Raw, to: made.clone() })
        }));
        Ok(t!("transfer-saved", name = kit::file_name(&made)))
    }

    /// Jobs right after job `n`.
    fn follow(&mut self, n: usize, more: impl Iterator<Item = (String, Work)>) {
        let more: Vec<Job> = more.map(|(name, work)| Job { name, work, stage: Stage::Waiting, of_folder: true }).collect();
        let at = (n + 1).min(self.jobs.len());
        self.jobs.splice(at..at, more);
    }
}

fn stored(v: Value) -> Result<String, String> {
    let e: Entry = serde_json::from_value(v).map_err(|_| Problem::NotUnderstood.words())?;
    Ok(t!("transfer-stored", name = e.name, version = e.version))
}
