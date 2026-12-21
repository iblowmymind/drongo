//! Boot mappings made before boot files moved to the File Service name a
//! file in the server's working directory (`Key: Dolphin Microcode 3400
//! Initial.eb!2`).  An entry whose file is on the File Service already is
//! given that file's path; the rest wait for an administrator to choose
//! the drawer their files are copied to.  The old files are never removed.

use super::{parse_profile, BootService, Entry};
use crate::store::{FileStore, Request, Share};

/// The profile as it was before its first entry was given a path.
const KEPT_PROFILE: &str = "BootService.profile.old";

/// A File Service path as a profile entry has it.
fn path(server: &str, dirs: &[String], name: &str) -> String {
    format!("[{}]<{}>{name}", server.split(':').next().unwrap_or(server), dirs.join(">"))
}

/// A working-directory name without the `!2` an imported file kept in it.
pub fn unversioned(name: &str) -> &str {
    match name.rsplit_once('!') {
        Some((n, v)) if !n.is_empty() && !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => n,
        Some(_) | None => name,
    }
}

/// The path of the File Service's copy of the working-directory file
/// `name`, whose contents were `old`: one with the same contents, or, with
/// the old file gone, the file of that name if no two of them differ.
fn on_file_service(name: &str, old: Option<&[u8]>, shares: &[Share], store: &FileStore) -> Option<String> {
    let name = unversioned(name);
    let all = Request { comps: vec!["*".into(), name.into()], version: "*".into() };
    let mut found = store.lookup(None, &all);
    found.retain(|e| e.name.eq_ignore_ascii_case(name));
    found.sort_by_key(|e| (e.dirs.len(), e.share, e.dirs.clone(), std::cmp::Reverse(e.version)));
    let same_file = |a: &crate::store::Entry, b: &crate::store::Entry| a.share == b.share && a.dirs == b.dirs;
    let newest = |e: &crate::store::Entry| !found.iter().any(|o| same_file(o, e) && o.version > e.version);
    let chosen = match old {
        Some(old) => found.iter().find(|e| e.size == old.len() as u64 && std::fs::read(&e.path).is_ok_and(|b| b == old))?,
        None => {
            let mut candidates = found.iter().filter(|e| newest(e));
            let first = candidates.next()?;
            let contents = std::fs::read(&first.path).ok()?;
            if !candidates.all(|e| std::fs::read(&e.path).is_ok_and(|b| b == contents)) {
                return None;
            }
            first
        }
    };
    let version = if newest(chosen) { String::new() } else { format!("!{}", chosen.version) };
    Some(path(&shares.get(chosen.share)?.server, &chosen.dirs, &format!("{}{version}", chosen.name)))
}

impl BootService {
    /// The profile's entries that name a working-directory file.
    pub fn old_names(&self, profile: &str) -> Vec<Entry> {
        let text = self.find(profile).and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let mut entries = parse_profile(&String::from_utf8_lossy(&text)).0;
        entries.retain(|e| !e.name.starts_with(['[', '<']));
        entries
    }

    /// Give the profile's working-directory entries the paths `place`
    /// finds for their files, and keep everything else in it; the names
    /// and paths changed.
    pub fn place_old_names(&self, profile: &str, place: &dyn Fn(&str) -> Option<String>) -> Result<Vec<(String, String)>, String> {
        let Some(file) = self.find(profile) else { return Ok(Vec::new()) };
        let old = std::fs::read(&file).map_err(|e| format!("Cannot read {profile}: {e}"))?;
        let old = String::from_utf8_lossy(&old).into_owned();
        let mut placed: Vec<(String, String)> = Vec::new();
        let mut text = String::new();
        for line in old.split_inclusive(['\r', '\n']) {
            let entry = parse_profile(line).0.pop().filter(|e| !e.name.starts_with(['[', '<']));
            let new = entry.and_then(|e| {
                let to = match placed.iter().find(|(n, _)| *n == e.name) {
                    Some((_, to)) => to.clone(),
                    None => place(&e.name)?,
                };
                let moved = Entry { name: to.clone(), ..e.clone() };
                // A path a profile cannot hold ("--" starts a comment) is no use.
                if parse_profile(&moved.line()).0 != [moved.clone()] {
                    return None;
                }
                let body = line.split("--").next().unwrap_or(line);
                let kept = line.get(body.trim_end().len()..).unwrap_or("\n");
                if !placed.iter().any(|(n, _)| *n == e.name) {
                    placed.push((e.name, to));
                }
                Some(format!("{}{kept}", moved.line()))
            });
            text.push_str(new.as_deref().unwrap_or(line));
        }
        if !placed.is_empty() {
            let kept = self.dir.join(KEPT_PROFILE);
            if !kept.exists() {
                crate::fs::write_atomic(&kept, old.as_bytes()).map_err(|e| format!("Cannot write {KEPT_PROFILE}: {e}"))?;
            }
            crate::fs::write_atomic(&file, text.as_bytes()).map_err(|e| format!("Cannot write {profile}: {e}"))?;
        }
        Ok(placed)
    }

    /// Give the entries whose files are on the File Service already those
    /// files' paths, with a message for each to `log`.
    pub fn find_old_names(&self, profile: &str, shares: &[Share], log: &dyn Fn(&str)) {
        if self.old_names(profile).is_empty() {
            return;
        }
        let store = FileStore::new(shares.to_vec());
        let place = |name: &str| on_file_service(name, self.find(name).and_then(|p| std::fs::read(p).ok()).as_deref(), shares, &store);
        match self.place_old_names(profile, &place) {
            Ok(placed) => placed.iter().for_each(|(name, to)| log(&format!("{name} is now {to}."))),
            Err(e) => log(&e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot_service::PROFILE_FILE;
    use std::path::PathBuf;

    struct Dirs(PathBuf);

    impl Drop for Dirs {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A Boot Service with `old` in its working directory and `on_fs`
    /// (drawer path and contents) on the volume IO.
    fn setup(name: &str, profile: &str, old: &[(&str, &str)], on_fs: &[(&str, &str)]) -> (Dirs, BootService, Vec<Share>) {
        let d = std::env::temp_dir().join(format!("drongo-old-names-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let b = BootService::open(&d.join("boot")).unwrap();
        std::fs::write(d.join("boot").join(PROFILE_FILE), profile).unwrap();
        for (n, data) in old {
            std::fs::write(d.join("boot").join(n), data).unwrap();
        }
        let mut shares: Vec<Share> = Vec::new();
        for (p, data) in on_fs {
            let file = d.join("fs").join(p);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, data).unwrap();
            let drawer = p.split('/').next().unwrap().to_string();
            if !shares.iter().any(|s| s.volume == drawer) {
                shares.push(Share { server: "IO:Home:Chaos".into(), dir: d.join("fs").join(&drawer), volume: drawer });
            }
        }
        (Dirs(d), b, shares)
    }

    fn profile(b: &BootService) -> String {
        std::fs::read_to_string(b.dir().join(PROFILE_FILE)).unwrap()
    }

    #[test]
    fn an_old_mapping_gets_the_path_of_the_same_file_on_the_file_service() {
        let text = "-- mine\nKey: Dolphin Microcode 3400 Initial.eb!2 -- D0\r\nKey: Dorado Boot 10 NetExec.boot\n";
        let (_d, b, shares) = setup(
            "same",
            text,
            &[("Initial.eb!2", "initial two"), ("NetExec.boot", "net")],
            &[("Murray/Initial.eb!1", "initial one"), ("Murray/Initial.eb!2", "initial two"), ("Murray/Sub/NetExec.boot!1", "net"), ("Murray/Sub/NetExec.boot!2", "newer")],
        );
        b.find_old_names(PROFILE_FILE, &shares, &|_| ());
        assert_eq!(profile(&b), "-- mine\nKey: Dolphin Microcode 3400 [IO]<Murray>Initial.eb -- D0\r\nKey: Dorado Boot 10 [IO]<Murray>Sub>NetExec.boot!1\n");
        assert!(b.old_names(PROFILE_FILE).is_empty());
        let store = FileStore::new(shares);
        let found = crate::BootFile::resolve("[IO]<Murray>Sub>NetExec.boot!1", &store).unwrap();
        assert_eq!(std::fs::read_to_string(found).unwrap(), "net");
        assert_eq!(std::fs::read_to_string(b.dir().join(KEPT_PROFILE)).unwrap(), text, "the old profile is kept");
        assert!(b.dir().join("Initial.eb!2").exists(), "old boot files stay");
    }

    #[test]
    fn an_old_mapping_is_left_alone_when_its_file_is_not_on_the_file_service_or_it_is_unclear_which_it_is() {
        let text = "Key: Dove Germ 25200004030 Dove.germ\nKey: Alto Boot 1 Two.boot\nKey: Alto Boot 2 Gone.boot\nKey: Alto Boot 3 One.boot\n";
        let (_d, b, shares) = setup(
            "unclear",
            text,
            &[("Dove.germ", "mine")],
            &[("A/Dove.germ!1", "another"), ("A/Two.boot!1", "x"), ("B/Two.boot!1", "y"), ("B/One.boot!1", "one")],
        );
        b.find_old_names(PROFILE_FILE, &shares, &|_| ());
        assert_eq!(profile(&b), text.replace("3 One.boot", "3 [IO]<B>One.boot"));
        assert_eq!(b.old_names(PROFILE_FILE).iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Dove.germ", "Two.boot", "Gone.boot"]);
    }
}
