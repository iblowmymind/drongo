//! The manager's file browser: files in a volume's drawers fetched and
//! stored as they are or as PC File Access (NSInterop) files, their
//! attributes changed, deleted, and folders made.
//!
//! A path is the drawer and then folders and file, joined by `/`; a name
//! may end in `!N` to pick a version, otherwise the highest is meant.
//! Files are stored through the File Service's own Deserialize, so they
//! get IDs, versions and positions just as a workstation's would.

use super::more::{base64, payload, MAX_PAYLOAD};
use super::{bad, refused, Call, Fault};
use crate::pcfa::{self, Item};
use crate::store::Share;
use crate::xns::courier::Writer;
use crate::xns::filing::attributes::{self as fa, Attribute};
use crate::xns::filing::serial;
use crate::xns::filing::tree::{self, Child, Node, Tree, User, XEROX_EPOCH};
use serde_json::{json, Value};
use std::path::PathBuf;

/// A drawer opened for the browser: its tree and the drawer's node.
struct Drawer {
    tree: Tree,
    volume: String,
    drawer: String,
}

fn open(c: &Call) -> Result<(Drawer, Vec<String>), Fault> {
    let volume = c.name("volume")?.to_string();
    let path = c.text("path")?;
    let mut parts = path.split('/').filter(|p| !p.is_empty()).map(str::to_string);
    let drawer = parts.next().ok_or_else(|| bad("\"path\" must start with a file drawer"))?;
    let d = c.server.fs.drawer(&volume, &drawer).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("There is no file drawer {drawer}.")))?;
    let tree = Tree::new(vec![Share { server: volume.clone(), volume: d.name.clone(), dir: c.server.fs.drawer_dir(&volume, &d.name) }]);
    Ok((Drawer { tree, volume, drawer: d.name }, parts.collect()))
}

/// A name and the version asked for, from `Name!N`.
fn versioned(part: &str) -> (&str, Option<u16>) {
    match part.rsplit_once('!') {
        Some((n, v)) if !n.is_empty() => v.parse().map_or((part, None), |v| (n, Some(v))),
        _ => (part, None),
    }
}

fn find(t: &Tree, dir: &Node, part: &str) -> Option<Child> {
    let (name, version) = versioned(part);
    let same = t.children(dir).into_iter().filter(|c| c.name().eq_ignore_ascii_case(name.as_bytes()));
    match version {
        Some(v) => same.into_iter().find(|c| c.version() == v),
        None => same.max_by_key(Child::version),
    }
}

/// The node at `parts` below the drawer, and its entry in its folder
/// (None for the drawer itself).
fn walk(d: &Drawer, parts: &[String]) -> Result<(Node, Option<Child>), Fault> {
    let mut node = Node::In { share: 0, rel: PathBuf::new() };
    let mut last = None;
    for p in parts {
        if !d.tree.is_dir(&node) {
            return Err(refused(format!("{} is not a folder.", last.as_ref().map_or_else(String::new, |c: &Child| String::from_utf8_lossy(&c.name()).into_owned()))));
        }
        let c = find(&d.tree, &node, p).ok_or_else(|| refused(format!("There is no file {p}.")))?;
        node = d.tree.child_node(&node, &c.host).ok_or_else(|| refused(format!("There is no file {p}.")))?;
        last = Some(c);
    }
    Ok((node, last))
}

fn xerox(c: &Call, key: &str) -> Result<Option<u32>, Fault> {
    match c.params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().and_then(|t| u32::try_from(t + XEROX_EPOCH).ok()).map(Some).ok_or_else(|| bad(format!("\"{key}\" must be a time in seconds since 1970, from 1901 to 2037"))),
    }
}

fn format(c: &Call) -> Result<bool, Fault> {
    match c.text_or("format", "raw")? {
        "raw" => Ok(false),
        "pcfa" => Ok(true),
        f => Err(bad(format!("\"format\" is raw or pcfa, not {f}"))),
    }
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
        it.data = std::fs::read(&c.path).map_err(|e| refused(format!("Cannot read {}: {e}", String::from_utf8_lossy(&it.name))))?;
    }
    Ok(it)
}

/// fs.file.get {volume, path, format?}: a file's content, or with format
/// pcfa a file or folder as a PC File Access file; base64.
pub fn fs_file_get(c: &Call) -> Result<Value, Fault> {
    let as_pcfa = format(c)?;
    let (d, parts) = open(c)?;
    let (node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("Pick a file or folder inside the drawer."))?;
    let name = String::from_utf8_lossy(&entry.name()).into_owned();
    if !as_pcfa {
        if entry.is_dir {
            return Err(refused(format!("{name} is a folder; fetch it as a PC File Access file.")));
        }
        if entry.size > MAX_PAYLOAD as u64 {
            return Err(refused(format!("{name} is more than {} MB.", MAX_PAYLOAD >> 20)));
        }
        let data = std::fs::read(&entry.path).map_err(|e| refused(format!("Cannot read {name}: {e}")))?;
        return Ok(json!({"name": name, "version": entry.version(), "format": "raw", "data": base64(&data)}));
    }
    let mut budget = MAX_PAYLOAD;
    let it = item(&d.tree, &node, &entry, &mut budget, 0)?;
    let bytes = pcfa::write(&it, tree::now());
    if bytes.len() > MAX_PAYLOAD + (1 << 20) {
        return Err(refused(format!("That is more than {} MB to copy at once.", MAX_PAYLOAD >> 20)));
    }
    Ok(json!({"name": name, "version": entry.version(), "format": "pcfa", "data": base64(&bytes)}))
}

// --- storing ---

/// A serialized file (Filing's SerializedFile) for `it`, for the File
/// Service's Deserialize.
fn serialize(it: &Item, fallback: &User, w: &mut Writer) {
    let mut attrs = vec![
        Attribute { kind: fa::NAME, value: fa::string_value(&it.name) },
        Attribute { kind: fa::TYPE, value: fa::long_value(it.file_type) },
        Attribute { kind: fa::IS_DIRECTORY, value: fa::bool_value(it.is_dir) },
        Attribute { kind: fa::CREATED_BY, value: fa::user_value(it.created_by.as_ref().unwrap_or(fallback)) },
        Attribute { kind: fa::MODIFIED_BY, value: fa::user_value(it.modified_by.as_ref().or(it.created_by.as_ref()).unwrap_or(fallback)) },
    ];
    if it.created != 0 {
        attrs.push(Attribute { kind: fa::CREATED_ON, value: fa::long_value(it.created) });
    }
    if it.modified != 0 {
        attrs.push(Attribute { kind: fa::MODIFIED_ON, value: fa::long_value(it.modified) });
    }
    fa::write_sequence(w, &attrs);
    serial::write_stream(w, &fa::words(&it.data));
    w.bool(it.data.len().is_multiple_of(2));
    w.word(it.children.len().min(0xffff) as u16);
    for k in it.children.iter().take(0xffff) {
        serialize(k, fallback, w);
    }
}

fn count(it: &Item) -> (usize, usize) {
    it.children.iter().map(count).fold((1, it.other_segments.min(1)), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// Store `it` in the folder at `parts`; the stored file's name and version.
fn store(c: &Call, d: &Drawer, parts: &[String], it: &Item) -> Result<(String, u16), Fault> {
    if it.name.is_empty() || it.name.len() > pcfa::MAX_NAME {
        return Err(bad(format!("A name has 1 to {} characters.", pcfa::MAX_NAME)));
    }
    let (dir, _) = walk(d, parts)?;
    if !d.tree.is_dir(&dir) {
        return Err(refused("Files can only be put in a drawer or a folder."));
    }
    let server = crate::chs::Name::parse(&c.server.name(), &crate::chs::Name::default());
    let fallback: User = [server.organization.clone(), server.domain.clone(), server.object.clone()];
    let mut w = Writer::default();
    w.long(serial::Version::Three.number());
    serialize(it, &fallback, &mut w);
    let filing = crate::exec::remote::filing_over(c.server, Tree::new(d.tree.shares.clone()));
    let node = serial::deserialize(&filing, &dir, &[], &w.done(), 0).map_err(|e| refused(store_failure(&e)))?;
    let made = d.tree.meta(&node);
    Ok((String::from_utf8_lossy(&it.name).into_owned(), made.version.unwrap_or(1)))
}

fn store_failure(e: &crate::xns::filing::Fail) -> String {
    use crate::xns::filing::Fail;
    match e {
        Fail::Insertion(_) => "A file of that name and version is already there.".into(),
        Fail::Space(_) => "There is no room for it in that drawer.".into(),
        Fail::Access(_) => "The File Service does not allow that there.".into(),
        Fail::Transfer(_) | Fail::AttributeType(..) | Fail::AttributeValue(..) => "The File Service could not take that file as it is.".into(),
        other => format!("The File Service could not store it ({other:?})."),
    }
}

/// fs.file.put {volume, path, data, format?, name?, type?}: store a file
/// in the folder at path (raw needs name; a PC File Access file brings
/// its own, which name replaces).  A name already there gets a new version.
pub fn fs_file_put(c: &Call) -> Result<Value, Fault> {
    let as_pcfa = format(c)?;
    let data = payload(c, "data")?;
    let (d, parts) = open(c)?;
    let mut it = if as_pcfa {
        pcfa::parse(&data).map_err(refused)?
    } else {
        let now = tree::now();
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
    let (items, documents) = count(&it);
    let (name, version) = store(c, &d, &parts, &it)?;
    c.server.log("File Service", &format!("{name} stored in {} on {} from the manager", d.drawer, d.volume));
    let mut r = json!({"name": name, "version": version, "items": items});
    if documents > 0 {
        r["notKept"] = json!(format!("{documents} of these hold document pages or properties that a File Service file has no place for; only their contents were kept."));
    }
    Ok(r)
}

/// fs.folder.add {volume, path, name}: a new folder in the folder at path.
pub fn fs_folder_add(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    let now = tree::now();
    let it = Item { name: c.text("name")?.as_bytes().to_vec(), file_type: fa::T_DIRECTORY, is_dir: true, created: now, modified: now, ..Item::default() };
    let (name, version) = store(c, &d, &parts, &it)?;
    Ok(json!({"name": name, "version": version}))
}

// --- changing ---

/// fs.file.attributes.set {volume, path, name?, type?, createdOn?,
/// modifiedOn?}: times in seconds since 1970, as fs.browse gives them.
pub fn fs_file_attributes_set(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    let (node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("A drawer is changed with fs.drawer.set."))?;
    let mut m = entry.meta.clone();
    if let Some(name) = c.params.get("name") {
        let name = name.as_str().ok_or_else(|| bad("\"name\" must be a string"))?.as_bytes();
        if name.is_empty() || name.len() > pcfa::MAX_NAME {
            return Err(bad(format!("A name has 1 to {} characters.", pcfa::MAX_NAME)));
        }
        let parent = d.tree.parent(&node).ok_or_else(|| refused("There is no such file."))?;
        let clash = d.tree.children(&parent).iter().any(|k| k.host != entry.host && k.version() == entry.version() && k.name().eq_ignore_ascii_case(name));
        if clash {
            return Err(refused(format!("{} already exists in that folder.", String::from_utf8_lossy(name))));
        }
        m.name = (name != entry.host.as_bytes()).then(|| name.to_vec());
    }
    if let Some(t) = c.number("type")? {
        m.file_type = Some(u32::try_from(t).map_err(|_| bad("\"type\" is a file type number"))?);
    }
    if let Some(t) = xerox(c, "createdOn")? {
        m.created_on = Some(t);
    }
    if let Some(t) = xerox(c, "modifiedOn")? {
        m.modified_on = Some(t);
    }
    d.tree.set_meta(&node, m).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// fs.file.delete {volume, path}: a file, or a folder and everything in it.
pub fn fs_file_delete(c: &Call) -> Result<Value, Fault> {
    let (d, parts) = open(c)?;
    let (node, entry) = walk(&d, &parts)?;
    let entry = entry.ok_or_else(|| refused("A drawer is deleted with fs.drawer.delete."))?;
    let gone = if entry.is_dir { std::fs::remove_dir_all(&entry.path) } else { std::fs::remove_file(&entry.path) };
    gone.map_err(|e| refused(format!("Cannot delete {}: {e}", String::from_utf8_lossy(&entry.name()))))?;
    if let Some(parent) = d.tree.parent(&node) {
        let mut side = d.tree.sidecar(&parent);
        side.remove(&entry.host);
        d.tree.write_sidecar(&parent, &side).map_err(|e| refused(e.to_string()))?;
    }
    c.server.log("File Service", &format!("{} deleted from {} on {} from the manager", String::from_utf8_lossy(&entry.name()), d.drawer, d.volume));
    Ok(Value::Null)
}
