//! What the File Service activity commands read and change in a volume's
//! files: its desktops (List Desktops, Delete Desktop), the old versions
//! of files (Delete Old Versions) and how its drawers use the disk
//! (Report Disk Usage), as the File Service 10.0 booklet describes them.

use super::{Volumes, DESKTOPS};
use crate::store::Share;
use crate::xns::filing::hold::hold;
use crate::xns::filing::tree::{change_sidecar, Child, Meta, Node, Tree, XEROX_EPOCH};
use std::path::{Path, PathBuf};

/// The deepest a walk of a drawer goes, and the most files it looks at.
const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 1_000_000;

/// A desktop stored on the File Service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desktop {
    pub name: String,
    pub pages: u64,
    /// Unix seconds.
    pub created: i64,
}

/// A file whose older versions Delete Old Versions would discard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldVersion {
    /// The directory it is in, `Drawer/Folder`.
    pub container: String,
    /// `Name!3`.
    pub name: String,
    pub pages: u64,
    dir: PathBuf,
    host: String,
}

/// What Delete Old Versions finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldVersions {
    /// Whether any file at all has a name asked for.
    pub matched: bool,
    pub files: Vec<OldVersion>,
}

/// One drawer's line of the disk usage report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub drawer: String,
    pub files: u64,
    pub pages: u64,
    pub old_files: u64,
    pub old_pages: u64,
    /// Pages last referenced up to 30, 60, 90 and 180 days ago, and
    /// longer ago or never.
    pub by_age: [u64; 5],
}

/// A one-drawer tree, to read a drawer's files as the Filing service does.
fn tree(dir: &Path) -> Tree {
    Tree::new(vec![Share { server: String::new(), volume: String::new(), dir: dir.to_path_buf() }])
}

fn unix(xerox: u32) -> i64 {
    i64::from(xerox) - XEROX_EPOCH
}

fn pages(c: &Child) -> u64 {
    c.size.div_ceil(512)
}

/// Hand every directory from `node` down to `each`, with what is in it;
/// `each` says which of its folders to go on into.
fn walk(t: &Tree, node: &Node, depth: usize, seen: &mut usize, each: &mut dyn FnMut(&Node, &[Child]) -> Vec<String>) {
    let children = t.children(node);
    *seen += children.len();
    if *seen > MAX_FILES {
        return;
    }
    for host in each(node, &children) {
        if depth < MAX_DEPTH {
            if let Some(child) = t.child_node(node, &host) {
                walk(t, &child, depth + 1, seen, each);
            }
        }
    }
}

/// Of the entries of one directory, each name's versions but the highest
/// `keep`, lowest first.
fn surplus(entries: &[Child], keep: usize) -> Vec<&Child> {
    let mut by_name: std::collections::BTreeMap<Vec<u8>, Vec<&Child>> = std::collections::BTreeMap::new();
    for c in entries {
        by_name.entry(c.name().to_ascii_lowercase()).or_default().push(c);
    }
    let mut out = Vec::new();
    for (_, mut v) in by_name {
        v.sort_by_key(|c| c.version());
        let drop = v.len().saturating_sub(keep);
        out.extend(v.into_iter().take(drop));
    }
    out
}

impl Volumes {
    /// The desktops on a volume, by name.
    pub fn desktops(&self, volume: &str) -> Vec<Desktop> {
        let dir = self.drawer_dir(volume, DESKTOPS);
        let t = tree(&dir);
        let root = Node::In { share: 0, rel: PathBuf::new() };
        let mut v: Vec<Desktop> = t
            .children(&root)
            .into_iter()
            .map(|c| Desktop {
                name: String::from_utf8_lossy(&c.name()).into_owned(),
                pages: if c.is_dir { super::pages_under(&c.path) } else { pages(&c) },
                created: c.meta.created_on.map_or_else(|| unix(c.mtime), unix),
            })
            .collect();
        v.sort_by_key(|d| d.name.to_ascii_lowercase());
        v
    }

    /// Where the desktop named `name` is on the host, under the Desktops
    /// directory.
    pub fn desktop_host_name(&self, volume: &str, name: &str) -> Option<String> {
        let t = tree(&self.drawer_dir(volume, DESKTOPS));
        t.children(&Node::In { share: 0, rel: PathBuf::new() }).into_iter().find(|c| c.name().eq_ignore_ascii_case(name.as_bytes())).map(|c| c.host)
    }

    /// Delete the desktop named `name` on a volume; false if there is none.
    pub fn delete_desktop(&self, volume: &str, name: &str) -> std::io::Result<bool> {
        let dir = self.drawer_dir(volume, DESKTOPS);
        let t = tree(&dir);
        let root = Node::In { share: 0, rel: PathBuf::new() };
        let _held = t.hold(&[&root]);
        let Some(c) = t.children(&root).into_iter().find(|c| c.name().eq_ignore_ascii_case(name.as_bytes())) else { return Ok(false) };
        if c.is_dir { std::fs::remove_dir_all(&c.path)? } else { std::fs::remove_file(&c.path)? }
        if let Some(n) = t.child_node(&root, &c.host) {
            t.set_meta(&n, Meta::default())?;
        }
        Ok(true)
    }

    /// The directory `container` names on a volume (`Drawer/Folder`, by
    /// Xerox names), as a one-drawer tree and the node in it.
    fn container(&self, volume: &str, container: &str) -> Option<(Tree, Node, String)> {
        let mut parts = container.split('/').filter(|p| !p.is_empty());
        let drawer = self.drawer(volume, parts.next()?).ok()??;
        let t = tree(&self.drawer_dir(volume, &drawer.name));
        let mut node = Node::In { share: 0, rel: PathBuf::new() };
        let mut shown = drawer.name.clone();
        for p in parts {
            let c = t.children(&node).into_iter().filter(|c| c.is_dir && c.name().eq_ignore_ascii_case(p.as_bytes())).max_by_key(Child::version)?;
            shown = format!("{shown}/{}", String::from_utf8_lossy(&c.name()));
            node = t.child_node(&node, &c.host)?;
        }
        Some((t, node, shown))
    }

    /// Whether `container` names a directory on a volume.
    pub fn has_container(&self, volume: &str, container: &str) -> bool {
        self.container(volume, container).is_some()
    }

    /// The old versions of the files and folders matching `pattern` in
    /// `container` (and below it, with `all_levels`) beyond the highest
    /// `keep`; None if there is no such container.  An old version of a
    /// folder goes whole, so nothing in it is named and it counts no pages.
    pub fn old_versions(&self, volume: &str, container: &str, pattern: &str, keep: usize, all_levels: bool) -> Option<OldVersions> {
        let (t, node, shown) = self.container(volume, container)?;
        let base = t.path(&node)?;
        let mut found = OldVersions { matched: false, files: Vec::new() };
        walk(&t, &node, 0, &mut 0, &mut |node, children| {
            let asked: Vec<Child> = children.iter().filter(|c| crate::chs::matches(pattern, &String::from_utf8_lossy(&c.name()))).cloned().collect();
            found.matched |= !asked.is_empty();
            let old = surplus(&asked, keep);
            if let Some((dir, below)) = t.path(node).and_then(|dir| Some((dir.clone(), dir.strip_prefix(&base).ok()?.to_path_buf()))) {
                let container = below.components().fold(shown.clone(), |c, part| format!("{c}/{}", part.as_os_str().to_string_lossy()));
                found.files.extend(old.iter().map(|c| OldVersion {
                    container: container.clone(),
                    name: format!("{}!{}", String::from_utf8_lossy(&c.name()), c.version()),
                    pages: if c.is_dir { 0 } else { pages(c) },
                    dir: dir.clone(),
                    host: c.host.clone(),
                }));
            }
            children.iter().filter(|c| all_levels && c.is_dir && !old.iter().any(|o| o.host == c.host)).map(|c| c.host.clone()).collect()
        });
        Some(found)
    }

    /// Discard one old version Delete Old Versions found.
    pub fn delete_version(&self, v: &OldVersion) -> std::io::Result<()> {
        let _held = hold([&v.dir]);
        let path = v.dir.join(&v.host);
        if path.symlink_metadata()?.is_dir() { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
        change_sidecar(&v.dir, |side| {
            side.remove(&v.host);
        })
    }

    /// How each drawer matching `pattern` with at least `min_pages` uses
    /// the disk, as of `now` (Unix seconds).  A folder counts as a file,
    /// of no pages, but its versions are not old ones (DiskUsageCommandImpl
    /// entry 11).
    pub fn disk_usage(&self, volume: &str, pattern: &str, min_pages: u64, now: i64) -> Vec<Usage> {
        let mut out = Vec::new();
        for d in self.drawers(volume).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(pattern, &d.name)) {
            let t = tree(&self.drawer_dir(volume, &d.name));
            let mut u = Usage { drawer: d.name.clone(), ..Usage::default() };
            walk(&t, &Node::In { share: 0, rel: PathBuf::new() }, 0, &mut 0, &mut |_, children| {
                let (folders, files): (Vec<Child>, Vec<Child>) = children.iter().cloned().partition(|c| c.is_dir);
                u.files += children.len() as u64;
                for c in &files {
                    let p = pages(c);
                    u.pages += p;
                    let read = c.meta.read_on.or(c.meta.modified_on).map_or_else(|| unix(c.mtime), unix);
                    let slot = [30, 60, 90, 180].iter().position(|days| now - read <= days * 86_400).unwrap_or(4);
                    u.by_age[slot] += p;
                }
                for c in surplus(&files, 1) {
                    u.old_files += 1;
                    u.old_pages += pages(c);
                }
                folders.into_iter().map(|c| c.host).collect()
            });
            if u.pages >= min_pages {
                out.push(u);
            }
        }
        out
    }

    /// Put a report in the directory `container` names: a file of type
    /// unspecified named `name`, holding `text`, made at `now`.
    pub fn write_report(&self, volume: &str, container: &str, name: &str, text: &str, now: u32) -> Option<()> {
        let (t, node, _) = self.container(volume, container)?;
        let _held = t.hold(&[&node]);
        let host = match t.children(&node).into_iter().find(|c| !c.is_dir && c.version() == 1 && c.name().eq_ignore_ascii_case(name.as_bytes())) {
            Some(old) => old.host,
            None => t.new_host_name(&node, name.as_bytes(), 1, false, None)?,
        };
        let path = t.path(&node)?.join(&host);
        crate::fs::write_atomic(&path, text.replace('\n', "\r").as_bytes()).ok()?;
        let child = t.child_node(&node, &host)?;
        t.set_meta(&child, Meta { name: Tree::name_beside(&host, name.as_bytes().to_vec()), created_on: Some(now), modified_on: Some(now), ..Meta::default() }).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volumes(tag: &str) -> Volumes {
        let d = std::env::temp_dir().join(format!("drongo-usage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let v = Volumes::open(&d).unwrap();
        v.create("V:D:O").unwrap();
        v.add_drawer("V:D:O", "Baker", "Baker:D:O", 0).unwrap();
        v
    }

    /// Files `Memo` versions 1 to 3 and `Plan` version 1, in Baker/Notes.
    fn versions(v: &Volumes) -> PathBuf {
        let dir = v.drawer_dir("V:D:O", "Baker").join("Notes");
        std::fs::create_dir_all(&dir).unwrap();
        for host in ["Memo", "Memo!2", "Memo!3", "Plan"] {
            std::fs::write(dir.join(host), vec![0; 600]).unwrap();
        }
        std::fs::write(dir.join(crate::xns::filing::tree::SIDECAR), "Memo\ttype=2\nMemo!2\ttype=2\nMemo!3\ttype=2\n").unwrap();
        dir
    }

    #[test]
    fn delete_old_versions_keeps_the_highest_versions_of_each_matching_file() {
        let v = volumes("old");
        let dir = versions(&v);
        let old = v.old_versions("V:D:O", "Baker/Notes", "Me*", 1, false).unwrap();
        assert_eq!(old.files.iter().map(|o| (o.container.as_str(), o.name.as_str())).collect::<Vec<_>>(), [("Baker/Notes", "Memo!1"), ("Baker/Notes", "Memo!2")]);
        // Only immediate descendants unless all levels are asked for.
        assert!(v.old_versions("V:D:O", "Baker", "*", 1, false).unwrap().files.is_empty());
        assert_eq!(v.old_versions("V:D:O", "Baker", "*", 2, true).unwrap().files.len(), 1);
        for o in &old.files {
            v.delete_version(o).unwrap();
        }
        assert!(dir.join("Memo!3").is_file() && !dir.join("Memo").exists() && !dir.join("Memo!2").exists());
        let side = std::fs::read_to_string(dir.join(crate::xns::filing::tree::SIDECAR)).unwrap();
        assert!(side.contains("Memo!3") && !side.contains("Memo!2\t"), "{side}");
        assert!(!v.old_versions("V:D:O", "Baker", "Other", 1, true).unwrap().matched);
        assert!(v.old_versions("V:D:O", "No Such Drawer", "*", 1, false).is_none());
    }

    #[test]
    fn delete_old_versions_takes_an_old_version_of_a_folder_whole() {
        let v = volumes("old-folder");
        let dir = versions(&v);
        let baker = dir.parent().unwrap();
        std::fs::rename(&dir, baker.join("Notes!2")).unwrap();
        std::fs::create_dir_all(baker.join("Notes!3")).unwrap();
        let old = v.old_versions("V:D:O", "Baker", "*", 1, true).unwrap();
        assert_eq!(old.files.iter().map(|o| (o.container.as_str(), o.name.as_str(), o.pages)).collect::<Vec<_>>(), [("Baker", "Notes!2", 0)]);
        v.delete_version(&old.files[0]).unwrap();
        assert!(!baker.join("Notes!2").exists() && baker.join("Notes!3").is_dir());
    }

    #[test]
    fn the_disk_usage_report_counts_files_old_versions_and_pages_by_age() {
        let v = volumes("usage");
        versions(&v);
        let now = crate::store::now_unix() + 45 * 86_400;
        let u = v.disk_usage("V:D:O", "B*", 0, now);
        assert_eq!(u.len(), 1);
        assert_eq!((u[0].files, u[0].pages, u[0].old_files, u[0].old_pages), (5, 8, 2, 4));
        assert_eq!(u[0].by_age, [0, 8, 0, 0, 0]);
        assert!(v.disk_usage("V:D:O", "*", 9, now).iter().all(|u| u.pages >= 9));
    }

    #[test]
    fn desktops_are_listed_with_their_size_and_deleted_by_name() {
        let v = volumes("desktops");
        let d = v.drawer_dir("V:D:O", DESKTOPS).join("Jim Baker");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("x"), vec![0; 1100]).unwrap();
        let list = v.desktops("V:D:O");
        assert_eq!(list.iter().map(|d| (d.name.as_str(), d.pages)).collect::<Vec<_>>(), [("Jim Baker", 3)]);
        assert!(!v.delete_desktop("V:D:O", "Nobody").unwrap());
        assert!(v.delete_desktop("V:D:O", "jim baker").unwrap());
        assert!(v.desktops("V:D:O").is_empty());
    }
}
