//! Backup and restore of the File Service from the management API: now,
//! or on a schedule, a volume or one file drawer, to archive files on the
//! server's computer.  Rigid disk backup, set with the Executive's Set
//! Backup Parameters, is shown and can be run, stopped and restored from
//! too.  Both run in the background; `fs.backup.list` follows them.

use super::{bad, refused, Call, Fault};
use crate::parc::Site;
use crate::server::file_backups::{minute, Kind};
use crate::server::parc_mirror::Stage;
use crate::volumes::{backup_manifest, BackupParams, Destination, Existing, Increment, Medium, Place, State, Target, MAX_CYCLE};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The volume and drawer of a call, as they are named on the server.
fn target(c: &Call) -> Result<Target, Fault> {
    let volume = open_volume(c)?;
    let drawer = c.text_or("drawer", "")?.trim();
    if drawer.is_empty() {
        return Ok(Target::volume(&volume));
    }
    let d = c.server.fs.drawer(&volume, drawer).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("There is no file drawer {drawer}.")))?;
    Ok(Target { volume, drawer: d.name })
}

fn open_volume(c: &Call) -> Result<String, Fault> {
    let name = c.name("volume")?.to_string();
    let v = c.server.fs.volume(&name).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No volume {name}.")))?;
    if v.state == State::Closed {
        return Err(refused(format!("Volume {name} is closed.")));
    }
    Ok(v.name)
}

/// A target whose drawer may be gone, to change or forget its schedule.
fn named_target(c: &Call) -> Result<Target, Fault> {
    Ok(Target { volume: c.name("volume")?.to_string(), drawer: c.text_or("drawer", "")?.trim().to_string() })
}

fn increment(c: &Call, i: &Increment) -> Value {
    let archive = matches!(i.to, Destination::Archive(_));
    json!({
        "id": i.id, "volume": i.target.volume, "drawer": i.target.drawer, "number": i.number, "started": i.started, "finished": i.finished,
        "complete": i.complete, "full": i.full, "to": i.to.to_string(), "archive": archive, "here": c.server.fs.increment_place(i).path().exists(),
        "files": i.files, "bytes": i.bytes, "problem": i.problem,
    })
}

pub(super) fn fs_backup_list(c: &Call) -> Result<Value, Fault> {
    let s = c.server;
    let jobs = s.fs.backup_jobs().map_err(|e| refused(e.to_string()))?;
    let jobs: Vec<Value> = jobs
        .iter()
        .map(|(t, p)| {
            let (path, to) = match &p.medium {
                Medium::Archive { path } => (Some(path), path.clone()),
                Medium::Rigid { group, drawer, .. } => (None, format!("{group} <{drawer}>")),
            };
            json!({
                "volume": t.volume, "drawer": t.drawer, "path": path, "to": to, "epoch": p.epoch, "cycle": p.cycle, "automatic": p.automatic,
                "start": p.start, "stop": p.stop, "hours": p.hours, "problem": s.backup_refused(t).map(|(_, why)| why),
            })
        })
        .collect();
    let running: Vec<Value> = s
        .file_backups()
        .iter()
        .map(|r| {
            let kind = match r.kind {
                Kind::Backup | Kind::Automatic => "backup",
                Kind::Restore => "restore",
                Kind::Copy => "copy",
            };
            json!({
                "volume": r.target.volume, "drawer": r.target.drawer, "kind": kind, "started": r.started,
                "files": r.progress.files.load(Ordering::Relaxed), "bytes": r.progress.bytes.load(Ordering::Relaxed),
            })
        })
        .collect();
    let restored = s.last_restore().map(|r| json!({"volume": r.volume, "from": r.from, "finished": r.finished, "files": r.files, "problem": r.problem}));
    let increments: Vec<Value> = s.fs.increments("").iter().map(|i| increment(c, i)).collect();
    Ok(json!({"jobs": jobs, "increments": increments, "running": running, "restored": restored, "mirror": mirror(c)}))
}

/// Mirror from PARC Archive, the one under way or the last.
fn mirror(c: &Call) -> Value {
    let Some(m) = c.server.parc_mirror() else { return Value::Null };
    let (stage, problem) = match m.stage() {
        Stage::Finding => ("finding", None),
        Stage::Downloading => ("downloading", None),
        Stage::Restoring(_) => ("restoring", None),
        Stage::Ended => ("ended", None),
        Stage::Failed(why) => ("failed", Some(why)),
    };
    json!({
        "id": m.id, "stage": stage, "problem": problem, "bytes": m.progress.bytes.load(Ordering::Relaxed), "allBytes": m.totals.bytes.load(Ordering::Relaxed),
    })
}

pub(super) fn fs_mirror_start(c: &Call) -> Result<Value, Fault> {
    let volume = match c.text_or("volume", "")?.trim() {
        "" => None,
        _ => Some(open_volume(c)?),
    };
    let id = c.server.start_parc_mirror(Arc::new(Site::new()), c.text("paths")?, volume, existing(c)?).map_err(refused)?;
    Ok(json!({"id": id}))
}

pub(super) fn fs_mirror_stop(c: &Call) -> Result<Value, Fault> {
    if c.server.cancel_parc_mirror() { Ok(Value::Null) } else { Err(refused("Nothing is being mirrored.")) }
}

pub(super) fn fs_backup_start(c: &Call) -> Result<Value, Fault> {
    let t = target(c)?;
    let path = c.text("path")?.trim().to_string();
    let full = c.flag("full")?.ok_or_else(|| bad("\"full\" (true or false) is required"))?;
    // Without a cycle of its own, every file goes again within the longest.
    let cycle = if full { 0 } else { c.server.fs.backup_params(&t).map(|p| p.cycle).filter(|d| *d > 0).unwrap_or(MAX_CYCLE) };
    let p = BackupParams { medium: Medium::Archive { path }, epoch: None, cycle, automatic: false, start: String::new(), stop: String::new(), hours: 24, set_on: 0 };
    c.server.start_file_backup(&t, &p, Kind::Backup).map_err(refused)?;
    Ok(Value::Null)
}

pub(super) fn fs_backup_stop(c: &Call) -> Result<Value, Fault> {
    let volume = c.name("volume")?.to_string();
    if c.server.stop_file_backup(&volume) { Ok(Value::Null) } else { Err(refused("Backup is not running.")) }
}

/// The parameters that are given change; a new schedule needs `path`,
/// `cycle` and `hours`.
pub(super) fn fs_backup_schedule_set(c: &Call) -> Result<Value, Fault> {
    let t = target(c)?;
    let was = c.server.fs.backup_params(&t);
    let given = |key: &str, most: u32| -> Result<Option<u32>, Fault> {
        c.number(key)?.map(|n| u32::try_from(n).ok().filter(|n| *n <= most).ok_or_else(|| bad(format!("\"{key}\" is at most {most}")))).transpose()
    };
    let need = |key: &str| bad(format!("\"{key}\" is required"));
    let path = match c.text_or("path", "")?.trim() {
        "" => None,
        p => {
            c.server.archive_for(p).map_err(refused)?;
            Some(p.to_string())
        }
    };
    let time = |key: &str, was: Option<&String>| -> Result<String, Fault> {
        let t = c.text_or(key, was.map_or("", String::as_str))?.trim();
        if t.is_empty() || minute(t).is_some() { Ok(t.to_string()) } else { Err(bad("A time is given as hh:mm.")) }
    };
    let w = was.as_ref();
    let p = BackupParams {
        medium: path.map(|path| Medium::Archive { path }).or_else(|| w.map(|w| w.medium.clone())).ok_or_else(|| need("path"))?,
        epoch: w.and_then(|w| w.epoch),
        cycle: given("cycle", MAX_CYCLE)?.or(w.map(|w| w.cycle)).ok_or_else(|| need("cycle"))?,
        automatic: c.flag("automatic")?.or(w.map(|w| w.automatic)).unwrap_or(true),
        start: time("start", w.map(|w| &w.start))?,
        stop: time("stop", w.map(|w| &w.stop))?,
        hours: given("hours", MAX_CYCLE * 24)?.or(w.map(|w| w.hours)).filter(|h| *h > 0).ok_or_else(|| need("hours"))?,
        set_on: 0,
    };
    c.server.fs.set_backup_params(&t, &p).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

pub(super) fn fs_backup_schedule_delete(c: &Call) -> Result<Value, Fault> {
    if c.server.fs.delete_backup_params(&named_target(c)?).map_err(|e| refused(e.to_string()))? { Ok(Value::Null) } else { Err(refused("There is no such schedule.")) }
}

pub(super) fn fs_backup_schedule_run(c: &Call) -> Result<Value, Fault> {
    let t = target(c)?;
    let p = c.server.fs.backup_params(&t).ok_or_else(|| refused("There is no such schedule."))?;
    c.server.start_file_backup(&t, &p, Kind::Backup).map_err(refused)?;
    Ok(Value::Null)
}

pub(super) fn fs_backup_increment_delete(c: &Call) -> Result<Value, Fault> {
    let id = c.number("id")?.ok_or_else(|| bad("\"id\" is required"))?;
    let i = c.server.fs.increments("").into_iter().find(|i| u64::try_from(i.id) == Ok(id)).ok_or_else(|| refused("There is no such backup."))?;
    if i.finished.is_none() && c.server.file_backups().iter().any(|r| r.target.volume == i.target.volume) {
        return Err(refused("This backup is still running."));
    }
    c.server.fs.delete_increment(&i).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// What is restored from an archive or an increment: it, and, for one this
/// server's log knows, the increments before it that it builds on, newest
/// first.
fn places(c: &Call) -> Result<Vec<Place>, Fault> {
    let fs = &c.server.fs;
    let log = fs.increments("");
    let (first, logged) = match c.number("id")? {
        Some(id) => {
            let i = log.iter().find(|i| u64::try_from(i.id) == Ok(id)).ok_or_else(|| refused("There is no such backup."))?;
            (fs.increment_place(i), Some(i))
        }
        None => {
            let path = c.text("path")?.trim();
            if !Path::new(path).is_absolute() {
                return Err(refused("Type the whole path of the archive file, from the top folder."));
            }
            (Place::Archive(path.into()), log.iter().find(|i| matches!(&i.to, Destination::Archive(p) if p == Path::new(path))))
        }
    };
    let mut out = vec![first];
    if let Some(i) = logged.filter(|i| !i.full) {
        for before in log.iter().rev().filter(|x| x.target == i.target && x.number < i.number && x.finished.is_some() && x.files > 0) {
            out.push(fs.increment_place(before));
            if before.full && before.complete {
                break;
            }
        }
    }
    Ok(out)
}

fn read(p: &Place) -> Result<Option<crate::volumes::Manifest>, Fault> {
    backup_manifest(p).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => refused(format!("There is no backup at {}.", p.path().display())),
        _ => refused(e.to_string()),
    })
}

pub(super) fn fs_backup_inspect(c: &Call) -> Result<Value, Fault> {
    let places = places(c)?;
    let Some(m) = places.first().map(read).transpose()?.flatten() else { return Err(refused("This backup does not say what it holds.")) };
    let missing: Vec<String> = places.iter().filter(|p| !p.path().exists()).map(|p| p.path().display().to_string()).collect();
    Ok(json!({
        "volume": m.volume, "container": m.container, "started": m.started, "full": m.full, "files": m.files,
        "drawers": m.drawers.iter().map(|d| &d.name).collect::<Vec<_>>(), "before": places.len() - 1, "missing": missing,
    }))
}

fn existing(c: &Call) -> Result<Existing, Fault> {
    match c.text("existing")? {
        "newer" => Ok(Existing::KeepNewer),
        "overwrite" => Ok(Existing::Overwrite),
        "version" => Ok(Existing::NewVersion),
        _ => Err(bad("\"existing\" is newer, overwrite or version")),
    }
}

pub(super) fn fs_restore(c: &Call) -> Result<Value, Fault> {
    let volume = open_volume(c)?;
    let existing = existing(c)?;
    let places = places(c)?;
    for p in &places {
        read(p)?;
    }
    let from = places.first().map(|p| p.path().display().to_string()).unwrap_or_default();
    c.server.start_file_restore(&volume, places, from, c.text_or("container", "")?, existing).map_err(refused)?;
    Ok(Value::Null)
}
