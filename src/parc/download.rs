//! Fetching what was found: into a folder that holds a backup of each
//! volume, as a rigid disk backup has it (`Place::Folder`).

use super::{patiently, Entry, Museum, Refused};
use crate::volumes::{put_file, Drawer, Manifest, Place, Progress, Sink, Stopped, BACKUP_DATA, EVERYONE};
use crate::xns::filing::tree::{format_sidecar, host_name, Meta, Sidecar, SIDECAR, XEROX_EPOCH};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// How many files are asked of the museum at once.
const AT_ONCE: usize = 4;

/// What there is to fetch.
#[derive(Debug, Default)]
pub struct Totals {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

/// The record of `e` that a file with this content is.
fn record_of(e: &Entry, data: &[u8]) -> Option<usize> {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    e.records.iter().position(|r| (r.size, r.crc) == (data.len() as u64, crc.sum()))
}

/// A file's content and which of its records it is, checked; none if the
/// museum does not have it as it lists it.
pub fn contents(museum: &dyn Museum, e: &Entry, progress: &Progress) -> Result<Option<(Vec<u8>, usize)>, Stopped> {
    // The records' names may differ in case, and only one be an address.
    let mut paths: Vec<&str> = Vec::new();
    for r in &e.records {
        if !paths.contains(&r.path.as_str()) {
            paths.push(&r.path);
        }
    }
    let most = e.records.iter().map(|r| r.size).max().unwrap_or(0);
    for path in paths {
        let mut other = false;
        let got = patiently(progress, || {
            let mut data = Vec::new();
            museum.get(e.archive, path)?.take(most + 1).read_to_end(&mut data)?;
            let record = record_of(e, &data);
            other = record.is_none();
            record.map(|r| (data, r)).ok_or_else(|| Refused::Later("it is not the file listed".into()))
        })?;
        match got {
            Ok(found) => return Ok(Some(found)),
            Err(Refused::Gone) => {}
            Err(Refused::Later(_)) if other => return Ok(None),
            Err(Refused::Later(why) | Refused::Never(why)) => return Err(super::unreachable(e.archive, &why)),
        }
    }
    Ok(None)
}

/// Where a volume's backup is in `dir`.
pub fn place(dir: &Path, volume: &str) -> Place {
    Place::Folder(dir.join(host_name(volume.as_bytes())))
}

/// The folder of an entry, and its file there.
fn target(dir: &Path, e: &Entry) -> (PathBuf, String) {
    let folder = e.folders.iter().fold(place(dir, &e.volume).path().join(BACKUP_DATA), |p, f| p.join(host_name(f.as_bytes())));
    (folder, format!("{}!{}", host_name(e.name.as_bytes()), e.version))
}

/// Remove what is in `dir` besides `wanted`, such as an earlier mirror's.
fn clear(dir: &Path, wanted: &BTreeSet<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let path = e.path();
        if e.file_type()?.is_dir() {
            clear(&path, wanted)?;
            // It stays if something is left in it.
            let _ = std::fs::remove_dir(&path);
        } else if !wanted.contains(&path) {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn meta(e: &Entry, record: usize) -> Meta {
    let Some(r) = e.records.get(record) else { return Meta::default() };
    let on = (r.made + XEROX_EPOCH).clamp(0, i64::from(u32::MAX)) as u32;
    Meta {
        name: Some(e.name.clone().into_bytes()),
        file_type: r.file_type,
        created_on: Some(on),
        modified_on: Some(on),
        // A Grapevine registry (`Murray.PA`) is no Clearinghouse domain, so
        // the author stays whole.
        created_by: (!r.author.is_empty()).then(|| [String::new(), String::new(), r.author.clone()]),
        ..Meta::default()
    }
}

/// Files with the same content, fetched once.
fn alike(files: &[Entry]) -> Vec<Vec<usize>> {
    let mut groups: BTreeMap<(u64, u32, usize), Vec<usize>> = BTreeMap::new();
    for (n, e) in files.iter().enumerate() {
        let key = match e.records.as_slice() {
            [r] => (r.size, r.crc, 0),
            // Which of its records it is shows only once it is here.
            _ => (0, 0, n + 1),
        };
        groups.entry(key).or_default().push(n);
    }
    let mut groups: Vec<_> = groups.into_values().collect();
    groups.sort_unstable();
    groups
}

/// Fetch `files` into `dir`, a backup a volume; the files the museum does
/// not have as it lists them.  Files there from a mirror that ended early
/// are not fetched again.
pub fn download(museum: &dyn Museum, files: &[Entry], dir: &Path, totals: &Totals, progress: &Progress) -> Result<Vec<usize>, Stopped> {
    let targets: Vec<(PathBuf, String)> = files.iter().map(|e| target(dir, e)).collect();
    std::fs::create_dir_all(dir)?;
    clear(dir, &targets.iter().map(|(d, f)| d.join(f)).collect())?;
    for folder in targets.iter().map(|(d, _)| d).collect::<BTreeSet<_>>() {
        std::fs::create_dir_all(folder)?;
    }
    let size = |e: &Entry| e.records.first().map_or(0, |r| r.size);
    totals.files.store(files.len() as u64, Ordering::Relaxed);
    totals.bytes.store(files.iter().map(size).sum(), Ordering::Relaxed);

    let groups = alike(files);
    let (next, ended) = (AtomicUsize::new(0), AtomicBool::new(false));
    // Which record each file is; none for one that could not be had.
    let found: Mutex<HashMap<usize, Option<usize>>> = Mutex::default();
    let fetch = |group: &[usize]| -> Result<(), Stopped> {
        let mut got: Option<(Vec<u8>, usize)> = None;
        let mut missing = Vec::new();
        for &n in group {
            let path = targets[n].0.join(&targets[n].1);
            let here = std::fs::metadata(&path).is_ok_and(|m| files[n].records.iter().any(|r| r.size == m.len())).then(|| std::fs::read(&path)).transpose()?;
            match here.and_then(|d| record_of(&files[n], &d).map(|r| (d, r))) {
                Some((data, r)) => {
                    found.lock().unwrap_or_else(PoisonError::into_inner).insert(n, Some(r));
                    progress.add(data.len() as u64);
                    got = Some((data, r));
                }
                None => missing.push(n),
            }
        }
        for n in missing {
            if got.is_none() {
                got = contents(museum, &files[n], progress)?;
            }
            if let Some((data, r)) = &got {
                put_file(&targets[n].0.join(&targets[n].1), &mut data.as_slice(), files[n].records[*r].made)?;
            }
            found.lock().unwrap_or_else(PoisonError::into_inner).insert(n, got.as_ref().map(|(_, r)| *r));
            progress.add(size(&files[n]));
        }
        Ok(())
    };
    let work = || -> Result<(), Stopped> {
        while let Some(group) = groups.get(next.fetch_add(1, Ordering::Relaxed)) {
            if ended.load(Ordering::Relaxed) {
                break;
            }
            progress.check().and_then(|()| fetch(group)).inspect_err(|_| ended.store(true, Ordering::Relaxed))?;
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..AT_ONCE.min(groups.len())).map(|_| s.spawn(work)).collect();
        let ends: Vec<_> = workers.into_iter().map(|w| w.join().unwrap_or_else(|_| Err(Stopped::Failed("the download failed".into())))).collect();
        ends.into_iter().collect::<Result<(), _>>()
    })?;

    let found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
    let mut attributes: BTreeMap<&PathBuf, Sidecar> = BTreeMap::new();
    let mut volumes: BTreeMap<&str, (BTreeSet<&str>, u64)> = BTreeMap::new();
    for (n, e) in files.iter().enumerate() {
        let Some(record) = found.get(&n).copied().flatten() else { continue };
        attributes.entry(&targets[n].0).or_default().insert(targets[n].1.clone(), meta(e, record));
        let v = volumes.entry(&e.volume).or_default();
        v.0.extend(e.folders.first().map(String::as_str));
        v.1 += 1;
    }
    for (folder, side) in attributes {
        std::fs::write(folder.join(SIDECAR), format_sidecar(&side))?;
    }
    for (volume, (drawers, files)) in volumes {
        // Everyone may read them; the museum tells no owner.
        let drawer = |d: &str| Drawer { name: d.into(), owner: String::new(), page_limit: 0, access: vec![(EVERYONE.into(), crate::volumes::rights::READ)], host: None };
        let m = Manifest { volume: volume.into(), container: String::new(), started: crate::store::now_unix(), full: true, files, drawers: drawers.into_iter().map(drawer).collect() };
        let mut sink = Sink::create(&place(dir, volume))?;
        sink.manifest(&m)?;
        sink.finish()?;
    }
    Ok((0..files.len()).filter(|n| found.get(n).copied().flatten().is_none()).collect())
}
