//! The File Manager's work: listing, reading, storing, changing, copying
//! and deleting files, and finding the person's stored desktop.

use super::desktop::{self, Held, DESKTOP};
use super::{letters, Client};
use crate::chs::Name;
use crate::pcfa::{self, Item};
use crate::mail::old::attr::NOTE;
use crate::volumes::{rights, DESKTOPS};
use crate::xns::courier::FileSource;
use crate::xns::filing::attributes::{self as fa, Attribute};
use crate::xns::filing::local::{As, Local};
use crate::xns::filing::{position, serial};
use crate::xns::filing::tree::{Child, Node, Tree, User};
use crate::xns::filing::{AccessProblem, Fail, HandleProblem, InsertionProblem, SpaceProblem};
use crate::xns::spool::Spool;
use std::collections::HashMap;

/// The attribute GlobalView keeps an icon's place in: how far its left is
/// from the right of the desktop and its top from the bottom, in pixels,
/// two words.
const ICON_PLACE: u32 = 4403;
/// Where GlobalView for X keeps it, in a workspace's window.  It leaves
/// what another workstation put in the first as it was, as they do with
/// this one, so it counts only where the first is not on every icon.
const ICON_PLACE_IN_WORKSPACE: u32 = 4415;
/// The width and the height an icon has there.
const ICON_CELL: u16 = 72;

/// A mail note put on a desktop or in a drawer: a file without content,
/// whose words are an attribute.
pub use crate::preview::MAIL_NOTE;

/// The longest name a file has, in bytes.
pub const MAX_NAME: usize = 100;
/// The most that is wrapped or unwrapped at once, as it is held in memory.
pub const MAX_WRAPPED: u64 = 64 << 20;

/// Where a file is: its volume, then the key of each drawer, folder and
/// file on the way to it ([`Entry::key`]); a volume's own root has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub volume: String,
    pub path: Vec<String>,
}

impl Place {
    pub fn volume(name: &str) -> Place {
        Place { volume: name.into(), path: Vec::new() }
    }

    pub fn child(&self, key: &str) -> Place {
        let mut path = self.path.clone();
        path.push(key.into());
        Place { volume: self.volume.clone(), path }
    }

    /// What it is in; a volume is in nothing.
    pub fn parent(&self) -> Option<Place> {
        let (_, path) = self.path.split_last()?;
        Some(Place { volume: self.volume.clone(), path: path.to_vec() })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Drawer,
    Folder,
    File,
}

/// A drawer, folder or file as a listing has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What tells it from the others of its folder, versions included.
    pub key: String,
    pub name: String,
    pub version: u16,
    pub kind: Kind,
    pub file_type: u32,
    /// The bytes of its content.
    pub size: u64,
    /// Seconds since 1970.
    pub modified: i64,
    /// Where its icon last stood on a desktop: the column from the right and
    /// the row from the bottom.
    pub at: Option<(u16, u16)>,
}

/// What the Inspector shows besides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub entry: Entry,
    pub created: i64,
    pub created_by: Option<Name>,
    pub modified_by: Option<Name>,
    /// None if nobody has read it.
    pub read: Option<(i64, Option<Name>)>,
    /// The person's rights to it (`volumes::rights` bits).
    pub rights: u8,
}

/// What a person changes of a file; None stays as it is.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub name: Option<String>,
    pub version: Option<u16>,
    pub file_type: Option<u32>,
    pub created: Option<i64>,
}

/// A volume's drawer as its list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawer {
    pub entry: Entry,
    pub owner: String,
    pub pages: u64,
    pub rights: u8,
}

/// Why something was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NotFound,
    NotAllowed,
    /// Someone has it open.
    InUse,
    NotAFolder,
    NameTaken,
    BadName,
    /// The drawer's page limit, or a folder's.
    DrawerFull,
    DiskFull,
    IntoItself,
    /// More than [`MAX_WRAPPED`].
    TooLarge,
    /// It looks like a PC File Access file and is damaged.
    Damaged,
    Failed,
}

impl From<Fail> for Problem {
    fn from(f: Fail) -> Problem {
        match f {
            Fail::Access(AccessProblem::FileNotFound) => Problem::NotFound,
            Fail::Access(AccessProblem::AccessRightsInsufficient | AccessProblem::AccessRightsIndeterminate) => Problem::NotAllowed,
            Fail::Access(AccessProblem::FileInUse) => Problem::InUse,
            Fail::Handle(HandleProblem::DirectoryRequired) => Problem::NotAFolder,
            Fail::Insertion(InsertionProblem::LoopInHierarchy) => Problem::IntoItself,
            Fail::Insertion(_) => Problem::NameTaken,
            Fail::Space(SpaceProblem::AllocationExceeded) => Problem::DrawerFull,
            Fail::Space(_) => Problem::DiskFull,
            Fail::AttributeValue(_, fa::NAME) => Problem::BadName,
            Fail::Access(_)
            | Fail::Handle(_)
            | Fail::AttributeType(..)
            | Fail::AttributeValue(..)
            | Fail::ControlType(..)
            | Fail::ControlValue(..)
            | Fail::ScopeType(..)
            | Fail::ScopeValue(..)
            | Fail::Authentication(_)
            | Fail::Range(_)
            | Fail::Service(_)
            | Fail::Session
            | Fail::ServiceAlreadySet
            | Fail::Transfer(_)
            | Fail::Undefined(_) => Problem::Failed,
        }
    }
}

pub type Result<T> = std::result::Result<T, Problem>;

/// The person's session with the files, for as long as it is kept.
pub struct Files<'a> {
    client: &'a Client,
    local: Local,
}

/// Where a new file goes, with room for its content as it comes.
pub struct Upload {
    dir: Node,
    spool: Spool,
}

impl Upload {
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.spool.write(data).map_err(|e| Fail::from(e).into())
    }
}

impl Client {
    pub fn files(&self) -> Files<'_> {
        let service = crate::exec::remote::filing_over(&self.server, Tree::new(Vec::new())).with_activity(self.server.filing_activity.clone());
        let user: User = [self.user.organization.clone(), self.user.domain.clone(), self.user.object.clone()];
        let volume = service.tree().online().first().copied().unwrap_or(0);
        Files { client: self, local: Local::new(service, As::User(user), volume) }
    }
}

impl Files<'_> {
    /// The volumes online.
    pub fn volumes(&self) -> Vec<String> {
        let tree = self.local.tree();
        tree.online().into_iter().filter_map(|v| tree.volumes.get(usize::from(v)).cloned()).collect()
    }

    /// The file at `place` and its entry in its folder (None for a volume).
    /// Rule: the File Service lets every workstation read the Desktops
    /// directory, so that anyone can store and retrieve a desktop; here a
    /// person's desktop is theirs alone.
    fn find(&self, place: &Place) -> Result<(Node, Option<Child>)> {
        let mine = |d: Place| d.volume.eq_ignore_ascii_case(&place.volume) && place.path.starts_with(&d.path);
        if in_desktops(place) && !self.desktop().is_some_and(mine) {
            return Err(Problem::NotAllowed);
        }
        self.find_any(place)
    }

    fn find_any(&self, place: &Place) -> Result<(Node, Option<Child>)> {
        let tree = self.local.tree();
        let named = |v: &u16| tree.volumes.get(usize::from(*v)).is_some_and(|n| n.eq_ignore_ascii_case(&place.volume));
        let volume = tree.online().into_iter().find(named).ok_or(Problem::NotFound)?;
        let mut node = Node::Root(volume);
        let mut entry = None;
        for key in &place.path {
            // Who may not list a folder is not told what is in it.
            self.local.may_list(&node)?;
            let c = tree.children(&node).into_iter().find(|c| c.host == *key).ok_or(Problem::NotFound)?;
            node = tree.child_node(&node, &c.host).ok_or(Problem::NotFound)?;
            entry = Some(c);
        }
        Ok((node, entry))
    }

    fn entry(&self, n: &Node, c: &Child) -> Entry {
        let long = |kind| self.local.attribute(n, kind, Some(c)).and_then(|v| fa::read_long(&v).ok()).unwrap_or(0);
        let drawer = matches!(self.local.tree().parent(n), Some(Node::Root(_)));
        Entry {
            key: c.host.clone(),
            name: letters::file_name(&c.name()),
            version: c.version(),
            kind: match (drawer, c.is_dir) {
                (true, _) => Kind::Drawer,
                (false, true) => Kind::Folder,
                (false, false) => Kind::File,
            },
            file_type: long(fa::TYPE),
            size: if c.is_dir { 0 } else { c.size },
            modified: self.client.unix(long(fa::MODIFIED_ON)),
            at: self.local.attribute(n, ICON_PLACE, Some(c)).and_then(|v| icon_place(&v)),
        }
    }

    /// What `place` is within a desktop that is one file; None if it is
    /// anywhere else.
    fn held(&self, place: &Place) -> Result<Option<Held>> {
        let [first, desktop, within @ ..] = place.path.as_slice() else { return Ok(None) };
        if !in_desktops(place) {
            return Ok(None);
        }
        let (n, c) = self.find(&Place::volume(&place.volume).child(first).child(desktop))?;
        if c.is_none_or(|c| c.is_dir) {
            return Ok(None);
        }
        let all = Held::desktop(desktop, self.local.content(&n)?)?;
        within.iter().try_fold(all, |h, key| h.child(key)).map(Some)
    }

    fn held_entry(&self, h: &Held) -> Result<Entry> {
        let of = h.attributes()?;
        // A serialized file has only the date it was made, as a rule.
        let changed = match desktop::long(&of, fa::MODIFIED_ON) {
            0 => desktop::long(&of, fa::CREATED_ON),
            t => t,
        };
        let folder = desktop::value(&of, fa::IS_DIRECTORY).and_then(|v| v.first()) == Some(&1);
        Ok(Entry {
            key: h.key.clone(),
            name: desktop::value(&of, fa::NAME).and_then(|v| fa::read_string(v).ok()).map(|n| letters::file_name(&n)).unwrap_or_default(),
            version: desktop::value(&of, fa::VERSION).and_then(|v| v.first()).copied().unwrap_or(1),
            kind: if folder { Kind::Folder } else { Kind::File },
            file_type: desktop::long(&of, fa::TYPE),
            size: if folder { 0 } else { h.item()?.data.len() as u64 },
            modified: self.client.unix(changed),
            at: desktop::value(&of, ICON_PLACE).and_then(icon_place),
        })
    }

    pub fn find_entry(&self, place: &Place) -> Result<Entry> {
        if let Some(h) = self.held(place)? {
            return self.held_entry(&h);
        }
        let (n, c) = self.find(place)?;
        let c = c.ok_or(Problem::NotFound)?;
        self.local.may_see(&n)?;
        Ok(self.entry(&n, &c))
    }

    /// What a book holds, in its own order: the newest version of each.
    /// The workstation keeps the order as Filing positions.
    pub fn chapters(&self, place: &Place) -> Result<Vec<Entry>> {
        // A serialized book has its files in order.
        if self.held(place)?.is_some() {
            return self.list(place);
        }
        let (dir, _) = self.find(place)?;
        let tree = self.local.tree();
        let mut all = Vec::new();
        for e in self.list(place)? {
            let child = tree.children(&dir).into_iter().find(|c| c.host == e.key);
            let stands = tree.child_node(&dir, &e.key).and_then(|n| self.local.attribute(&n, fa::POSITION, child.as_ref()));
            all.push((stands.and_then(|v| position::words(&v).map(<[u16]>::to_vec)), e));
        }
        let newest: HashMap<String, u16> = all.iter().fold(HashMap::new(), |mut m, (_, e)| {
            let v = m.entry(e.name.to_lowercase()).or_default();
            *v = e.version.max(*v);
            m
        });
        all.retain(|(_, e)| newest.get(&e.name.to_lowercase()) == Some(&e.version));
        all.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(all.into_iter().map(|(_, e)| e).collect())
    }

    /// Every drawer of a volume, also those the person has no access to, as
    /// a workstation lists them; the Desktops directory is left out.
    pub fn drawers(&self, volume: &str) -> Result<Vec<Drawer>> {
        let (root, _) = self.find(&Place::volume(volume))?;
        self.local.may_list(&root)?;
        let tree = self.local.tree();
        let all = tree.children(&root).into_iter().filter(|c| !c.host.eq_ignore_ascii_case(DESKTOPS));
        Ok(all
            .filter_map(|c| {
                let n = tree.child_node(&root, &c.host)?;
                let owner = tree.drawer(&n).map(|(_, p)| p.owner.clone()).unwrap_or_default();
                Some(Drawer { entry: self.entry(&n, &c), owner, pages: self.client.server.fs.pages_lately(volume, &c.host), rights: self.local.rights(&n) })
            })
            .collect())
    }

    /// What is in the drawer or folder at `place`.
    pub fn list(&self, place: &Place) -> Result<Vec<Entry>> {
        if let Some(h) = self.held(place)? {
            let within = h.within()?;
            let mut all = within.iter().map(|h| self.held_entry(h)).collect::<Result<Vec<_>>>()?;
            if all.iter().any(|e| e.at.is_none()) {
                let mut places = Vec::new();
                for h in &within {
                    places.push(desktop::value(&h.attributes()?, ICON_PLACE_IN_WORKSPACE).and_then(icon_place));
                }
                // Its window's edges are not the desktop's.
                let edge = places.iter().flatten().copied().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
                for (e, p) in all.iter_mut().zip(places) {
                    e.at = p.map(|(c, r)| (c - edge.0, r - edge.1)).or(e.at);
                }
            }
            return Ok(all);
        }
        let (dir, _) = self.find(place)?;
        self.local.may_read(&dir)?;
        let tree = self.local.tree();
        if !tree.is_dir(&dir) {
            return Err(Problem::NotAFolder);
        }
        Ok(tree.children(&dir).iter().filter_map(|c| Some(self.entry(&tree.child_node(&dir, &c.host)?, c))).collect())
    }

    pub fn details(&self, place: &Place) -> Result<Details> {
        let who = |v: &[u16]| {
            let [organization, domain, object] = fa::read_user(v).ok()?;
            Some(Name { organization, domain, object }).filter(|n| !n.object.trim().is_empty())
        };
        if let Some(h) = self.held(place)? {
            let of = h.attributes()?;
            let by = |kind| desktop::value(&of, kind).and_then(who);
            let created = self.client.unix(desktop::long(&of, fa::CREATED_ON));
            let mut entry = self.held_entry(&h)?;
            if let [_, _] = place.path.as_slice() {
                // The desktop itself: when it was stored.
                let (n, c) = self.find(place)?;
                entry.modified = self.entry(&n, &c.ok_or(Problem::NotFound)?).modified;
            }
            return Ok(Details { entry, created, created_by: by(fa::CREATED_BY), modified_by: by(fa::MODIFIED_BY), read: None, rights: rights::READ });
        }
        let (n, c) = self.find(place)?;
        let c = c.ok_or(Problem::NotFound)?;
        self.local.may_see(&n)?;
        let get = |kind| self.local.attribute(&n, kind, Some(&c));
        let time = |kind| get(kind).and_then(|v| fa::read_long(&v).ok()).filter(|t| *t != 0).map(|t| self.client.unix(t));
        let by = |kind| get(kind).and_then(|v| who(&v));
        Ok(Details {
            entry: self.entry(&n, &c),
            created: time(fa::CREATED_ON).unwrap_or(0),
            created_by: by(fa::CREATED_BY),
            modified_by: by(fa::MODIFIED_BY),
            read: time(fa::READ_ON).map(|t| (t, by(fa::READ_BY))),
            rights: self.local.rights(&n),
        })
    }

    /// The content of the file at `place`, and what it is; a folder's or a
    /// book's own.  It is marked read as a workstation's Retrieve does, but
    /// not in a stored desktop, which stays as the workstation left it.
    pub fn read(&self, place: &Place) -> Result<(Entry, FileSource)> {
        if let Some(h) = self.held(place)? {
            let (e, data) = (self.held_entry(&h)?, h.item()?.data);
            let note = (e.file_type == MAIL_NOTE).then(|| h.attributes().ok().and_then(|of| note(desktop::value(&of, NOTE)?))).flatten();
            return Ok((e, note.unwrap_or(data).into()));
        }
        let (n, c) = self.find(place)?;
        let c = c.ok_or(Problem::NotFound)?;
        let mut source = self.local.content(&n)?;
        if c.meta.file_type == Some(MAIL_NOTE) {
            source = self.local.attribute(&n, NOTE, Some(&c)).and_then(|v| note(&v)).map_or(source, FileSource::from);
        }
        if !in_desktops(place) {
            self.local.mark_read(&n);
        }
        Ok((self.entry(&n, &c), source))
    }

    /// The value of an attribute that the file's own software keeps.
    pub fn attribute(&self, place: &Place, kind: u32) -> Option<Vec<u16>> {
        if let Some(h) = self.held(place).ok()? {
            return desktop::value(&h.attributes().ok()?, kind).map(<[u16]>::to_vec);
        }
        let (n, c) = self.find(place).ok()?;
        self.local.attribute(&n, kind, c.as_ref())
    }

    /// The file or folder at `place` with everything in it, for
    /// [`Client::wrapped`].  Rule: if anything in it may not be read, none
    /// of it is given.
    pub fn whole(&self, place: &Place) -> Result<Item> {
        if let Some(h) = self.held(place)? {
            return h.item();
        }
        let (n, c) = self.find(place)?;
        c.ok_or(Problem::NotFound)?;
        self.local.may_read(&n)?;
        if self.bytes(&n) > MAX_WRAPPED {
            return Err(Problem::TooLarge);
        }
        let item = serial::read(&self.local.serialize(&n)?).ok_or(Problem::Failed)?;
        if !in_desktops(place) {
            self.local.mark_read(&n);
        }
        Ok(item)
    }

    /// The bytes in the file or folder at `n`, counted no further than
    /// past [`MAX_WRAPPED`].
    fn bytes(&self, n: &Node) -> u64 {
        let tree = self.local.tree();
        let mut bytes = tree.path(n).and_then(|p| p.metadata().ok()).filter(|m| m.is_file()).map_or(0, |m| m.len());
        let mut folders = vec![n.clone()];
        while let Some(dir) = folders.pop().filter(|_| bytes <= MAX_WRAPPED) {
            for c in tree.children(&dir) {
                bytes += c.size;
                if c.is_dir {
                    folders.extend(tree.child_node(&dir, &c.host));
                }
            }
        }
        bytes
    }

    /// Store what a PC File Access file holds in the folder at `place`,
    /// with the name, type, times and users it kept.
    pub fn unwrap(&self, place: &Place, file: &[u8]) -> Result<Entry> {
        let (dir, _) = self.changing(place)?;
        if file.len() as u64 > MAX_WRAPPED {
            return Err(Problem::TooLarge);
        }
        let item = pcfa::parse(file).map_err(|_| Problem::Damaged)?;
        named(&letters::file_name(&item.name))?;
        let me = self.client.user();
        let made = self.local.deserialize(&dir, &[], &serial::write(&item, &[me.organization.clone(), me.domain.clone(), me.object.clone()]))?;
        self.made(&made)
    }

    /// Begin a new file in the folder at `place`.
    pub fn upload(&self, place: &Place) -> Result<Upload> {
        let (dir, _) = self.changing(place)?;
        Ok(Upload { spool: self.local.receive(&dir)?, dir })
    }

    /// Put an upload in place; a name already there gets a new version.
    pub fn store(&self, upload: Upload, name: &str, file_type: u32) -> Result<Entry> {
        let attrs = [named(name)?, Attribute { kind: fa::TYPE, value: fa::long_value(file_type) }];
        let n = self.local.store(&upload.dir, &attrs, Some(upload.spool))?;
        self.made(&n)
    }

    pub fn add_folder(&self, place: &Place, name: &str) -> Result<Entry> {
        let (dir, _) = self.changing(place)?;
        let n = self.local.store(&dir, &[named(name)?, Attribute { kind: fa::IS_DIRECTORY, value: fa::bool_value(true) }], None)?;
        self.made(&n)
    }

    /// Change what is given of the file at `place`, and how it is then.
    pub fn change(&self, place: &Place, to: &Change) -> Result<Entry> {
        let (n, was) = self.changing(place)?;
        let was = was.map(|c| self.entry(&n, &c)).ok_or(Problem::NotFound)?;
        let mut attrs = Vec::new();
        if let Some(name) = &to.name {
            attrs.push(named(name)?);
        }
        attrs.extend(to.version.map(|v| Attribute { kind: fa::VERSION, value: vec![v] }));
        attrs.extend(to.file_type.map(|t| Attribute { kind: fa::TYPE, value: fa::long_value(t) }));
        attrs.extend(to.created.map(|t| Attribute { kind: fa::CREATED_ON, value: fa::long_value(self.client.xerox(t)) }));
        self.local.change(&n, attrs)?;
        // Its key is another once its name or version is.
        let name = to.name.as_deref().map_or(was.name.as_str(), str::trim);
        let mut folder = place.clone();
        folder.path.pop();
        let all = if folder.path.is_empty() { vec![self.made(&n)?] } else { self.list(&folder)? };
        all.into_iter().find(|e| e.name == name && e.version == to.version.unwrap_or(was.version)).ok_or(Problem::NotFound)
    }

    pub fn delete(&self, place: &Place) -> Result<()> {
        let (n, _) = self.changing(place)?;
        Ok(self.local.delete(&n)?)
    }

    pub fn copy(&self, from: &Place, into: &Place) -> Result<Entry> {
        let held = self.held(from)?;
        let (dir, _) = self.changing(into)?;
        if let Some(h) = held {
            return self.made(&self.local.deserialize(&dir, &[], h.serialized())?);
        }
        let (n, c) = self.find(from)?;
        c.ok_or(Problem::NotFound)?;
        self.made(&self.local.copy(&n, &dir)?)
    }

    pub fn relocate(&self, from: &Place, into: &Place) -> Result<Entry> {
        let (n, _) = self.changing(from)?;
        let (dir, _) = self.changing(into)?;
        if self.local.tree().parent(&n).as_ref() == Some(&dir) {
            return self.made(&n);
        }
        self.made(&self.local.relocate(&n, &dir)?)
    }

    /// Where the person's desktop is, on the first volume that has one.
    /// Rule: a desktop named without a domain is theirs only if they stored
    /// it, as someone of another domain may have the same name.
    pub fn desktop(&self) -> Option<Place> {
        let tree = self.local.tree();
        let me = self.client.user();
        self.volumes().into_iter().find_map(|volume| {
            let desktops = Place::volume(&volume).child(DESKTOPS);
            let (dir, _) = self.find_any(&desktops).ok()?;
            let mine = tree.children(&dir).into_iter().filter(|c| {
                let name = letters::file_name(&c.name());
                let stored_by_me = || c.meta.created_by.as_ref().is_some_and(|[o, d, n]| Name::new(n, d, o).same(me));
                let desktop = c.is_dir || tree.child_node(&dir, &c.host).is_some_and(|n| self.local.attribute(&n, fa::TYPE, Some(c)).and_then(|v| fa::read_long(&v).ok()) == Some(DESKTOP));
                desktop && Name::parse(&name, me).same(me) && (name.matches(':').count() == 2 || stored_by_me())
            });
            let mine = mine.max_by_key(Child::version)?;
            Some(desktops.child(&mine.host))
        })
    }

    /// The file at `place`, to be changed or added to: in a drawer, and in
    /// no stored desktop.
    fn changing(&self, place: &Place) -> Result<(Node, Option<Child>)> {
        if place.path.is_empty() || in_desktops(place) {
            return Err(Problem::NotAllowed);
        }
        self.find(place)
    }

    fn made(&self, n: &Node) -> Result<Entry> {
        let tree = self.local.tree();
        let dir = tree.parent(n).ok_or(Problem::NotFound)?;
        let c = tree.children(&dir).into_iter().find(|c| tree.child_node(&dir, &c.host).as_ref() == Some(n)).ok_or(Problem::NotFound)?;
        Ok(self.entry(n, &c))
    }
}

/// The words of a mail note.
fn note(v: &[u16]) -> Option<Vec<u8>> {
    fa::read_string(v).ok().filter(|n| !n.is_empty())
}

/// The attribute has the left and the upper edge of an icon's field, so the
/// bottom row is the second in pixels.
fn icon_place(v: &[u16]) -> Option<(u16, u16)> {
    Some((v.first()? / ICON_CELL, (v.get(1)? / ICON_CELL).saturating_sub(1)))
}

fn in_desktops(place: &Place) -> bool {
    place.path.first().is_some_and(|d| d.eq_ignore_ascii_case(DESKTOPS))
}

fn named(name: &str) -> Result<Attribute> {
    let name = name.trim();
    if name.is_empty() || name.len() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(Problem::BadName);
    }
    Ok(Attribute { kind: fa::NAME, value: fa::string_value(&letters::typed_name(name)) })
}
