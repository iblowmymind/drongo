//! The manager's file browser: files in a volume's drawers fetched and
//! stored as they are or as PC File Access (NSInterop) files, their
//! attributes changed, deleted, and folders made.  Files copied from
//! floppies come as parts, which are put together here
//! ([`crate::floppy::incomplete`]).
//!
//! A path is the drawer and then folders and file, joined by `/`: names,
//! each of which may end in `!N` to pick a version, otherwise the highest
//! is meant.  As an array it has the keys that fs.browse gives, each of
//! which is one file, whatever is in its name.
//! Files are stored through the File Service's own Deserialize, so they
//! get IDs, versions and positions just as a workstation's would.

use super::more::{base64, payload, MAX_PAYLOAD};
use super::{bad, refused, Call, Fault};
use crate::chs::Name;
use crate::floppy::incomplete;
use crate::floppy::parts::{Contents as PartContents, Mismatch, Parts};
use crate::pcfa::{self, Item};
use crate::preview::{self, Contents, Problem, BOOKS};
use crate::store::Share;
use crate::xns::filing::attributes::{self as fa, Attribute};
use crate::xns::filing::serial;
use crate::xns::filing::{AccessProblem, Fail, InsertionProblem, Relocation};
use crate::xns::filing::tree::{Child, Meta, Node, Tree, User, XEROX_EPOCH};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use xerox_documents::{Beside, BASE_VIEW, STACK, VIEW, VIEW_NUMBER};

/// A drawer opened for the browser: its tree and the drawer's node.
struct Drawer {
    tree: Tree,
    volume: String,
    drawer: String,
}

/// One step of a path, from a folder to what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// By its name, and maybe its version.
    Name(String),
    /// By its key from fs.browse, or its name where nothing has that key.
    Key(String),
}

impl Step {
    pub(super) fn text(&self) -> &str {
        match self {
            Step::Name(s) | Step::Key(s) => s,
        }
    }
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

/// The steps of the path in parameter `key`: an array of keys (which may
/// have `/` in them) or names joined by `/`.
pub(super) fn path_parts(c: &Call, key: &str, required: bool) -> Result<Vec<Step>, Fault> {
    match c.params.get(key) {
        None | Some(Value::Null) if !required => Ok(Vec::new()),
        None | Some(Value::Null) => Err(bad(format!("\"{key}\" is required"))),
        Some(Value::String(s)) => Ok(s.split('/').filter(|p| !p.is_empty()).map(|p| Step::Name(p.to_string())).collect()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| v.as_str().filter(|s| !s.is_empty()).map(|s| Step::Key(s.to_string())).ok_or_else(|| bad(format!("\"{key}\" must be an array of non-empty strings"))))
            .collect(),
        Some(_) => Err(bad(format!("\"{key}\" must be a string or an array of strings"))),
    }
}

fn open(c: &Call) -> Result<(Drawer, Vec<Step>), Fault> {
    open_at(c, &c.name("volume")?.to_string(), path_parts(c, "path", true)?, "path")
}

/// The drawer `parts` (from parameter `key`) starts with, and the rest of it.
fn open_at(c: &Call, volume: &str, parts: Vec<Step>, key: &str) -> Result<(Drawer, Vec<Step>), Fault> {
    let volume = volume.to_string();
    let mut parts = parts.into_iter();
    let drawer = parts.next().ok_or_else(|| bad(format!("\"{key}\" must start with a file drawer")))?;
    let d = c.server.fs.drawer(&volume, drawer.text()).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("There is no file drawer {drawer}.")))?;
    let tree = Tree::new(vec![Share { server: volume.clone(), volume: d.name.clone(), dir: c.server.fs.drawer_dir(&volume, &d.name) }]);
    Ok((Drawer { tree, volume, drawer: d.name }, parts.collect()))
}

/// A name and the version asked for, from `Name!N`.
fn versioned(part: &str) -> (&str, Option<u16>) {
    crate::xns::filing::tree::split_version(part)
}

fn display_name(bytes: &[u8]) -> String {
    crate::client::letters::file_name(bytes)
}

/// What `step` leads to in a folder.
pub(super) fn find(t: &Tree, dir: &Node, step: &Step) -> Option<Child> {
    let children = t.children(dir);
    let keyed = |key: &str| children.iter().find(|c| c.host == key).cloned();
    match step {
        // The key of an old version can be just its name.
        Step::Name(name) => named(&children, name).or_else(|| keyed(name)),
        Step::Key(key) => keyed(key).or_else(|| named(&children, key)),
    }
}

/// The version asked for of the file with a name, or its highest.
fn named(children: &[Child], part: &str) -> Option<Child> {
    let (name, version) = versioned(part);
    let mut same = children.iter().filter(|c| {
        let raw = c.name();
        raw.eq_ignore_ascii_case(name.as_bytes()) || display_name(&raw).eq_ignore_ascii_case(name)
    });
    match version {
        Some(v) => same.find(|c| c.version() == v),
        None => same.max_by_key(|c| c.version()),
    }
    .cloned()
}

/// The node at `parts` below the drawer, and its entry in its folder
/// (None for the drawer itself).
fn walk(d: &Drawer, parts: &[Step]) -> Result<(Node, Option<Child>), Fault> {
    walk_from(&d.tree, 0, parts)
}

/// `walk` below the drawer `share` of a tree.
fn walk_from(tree: &Tree, share: usize, parts: &[Step]) -> Result<(Node, Option<Child>), Fault> {
    let mut node = Node::In { share, rel: PathBuf::new() };
    let mut last = None;
    for p in parts {
        if !tree.is_dir(&node) {
            return Err(refused(format!("{} is not a folder.", last.as_ref().map_or_else(String::new, |c: &Child| display_name(&c.name())))));
        }
        let c = find(tree, &node, p).ok_or_else(|| refused(format!("There is no file {p}.")))?;
        node = tree.child_node(&node, &c.host).ok_or_else(|| refused(format!("There is no file {p}.")))?;
        last = Some(c);
    }
    Ok((node, last))
}

/// A time given in seconds since 1970, as the File Service keeps its own:
/// moved by the server's Clock Offset, as workstations' clocks are.
fn xerox(c: &Call, key: &str) -> Result<Option<u32>, Fault> {
    let offset = c.server.clock_offset() + XEROX_EPOCH;
    match c.params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().and_then(|t| u32::try_from(t.checked_add(offset)?).ok()).map(Some).ok_or_else(|| bad(format!("\"{key}\" must be a time in seconds since 1970, from 1901 to 2037"))),
    }
}

/// A file's created and modified times in seconds since 1970: the File
/// Service's own without its Clock Offset, or the host's.
pub(super) fn times(c: &Call, f: &Child) -> [i64; 2] {
    [f.meta.created_on, f.meta.modified_on].map(|own| own.map_or(i64::from(f.mtime) - XEROX_EPOCH, |t| since_1970(c, t)))
}

/// A time of the File Service's own in seconds since 1970, without its
/// Clock Offset.
fn since_1970(c: &Call, t: u32) -> i64 {
    i64::from(t) - c.server.clock_offset() - XEROX_EPOCH
}

/// The incomplete files of the folder `dir`, for fs.browse.
pub(super) fn incomplete_files(c: &Call, dir: &std::path::Path) -> Vec<Value> {
    let row = |(number, h): (u32, crate::floppy::parts::Head)| {
        json!({
            "name": display_name(h.file.place().name), "version": h.file.place().version, "isDirectory": false, "size": u64::from(h.pages()) * crate::floppy::PAGE as u64,
            "type": h.file.file_type, "createdOn": since_1970(c, h.file.created), "modifiedOn": since_1970(c, h.written),
            "incomplete": {"number": number, "runs": h.runs, "pages": h.size.pages, "lastPart": h.size.last_part},
        })
    };
    incomplete::list(dir).into_iter().map(row).collect()
}

/// How a file goes over the API.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    /// Its bytes.
    Raw,
    /// A PC File Access file.
    Pcfa,
    /// The parts of it copied from floppies (`Parts::encode`).
    Parts,
}

fn format(c: &Call) -> Result<Format, Fault> {
    match c.text_or("format", "raw")? {
        "raw" => Ok(Format::Raw),
        "pcfa" => Ok(Format::Pcfa),
        "parts" => Ok(Format::Parts),
        f => Err(bad(format!("\"format\" is raw, pcfa or parts, not {f}"))),
    }
}

/// The incomplete file a call is for ("incomplete", its number as
/// fs.browse gives it, in the folder at "path"): the folder and the number.
fn incomplete_file(c: &Call, d: &Drawer, parts: &[Step]) -> Result<Option<(Node, PathBuf, u32)>, Fault> {
    let Some(n) = c.number("incomplete")? else { return Ok(None) };
    let gone = || refused("That incomplete file is no longer there.");
    let (node, _) = walk(d, parts)?;
    let dir = d.tree.path(&node).ok_or_else(gone)?;
    Ok(Some((node, dir, u32::try_from(n).map_err(|_| gone())?)))
}

// --- fetching ---

/// The item at `node`, with everything under it, as a PC File Access
/// file holds it.
fn item(t: &Tree, node: &Node, c: &Child, budget: &mut usize, depth: usize) -> Result<Item, Fault> {
    if depth > 64 {
        return Err(refused("That folder is nested too deeply to copy."));
    }
    let m = &c.meta;
    let mut it = Item {
        name: c.name(),
        file_type: m.file_type.unwrap_or(if c.is_dir { fa::T_DIRECTORY } else { fa::T_UNSPECIFIED }),
        is_dir: c.is_dir,
        created: m.created_on.unwrap_or(c.mtime),
        modified: m.modified_on.unwrap_or(c.mtime),
        created_by: m.created_by.clone(),
        modified_by: m.modified_by.clone(),
        extended: m.extra.range(pcfa::EXTENDED..).map(|(k, v)| (*k, v.clone())).collect(),
        ..Item::default()
    };
    if c.is_dir {
        for k in t.children(node) {
            let n = t.child_node(node, &k.host).ok_or_else(|| refused("A file went away while it was being copied."))?;
            it.children.push(item(t, &n, &k, budget, depth + 1)?);
        }
    } else {
        let size = usize::try_from(c.size).unwrap_or(usize::MAX);
        *budget = budget.checked_sub(size).ok_or_else(|| refused(format!("That is more than {} MB to copy at once.", MAX_PAYLOAD >> 20)))?;
        it.data = std::fs::read(&c.path).map_err(|e| refused(format!("Cannot read {}: {e}", display_name(&it.name))))?;
    }
    Ok(it)
}

/// fs.file.get {volume, path, format?, incomplete?}: a file's content, or
/// with format pcfa a file or folder as a PC File Access file; base64.  An
/// incomplete file of the folder at path always comes as parts.
pub fn fs_file_get(c: &Call) -> Result<Value, Fault> {
    let format = format(c)?;
    let (d, parts) = open(c)?;
    if let Some((_, dir, number)) = incomplete_file(c, &d, &parts)? {
        let held = incomplete::read(&dir, number).ok_or_else(|| refused("That incomplete file is no longer there."))?;
        let name = display_name(held.file.place().name);
        let data = held.encode();
        if data.len() > MAX_PAYLOAD {
            return Err(refused(format!("{name} is more than {} MB.", MAX_PAYLOAD >> 20)));
        }
        return Ok(json!({"name": name, "format": "parts", "data": base64(&data)}));
    }
    let (node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("Pick a file or folder inside the drawer."))?;
    let name = display_name(&entry.name());
    if format != Format::Pcfa {
        if entry.is_dir {
            return Err(refused(format!("{name} is a folder; fetch it as a PC File Access file.")));
        }
        if entry.size > MAX_PAYLOAD as u64 {
            return Err(refused(format!("{name} is more than {} MB.", MAX_PAYLOAD >> 20)));
        }
        let [created, modified] = times(c, &entry);
        let data = std::fs::read(&entry.path).map_err(|e| refused(format!("Cannot read {name}: {e}")))?;
        return Ok(json!({"name": name, "version": entry.version(), "format": "raw", "createdOn": created, "modifiedOn": modified, "data": base64(&data)}));
    }
    let mut budget = MAX_PAYLOAD;
    let it = item(&d.tree, &node, &entry, &mut budget, 0)?;
    let bytes = pcfa::write(&it, c.server.file_time());
    if bytes.len() > MAX_PAYLOAD + (1 << 20) {
        return Err(refused(format!("That is more than {} MB to copy at once.", MAX_PAYLOAD >> 20)));
    }
    Ok(json!({"name": name, "version": entry.version(), "format": "pcfa", "data": base64(&bytes)}))
}

/// fs.file.preview {volume, path} or {data, type?}: open a file to look at.
/// It is kept as it is now, for fs.preview.page.
pub fn fs_file_preview(c: &Call) -> Result<Value, Fault> {
    let not = |p: Problem| refused(p.to_string());
    let contents = if c.params.get("data").is_some() {
        let file_type = c.number("type")?.map(|t| u32::try_from(t).map_err(|_| bad("\"type\" is too large"))).transpose()?;
        Contents::of(file_type.unwrap_or(fa::T_UNSPECIFIED), payload(c, "data")?, Beside::default())
    } else {
        let (d, parts) = open(c)?;
        let (node, entry) = walk(&d, &parts)?;
        let entry = entry.filter(|e| !e.is_dir || e.meta.file_type.is_some_and(|t| t == STACK || BOOKS.contains(&t))).ok_or_else(|| not(Problem::UnknownType))?;
        let read = |entry: &Child| {
            if entry.size > MAX_PAYLOAD as u64 {
                return Err(not(Problem::TooLarge));
            }
            std::fs::read(&entry.path).map_err(|e| refused(format!("Cannot read {}: {e}", display_name(&entry.name()))))
        };
        let contents = |entry: &Child| Ok::<_, Fault>(Contents::of(entry.meta.file_type.unwrap_or(fa::T_UNSPECIFIED), read(entry)?, Beside::read(|number| entry.meta.extra.get(&number).cloned())));
        match (entry.meta.file_type, parts.split_last()) {
            (Some(STACK), _) if entry.is_dir => {
                let all = d.tree.children(&node).into_iter().filter(|e| !e.is_dir);
                let all = all.filter_map(|e| Some((e.meta.file_type?, e.meta.created_on.unwrap_or(e.mtime), read(&e).ok()?)));
                Contents::stack(all)
            }
            _ if entry.is_dir => {
                let all = d.tree.children(&node).into_iter().filter(|e| !e.is_dir);
                let all = all.map(|e| (e.position().map(<[u16]>::to_vec), display_name(&e.name()), e.version(), e)).collect();
                let all = preview::chapters(all);
                if all.iter().map(|e| e.size).sum::<u64>() > MAX_PAYLOAD as u64 {
                    return Err(not(Problem::TooLarge));
                }
                Contents::book(all.iter().filter_map(|e| contents(e).ok()?.ok()), c.server)
            }
            (Some(VIEW), Some((_, folder))) => {
                let base = d.tree.children(&walk(&d, folder)?.0).into_iter().find(|e| e.meta.file_type == Some(BASE_VIEW)).ok_or_else(|| refused("The record file has no Base View."))?;
                Contents::view(read(&base)?, entry.meta.extra.get(&VIEW_NUMBER).cloned())
            }
            _ => contents(&entry)?,
        }
    }.map_err(not)?;
    let mut answer = contents.open(c.server).map_err(not)?.json();
    let id = c.server.previews.add(contents).map_err(|e| refused(e.to_string()))?;
    answer["id"] = json!(id);
    Ok(answer)
}

/// The file that was opened to look at.
fn previewed(c: &Call) -> Result<Arc<Contents>, Fault> {
    c.server.previews.get(c.text("id")?).ok_or_else(|| refused("Too many other files were opened since. Open it again."))
}

/// fs.preview.text {id, page?}: what the pages from this one on say.
pub fn fs_preview_text(c: &Call) -> Result<Value, Fault> {
    let page = super::print::page(c)?;
    Ok(previewed(c)?.text(c.server, page).map_err(|p| refused(p.to_string()))?.json())
}

/// fs.preview.page {id, page, small?}: a page of a file opened to look at.
pub fn fs_preview_page(c: &Call) -> Result<Value, Fault> {
    let contents = previewed(c)?;
    let page = c.number("page")?.and_then(|n| usize::try_from(n).ok()).ok_or_else(|| bad("\"page\" (a whole number) is required"))?;
    let small = c.params.get("small").and_then(Value::as_bool).unwrap_or(false);
    Ok(contents.page(c.server, page, small).map_err(|p| refused(p.to_string()))?.json())
}

// --- storing ---

fn count(it: &Item) -> usize {
    1 + it.children.iter().map(count).sum::<usize>()
}

/// The folder at `parts`, to put a file in.
fn folder(d: &Drawer, parts: &[Step]) -> Result<Node, Fault> {
    let (dir, _) = walk(d, parts)?;
    if d.tree.is_dir(&dir) { Ok(dir) } else { Err(refused("Files can only be put in a drawer or a folder.")) }
}

/// Store `it` in the folder at `parts`; the stored file's display name,
/// host key, version and size, read back from the volume.
fn store(c: &Call, d: &Drawer, parts: &[Step], it: &Item, version: Option<u16>) -> Result<(String, String, u16, u64), Fault> {
    if it.name.is_empty() || it.name.len() > pcfa::MAX_NAME {
        return Err(bad(format!("A name has 1 to {} characters.", pcfa::MAX_NAME)));
    }
    let dir = folder(d, parts)?;
    let server = Name::parse(&c.server.name(), &Name::default());
    let fallback: User = [server.organization.clone(), server.domain.clone(), server.object.clone()];
    let over: Vec<Attribute> = version.into_iter().map(|v| Attribute { kind: fa::VERSION, value: vec![v] }).collect();
    let (key, version, size) = store_serialized(c, d, &dir, &over, &serial::write(it, &fallback))?;
    Ok((display_name(&it.name), key, version, size))
}

/// Store a serialized file in `dir`, `over` in place of its own attributes:
/// its host key, version and size.
fn store_serialized(c: &Call, d: &Drawer, dir: &Node, over: &[Attribute], data: &[u8]) -> Result<(String, u16, u64), Fault> {
    let filing = crate::exec::remote::filing_over(c.server, Tree::new(d.tree.shares.clone()));
    let node = serial::deserialize(&filing, dir, over, data, 0).map_err(|e| refused(store_failure(&e)))?;
    let size = d.tree.path(&node).and_then(|p| p.metadata().ok()).filter(|m| m.is_file()).map_or(0, |m| m.len());
    Ok((host_of(&node), version_of(&node), size))
}

/// Store the parts of a file that a floppy holds.  They join those the
/// folder has already; once all are there the file is made, with the
/// attributes the floppies kept, and until then only the manager sees it.
/// Without a version asked for, the one in its name on the floppy is it.
fn store_parts(c: &Call, d: &Drawer, parts: &[Step], data: &[u8]) -> Result<Value, Fault> {
    let sent = Parts::decode(data).ok_or_else(|| refused("That is no part of a file from a floppy, or it is damaged."))?;
    let place = sent.file.place();
    let name = display_name(place.name);
    let version = version(c)?.or(place.version);
    let dir = folder(d, parts)?;
    let host = d.tree.path(&dir).ok_or_else(|| refused("The folder is no longer there."))?;
    let _held = d.tree.hold(&[&dir]);
    let (all, number) = incomplete::joined(&host, sent).map_err(|e| {
        refused(match e {
            Mismatch::OtherFile => format!("The incomplete {name} in that folder is another edition of the file."),
            Mismatch::TooLarge => format!("{name} is too large to be put together."),
        })
    })?;
    let Some(whole) = all.item() else {
        let number = incomplete::keep(&host, &all, number).map_err(|e| refused(format!("Cannot store {name}: {e}")))?;
        return Ok(json!({"name": name, "incomplete": number}));
    };
    let item = whole.map_err(|_| refused(format!("The parts of {name} do not fit together; one is of another edition of the file.")))?;
    let (key, version, size) = match all.file.contents() {
        PartContents::Serialized => {
            let mut over: Vec<Attribute> = (all.written != 0).then(|| Attribute { kind: fa::MODIFIED_ON, value: fa::long_value(all.written) }).into_iter().collect();
            over.extend(version.map(|v| Attribute { kind: fa::VERSION, value: vec![v] }));
            store_serialized(c, d, &dir, &over, &all.whole().unwrap_or_default())?
        }
        PartContents::Plain => store(c, d, parts, &item, version).map(|(_, key, version, size)| (key, version, size))?,
    };
    if let Some(n) = number {
        std::fs::remove_file(incomplete::path(&host, n)).map_err(|e| refused(format!("Cannot delete the incomplete {name}: {e}")))?;
    }
    Ok(json!({"key": key, "name": name, "version": version, "items": count(&item), "size": size}))
}

/// The host file name (key) of the file at `node`.
fn host_of(node: &Node) -> String {
    match node {
        Node::In { rel, .. } => rel.file_name().map_or_else(String::new, |h| h.to_string_lossy().into_owned()),
        Node::Root(_) => String::new(),
    }
}

/// The version of the file at `node`.
fn version_of(node: &Node) -> u16 {
    match node {
        Node::In { rel, .. } => rel.file_name().map_or(1, |h| crate::xns::filing::tree::version_of(&h.to_string_lossy())),
        Node::Root(_) => 1,
    }
}

fn store_failure(e: &Fail) -> String {
    match e {
        Fail::Insertion(_) => "A file of that name and version is already there.".into(),
        Fail::Space(_) => "There is no room for it in that drawer.".into(),
        Fail::Access(AccessProblem::FileNotFound) => "The folder is no longer there.".into(),
        Fail::Access(_) => "The File Service does not allow that there.".into(),
        Fail::Transfer(_) | Fail::AttributeType(..) | Fail::AttributeValue(..) => "The File Service could not take that file as it is.".into(),
        Fail::Undefined(errno) if *errno != 0 => format!("The File Service could not store it: {}.", std::io::Error::from_raw_os_error(i32::from(*errno))),
        other => format!("The File Service could not store it ({other:?})."),
    }
}

/// fs.file.put {volume, path, data, format?, name?, type?, version?,
/// createdOn?, modifiedOn?, createdBy?}: store a file in the folder at path (raw needs
/// name; a PC File Access file brings its own, which name replaces, as the
/// times and the user do).  A name already there gets a new version unless version
/// (1..=65534) is given.  `size` is what the volume then holds, to compare
/// with what was sent.  Format parts brings everything but a version, and
/// answers `incomplete`, the file's number, while parts are missing.
pub fn fs_file_put(c: &Call) -> Result<Value, Fault> {
    let format = format(c)?;
    let data = payload(c, "data")?;
    let (d, parts) = open(c)?;
    if format == Format::Parts {
        return store_parts(c, &d, &parts, &data);
    }
    let as_pcfa = format == Format::Pcfa;
    let mut it = if as_pcfa {
        pcfa::parse(&data).map_err(refused)?
    } else {
        let now = c.server.file_time();
        Item { name: c.text("name")?.as_bytes().to_vec(), created: now, modified: now, data, ..Item::default() }
    };
    if as_pcfa {
        if let Some(n) = c.params.get("name").and_then(Value::as_str) {
            it.name = n.as_bytes().to_vec();
        }
    }
    if let Some(t) = c.number("type")? {
        it.file_type = u32::try_from(t).map_err(|_| bad("\"type\" is a file type number"))?;
    }
    it.created = xerox(c, "createdOn")?.unwrap_or(it.created);
    it.modified = xerox(c, "modifiedOn")?.unwrap_or(it.modified);
    if let Some(by) = c.params.get("createdBy").filter(|v| !v.is_null()) {
        let by = by.as_str().map(|n| Name::parse(n, &Name::default())).filter(|n| !n.object.is_empty() && !n.too_long()).ok_or_else(|| bad("\"createdBy\" must be a user's name"))?;
        it.created_by = Some([by.organization, by.domain, by.object]);
    }
    let version = version(c)?;
    let items = count(&it);
    let (name, key, version, size) = store(c, &d, &parts, &it, version)?;
    Ok(json!({"key": key, "name": name, "version": version, "items": items, "size": size}))
}

/// fs.folder.add {volume, path, name, reuse?}: a new folder in the folder
/// at path, or with reuse the one of that name there, if there is one.
pub fn fs_folder_add(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    if c.params.get("reuse").and_then(Value::as_bool).unwrap_or(false) {
        let name = c.text("name")?;
        let there = d.tree.children(&folder(&d, &parts)?).into_iter().filter(|f| f.is_dir && display_name(&f.name()).eq_ignore_ascii_case(name));
        if let Some(f) = there.max_by_key(Child::version) {
            return Ok(json!({"key": f.host, "name": display_name(&f.name()), "version": f.version()}));
        }
    }
    let now = c.server.file_time();
    let it = Item { name: c.text("name")?.as_bytes().to_vec(), file_type: fa::T_DIRECTORY, is_dir: true, created: now, modified: now, ..Item::default() };
    let (name, key, version, _) = store(c, &d, &parts, &it, None)?;
    Ok(json!({"key": key, "name": name, "version": version}))
}

// --- changing ---

/// A number that may be a file's version.
fn version(c: &Call) -> Result<Option<u16>, Fault> {
    let Some(v) = c.number("version")? else { return Ok(None) };
    u16::try_from(v).ok().filter(|v| (1..=65534).contains(v)).map(Some).ok_or_else(|| bad("\"version\" must be 1 to 65534"))
}

/// The attributes that keep a file's last change as it was, which Filing
/// would make now and the caller's.
fn unchanged(f: &Child) -> Vec<Attribute> {
    let mut keep = vec![Attribute { kind: fa::MODIFIED_ON, value: fa::long_value(f.meta.modified_on.unwrap_or(f.mtime)) }];
    keep.extend(f.meta.modified_by.as_ref().map(|u| Attribute { kind: fa::MODIFIED_BY, value: fa::user_value(u) }));
    keep
}

/// fs.file.attributes.set {volume, path, name?, version?, type?,
/// createdOn?, modifiedOn?}: times in seconds since 1970, as fs.browse
/// gives them.  A name and version another file of the folder has are
/// refused.
pub fn fs_file_attributes_set(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    let (mut node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("A drawer is changed with fs.drawer.set."))?;
    let name = match c.params.get("name") {
        None | Some(Value::Null) => entry.name(),
        Some(name) => name.as_str().ok_or_else(|| bad("\"name\" must be a string"))?.as_bytes().to_vec(),
    };
    if name.is_empty() || name.len() > pcfa::MAX_NAME {
        return Err(bad(format!("A name has 1 to {} characters.", pcfa::MAX_NAME)));
    }
    let version = version(c)?.unwrap_or(entry.version());
    let file_type = c.number("type")?.map(|t| u32::try_from(t).map_err(|_| bad("\"type\" is a file type number"))).transpose()?;
    let (created, modified) = (xerox(c, "createdOn")?, xerox(c, "modifiedOn")?);
    let parent = d.tree.parent(&node).ok_or_else(|| refused("There is no such file."))?;
    let _held = d.tree.hold(&[&parent]);
    if (&name, version) != (&entry.name(), entry.version()) {
        let mut attrs = unchanged(&entry);
        attrs.push(Attribute { kind: fa::NAME, value: fa::string_value(&name) });
        attrs.push(Attribute { kind: fa::VERSION, value: vec![version] });
        node = crate::exec::remote::filing_over(c.server, d.tree.clone()).relocate(&node, &parent, &attrs, Relocation::Rename, 0).map_err(|e| match e {
            Fail::Insertion(_) => refused(format!("{}, version {version}, already exists in that folder.", display_name(&name))),
            other => refused(store_failure(&other)),
        })?;
    }
    d.tree
        .change_meta(&node, |m| {
            m.file_type = file_type.or(m.file_type);
            m.created_on = created.or(m.created_on);
            m.modified_on = modified.or(m.modified_on);
        })
        .map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// fs.file.delete {volume, path, incomplete?}: a file, a folder and
/// everything in it, or an incomplete file of the folder at path.
pub fn fs_file_delete(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    if let Some((node, dir, number)) = incomplete_file(c, &d, &parts)? {
        let _held = d.tree.hold(&[&node]);
        return std::fs::remove_file(incomplete::path(&dir, number)).map(|()| Value::Null).map_err(|e| refused(format!("Cannot delete the incomplete file: {e}")));
    }
    let (node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("A drawer is deleted with fs.drawer.delete."))?;
    let _held = d.tree.hold_meta(&node);
    let gone = if entry.is_dir { std::fs::remove_dir_all(&entry.path) } else { std::fs::remove_file(&entry.path) };
    gone.map_err(|e| refused(format!("Cannot delete {}: {e}", display_name(&entry.name()))))?;
    d.tree.set_meta(&node, Meta::default()).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// fs.file.move {volume, path, toVolume?, toPath}: move a file or folder
/// into another folder or drawer, as Filing's Move does: it keeps its file
/// ID and everything in it.  Its version stays if that is free there, else
/// it takes the next, and its dates stay as they were.
pub fn fs_file_move(c: &Call) -> Result<Value, Fault> {
    relocate(c, Relocation::Move)
}

/// fs.file.copy {volume, path, toVolume?, toPath}: copy a file or folder
/// into another folder or drawer, as Filing's Copy does, of any size and
/// with every attribute; its version and dates as fs.file.move's.
pub fn fs_file_copy(c: &Call) -> Result<Value, Fault> {
    relocate(c, Relocation::Copy)
}

fn relocate(c: &Call, how: Relocation) -> Result<Value, Fault> {
    let done = if how == Relocation::Copy { "copied" } else { "moved" };
    let (src, parts) = open(c)?;
    let entry = walk(&src, &parts)?.1.ok_or_else(|| refused(format!("A file drawer cannot be {done}.")))?;
    let to_volume = if c.params.get("toVolume").is_none_or(Value::is_null) { src.volume.clone() } else { c.name("toVolume")?.to_string() };
    let (dst, to_parts) = open_at(c, &to_volume, path_parts(c, "toPath", true)?, "toPath")?;
    // Both drawers in one tree (one drawer once, so that a folder is
    // recognised inside itself).
    let mut shares = src.tree.shares.clone();
    let same_drawer = src.volume == dst.volume && src.drawer == dst.drawer;
    if !same_drawer {
        shares.extend(dst.tree.shares.iter().cloned());
    }
    let tree = Tree::new(shares);
    let (node, _) = walk_from(&tree, 0, &parts)?;
    let (into, _) = walk_from(&tree, usize::from(!same_drawer), &to_parts)?;
    let name = entry.name();
    let shown = display_name(&name);
    if !tree.is_dir(&into) {
        return Err(refused(format!("Files can only be {done} into a drawer or a folder.")));
    }
    if how == Relocation::Move && tree.parent(&node).as_ref() == Some(&into) {
        return Ok(json!({"key": entry.host, "name": shown, "version": entry.version()}));
    }
    let _held = tree.hold(&[&into, &tree.parent(&node).unwrap_or_else(|| into.clone())]);
    let mut keep = unchanged(&entry);
    if !tree.children(&into).iter().any(|k| k.name().eq_ignore_ascii_case(&name) && k.version() == entry.version()) {
        keep.push(Attribute { kind: fa::VERSION, value: vec![entry.version()] });
    }
    let made = crate::exec::remote::filing_over(c.server, tree).relocate(&node, &into, &keep, how, 0).map_err(|e| match e {
        Fail::Insertion(InsertionProblem::LoopInHierarchy) => refused(format!("A folder cannot be {done} into itself.")),
        other => refused(store_failure(&other)),
    })?;
    Ok(json!({"key": host_of(&made), "name": shown, "version": version_of(&made)}))
}
