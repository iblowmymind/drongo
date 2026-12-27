//! The Filing service, program 10 versions 4 to 6 (SNSS 108605 for
//! version 6; the Courier declarations of versions 4 and 5 differ in the
//! credentials Logon takes, in AuthenticationError's arguments, and in
//! the procedures they have: SetService only in 4, RetrieveBytes and
//! ReplaceBytes from 5), over the shared folders (see `tree`).
//!
//! Bulk data goes only to and from immediate sinks and sources (the
//! call's own connection), as workstations use them.

pub mod activity;
pub mod attributes;
pub(crate) mod hold;
pub(crate) mod local;
pub mod pathname;
pub mod position;
mod refused;
pub mod serial;
pub mod tree;

use super::authentication::{self, Credentials};
use super::{xchar, Directory};
use crate::chs::{Granted, Name};
use crate::volumes::{Added, Drawer};
use super::courier::{Bulk, FileSource, Incomplete, Malformed, Outcome, Reader, Reject, SpoolFinish, Writer};
use super::spool::Spool;
use attributes::*;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use pathname::Step;
use tree::{Child, FileId, Ids, Meta, Node, Tree, User, NULL_ID};

pub const PROGRAM: u32 = 10;
/// Versions 2 and 3 are the ones before Services 8, which SDS dropped and
/// Services 11.2 still answers (NSFileCourierServerImpl5): Filing 4's forms
/// but for a Logon that names no service, SetService and Open to choose a
/// volume afterwards, a scope without depth, and control and scope errors
/// of one word.
pub const VERSIONS: (u16, u16) = (2, 6);
/// FilingSubset: Filing 6 under a program and a version of its own.
pub const SUBSET_PROGRAM: u32 = 1500;
pub const SUBSET_VERSIONS: (u16, u16) = (1, 1);
/// Seconds a session lasts without a call (what Continue tells).
const CONTINUANCE: u16 = 600;
/// The most sessions and open handles kept; the oldest go first.
const MAX_SESSIONS: usize = 256;
const MAX_HANDLES: usize = 4096;
/// UndefinedError's problem when no handle is left (SDS alloc_file_handle0).
const OUT_OF_HANDLES: u16 = 0x300;
/// How many files a search by file ID looks through.
const MAX_SEARCH: usize = 100_000;
/// How long a session may be idle before a Logon that finds the table full
/// takes its place (SDS GarbageCollectSessions).
const SESSION_COLLECTED: std::time::Duration = std::time::Duration::from_secs(600);
/// Seconds a session lasts without a call: the SDS server's process for
/// a connection exits when its 3000 s alarm fires (set_continuance_timer),
/// and its sessions go with it.
const SESSION_IDLE: std::time::Duration = std::time::Duration::from_secs(3000);
/// How old a strong verifier may be at Logon (SDS ProcessStrongAuth: ten
/// hours behind the server's clock; one from the future is taken).
const VERIFIER_AGE: i64 = 36_000;

/// The attributes each procedure refuses with AttributeTypeError
/// `[disallowed]` (SDS check_for_forbidden_attributes; the same in SDS 12
/// and 14, Filing 4 and 5).
mod forbidden {
    use super::attributes::*;
    pub const OPEN: &[u32] = &[
        ACCESS_LIST, CHECKSUM, CHILDREN_UNIQUELY_NAMED, CREATED_BY, CREATED_ON, DATA_SIZE, DEFAULT_ACCESS_LIST, IS_DIRECTORY, IS_TEMPORARY, MODIFIED_BY,
        MODIFIED_ON, NUMBER_OF_CHILDREN, ORDERING, POSITION, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE, SUBTREE_SIZE_LIMIT, TYPE,
    ];
    /// PATHNAME is not here: SDS refuses it, Services 11.2 makes the file
    /// at its end ([`super::Service::at_pathname`]).
    pub const CREATE: &[u32] = &[FILE_ID, MODIFIED_BY, MODIFIED_ON, NUMBER_OF_CHILDREN, PARENT_ID, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE];
    pub const CHANGE: &[u32] =
        &[FILE_ID, IS_DIRECTORY, IS_TEMPORARY, MODIFIED_BY, MODIFIED_ON, NUMBER_OF_CHILDREN, PARENT_ID, PATHNAME, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE];
    pub const COPY: &[u32] = &[
        CHECKSUM, CHILDREN_UNIQUELY_NAMED, CREATED_BY, CREATED_ON, DATA_SIZE, FILE_ID, IS_DIRECTORY, MODIFIED_BY, MODIFIED_ON, NUMBER_OF_CHILDREN, ORDERING,
        PARENT_ID, PATHNAME, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE, TYPE,
    ];
    /// COPY's, but for the pathname, which Services 11.2 takes here too
    /// (StreamOpsAImpl 18).
    pub const DESERIALIZE: &[u32] = &[
        CHECKSUM, CHILDREN_UNIQUELY_NAMED, CREATED_BY, CREATED_ON, DATA_SIZE, FILE_ID, IS_DIRECTORY, MODIFIED_BY, MODIFIED_ON, NUMBER_OF_CHILDREN, ORDERING,
        PARENT_ID, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE, TYPE,
    ];
    pub const REPLACE: &[u32] = &[
        ACCESS_LIST, CHILDREN_UNIQUELY_NAMED, DEFAULT_ACCESS_LIST, FILE_ID, IS_DIRECTORY, IS_TEMPORARY, MODIFIED_BY, MODIFIED_ON, NAME, NUMBER_OF_CHILDREN,
        ORDERING, PARENT_ID, PATHNAME, POSITION, READ_BY, READ_ON, STORED_SIZE, SUBTREE_SIZE, SUBTREE_SIZE_LIMIT, TYPE, VERSION,
    ];

    /// AttributeTypeError `[disallowed]` for the first attribute in `table`.
    /// One given twice is taken, as SDS does (Services 11.2 refuses it,
    /// `[duplicated]`: NSFilingControlAImpl 6; so with controls and scopes).
    pub fn check(table: &[u32], attrs: &[Attribute]) -> Result<(), super::Fail> {
        match attrs.iter().find(|a| table.contains(&a.kind)) {
            Some(a) => Err(super::Fail::AttributeType(super::Problem::Disallowed, a.kind)),
            None => Ok(()),
        }
    }
}

/// The remote errors (with their arguments).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    AttributeType(Problem, u32),
    AttributeValue(Problem, u32),
    ControlType(Problem, u16),
    ControlValue(Problem, u16),
    ScopeType(u16, u16),
    ScopeValue(u16, u16),
    Access(AccessProblem),
    Authentication(authentication::Problem),
    Handle(HandleProblem),
    Insertion(InsertionProblem),
    Range(Problem),
    Service(ServiceProblem),
    Session,
    /// SessionError `[serviceAlreadySet]` (Filing 2 and 3).
    ServiceAlreadySet,
    Space(SpaceProblem),
    Transfer(TransferProblem),
    Undefined(u16),
}

/// ArgumentProblem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Illegal = 0,
    Disallowed = 1,
    Unreasonable = 2,
    Unimplemented = 3,
    Duplicated = 4,
    Missing = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessProblem {
    AccessRightsInsufficient = 0,
    /// Whether the caller is in a group that would grant the right could
    /// not be found out.
    AccessRightsIndeterminate = 1,
    FileDamaged = 3,
    /// Another handle has the file (or something under it) open.
    FileInUse = 4,
    FileNotFound = 5,
    FileOpen = 6,
    /// Filing 2 and 3: an Open that names a volume there is none of.
    VolumeNotFound = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleProblem {
    Invalid = 0,
    NullDisallowed = 1,
    DirectoryRequired = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionProblem {
    FileNotUnique = 1,
    LoopInHierarchy = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceProblem {
    /// Simple credentials nobody could check.
    CannotAuthenticate = 0,
    ServiceFull = 1,
    ServiceUnavailable = 2,
    /// SetService's, for a volume there is none of.
    ServiceUnknown = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceProblem {
    /// The drawer's page limit.
    AllocationExceeded = 0,
    MediumFull = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferProblem {
    Aborted = 0,
    FormatIncorrect = 2,
    NoRendezvous = 3,
}

impl Fail {
    pub(crate) fn outcome(self, version: u16) -> Outcome {
        let mut w = Writer::default();
        let error = match self {
            Fail::AttributeType(p, t) => {
                w.word(p as u16).long(t);
                0
            }
            Fail::AttributeValue(p, t) => {
                w.word(p as u16).long(t);
                1
            }
            // Filing 2 and 3 pack the problem and the type in a word, the
            // type its last two bits, or three for a scope's.
            Fail::ControlType(p, t) => {
                if version < 4 {
                    w.word((p as u16) << 2 | t);
                } else {
                    w.word(p as u16).word(t);
                }
                2
            }
            Fail::ControlValue(p, t) => {
                if version < 4 {
                    w.word((p as u16) << 2 | t);
                } else {
                    w.word(p as u16).word(t);
                }
                3
            }
            Fail::ScopeType(p, t) => {
                if version < 4 {
                    w.word(p << 3 | t);
                } else {
                    w.word(p).word(t);
                }
                4
            }
            Fail::ScopeValue(p, t) => {
                if version < 4 {
                    w.word(p << 3 | t);
                } else {
                    w.word(p).word(t);
                }
                5
            }
            Fail::Access(p) => {
                w.word(p as u16);
                6
            }
            Fail::Authentication(p) => {
                use authentication::Problem::{CredentialsInvalid, VerifierExpired, VerifierInvalid, VerifierReused};
                // Filing 2 and 3 know two problems.
                let p = match p {
                    VerifierInvalid | VerifierExpired | VerifierReused if version < 4 => VerifierInvalid,
                    _ if version < 4 => CredentialsInvalid,
                    p => p,
                };
                w.word(p as u16);
                // Version 6 adds the secondary credentials type wanted.
                if version >= 6 {
                    w.word(0);
                }
                7
            }
            Fail::Handle(p) => {
                w.word(p as u16);
                9
            }
            Fail::Insertion(p) => {
                w.word(p as u16);
                10
            }
            Fail::Service(p) => {
                w.word(p as u16);
                11
            }
            Fail::Session => {
                w.word(0);
                12
            }
            Fail::ServiceAlreadySet => {
                w.word(1);
                12
            }
            Fail::Space(p) => {
                w.word(p as u16);
                13
            }
            Fail::Transfer(p) => {
                w.word(p as u16);
                14
            }
            Fail::Undefined(p) => {
                w.word(p);
                15
            }
            Fail::Range(p) => {
                w.word(p as u16);
                16
            }
        };
        Outcome::Abort { error, args: w.done() }
    }
}

/// A host error as SDS `unix_raise` gives it: no permission is
/// accessRightsInsufficient, a full disk mediumFull, a path too long for
/// the host AttributeValueError [unreasonable, pathname], and anything else
/// UndefinedError with the host's error number. Drongo also gives
/// fileNotFound and fileNotUnique for what SDS checks before it gets that
/// far.
impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Fail {
        match e.kind() {
            io::ErrorKind::NotFound => Fail::Access(AccessProblem::FileNotFound),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Fail::Access(AccessProblem::AccessRightsInsufficient),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge => Fail::Space(SpaceProblem::MediumFull),
            io::ErrorKind::AlreadyExists => Fail::Insertion(InsertionProblem::FileNotUnique),
            io::ErrorKind::InvalidFilename => Fail::AttributeValue(Problem::Unreasonable, PATHNAME),
            _ => Fail::Undefined(e.raw_os_error().map_or(0, |n| n as u16)),
        }
    }
}

/// What a procedure did, before it is a Courier outcome.
enum Done {
    Return(Vec<u8>),
    Bulk(Vec<u8>, Vec<u8>),
    /// A file's content as bulk data, read as the connection takes it.
    File(FileSource),
    /// Bulk data onto disk as it comes (into the spool), then the rest.
    Spool(Spool, Box<dyn FnOnce(&Service, Spool) -> Result<Vec<u8>, Fail> + Send>),
    NoSuchProcedure,
}

type Result<T, E = Fail> = std::result::Result<T, E>;

/// A logged-on client.
struct Session {
    user: User,
    /// The volume logged on to.
    volume: u16,
    /// Whether its volume can be chosen no more (Filing 2 and 3): one was,
    /// or a call was made on the one it had.
    settled: bool,
    /// When it was last called; None if one of the server's services has
    /// it, which ends it itself.
    last: Option<std::time::Instant>,
}

/// The transient controls of an open handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Controls {
    lock: u16,
    timeout: u16,
    /// The rights (`volumes::rights` bits) calls through the handle may use.
    access: u8,
}

impl Default for Controls {
    /// SDS interprete_controls: no lock, a timeout of 20, every access.
    fn default() -> Controls {
        Controls { lock: 0, timeout: 20, access: crate::volumes::rights::ALL }
    }
}

struct Handle {
    node: Node,
    session: u32,
    controls: Controls,
    /// Create or Store made a temporary file with it: closing it deletes
    /// the file (SDS FS_Close). No other handle on the file does.
    temporary: bool,
}

struct State {
    sessions: HashMap<u32, Session>,
    handles: HashMap<u32, Handle>,
    next: u32,
    /// File IDs seen, where they were.
    ids: HashMap<FileId, Node>,
}

impl Default for State {
    fn default() -> State {
        State { sessions: HashMap::new(), handles: HashMap::new(), next: (crate::store::now_unix() as u32) << 8, ids: HashMap::new() }
    }
}

impl State {
    fn fresh(&mut self) -> u32 {
        loop {
            self.next = self.next.wrapping_add(0x0001_0003);
            if self.next != 0 && !self.sessions.contains_key(&self.next) && !self.handles.contains_key(&self.next) {
                return self.next;
            }
        }
    }
}

/// What `*:*:*` may do to a desktop stored with no access list of its
/// own.  SDS 14 gives read and write; Drongo adds add and remove, so an
/// older workstation that gives its desktop no list can still fill it.
const DESKTOP_RIGHTS: u8 = {
    use crate::volumes::rights::{ADD, READ, REMOVE, WRITE};
    READ | WRITE | ADD | REMOVE
};

/// The file service.
#[derive(Clone)]
pub struct Service {
    /// The drawers it serves, unless `activity` follows the server's volumes.
    fixed: Arc<Tree>,
    dir: Arc<Directory>,
    /// The sessions, handles and statistics, and the volumes served; the
    /// server's, kept while the service is put back on the network.
    pub activity: Arc<activity::Activity>,
}

fn handle_value(h: u32) -> [u16; 2] {
    [(h >> 16) as u16, h as u16]
}

fn read_handle(r: &mut Reader) -> Result<u32, Malformed> {
    r.long()
}

/// Controls as a call gives them (SDS interprete_controls): a type may
/// come again, the last counting; a lock past exclusive, or an access
/// type past remove (but fullAccess alone), is ControlValueError `[illegal]`.
fn read_controls(version: u16, r: &mut Reader) -> Result<Result<Controls, Fail>, Malformed> {
    Ok(read_named_controls(version, r, Controls::default())?.map(|(c, _)| c))
}

/// Controls over `c`, and which types the call named (bit 1 << type).
fn read_named_controls(version: u16, r: &mut Reader, mut c: Controls) -> Result<Result<(Controls, u8), Fail>, Malformed> {
    let n = r.word()?;
    let mut named = 0u8;
    let mut fail = None;
    for _ in 0..n {
        let t = r.word()?;
        if t <= 2 {
            named |= 1 << t;
        }
        match t {
            0 => {
                c.lock = r.word()?;
                if c.lock > 2 {
                    fail.get_or_insert(Fail::ControlValue(Problem::Illegal, 0));
                }
            }
            1 => c.timeout = r.word()?,
            2 if version <= 4 => match v4_access_to_rights(r.word()?) {
                Some(bits) => c.access = bits,
                None => {
                    fail.get_or_insert(Fail::ControlValue(Problem::Illegal, 2));
                }
            },
            2 => {
                let types = r.words()?;
                // Mesa clients say fullAccess as the one type 177777B
                // (NSFileCourierUtilityBImpl ControlDescription).
                if types == [FULL_ACCESS] {
                    c.access = crate::volumes::rights::ALL;
                    continue;
                }
                c.access = 0;
                for t in types {
                    match ACCESS_TYPES.get(usize::from(t)) {
                        Some(&bit) => c.access |= bit,
                        None => {
                            fail.get_or_insert(Fail::ControlValue(Problem::Illegal, 2));
                        }
                    }
                }
            }
            _ => return Err(Malformed),
        }
    }
    Ok(fail.map_or(Ok((c, named)), Err))
}

/// Filing 5's AccessTypes in order: read, write, owner, add, remove.
const ACCESS_TYPES: [u8; 5] = [crate::volumes::rights::READ, crate::volumes::rights::WRITE, crate::volumes::rights::OWNER, crate::volumes::rights::ADD, crate::volumes::rights::REMOVE];

/// The attributes a part of a pathname gives a new file: its name, and its
/// version unless that is the next one.
fn named(name: &[u8], version: u16) -> Vec<Attribute> {
    let mut attrs = vec![Attribute { kind: NAME, value: string_value(name) }];
    if version != VERSION_HIGHEST {
        attrs.push(Attribute { kind: VERSION, value: vec![version] });
    }
    attrs
}

/// Bytes that mean something in a pathname; `'` before one makes it a
/// character of the name (SDS PrefixSpecialChars, UnprefixSpecialChars).
const SPECIAL: &[u8] = b"!#'*/";

/// A pathname: components split at unquoted `/`, each with a version
/// after its last unquoted `!` (none: the highest). As SDS
/// XnsToUnixPathname has it, slashes in a row are one, a `'` before any
/// other character is itself, and so is a `!` with no version after it.
/// A byte of another character set is never special.
pub fn parse_pathname(p: &[u8]) -> Option<Vec<(Vec<u8>, u16)>> {
    let (plain, _) = xchar::plain(p);
    let special = |i: usize| plain.get(i) == Some(&true) && SPECIAL.contains(&p[i]);
    let mut out = Vec::new();
    let mut name = Vec::new();
    let mut version = None;
    let mut i = 0;
    while i <= p.len() {
        if i == p.len() || (special(i) && p[i] == b'/') {
            let whole = std::mem::take(&mut name);
            let (name, version) = version.take().and_then(|at| versioned(&whole, at)).unwrap_or((whole.as_slice(), VERSION_HIGHEST));
            // What takes a name back to the first character set for the
            // "/" or "!" after it is not part of it.
            let name = name.strip_suffix(&xchar::FIRST_SET).unwrap_or(name);
            if !name.is_empty() {
                out.push((name.to_vec(), version));
            } else if version != VERSION_HIGHEST {
                return None;
            }
            i += 1;
            continue;
        }
        if special(i) && p[i] == b'\'' && special(i + 1) {
            i += 1;
        } else if special(i) && p[i] == b'!' {
            version = Some(name.len());
        }
        name.push(p[i]);
        i += 1;
    }
    Some(out)
}

/// A component as its name and the version after the `!` at `at`; None if
/// no version is there.
fn versioned(part: &[u8], at: usize) -> Option<(&[u8], u16)> {
    let version = match &part[at + 1..] {
        b"+" => VERSION_HIGHEST,
        b"-" => VERSION_LOWEST,
        v => std::str::from_utf8(v).ok()?.parse().ok()?,
    };
    Some((&part[..at], version))
}

/// A name as a pathname has it, back in the first character set at its
/// end so that what follows is read right (SDS UnixToXnsPathname).
fn quote_path_part(name: &[u8], out: &mut Vec<u8>) {
    let (plain, first) = xchar::plain(name);
    for (&c, plain) in name.iter().zip(plain) {
        if plain && SPECIAL.contains(&c) {
            out.push(b'\'');
        }
        out.push(c);
    }
    if !first {
        out.extend(xchar::FIRST_SET);
    }
}

/// The version a client gives a new file or a changed one, if it is one:
/// not the highest or the lowest.
fn wanted_version(attrs: &[Attribute]) -> Option<u16> {
    attrs.iter().find(|a| a.kind == VERSION).and_then(|a| read_word(&a.value).ok()).filter(|v| !matches!(*v, VERSION_HIGHEST | VERSION_LOWEST))
}

/// The version that `wanted` picks among `versions` (lowest, highest, or
/// that one).
fn pick(children: Vec<Child>, name: &[u8], wanted: u16) -> Option<Child> {
    let mut same: Vec<Child> = children.into_iter().filter(|c| c.name().eq_ignore_ascii_case(name)).collect();
    same.sort_by_key(Child::version);
    match wanted {
        VERSION_HIGHEST => same.pop(),
        VERSION_LOWEST => same.into_iter().next(),
        v => same.into_iter().find(|c| c.version() == v),
    }
}


/// The bytes the files under `dir` take, in whole 512-byte pages, the
/// service's own attribute files left out but directories' content in
/// (subtreeSize and its limit).
fn subtree_bytes(dir: &Path) -> u64 {
    fn walk(p: &Path, depth: usize, seen: &mut usize) -> u64 {
        let Ok(rd) = std::fs::read_dir(p) else { return 0 };
        let mut n = 0;
        for e in rd.flatten() {
            *seen += 1;
            if *seen > MAX_SEARCH || depth > 64 {
                break;
            }
            let name = e.file_name();
            if tree::is_clutter(&name.to_string_lossy()) && name != tree::DIR_CONTENT {
                continue;
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => n += walk(&e.path(), depth + 1, seen),
                Ok(m) => n += m.len().div_ceil(512) * 512,
                Err(_) => {}
            }
        }
        n
    }
    walk(dir, 0, &mut 0)
}

/// Who may do what to a volume's root directory: everyone reads it (SDS
/// fsadm5 CreateVolumeAttributes); only the server's administrators make
/// drawers there.
fn root_entries() -> attributes::Entries {
    vec![(["*".into(), "*".into(), "*".into()], crate::volumes::rights::READ)]
}

/// What `enumerate` carries down a tree.
struct Walk<'a> {
    scope: &'a Scope,
    session: u32,
    /// Whether anything asks for the files' positions.
    positions: bool,
    limit: usize,
}

/// How `relocate` takes a file to its new place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relocation {
    Copy,
    Move,
    /// ChangeAttributes of name or version: the same directory.
    Rename,
}

/// A host file's type as the SDS File Service reads it from its first
/// 2048 bytes (GetUnixFile_type): "rasterencoding", "imgformat" or
/// "interpress/xerox" starting within the first 50 bytes (case ignored),
/// a CALS file ("srcdocid: " then "rtype: 1" at 0x300), text if every
/// byte is ASCII and not NUL, else unspecified (so is an empty file).
/// Unlike there, a file with other control characters is not text, nor is
/// a compiled TIP table: its counts can be line feeds, and Retrieve would
/// change them.
fn sniff_type(path: &Path) -> u32 {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else { return T_UNSPECIFIED };
    let mut head = vec![0u8; 2048];
    let mut got = 0;
    while got < head.len() {
        match f.read(&mut head[got..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => got += k,
        }
    }
    head.truncate(got);
    if head.is_empty() {
        return T_UNSPECIFIED;
    }
    let mut start: Vec<u8> = head.iter().take(128).map(u8::to_ascii_lowercase).collect();
    start.resize(128, 0);
    let within = |pattern: &[u8]| (0..50).any(|i| start[i..].starts_with(pattern));
    if within(b"rasterencoding") {
        return 4428;
    }
    if within(b"imgformat") {
        return 5670;
    }
    if within(b"interpress/xerox") {
        return 4361;
    }
    if head.starts_with(b"srcdocid: ") {
        use std::io::{Seek, SeekFrom};
        let mut rtype = [0u8; 8];
        let cals = f.seek(SeekFrom::Start(0x300)).is_ok() && f.read_exact(&mut rtype).is_ok() && &rtype == b"rtype: 1";
        return if cals { 6501 } else { T_UNSPECIFIED };
    }
    let text = |b: &u8| matches!(b, b'\t' | b'\n' | b'\r' | 0x0c | b' '..=b'~');
    if !head.starts_with(b"TIPTABLE") && head.iter().all(text) { T_TEXT } else { T_UNSPECIFIED }
}

/// A host file's change and access times as Xerox times, for the created
/// and read dates of a file without its own (SDS: st_ctime, st_atime).
fn host_times(path: &Path, mtime: u32) -> (u32, u32) {
    let Ok(md) = std::fs::metadata(path) else { return (mtime, mtime) };
    let xerox = |unix: i64| (unix + tree::XEROX_EPOCH) as u32;
    #[cfg(unix)]
    let changed = {
        use std::os::unix::fs::MetadataExt;
        xerox(md.ctime())
    };
    #[cfg(not(unix))]
    let changed = md.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(mtime, |d| xerox(d.as_secs() as i64));
    let accessed = md.accessed().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(mtime, |d| xerox(d.as_secs() as i64));
    (changed, accessed)
}

/// Take the attributes a volume keeps for its drawers (name, owner, page
/// limit, access list) into `d`; the others.
fn drawer_changes(d: &mut Drawer, attrs: &[Attribute]) -> Result<Vec<Attribute>> {
    let mut rest = Vec::new();
    for a in attrs {
        let bad = || Fail::AttributeValue(if a.value.is_empty() { Problem::Disallowed } else { Problem::Illegal }, a.kind);
        match a.kind {
            NAME => {
                let name = read_string(&a.value).ok().and_then(|n| String::from_utf8(n).ok()).ok_or_else(bad)?;
                if name.trim().is_empty() || (name != d.name && crate::volumes::drawer_name_problem(&name).is_some()) {
                    return Err(bad());
                }
                d.name = name;
            }
            DRAWER_OWNER => d.owner = read_string(&a.value).ok().and_then(|n| String::from_utf8(n).ok()).ok_or_else(bad)?,
            SUBTREE_SIZE_LIMIT => {
                let bytes = read_long(&a.value).map_err(|_| bad())?;
                d.page_limit = if bytes == u32::MAX { 0 } else { bytes.div_ceil(512).max(1) };
            }
            ACCESS_LIST => {
                // A defaulted list leaves the drawer the one it has.
                let (entries, defaulted) = read_access_list(&a.value).map_err(|_| bad())?;
                if !defaulted {
                    d.access = entries.into_iter().map(|([object, domain, organization], r)| (Name::new(&object, &domain, &organization).to_string(), r)).collect();
                }
            }
            // A drawer has one version.
            VERSION => {}
            _ => rest.push(a.clone()),
        }
    }
    Ok(rest)
}

impl Service {
    pub fn new(tree: Tree, dir: Arc<Directory>) -> Service {
        Service { fixed: Arc::new(tree), dir, activity: Arc::default() }
    }

    /// The time files are dated by now: the server's clock, whoever calls.
    pub fn now(&self) -> u32 {
        tree::now(self.dir.clock_offset)
    }

    /// This, for the caller `dir` is for.
    pub fn for_caller(self: &Arc<Self>, dir: &Arc<Directory>) -> Arc<Service> {
        if dir.shift == self.dir.shift { self.clone() } else { Arc::new(Service { dir: dir.clone(), ..Service::clone(self) }) }
    }

    /// How far the caller's clock is from the server's.
    fn clock(&self) -> crate::time::Shift {
        self.dir.shift
    }

    /// Attributes as a call of `version` gives them, its times by the
    /// server's clock (see [`attrs_in`]).
    fn given(&self, version: u16, attrs: Vec<Attribute>) -> Vec<Attribute> {
        let mut attrs = attrs_in(version, attrs);
        attrs.iter_mut().for_each(|a| a.shift(|t| self.dir.shift.back(t)));
        attrs
    }

    /// A scope as a call gives it, the times it filters on by the server's
    /// clock.
    fn scope(&self, version: u16, r: &mut Reader) -> Result<std::result::Result<Scope, ScopeProblem>, Malformed> {
        let mut scope = read_scope_for(version, r)?;
        if let Ok(s) = &mut scope {
            s.filter.shift(&|t| self.dir.shift.back(t));
        }
        Ok(scope)
    }

    /// The drawers and volumes as they are now.
    pub fn tree(&self) -> Arc<Tree> {
        self.activity.drawers().unwrap_or_else(|| self.fixed.clone())
    }

    pub fn with_activity(mut self, activity: Arc<activity::Activity>) -> Service {
        self.activity = activity;
        self
    }

    /// A FilingSubset call: version 1 has version 6 of Filing's procedures,
    /// arguments, results and errors (Services 11.2 NSFileCourierServerImpl
    /// 5: program 1500 takes version 6's descriptions).
    pub fn call_subset(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if !(SUBSET_VERSIONS.0..=SUBSET_VERSIONS.1).contains(&version) {
            return Outcome::Reject(Reject::NoSuchVersion { low: SUBSET_VERSIONS.0, high: SUBSET_VERSIONS.1 });
        }
        self.call(VERSIONS.1, procedure, args)
    }

    pub fn call(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
            return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
        }
        let mut r = Reader::new(args);
        let mut caller = None;
        let done = match self.serve(version, procedure, &mut r, &mut caller) {
            Ok(Ok(done)) => done,
            Ok(Err(fail)) => {
                self.tell_refused(version, procedure, args, caller, &fail);
                return fail.outcome(version);
            }
            Err(Malformed) => return Outcome::Reject(Reject::InvalidArguments),
        };
        match done {
            Done::Return(b) => Outcome::Return(b),
            Done::NoSuchProcedure => Outcome::Reject(Reject::NoSuchProcedure),
            Done::Bulk(bulk, results) => Outcome::ReturnWithBulk { bulk, results },
            Done::File(source) => {
                // A file that cannot be read to its end mid-way: the
                // transfer is given up (TransferError [aborted]).
                let failed = match Fail::Transfer(TransferProblem::Aborted).outcome(version) {
                    Outcome::Abort { error, args } => (error, args),
                    _ => (0, Vec::new()),
                };
                Outcome::ReturnWithFile { source: Box::new(source), results: Vec::new(), failed }
            }
            Done::Spool(spool, then) => {
                let (me, args) = (self.clone(), args.to_vec());
                SpoolFinish::outcome(spool, move |got| {
                    let done = match got {
                        Ok(spool) => then(&me, spool),
                        // SDS FS_Store: "BDT transfer aborted", and the file
                        // is deleted (the spool goes when dropped).
                        Err(Incomplete::Aborted) => Err(Fail::Transfer(TransferProblem::Aborted)),
                        Err(Incomplete::DiskFull) => Err(Fail::Space(SpaceProblem::MediumFull)),
                    };
                    match done {
                        Ok(results) => Outcome::Return(results),
                        Err(f) => {
                            me.tell_refused(version, procedure, &args, caller, &f);
                            f.outcome(version)
                        }
                    }
                })
            }
        }
    }

    /// The session a call names; SessionError for one unknown or gone
    /// idle. The verifier is not checked: the SDS server only keeps a
    /// newer strong verifier and raises nothing (check_session).
    fn session(&self, r: &mut Reader) -> Result<Result<u32>, Malformed> {
        let token = r.long()?;
        r.words()?;
        let mut st = self.activity.state.lock().unwrap();
        let now = std::time::Instant::now();
        let gone: Vec<u32> = st.sessions.iter().filter(|(_, s)| s.last.is_some_and(|l| now.duration_since(l) > SESSION_IDLE)).map(|(k, _)| *k).collect();
        if !gone.is_empty() {
            drop(st);
            self.activity.end(&gone, Some(&self.tree()));
            st = self.activity.state.lock().unwrap();
        }
        Ok(match st.sessions.get_mut(&token) {
            None => Err(Fail::Session),
            Some(s) => {
                s.last = Some(now);
                Ok(token)
            }
        })
    }

    /// The entries of a drawer's own access list (from its policy;
    /// without one, everyone has every right).
    fn drawer_entries(&self, share: usize) -> attributes::Entries {
        match self.tree().policy.get(share) {
            Some(Some(p)) => p
                .access
                .iter()
                .map(|(member, r)| {
                    let m = Name::parse(member, &self.dir.server);
                    ([m.object, m.domain, m.organization], *r)
                })
                .collect(),
            _ => vec![(["*".into(), "*".into(), "*".into()], crate::volumes::rights::ALL)],
        }
    }

    /// A list attribute (access or default access) as stored, if it is
    /// given explicitly (not defaulted); a volume's drawer has the list
    /// kept with the volume, which the Executive shows and changes too.
    fn explicit(&self, n: &Node, kind: u32) -> Option<attributes::Entries> {
        if let (ACCESS_LIST, Node::In { share, .. }, Some(_)) = (kind, n, self.tree().drawer(n)) {
            return Some(self.drawer_entries(*share));
        }
        let v = self.tree().meta(n).extra.get(&kind).cloned()?;
        match attributes::read_access_list(&v) {
            Ok((e, false)) => Some(e),
            _ => None,
        }
    }

    /// Whether a node is a volume's Desktops directory.  SDS 14 fsadm5
    /// makes it with its children uniquely named (one desktop a user) and
    /// a default access list of its own (CreateDesktopsDirAttributes).
    fn is_desktops(&self, n: &Node) -> bool {
        self.tree().drawer(n).is_some_and(|(s, _)| s.volume.eq_ignore_ascii_case(crate::volumes::DESKTOPS))
    }

    /// The access list a directory gives what is made in it: its default
    /// list, else its own access list, else what its parent gives, up to
    /// the drawer's (SDS CheckXNSAccessRights and GetExplicitAccessList,
    /// Services 11.2 FileOpsCImpl 2).
    fn default_entries(&self, dir: &Node) -> attributes::Entries {
        let mut at = dir.clone();
        loop {
            let Node::In { share, rel } = &at else { return root_entries() };
            if let Some(e) = self.explicit(&at, DEFAULT_ACCESS_LIST) {
                return e;
            }
            if self.is_desktops(&at) {
                return vec![(["*".into(), "*".into(), "*".into()], DESKTOP_RIGHTS)];
            }
            if let Some(e) = self.explicit(&at, ACCESS_LIST) {
                return e;
            }
            if rel.as_os_str().is_empty() {
                return self.drawer_entries(*share);
            }
            match self.tree().parent(&at) {
                Some(p) => at = p,
                None => return self.drawer_entries(*share),
            }
        }
    }

    /// A file's access list: its own when given, else its parent's
    /// default (SDS CheckXNSAccessRights); whether it is defaulted.
    fn access_entries(&self, n: &Node) -> (attributes::Entries, bool) {
        if let Some(e) = self.explicit(n, ACCESS_LIST) {
            return (e, false);
        }
        match (n, self.tree().parent(n)) {
            (Node::In { share, rel }, _) if rel.as_os_str().is_empty() => (self.drawer_entries(*share), true),
            (_, Some(p)) => (self.default_entries(&p), true),
            _ => (root_entries(), false),
        }
    }

    /// The rights (`volumes::rights` bits) `who` has to `n`: every right
    /// for an administrator of the server's domain (SDS CheckAccessRights),
    /// else those of the entries naming them, then of the groups they are
    /// in (CheckAccessListNames, CheckAccessListGroups).
    fn rights(&self, n: &Node, who: &Name) -> Granted {
        let certain = |rights| Granted { rights, doubtful: 0 };
        let all = certain(crate::volumes::rights::ALL);
        let (org, domain) = (&self.dir.server.organization, &self.dir.server.domain);
        let db = &self.dir.db;
        let admin = crate::chs::Scope::Domain(org.clone(), domain.clone());
        if db.in_acl(&admin, crate::chs::AccessList::Administrators, who) || db.in_acl(&crate::chs::Scope::Organization(org.clone()), crate::chs::AccessList::Administrators, who) {
            return all;
        }
        let Node::In { .. } = n else {
            // The root lists the drawers.
            return certain(crate::volumes::rights::READ);
        };
        let (entries, _) = self.access_entries(n);
        let names: Vec<(Name, u8)> = entries.into_iter().map(|([o, d, g], r)| (Name::new(&o, &d, &g), r)).collect();
        db.granted(&names, who)
    }

    fn who(&self, session: u32) -> Name {
        let [o, d, obj] = self.user(session);
        Name::new(&obj, &d, &o)
    }

    /// Fail unless the session's user has every right in `need` (as
    /// `volumes::rights` bits) to `n`; one that hangs on a group nothing
    /// is known of is AccessError `[accessRightsIndeterminate]` (SDS
    /// CheckAccessList).
    fn require(&self, n: &Node, session: u32, need: u8) -> Result<()> {
        let has = self.rights(n, &self.who(session));
        match need & !has.rights {
            0 => Ok(()),
            lacking if lacking & !has.doubtful == 0 => Err(Fail::Access(AccessProblem::AccessRightsIndeterminate)),
            _ => Err(Fail::Access(AccessProblem::AccessRightsInsufficient)),
        }
    }

    /// `require` through a handle: the rights its access control lets it
    /// use as well (SDS CheckEffectiveAccess: AccessError
    /// `[accessRightsInsufficient]` for one it was opened without). The
    /// null handle may use every right.
    fn effective(&self, h: u32, n: &Node, session: u32, need: u8) -> Result<()> {
        let allowed = if h == 0 { crate::volumes::rights::ALL } else { self.activity.state.lock().unwrap().handles.get(&h).map_or(crate::volumes::rights::ALL, |o| o.controls.access) };
        if allowed & need != need {
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        self.require(n, session, need)
    }

    /// AccessError `[fileInUse]` if another session's lock on one of `nodes`
    /// stands in the way of a call that reads them (`exclusive` false: an
    /// exclusive lock does) or changes them (any lock does): the SDS File
    /// Service takes implicit locks for each call (Acquire*ImplicitLock).
    fn implicit(&self, nodes: &[Option<&Node>], session: u32, exclusive: bool) -> Result<()> {
        let st = self.activity.state.lock().unwrap();
        let blocked = st.handles.values().any(|h| h.session != session && h.controls.lock != 0 && (exclusive || h.controls.lock == 2) && nodes.contains(&Some(&h.node)));
        if blocked { Err(Fail::Access(AccessProblem::FileInUse)) } else { Ok(()) }
    }

    /// `require` for `n` and everything under it (SDS
    /// CheckAccessRightsToSubtree, which Copy and Serialize use).
    fn require_subtree(&self, n: &Node, session: u32, need: u8) -> Result<()> {
        self.require(n, session, need)?;
        let mut stack = vec![n.clone()];
        let mut seen = 0;
        while let Some(d) = stack.pop() {
            for c in self.tree().children(&d) {
                seen += 1;
                if seen > MAX_SEARCH {
                    return Err(Fail::Access(AccessProblem::FileDamaged));
                }
                let Some(k) = self.tree().child_node(&d, &c.host) else { continue };
                self.require(&k, session, need)?;
                if c.is_dir {
                    stack.push(k);
                }
            }
        }
        Ok(())
    }

    /// Whether another session has `n`, or a file under it, open (SDS
    /// GetNbOfUses and GetNbOfSubFilesUsed, which count other sessions'
    /// handles: AccessError `[fileInUse]` for Delete, Move and renames).
    fn in_use(&self, n: &Node, session: u32) -> bool {
        let st = self.activity.state.lock().unwrap();
        st.handles.values().any(|h| h.session != session && h.node.is_in(n))
    }

    /// Fail if `more` bytes in `n` would take a directory it is in, or
    /// itself, past its limit: a drawer's page limit, any other's
    /// subtreeSizeLimit (SDS CheckLimit for the drawer and
    /// PropagateSubtreeChanges for every directory above, Services 11.2
    /// ContainedFileBImpl 48: SpaceError `[allocationExceeded]`).  Those that
    /// hold `moved` already count it.
    fn room(&self, n: &Node, more: u64, moved: Option<&Node>) -> Result<()> {
        let more = more.div_ceil(512) * 512;
        let over = self.limits(n, moved).any(|(used, limit)| used + more > limit);
        if over { Err(Fail::Space(SpaceProblem::AllocationExceeded)) } else { Ok(()) }
    }

    /// The bytes used and allowed in each directory with a limit from `n`
    /// up, as far as the first that `moved` is in.
    fn limits<'a>(&'a self, n: &Node, moved: Option<&'a Node>) -> impl Iterator<Item = (u64, u64)> + 'a {
        let tree = self.tree();
        let first = if tree.is_dir(n) { Some(n.clone()) } else { tree.parent(n) };
        let above = tree.clone();
        std::iter::successors(first, move |dir| above.parent(dir)).take_while(move |dir| matches!(dir, Node::In { .. }) && !moved.is_some_and(|m| m.is_in(dir))).filter_map(move |dir| match &dir {
            Node::In { share, rel } if rel.as_os_str().is_empty() && tree.policy.get(*share).is_some_and(Option::is_some) => tree.policy[*share].as_ref().and_then(|p| (p.page_limit != 0).then(|| (crate::volumes::pages_under(&p.dir) * 512, u64::from(p.page_limit) * 512))),
            _ => {
                let limit = tree.meta(&dir).extra.get(&SUBTREE_SIZE_LIMIT).and_then(|v| read_long(v).ok()).filter(|&l| l != u32::MAX)?;
                Some((tree.path(&dir).map_or(0, |p| subtree_bytes(&p)), limit.into()))
            }
        })
    }

    fn user(&self, session: u32) -> User {
        self.activity.state.lock().unwrap().sessions.get(&session).map(|s| s.user.clone()).unwrap_or_default()
    }

    /// The file a handle names (the null handle: the root, if allowed).
    fn handle(&self, h: u32, session: u32, null_ok: bool) -> Result<Node> {
        if h == 0 {
            let volume = self.activity.state.lock().unwrap().sessions.get(&session).map_or(0, |s| s.volume);
            return if null_ok { Ok(Node::Root(volume)) } else { Err(Fail::Handle(HandleProblem::NullDisallowed)) };
        }
        let st = self.activity.state.lock().unwrap();
        match st.handles.get(&h) {
            Some(o) if o.session == session => Ok(o.node.clone()),
            _ => Err(Fail::Handle(HandleProblem::Invalid)),
        }
    }

    fn directory(&self, h: u32, session: u32) -> Result<Node> {
        let n = self.handle(h, session, true)?;
        if self.tree().is_dir(&n) { Ok(n) } else { Err(Fail::Handle(HandleProblem::DirectoryRequired)) }
    }

    /// Whether a session may hold `lock` (0 none, 1 share, 2 exclusive)
    /// on `n` beside other sessions' handles on it (SDS ChangeLock: a
    /// session's own locks never conflict).
    fn lockable(&self, n: &Node, lock: u16, session: u32) -> bool {
        lock == 0 || !self.activity.state.lock().unwrap().handles.values().any(|h| h.session != session && &h.node == n && h.controls.lock != 0 && (lock == 2 || h.controls.lock == 2))
    }

    fn open_handle(&self, node: Node, session: u32, controls: Controls) -> Result<Vec<u8>> {
        self.new_handle(node, session, controls, false)
    }

    /// The handle Create or Store gives for the file it made.
    fn created_handle(&self, node: Node, session: u32, controls: Controls) -> Result<Vec<u8>> {
        let temporary = self.tree().meta(&node).temporary;
        self.new_handle(node, session, controls, temporary)
    }

    fn new_handle(&self, node: Node, session: u32, controls: Controls, temporary: bool) -> Result<Vec<u8>> {
        let v = handle_value(self.handle_on(node, session, controls, temporary)?);
        Ok(Writer::default().word(v[0]).word(v[1]).done())
    }

    fn handle_on(&self, node: Node, session: u32, controls: Controls, temporary: bool) -> Result<u32> {
        if !self.lockable(&node, controls.lock, session) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        let mut st = self.activity.state.lock().unwrap();
        if st.handles.len() >= MAX_HANDLES {
            return Err(Fail::Undefined(OUT_OF_HANDLES));
        }
        let h = st.fresh();
        let id = self.tree().file_id(&node);
        st.ids.insert(id, node.clone());
        st.handles.insert(h, Handle { node, session, controls, temporary });
        Ok(h)
    }

    /// Point open handles at a file's new place (after a move or rename),
    /// and forget handles on what was deleted.
    fn moved(&self, from: &Node, to: Option<&Node>) {
        let mut st = self.activity.state.lock().unwrap();
        let remap = |n: &Node| -> Option<Node> {
            match (n, from, to) {
                (Node::In { rel, .. }, Node::In { rel: f, .. }, Some(Node::In { share, rel: t })) => {
                    let rest = rel.strip_prefix(f).ok()?;
                    Some(Node::In { share: *share, rel: if rest.as_os_str().is_empty() { t.clone() } else { t.join(rest) } })
                }
                _ => None,
            }
        };
        let mut drop = Vec::new();
        for (k, h) in st.handles.iter_mut() {
            if h.node.is_in(from) {
                match remap(&h.node) {
                    Some(n) => h.node = n,
                    None => drop.push(*k),
                }
            }
        }
        for k in drop {
            st.handles.remove(&k);
        }
        st.ids.retain(|_, n| !n.is_in(from));
    }

    /// Find a file by its ID: those seen first, then a search.
    fn by_id(&self, id: FileId) -> Option<Node> {
        if let Some(n) = self.activity.state.lock().unwrap().ids.get(&id).cloned() {
            if self.tree().path(&n).is_some_and(|p| p.exists()) && self.tree().file_id(&n) == id {
                return Some(n);
            }
        }
        if let Some(root) = self.tree().roots().find(|r| self.tree().file_id(r) == id) {
            return Some(root);
        }
        let mut stack: Vec<Node> = self.tree().roots().collect();
        let mut seen = 0;
        while let Some(dir) = stack.pop() {
            for c in self.tree().children(&dir) {
                seen += 1;
                if seen > MAX_SEARCH {
                    return None;
                }
                let Some(n) = self.tree().child_node(&dir, &c.host) else { continue };
                let cid = c.meta.id.unwrap_or_else(|| self.tree().file_id(&n));
                if cid == id {
                    self.activity.state.lock().unwrap().ids.insert(id, n.clone());
                    return Some(n);
                }
                if c.is_dir {
                    stack.push(n);
                }
            }
        }
        None
    }

    fn child(&self, dir: &Node, name: &[u8], version: u16) -> Option<(Node, Child)> {
        let c = pick(self.tree().children(dir), name, version)?;
        Some((self.tree().child_node(dir, &c.host)?, c))
    }

    fn walk(&self, from: &Node, path: &[u8]) -> Result<Node> {
        let parts = parse_pathname(path).ok_or(Fail::AttributeValue(Problem::Illegal, PATHNAME))?;
        // "/" and the empty pathname name no file (SDS XnsToUnixPathname).
        if parts.is_empty() {
            return Err(Fail::Access(AccessProblem::FileNotFound));
        }
        let mut at = from.clone();
        for (name, version) in parts {
            if !self.tree().is_dir(&at) {
                return Err(Fail::Access(AccessProblem::FileNotFound));
            }
            at = self.child(&at, &name, version).ok_or(Fail::Access(AccessProblem::FileNotFound))?.0;
        }
        Ok(at)
    }

    /// The file Open's attributes name, from the directory handle `dir`
    /// (0: the null handle, `base` the root) (SDS FS_Open): fileID first,
    /// then name and version, then pathname, each in parentID's directory
    /// when given; attributes Open does not use are ignored.
    fn identify(&self, dir: u32, base: &Node, attrs: &[Attribute]) -> Result<Node> {
        forbidden::check(forbidden::OPEN, attrs)?;
        let mut id = None;
        let mut parent = None;
        let mut name = None;
        let mut path = None;
        let mut version = VERSION_HIGHEST;
        for a in attrs {
            // An attribute with no value at all is AttributeValueError
            // [disallowed] (SDS CheckAttribute: "No value attribute").
            let bad = || Fail::AttributeValue(if a.value.is_empty() { Problem::Disallowed } else { Problem::Illegal }, a.kind);
            match a.kind {
                FILE_ID => id = Some(read_file_id(&a.value).map_err(|_| bad())?),
                PARENT_ID => parent = Some(read_file_id(&a.value).map_err(|_| bad())?),
                NAME => name = Some(read_string(&a.value).map_err(|_| bad())?),
                PATHNAME => path = Some(read_string(&a.value).map_err(|_| bad())?),
                VERSION => version = read_word(&a.value).map_err(|_| bad())?,
                _ => {}
            }
        }
        // Ignore a null fileID when name/pathname (or root open) is given,
        // matching how older Pilot/NSFile clients populate nullFileID.
        if id == Some(NULL_ID) && (name.is_some() || path.is_some() || dir == 0) {
            id = None;
        }
        if id.is_none() && name.is_none() && path.is_none() {
            // SDS FS_Open: with nothing to name a file, the null directory
            // opens the volume's root (a parentID notwithstanding).
            return if dir == 0 { Ok(base.clone()) } else { Err(Fail::AttributeType(Problem::Missing, FILE_ID)) };
        }
        if dir != 0 && !self.tree().is_dir(base) {
            return Err(Fail::Handle(HandleProblem::DirectoryRequired));
        }
        let parent_node = match parent {
            Some(NULL_ID) | None => None,
            Some(p) => {
                let n = self.by_id(p).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
                if !self.tree().is_dir(&n) {
                    return Err(Fail::Handle(HandleProblem::DirectoryRequired));
                }
                Some(n)
            }
        };
        // A file ID names the file wherever it is: a parentID must name a
        // directory, but need not be the file's (SDS FS_Open).
        if let Some(id) = id {
            return self.by_id(id).ok_or(Fail::Access(AccessProblem::FileNotFound));
        }
        let within = parent_node.unwrap_or_else(|| base.clone());
        match (name, path) {
            (Some(n), _) => Ok(self.child(&within, &n, version).ok_or(Fail::Access(AccessProblem::FileNotFound))?.0),
            (None, Some(p)) => self.walk(&within, &p),
            (None, None) => Ok(base.clone()),
        }
    }

    /// The names and versions from the drawer down to a file.
    fn path_parts(&self, n: &Node) -> Vec<(Vec<u8>, u16)> {
        let mut parts = Vec::new();
        let mut at = n.clone();
        while let Some(p) = self.tree().parent(&at) {
            let host = match &at {
                Node::In { rel, .. } if rel.as_os_str().is_empty() => self.tree().volume(&at).unwrap_or("").to_string(),
                Node::In { rel, .. } => rel.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                Node::Root(_) => break,
            };
            parts.push(if matches!(p, Node::Root(_)) {
                (tree::name_of_host(&host), 1)
            } else {
                let (name, version) = tree::split_version(&host);
                (self.tree().meta(&at).name.unwrap_or_else(|| tree::name_of_host(name)), version.unwrap_or(1))
            });
            at = p;
        }
        parts.reverse();
        parts
    }

    fn pathname(&self, n: &Node) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, (name, version)) in self.path_parts(n).iter().enumerate() {
            if k > 0 {
                out.push(b'/');
            }
            quote_path_part(name, &mut out);
            out.extend_from_slice(format!("!{version}").as_bytes());
        }
        out
    }

    /// One attribute of a file; None if it has none of that type.
    fn attribute(&self, n: &Node, kind: u32, child: Option<&Child>) -> Option<Vec<u16>> {
        let owned;
        let c = match (child, n) {
            (Some(c), _) => Some(c),
            (None, Node::Root(_)) => None,
            (None, Node::In { rel, .. }) => {
                let path = self.tree().path(n)?;
                let md = std::fs::metadata(&path).ok()?;
                let host = if rel.as_os_str().is_empty() { self.tree().volume(n)?.to_string() } else { rel.file_name()?.to_string_lossy().into_owned() };
                owned = Child {
                    host,
                    path,
                    is_dir: md.is_dir(),
                    size: md.len(),
                    mtime: md.modified().map_or(0, |t| (t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + tree::XEROX_EPOCH) as u32),
                    meta: self.tree().meta(n),
                };
                Some(&owned)
            }
        };
        let is_dir = c.is_none_or(|c| c.is_dir);
        // A file the host made, without Filing attributes of its own, has
        // the name "  :  :  " for its users, the host's change, modify and
        // access times, and a type read from its first bytes (SDS
        // GetDefaultAttributes, GetUnixFile_type).
        let host_user = || -> User { ["  ".into(), "  ".into(), "  ".into()] };
        let times = || c.map_or((0, 0), |c| host_times(&c.path, c.mtime));
        let m = c.map(|c| &c.meta);
        Some(match kind {
            CHECKSUM => vec![0xffff],
            CHILDREN_UNIQUELY_NAMED => match n {
                Node::Root(_) => bool_value(true),
                Node::In { .. } => m.and_then(|m| m.extra.get(&CHILDREN_UNIQUELY_NAMED).cloned()).unwrap_or_else(|| bool_value(self.is_desktops(n))),
            },
            CREATED_BY => user_value(&m.and_then(|m| m.created_by.clone()).unwrap_or_else(host_user)),
            MODIFIED_BY => user_value(&m.and_then(|m| m.modified_by.clone()).unwrap_or_else(host_user)),
            READ_BY => user_value(&m.and_then(|m| m.read_by.clone()).unwrap_or_else(host_user)),
            CREATED_ON => long_value(m.and_then(|m| m.created_on).unwrap_or_else(|| times().0)),
            MODIFIED_ON => long_value(m.and_then(|m| m.modified_on).unwrap_or(c.map_or(0, |c| c.mtime))),
            READ_ON => long_value(m.and_then(|m| m.read_on).unwrap_or_else(|| times().1)),
            FILE_ID => self.tree().file_id(n).to_vec(),
            IS_DIRECTORY => bool_value(is_dir),
            IS_TEMPORARY => bool_value(m.is_some_and(|m| m.temporary)),
            NAME => string_value(&c.map_or_else(Vec::new, Child::name)),
            NUMBER_OF_CHILDREN => vec![if is_dir { self.tree().children(n).len().min(0xffff) as u16 } else { 0 }],
            ORDERING if is_dir => m.and_then(|m| m.extra.get(&ORDERING).cloned()).unwrap_or_else(|| Order::default().value()),
            PARENT_ID => self.tree().parent(n).map_or(NULL_ID, |p| self.tree().file_id(&p)).to_vec(),
            POSITION => match (m.and_then(|m| m.extra.get(&POSITION)), self.tree().parent(n)) {
                (Some(v), _) => v.clone(),
                (None, Some(dir)) => {
                    let (_, c) = self.family(&dir).into_iter().find(|(k, _)| k == n)?;
                    c.meta.extra.get(&POSITION)?.clone()
                }
                (None, None) => return None,
            },
            DATA_SIZE => long_value(if is_dir { self.dir_content_len(n).min(u64::from(u32::MAX)) as u32 } else { c.map_or(0, |c| c.size.min(u32::MAX as u64) as u32) }),
            STORED_SIZE => long_value(if is_dir { (self.dir_content_len(n).div_ceil(512) * 512).min(u64::from(u32::MAX)) as u32 } else { c.map_or(0, |c| (c.size.div_ceil(512) * 512).min(u32::MAX as u64) as u32) }),
            SUBTREE_SIZE => long_value(match c {
                Some(c) if c.is_dir => subtree_bytes(&c.path).min(u64::from(u32::MAX)) as u32,
                Some(c) => (c.size.div_ceil(512) * 512).min(u64::from(u32::MAX)) as u32,
                None => 0,
            }),
            // A drawer's is its page limit.
            SUBTREE_SIZE_LIMIT => match self.tree().drawer(n) {
                Some((_, p)) => long_value(if p.page_limit == 0 { u32::MAX } else { p.page_limit.saturating_mul(512) }),
                None => m.and_then(|m| m.extra.get(&SUBTREE_SIZE_LIMIT).cloned()).unwrap_or_else(|| long_value(u32::MAX)),
            },
            TYPE => long_value(m.and_then(|m| m.file_type).unwrap_or(match (n, c) {
                (Node::In { rel, .. }, Some(c)) if rel.as_os_str().is_empty() && c.name().eq_ignore_ascii_case(crate::volumes::DESKTOPS.as_bytes()) => T_DESKTOPS,
                (Node::In { rel, .. }, _) if rel.as_os_str().is_empty() => T_FILE_DRAWER,
                _ if is_dir => T_DIRECTORY,
                _ => c.map_or(T_UNSPECIFIED, |c| sniff_type(&c.path)),
            })),
            VERSION => vec![c.map_or(1, Child::version)],
            // A defaulted list is given expanded, still marked defaulted
            // (SDS ExpandDefaultedAccessListAttr).
            ACCESS_LIST => {
                let (e, defaulted) = self.access_entries(n);
                access_list_value(&e, defaulted)
            }
            DEFAULT_ACCESS_LIST if is_dir => match self.explicit(n, DEFAULT_ACCESS_LIST) {
                Some(e) => access_list_value(&e, false),
                None => access_list_value(&self.default_entries(n), true),
            },
            PATHNAME => string_value(&self.pathname(n)),
            DRAWER_OWNER => match (n, m.and_then(|m| m.extra.get(&DRAWER_OWNER)).filter(|_| self.tree().drawer(n).is_none())) {
                (_, Some(v)) => v.clone(),
                (Node::In { share, rel }, None) if rel.as_os_str().is_empty() => match self.tree().policy.get(*share) {
                    Some(Some(p)) if !p.owner.is_empty() => string_value(p.owner.as_bytes()),
                    _ => return None,
                },
                _ => return None,
            },
            // A file asked for its ordering gives the default one (SDS
            // GetMultiUnixFileAttributes); it has no default access list.
            ORDERING => Order::default().value(),
            DEFAULT_ACCESS_LIST => return None,
            other => m?.extra.get(&other)?.clone(),
        })
    }

    /// The attributes a call asks for (SDS GetMultiAttributes,
    /// GetAllAttributes). Types named one by one are all answered, in the
    /// order asked, one the file has no value for with an empty value.
    /// "All" gives the interpreted attributes and those stored, a file's
    /// without subtreeSizeLimit, childrenUniquelyNamed, ordering and
    /// defaultAccessList, and leaves out what has no value.
    fn attributes(&self, n: &Node, types: &[u32], child: Option<&Child>) -> Vec<Attribute> {
        if types != [ALL] {
            return types.iter().map(|&k| Attribute { kind: k, value: self.attribute(n, k, child).unwrap_or_default() }).collect();
        }
        let is_dir = child.map_or_else(|| self.tree().is_dir(n), |c| c.is_dir);
        let mut kinds: Vec<u32> = INTERPRETED.iter().copied().filter(|k| is_dir || !matches!(*k, SUBTREE_SIZE_LIMIT | CHILDREN_UNIQUELY_NAMED | ORDERING | DEFAULT_ACCESS_LIST)).collect();
        let extra = match child {
            Some(c) => c.meta.extra.keys().copied().collect::<Vec<_>>(),
            None => self.tree().meta(n).extra.keys().copied().collect(),
        };
        kinds.extend(extra.into_iter().filter(|k| !interpreted(*k)));
        if !kinds.contains(&DRAWER_OWNER) {
            kinds.push(DRAWER_OWNER);
        }
        kinds.into_iter().filter_map(|k| Some(Attribute { kind: k, value: self.attribute(n, k, child)? })).collect()
    }

    /// [`Service::attributes`] as a call of `version` is told them. Before
    /// Filing 4, 22 and 29 are the session's volume and this server's
    /// address (Services 11.2 NSFileCourierUtilityAImpl5 34, 36).
    fn told(&self, version: u16, session: u32, n: &Node, types: &[u32], child: Option<&Child>) -> Vec<Attribute> {
        let mut attrs = self.attributes(n, types, child);
        attrs.iter_mut().for_each(|a| a.shift(|t| self.dir.shift.out(t)));
        if version > 4 {
            return attrs;
        }
        if version < 4 {
            attrs.retain(|a| types != [ALL] || !matches!(a.kind, VOLUME_ID | SYSTEM_ELEMENT));
            if types == [ALL] {
                attrs.extend([VOLUME_ID, SYSTEM_ELEMENT].map(|kind| Attribute { kind, value: Vec::new() }));
            }
            for a in &mut attrs {
                match a.kind {
                    VOLUME_ID => {
                        let volume = self.activity.state.lock().unwrap().sessions.get(&session).map_or(0, |s| s.volume);
                        a.value = self.tree().file_id(&Node::Root(volume)).to_vec();
                    }
                    SYSTEM_ELEMENT => a.value = words(&self.dir.address.bytes()),
                    _ => {}
                }
            }
        }
        attrs.into_iter().map(to_v4).collect()
    }

    fn settled(&self, session: u32) -> bool {
        self.activity.state.lock().unwrap().sessions.get(&session).is_some_and(|s| s.settled)
    }

    fn settle(&self, session: u32) {
        if let Some(s) = self.activity.state.lock().unwrap().sessions.get_mut(&session) {
            s.settled = true;
        }
    }

    fn set_volume(&self, session: u32, volume: u16) {
        if let Some(s) = self.activity.state.lock().unwrap().sessions.get_mut(&session) {
            s.volume = volume;
            s.settled = true;
        }
    }

    /// The attributes of a Filing 2 or 3 Open. A volumeID and a name, and
    /// nothing more, open the volume of that name: the session's from then
    /// on, unless it has one already (Services 11.2
    /// NSFileCourierServerImpl5, Open).
    fn open_volume(&self, session: u32, mut attrs: Vec<Attribute>) -> Result<Vec<Attribute>> {
        let volume = attrs.iter().any(|a| a.kind == VOLUME_ID && a.value.iter().any(|&w| w != 0));
        let name = attrs.iter().find(|a| a.kind == NAME);
        if let (2, true, Some(name)) = (attrs.len(), volume, name) {
            if !self.settled(session) {
                let name = read_string(&name.value).map_err(|_| Fail::AttributeValue(Problem::Illegal, NAME))?;
                let name = Name::parse(&String::from_utf8_lossy(&name), &self.dir.server);
                let volume = self.tree().volume_named(&name.object).ok_or(Fail::Access(AccessProblem::VolumeNotFound))?;
                self.set_volume(session, volume);
            }
            attrs.clear();
        }
        attrs.retain(|a| !matches!(a.kind, VOLUME_ID | SYSTEM_ELEMENT));
        Ok(attrs)
    }

    /// Those of `kinds` the file has a value for.
    fn present(&self, n: &Node, kinds: &[u32]) -> Vec<Attribute> {
        kinds.iter().filter_map(|&k| Some(Attribute { kind: k, value: self.attribute(n, k, None)? })).collect()
    }

    /// Apply attributes a client gives (to a new file or one it changes).
    fn apply(&self, meta: &mut Meta, attrs: &[Attribute], how: Applied) -> Result<()> {
        for a in attrs {
            // An attribute with no value at all is AttributeValueError
            // [disallowed] (SDS CheckAttribute: "No value attribute").
            let bad = || Fail::AttributeValue(if a.value.is_empty() { Problem::Disallowed } else { Problem::Illegal }, a.kind);
            match a.kind {
                NAME => {
                    let n = read_string(&a.value).map_err(|_| bad())?;
                    if n.is_empty() || n.len() > 100 {
                        return Err(bad());
                    }
                    meta.name = Some(n);
                }
                // In the host name (tree::split_version).
                VERSION => drop(read_word(&a.value).map_err(|_| bad())?),
                TYPE => meta.file_type = Some(read_long(&a.value).map_err(|_| bad())?),
                CREATED_ON => meta.created_on = Some(read_long(&a.value).map_err(|_| bad())?),
                MODIFIED_ON => meta.modified_on = Some(read_long(&a.value).map_err(|_| bad())?),
                READ_ON => meta.read_on = Some(read_long(&a.value).map_err(|_| bad())?),
                CREATED_BY => meta.created_by = Some(read_user(&a.value).map_err(|_| bad())?),
                MODIFIED_BY => meta.modified_by = Some(read_user(&a.value).map_err(|_| bad())?),
                READ_BY => meta.read_by = Some(read_user(&a.value).map_err(|_| bad())?),
                IS_TEMPORARY => meta.temporary = read_word(&a.value).map_err(|_| bad())? != 0,
                // Kept as read, not as sent (SDS AttrTo* and back):
                // GlobalView drops a whole reply for a word too many.
                CHILDREN_UNIQUELY_NAMED => {
                    let unique = read_word(&a.value).map_err(|_| bad())? != 0;
                    meta.extra.insert(a.kind, bool_value(unique));
                }
                SUBTREE_SIZE_LIMIT => {
                    let limit = read_long(&a.value).map_err(|_| bad())?;
                    meta.extra.insert(a.kind, long_value(limit));
                }
                ORDERING => {
                    let order = Order::from_value(&a.value).map_err(|_| bad())?;
                    meta.extra.insert(a.kind, order.value());
                }
                ACCESS_LIST | DEFAULT_ACCESS_LIST => {
                    read_access_list(&a.value).map_err(|_| bad())?;
                    meta.extra.insert(a.kind, a.value.clone());
                }
                POSITION => {
                    if position::words(&a.value).is_none_or(|w| w.len() > position::MAX_WORDS) {
                        return Err(bad());
                    }
                    meta.extra.insert(a.kind, a.value.clone());
                }
                IS_DIRECTORY | DATA_SIZE | CHECKSUM if how == Applied::WithContent => {}
                FILE_ID | PARENT_ID | PATHNAME | NUMBER_OF_CHILDREN | STORED_SIZE | SUBTREE_SIZE | IS_DIRECTORY | DATA_SIZE | CHECKSUM => {
                    return Err(Fail::AttributeType(Problem::Disallowed, a.kind));
                }
                t => {
                    if a.value.len() > 0x7fff {
                        return Err(Fail::Space(SpaceProblem::MediumFull));
                    }
                    meta.extra.insert(t, a.value.clone());
                }
            }
        }
        Ok(())
    }

    /// Where a file made with a pathname goes: the directory its last part
    /// is made in, and the attributes with that part's name and version in
    /// the pathname's place.  The directories on the way that are missing
    /// are made, as Services 11.2 does (FileOpsAImpl 62, 9 and 22; SDS
    /// refuses the attribute).  Attributes with no pathname stay as given.
    fn at_pathname(&self, dir: &Node, mut attrs: Vec<Attribute>, session: u32) -> Result<(Node, Vec<Attribute>)> {
        use crate::volumes::rights::ADD;
        let Some(at) = attrs.iter().position(|a| a.kind == PATHNAME) else { return Ok((dir.clone(), attrs)) };
        // The name and the pathname both name the file.
        if attrs.iter().any(|a| a.kind == NAME) {
            return Err(Fail::AttributeType(Problem::Unreasonable, PATHNAME));
        }
        let illegal = || Fail::AttributeValue(Problem::Illegal, PATHNAME);
        let path = read_string(&attrs.remove(at).value).map_err(|_| illegal())?;
        let mut parts = parse_pathname(&path).ok_or_else(illegal)?;
        let (name, version) = parts.pop().ok_or_else(illegal)?;
        let mut into = dir.clone();
        for (name, version) in parts {
            into = match self.child(&into, &name, version) {
                Some((n, _)) if self.tree().is_dir(&n) => n,
                Some(_) => return Err(Fail::Handle(HandleProblem::DirectoryRequired)),
                None => {
                    self.require(&into, session, ADD)?;
                    self.implicit(&[Some(&into)], session, true)?;
                    let mut made = named(&name, version);
                    made.push(Attribute { kind: IS_DIRECTORY, value: vec![1] });
                    self.create(&into, &made, session, None)?
                }
            };
        }
        self.require(&into, session, ADD)?;
        self.implicit(&[Some(&into)], session, true)?;
        // A version of its own goes over the pathname's.
        let own_version = attrs.iter().any(|a| a.kind == VERSION);
        attrs.extend(named(&name, version).into_iter().filter(|a| a.kind != VERSION || !own_version));
        Ok((into, attrs))
    }

    /// Make a file or directory in `dir` from attributes, with its content
    /// if it comes with any; its node.  It is there whole or not at all:
    /// its attributes are written first, and its content, on the disk by
    /// then, is put in place in one step.
    fn create(&self, dir: &Node, attrs: &[Attribute], session: u32, mut content: Option<Spool>) -> Result<Node> {
        if let Node::Root(volume) = dir {
            return self.create_drawer(*volume, attrs, session);
        }
        // isDirectory alone decides (SDS FS_Create); the type is a type.
        let is_dir = attrs.iter().find(|a| a.kind == IS_DIRECTORY).is_some_and(|a| a.value.first().is_some_and(|w| *w != 0));
        let user = self.user(session);
        let now = self.now();
        // SDS defaults under the client's attributes: created and modified
        // now by the caller, never read (the null name, time 0), type 0.
        let mut meta = Meta {
            created_on: Some(now),
            modified_on: Some(now),
            created_by: Some(user.clone()),
            modified_by: Some(user),
            read_on: Some(0),
            read_by: Some(User::default()),
            file_type: Some(T_UNSPECIFIED),
            ..Meta::default()
        };
        self.apply(&mut meta, attrs, Applied::WithContent)?;
        // Filed by the caller and now (24, 25), under what the client gives
        // (SDS interprete_file_attributes_for_store's defaults;
        // deserialize_file's get_filed_attributes).
        let filed: Vec<Attribute> = [(FILED_BY, user_value(&self.user(session))), (FILED_ON, long_value(now))]
            .into_iter()
            .filter(|(k, _)| !attrs.iter().any(|a| a.kind == *k))
            .map(|(kind, value)| Attribute { kind, value })
            .collect();
        self.apply(&mut meta, &filed, Applied::WithContent)?;
        let name = meta.name.clone().ok_or(Fail::AttributeType(Problem::Missing, NAME))?;
        if let Some(spool) = &mut content {
            spool.close()?;
        }
        let _held = self.tree().hold(&[dir]);
        let siblings = self.tree().children(dir);
        let same: Vec<u16> = siblings.iter().filter(|c| c.name().eq_ignore_ascii_case(&name)).map(Child::version).collect();
        // A directory whose children are uniquely named takes no second
        // file of a name (SDS interprete_file_attributes_for_store, FileUnique).
        let unique = self.attribute(dir, CHILDREN_UNIQUELY_NAMED, None).is_some_and(|v| v.first().is_some_and(|w| *w != 0));
        if unique && !same.is_empty() {
            return Err(Fail::Insertion(InsertionProblem::FileNotUnique));
        }
        // Highest and lowest are no versions a file can have.
        let version = match wanted_version(attrs) {
            None => same.iter().max().map_or(1, |v| v.saturating_add(1)),
            Some(v) if same.contains(&v) => return Err(Fail::Insertion(InsertionProblem::FileNotUnique)),
            Some(v) => v,
        };
        let place = self.place(dir, meta.extra.get(&POSITION).map(Vec::as_slice), None);
        meta.stand(place);
        let host = self.tree().new_host_name(dir, &name, version, is_dir, None).ok_or(Fail::Insertion(InsertionProblem::FileNotUnique))?;
        let node = self.tree().child_node(dir, &host).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let path = self.tree().path(&node).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        meta.name = Tree::name_beside(&host, name);
        if is_dir && meta.file_type == Some(T_DIRECTORY) {
            meta.file_type = None;
        }
        let id = tree::new_id();
        meta.id = Some(id);
        self.tree().set_meta(&node, meta)?;
        let made = match content {
            // A directory's content goes in its content file (SDS FS_Store
            // writes to get_data_filename).
            Some(spool) if is_dir && !spool.is_empty() => std::fs::create_dir(&path).and_then(|()| spool.keep(&path.join(tree::DIR_CONTENT))),
            _ if is_dir => std::fs::create_dir(&path),
            Some(spool) => spool.keep(&path),
            None => std::fs::File::create_new(&path).map(drop),
        };
        if let Err(e) = made {
            if is_dir {
                let _ = std::fs::remove_dir(&path);
            }
            let _ = self.tree().set_meta(&node, Meta::default());
            return Err(e.into());
        }
        self.activity.state.lock().unwrap().ids.insert(id, node.clone());
        Ok(node)
    }

    /// A file's content was written: created and modified are now and
    /// the caller (SDS FS_Replace, FS_ReplaceBytes).
    /// A file's content as Retrieve, RetrieveBytes and Serialize send it,
    /// read from the disk as it goes, with no size limit (SDS FS_Retrieve
    /// reads the file 10000 bytes at a time into the stream). A host text
    /// file (no type of its own, and its bytes all ASCII) goes with each LF
    /// turned into CR (SDS FS_Retrieve: type text and not IsXnsAsciiFile,
    /// convert_buffer_to_cr); a file stored through Filing has a type of
    /// its own and goes as it was stored.
    fn content_source(&self, n: &Node) -> Result<FileSource> {
        let path = self.content_path(n)?;
        // A directory with no content yet has none (an empty content file).
        if self.tree().is_dir(n) && !path.exists() {
            std::fs::File::create(&path)?;
        }
        let text = !self.tree().is_dir(n) && self.tree().meta(n).file_type.is_none() && sniff_type(&path) == T_TEXT;
        Ok(FileSource::open(&path, text)?)
    }

    /// The size of a directory's own content (SDS GetMultiUnixFileAttributes
    /// reads dataSize from `.XNSDirContent`).
    fn dir_content_len(&self, n: &Node) -> u64 {
        self.tree().data_path(n).and_then(|p| p.metadata().ok()).map_or(0, |m| m.len())
    }

    /// The file was read now by the caller (SDS get_read_attributes).
    fn mark_read(&self, n: &Node, session: u32) {
        let _ = self.tree().change_meta(n, |meta| {
            meta.read_on = Some(self.now());
            meta.read_by = Some(self.user(session));
        });
    }

    fn touch_content(&self, meta: &mut Meta, session: u32) {
        let (now, user) = (self.now(), self.user(session));
        meta.created_on = Some(now);
        meta.created_by = Some(user.clone());
        meta.modified_on = Some(now);
        meta.modified_by = Some(user);
    }

    /// Make a file drawer: what SDS 14 fsadm5's CreateFileDrawer does, a
    /// Create in the volume's root with the drawer's name, owner, page
    /// limit and access list, which an administrator's workstation can
    /// call as well.  Drongo's volumes hold drawers alone: a file that is
    /// no directory is refused.
    fn create_drawer(&self, volume: u16, attrs: &[Attribute], session: u32) -> Result<Node> {
        let denied = || Fail::Access(AccessProblem::AccessRightsInsufficient);
        let volumes = self.activity.volumes().ok_or_else(denied)?;
        let is_dir = attrs.iter().find(|a| a.kind == IS_DIRECTORY).is_some_and(|a| a.value.first().is_some_and(|w| *w != 0));
        if !is_dir {
            return Err(denied());
        }
        let on = self.tree().volumes.get(usize::from(volume)).cloned().ok_or_else(denied)?;
        let owner = self.who(session).to_string();
        let mut new = Drawer { name: String::new(), access: vec![(owner.clone(), crate::volumes::rights::ALL)], owner, page_limit: 0, host: None };
        let rest = drawer_changes(&mut new, attrs)?;
        if new.name.is_empty() {
            return Err(Fail::AttributeType(Problem::Missing, NAME));
        }
        let now = self.now();
        let user = self.user(session);
        let mut meta = Meta { created_on: Some(now), modified_on: Some(now), created_by: Some(user.clone()), modified_by: Some(user), ..Meta::default() };
        self.apply(&mut meta, &rest, Applied::WithContent)?;
        let kept = |e: crate::prefix::Error| if e.is_full() { Fail::Space(SpaceProblem::MediumFull) } else { Fail::Access(AccessProblem::FileDamaged) };
        match volumes.add_drawer(&on, &new.name, &new.owner, new.page_limit).map_err(kept)? {
            Added::Yes => {}
            Added::Exists => return Err(Fail::Insertion(InsertionProblem::FileNotUnique)),
            Added::Full => return Err(Fail::Space(SpaceProblem::AllocationExceeded)),
        }
        volumes.change_drawer(&on, &new.name, &new).map_err(kept)?;
        let node = self.tree().child_node(&Node::Root(volume), &new.name).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        self.tree().set_meta(&node, meta)?;
        Ok(node)
    }

    /// Change a volume's drawer: its name, owner, page limit and access
    /// list are the volume's, as the Executive has them; the attributes
    /// left are the drawer's own.
    fn change_drawer(&self, n: &Node, attrs: Vec<Attribute>) -> Result<Vec<Attribute>> {
        let tree = self.tree();
        let (Some((share, policy)), Some(volumes)) = (tree.drawer(n), self.activity.volumes()) else { return Ok(attrs) };
        let old = Drawer { name: share.volume.clone(), owner: policy.owner.clone(), page_limit: policy.page_limit, access: policy.access.clone(), host: None };
        let mut new = old.clone();
        let rest = drawer_changes(&mut new, &attrs)?;
        if new != old && !volumes.change_drawer(&share.server, &share.volume, &new).map_err(|_| Fail::Access(AccessProblem::FileDamaged))? {
            return Err(Fail::AttributeType(Problem::Unreasonable, CHILDREN_UNIQUELY_NAMED));
        }
        Ok(rest)
    }

    /// Whether the session's user may change these attributes of `n`, a
    /// child of `parent`.
    fn may_change(&self, n: &Node, parent: Option<&Node>, h: u32, attrs: &[Attribute], s: u32) -> Result<()> {
        use crate::volumes::rights::{OWNER, WRITE};
        let on_parent = |need| parent.ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| self.require(p, s, need));
        // Write on the file always, even for its access lists alone.
        self.effective(h, n, s, WRITE)?;
        if attrs.iter().any(|a| matches!(a.kind, NAME | VERSION | SUBTREE_SIZE_LIMIT | POSITION)) {
            on_parent(WRITE)?;
        }
        if attrs.iter().any(|a| matches!(a.kind, ACCESS_LIST | DEFAULT_ACCESS_LIST)) && self.effective(h, n, s, OWNER).is_err() {
            on_parent(WRITE)?;
        }
        Ok(())
    }

    /// ChangeAttributes (SDS FS_ChangeAttributes): a name or version the
    /// file already has is no change; the rights each change needs, through
    /// the handle `h`; a rename of what is open elsewhere is AccessError
    /// `[fileInUse]`.  With no `h` no access list is looked at, as for a
    /// session with its access checks off (Services 11.2 FileOpsCImpl 10).
    fn change_attributes(&self, n: &Node, h: Option<u32>, mut attrs: Vec<Attribute>, s: u32) -> Result<()> {
        let _held = self.tree().hold_meta(n);
        let current = |k| self.attribute(n, k, None);
        attrs.retain(|a| !matches!(a.kind, NAME | VERSION) || current(a.kind).as_ref() != Some(&a.value));
        let parent = self.tree().parent(n);
        if let Some(h) = h {
            self.may_change(n, parent.as_ref(), h, &attrs, s)?;
        }
        let unique = |d: &Node| self.attribute(d, CHILDREN_UNIQUELY_NAMED, None).is_some_and(|v| v.first().is_some_and(|w| *w != 0));
        let duplicates = |d: &Node| {
            let mut names: Vec<Vec<u8>> = self.tree().children(d).iter().map(|c| c.name().to_ascii_lowercase()).collect();
            names.sort();
            names.windows(2).any(|w| w[0] == w[1])
        };
        if let Some(a) = attrs.iter().find(|a| a.kind == CHILDREN_UNIQUELY_NAMED) {
            if a.value.first().is_some_and(|w| *w != 0) && self.tree().is_dir(n) && duplicates(n) {
                return Err(Fail::AttributeType(Problem::Unreasonable, CHILDREN_UNIQUELY_NAMED));
            }
        }
        let renames = attrs.iter().any(|a| a.kind == NAME || a.kind == VERSION);
        if renames && self.in_use(n, s) {
            return Err(Fail::Access(AccessProblem::FileInUse));
        }
        // A drawer's new name goes with its other attributes.
        let is_drawer = self.tree().drawer(n).is_some();
        let attrs = self.change_drawer(n, attrs)?;
        if renames && !is_drawer {
            let parent = parent.clone().ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
            if let Some(name) = attrs.iter().find(|a| a.kind == NAME).and_then(|a| read_string(&a.value).ok()) {
                // SDS FileUnique2: any other file of the name.
                let clash = self.tree().children(&parent).iter().any(|c| c.name().eq_ignore_ascii_case(&name) && self.tree().child_node(&parent, &c.host).as_ref() != Some(n));
                if clash && unique(&parent) {
                    return Err(Fail::AttributeType(Problem::Unreasonable, CHILDREN_UNIQUELY_NAMED));
                }
            }
            self.relocate(n, &parent, &attrs, Relocation::Rename, s)?;
        } else {
            // The children stay in the order they had when the order
            // becomes the one by position.
            if attrs.iter().any(|a| a.kind == ORDERING) && self.tree().is_dir(n) {
                self.family(n);
            }
            let mut meta = self.tree().meta(n);
            self.apply(&mut meta, &attrs, Applied::Change)?;
            if let (Some(a), Some(p)) = (attrs.iter().find(|a| a.kind == POSITION), &parent) {
                meta.stand(self.place(p, Some(&a.value), Some(n)));
            }
            meta.modified_on = Some(self.now());
            meta.modified_by = Some(self.user(s));
            self.tree().set_meta(n, meta)?;
        }
        Ok(())
    }

    /// Every file under `dir` takes its access list and its default access
    /// list from above, and one that had its own is modified now by the
    /// caller (SDS set_access_to_defaulted, whose attributes default both;
    /// Services 11.2 FileOpsBImpl 46).
    fn unify(&self, dir: &Node, session: u32) -> Result<()> {
        let mut stack = vec![dir.clone()];
        let mut seen = 0;
        while let Some(d) = stack.pop() {
            let _held = self.tree().hold(&[&d]);
            for c in self.tree().children(&d) {
                seen += 1;
                if seen > MAX_SEARCH {
                    return Ok(());
                }
                let Some(k) = self.tree().child_node(&d, &c.host) else { continue };
                let mut meta = c.meta.clone();
                let own = [ACCESS_LIST, DEFAULT_ACCESS_LIST].map(|k| meta.extra.remove(&k).is_some());
                if own.contains(&true) {
                    meta.modified_on = Some(self.now());
                    meta.modified_by = Some(self.user(session));
                    self.tree().set_meta(&k, meta)?;
                }
                if c.is_dir {
                    stack.push(k);
                }
            }
        }
        Ok(())
    }

    /// Delete a file, and a folder with what is in it: each file under it
    /// needs write, one without it stays (with the folders holding it) and
    /// the rest go, and then the call fails with AccessError
    /// `[accessRightsInsufficient]` (SDS delete_file1).
    fn delete(&self, n: &Node, session: u32) -> Result<()> {
        if matches!(self.tree().parent(n), Some(Node::Root(_))) {
            return self.delete_drawer(n);
        }
        if self.tree().is_dir(n) && !self.delete_contents(n, session, 0)? {
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        self.take_away(n)
    }

    /// Take a file and all under it off the disk, whoever it is asking.
    fn take_away(&self, n: &Node) -> Result<()> {
        let path = self.tree().path(n).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let _held = self.tree().hold_meta(n);
        if path.is_dir() { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
        self.tree().set_meta(n, Meta::default())?;
        self.moved(n, None);
        Ok(())
    }

    /// Fill the file just made at `n`; if that fails, what was made of it
    /// goes again (SDS DeletePartiallyCreatedFiles) and the failure stands.
    fn or_nothing(&self, n: &Node, fill: Result<()>) -> Result<()> {
        fill.inspect_err(|_| {
            let _ = if matches!(self.tree().parent(n), Some(Node::Root(_))) { self.delete_drawer(n) } else { self.take_away(n) };
        })
    }

    /// The path a file's content goes to.
    fn content_path(&self, n: &Node) -> Result<PathBuf> {
        self.tree().data_path(n).ok_or(Fail::Access(AccessProblem::FileNotFound))
    }

    /// Delete a volume's drawer, which only an administrator may (SDS 14
    /// fsadm5 DeleteFileDrawer: a Delete of the drawer).  The Desktops
    /// directory stays, and so does the host folder of a host drawer or
    /// of one that is no volume's.
    fn delete_drawer(&self, n: &Node) -> Result<()> {
        let denied = || Fail::Access(AccessProblem::AccessRightsInsufficient);
        let tree = self.tree();
        let (share, _) = tree.drawer(n).filter(|(s, _)| !s.volume.eq_ignore_ascii_case(crate::volumes::DESKTOPS)).ok_or_else(denied)?;
        self.activity.volumes().ok_or_else(denied)?.delete_drawer(&share.server, &share.volume).map_err(|_| Fail::Access(AccessProblem::FileDamaged))?;
        self.moved(n, None);
        Ok(())
    }

    /// Delete what a folder holds that the caller may write; whether all of it went.
    fn delete_contents(&self, dir: &Node, session: u32, depth: usize) -> Result<bool> {
        if depth > 256 {
            return Ok(false);
        }
        let mut all = true;
        let _held = self.tree().hold(&[dir]);
        for c in self.tree().children(dir) {
            let Some(k) = self.tree().child_node(dir, &c.host) else { continue };
            let emptied = !c.is_dir || self.delete_contents(&k, session, depth + 1)?;
            if emptied && self.require(&k, session, crate::volumes::rights::WRITE).is_ok() {
                if c.is_dir { std::fs::remove_dir_all(&c.path)? } else { std::fs::remove_file(&c.path)? }
                self.tree().set_meta(&k, Meta::default())?;
                self.moved(&k, None);
            } else {
                all = false;
            }
        }
        Ok(all)
    }

    /// Move or copy `n` into `dir`, with attributes changed; the new node.
    pub(crate) fn relocate(&self, n: &Node, dir: &Node, attrs: &[Attribute], how: Relocation, session: u32) -> Result<Node> {
        let copy = how == Relocation::Copy;
        if matches!(dir, Node::Root(_)) || matches!(self.tree().parent(n), Some(Node::Root(_)) | None) {
            return Err(Fail::Access(AccessProblem::AccessRightsInsufficient));
        }
        if dir.is_in(n) {
            return Err(Fail::Insertion(InsertionProblem::LoopInHierarchy));
        }
        let _held = self.tree().hold(&[dir, &self.tree().parent(n).unwrap_or_else(|| dir.clone())]);
        let mut meta = self.tree().meta(n);
        let host_now = self.tree().rel(n).and_then(Path::file_name).map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
        let old_name = meta.name.clone().unwrap_or_else(|| tree::name_of_host(tree::split_version(&host_now).0));
        meta.name = Some(old_name.clone());
        let old_version = tree::version_of(&host_now);
        // Move and ChangeAttributes make the file modified now by the
        // caller, under what the client gives.
        meta.modified_on = Some(self.now());
        meta.modified_by = Some(self.user(session));
        if copy {
            // A copy is modified now by the caller, unread, not temporary,
            // and takes neither the version nor the position (SDS FS_Copy).
            meta.modified_on = Some(self.now());
            meta.modified_by = Some(self.user(session));
            meta.read_on = None;
            meta.read_by = None;
            meta.temporary = false;
        }
        self.apply(&mut meta, attrs, Applied::Change)?;
        // A rename in a directory ordered by position stays where it was;
        // anything else goes where the client says, else where a new file
        // of the directory goes (NSFile's DefaultPosition).
        let given = attrs.iter().find(|a| a.kind == POSITION).map(|a| a.value.as_slice());
        if how != Relocation::Rename || given.is_some() || self.order_of(dir).key != POSITION {
            meta.stand(self.place(dir, given, (!copy).then_some(n)));
        }
        let name = meta.name.clone().unwrap_or_default();
        // The other files of the name where it goes; a directory whose
        // children are uniquely named takes none beside it (Copy, Move:
        // InsertionError [fileNotUnique]).
        let same: Vec<u16> = self.tree().children(dir).iter().filter(|c| c.name().eq_ignore_ascii_case(&name) && (copy || self.tree().child_node(dir, &c.host).as_ref() != Some(n))).map(Child::version).collect();
        let unique = self.attribute(dir, CHILDREN_UNIQUELY_NAMED, None).is_some_and(|v| v.first().is_some_and(|w| *w != 0));
        if how != Relocation::Rename && unique && !same.is_empty() {
            return Err(Fail::Insertion(InsertionProblem::FileNotUnique));
        }
        // A version the client gives must be free; else a rename keeping
        // the name (case ignored) keeps the version, and anything else
        // takes the next version of the name there (SDS GetVersion).
        let version = match wanted_version(attrs) {
            Some(v) if same.contains(&v) => return Err(Fail::Insertion(InsertionProblem::FileNotUnique)),
            Some(v) => v,
            None if how == Relocation::Rename && name.eq_ignore_ascii_case(&old_name) => old_version,
            None => same.iter().max().map_or(1, |v| v.saturating_add(1)),
        };
        let host = self.tree().new_host_name(dir, &name, version, self.tree().is_dir(n), (!copy).then_some(n)).ok_or(Fail::Insertion(InsertionProblem::FileNotUnique))?;
        let to = self.tree().child_node(dir, &host).ok_or(Fail::Access(AccessProblem::FileNotFound))?;
        let (from_path, to_path) = (self.tree().path(n).unwrap_or_default(), self.tree().path(&to).unwrap_or_default());
        if how != Relocation::Rename {
            let size = if from_path.is_dir() { subtree_bytes(&from_path) } else { from_path.metadata()?.len() };
            self.room(dir, size, (!copy).then_some(n))?;
        }
        meta.name = Tree::name_beside(&host, name);
        meta.id = Some(if copy { tree::new_id() } else { self.tree().file_id(n) });
        self.tree().set_meta(&to, meta)?;
        let done = if copy {
            crate::fs::copy_tree(&from_path, &to_path).and_then(|_| if to_path.is_dir() { self.tree().keep_ids(&to, Ids::New) } else { Ok(()) })
        } else {
            let kept = if from_path.is_dir() { self.tree().keep_ids(n, Ids::Same) } else { Ok(()) };
            // Across drawers on different host volumes it is copied.
            kept.and_then(|()| std::fs::rename(&from_path, &to_path)).or_else(|_| {
                crate::fs::copy_tree(&from_path, &to_path)?;
                if from_path.is_dir() { std::fs::remove_dir_all(&from_path) } else { std::fs::remove_file(&from_path) }
            })
        };
        if let Err(e) = done {
            if !to_path.exists() {
                let _ = self.tree().set_meta(&to, Meta::default());
            }
            return Err(e.into());
        }
        if !copy && to != *n {
            self.tree().set_meta(n, Meta::default())?;
            self.moved(n, Some(&to));
        }
        Ok(to)
    }

    /// The order a directory lists its children in.
    fn order_of(&self, dir: &Node) -> Order {
        self.attribute(dir, ORDERING, None).and_then(|v| Order::from_value(&v).ok()).unwrap_or_default()
    }

    /// Put a directory's children in an order. SDS keeps a directory's
    /// table in ascending order of the key (names without case, then
    /// versions; dates as signed numbers), and walks it backward when the
    /// ordering is descending or the scope's direction is backward, but not
    /// both; by position, forward is always ascending.
    fn sort(&self, kids: &mut [(Node, Child)], order: Order, backward: bool) {
        if order.key == POSITION {
            // A file with none yet is the newest: last, or first where the
            // order is descending (NSFile's DefaultPosition).
            kids.sort_by(|(_, a), (_, b)| {
                let (x, y) = (a.position(), b.position());
                match (x, y) {
                    (Some(x), Some(y)) => x.cmp(y),
                    (x, y) if order.ascending => x.is_none().cmp(&y.is_none()),
                    (x, y) => x.is_some().cmp(&y.is_some()),
                }
            });
        } else {
            kids.sort_by(|(na, a), (nb, b)| {
                let (x, y) = (self.attribute(na, order.key, Some(a)), self.attribute(nb, order.key, Some(b)));
                let o = match (x, y) {
                    (Some(x), Some(y)) => match order.key {
                        CREATED_ON | MODIFIED_ON | READ_ON => read_long(&x).ok().map(|v| v as i32).cmp(&read_long(&y).ok().map(|v| v as i32)),
                        k => {
                            let how = if interpreted(k) { Interpretation::of(k) } else { order.interpretation };
                            how.compare(&x, &y).unwrap_or(std::cmp::Ordering::Equal)
                        }
                    },
                    (x, y) => x.is_some().cmp(&y.is_some()),
                };
                o.then_with(|| a.version().cmp(&b.version()))
            });
        }
        if backward != (order.key != POSITION && !order.ascending) {
            kids.reverse();
        }
    }

    /// A directory's children, unordered.
    fn kids(&self, dir: &Node) -> Vec<(Node, Child)> {
        self.tree().children(dir).into_iter().filter_map(|c| Some((self.tree().child_node(dir, &c.host)?, c))).collect()
    }

    /// A directory's children in its own order, every one with a position
    /// that fits it. New positions are kept; on a host that takes none they
    /// come out the same the next time.
    fn family(&self, dir: &Node) -> Vec<(Node, Child)> {
        let _held = self.tree().hold(&[dir]);
        let mut kids = self.kids(dir);
        self.sort(&mut kids, self.order_of(dir), false);
        let have: Vec<Option<&[u16]>> = kids.iter().map(|(_, c)| c.position()).collect();
        if let Some(all) = position::settle(&have) {
            self.stand(dir, &mut kids, all);
        }
        kids
    }

    /// Give a directory's children these positions.
    fn stand(&self, dir: &Node, kids: &mut [(Node, Child)], positions: Vec<Vec<u16>>) {
        let mut changed = Vec::new();
        for ((n, c), p) in kids.iter_mut().zip(positions) {
            if c.position() != Some(p.as_slice()) {
                c.meta.stand(Some(position::value(&p)));
                changed.push((n.clone(), c.host.clone(), c.meta.clone()));
            }
        }
        // A drawer keeps its own attributes; other files' are together in
        // their directory's.
        if matches!(dir, Node::Root(_)) {
            for (n, _, meta) in changed {
                let _ = self.tree().set_meta(&n, meta);
            }
        } else {
            let _ = self.tree().change_sidecar(dir, |side| side.extend(changed.into_iter().map(|(_, host, meta)| (host, meta))));
        }
    }

    /// The position a file put in `dir` gets, for the one its client gives
    /// (SDS AddFileInAccelTable, DuplicatePosition). In a directory ordered
    /// by position: with none given, at the end, or at the start where the
    /// order is descending; with another file's, right after it, or right
    /// before it where descending. In any other directory the order decides,
    /// so one is only kept if it turns out to fit.
    fn place(&self, dir: &Node, given: Option<&[u16]>, moved: Option<&Node>) -> Option<Vec<u16>> {
        let given = given.and_then(position::words);
        let order = self.order_of(dir);
        if order.key != POSITION {
            return given.filter(|p| *p != position::FIRST && *p != position::LAST).map(position::value);
        }
        let mut kids = self.family(dir);
        kids.retain(|(n, _)| Some(n) != moved);
        let have: Vec<&[u16]> = kids.iter().filter_map(|(_, c)| c.position()).collect();
        let at = match given {
            None if order.ascending => have.len(),
            None => 0,
            Some(p) if p == position::FIRST => 0,
            Some(p) if p == position::LAST => have.len(),
            Some(p) => match have.binary_search(&p) {
                Ok(i) => i + usize::from(order.ascending),
                Err(_) => return Some(position::value(p)),
            },
        };
        let after = at.checked_sub(1).and_then(|i| have.get(i)).copied().unwrap_or_default();
        let before = have.get(at).copied().unwrap_or(&position::LAST);
        if let Some(p) = position::between(after, before) {
            return Some(position::value(&p));
        }
        // No room there: all of them are spread anew.
        let mut all = position::settle(&vec![None; have.len() + 1])?;
        let own = all.remove(at);
        self.stand(dir, &mut kids, all);
        Some(position::value(&own))
    }

    /// The files under `dir` a scope passes, at most `limit` of them, as
    /// the SDS File Service's recursive_enumeration walks them: each
    /// directory's children in order (the scope's ordering, else the
    /// directory's), forward or backward, each child followed by what
    /// passes beneath it, down to the scope's depth. A subdirectory the
    /// caller may not read is passed over ("no read access to
    /// subdirectory %s, Continuing"). A filter that cannot compare a file
    /// fails the whole call. `types` are the attributes wanted of them.
    fn select(&self, dir: &Node, scope: &Scope, session: u32, types: &[u32], limit: usize) -> Result<Vec<(Node, Child)>> {
        let mut out = Vec::new();
        let positions = types.iter().any(|t| matches!(*t, POSITION | ALL)) || scope.filter.names(POSITION) || scope.ordering.is_some_and(|o| o.key == POSITION);
        let walk = Walk { scope, session, positions, limit: limit.min(MAX_SEARCH) };
        self.enumerate(dir, &walk, &mut Vec::new(), &mut out)?;
        Ok(out)
    }

    /// One directory of `select`, `way` down from the one listed.
    fn enumerate(&self, dir: &Node, walk: &Walk, way: &mut Vec<Step>, out: &mut Vec<(Node, Child)>) -> Result<()> {
        // No real tree goes deeper (SDS gives up past a 1023-byte path).
        const DEEPEST: usize = 256;
        if way.len() >= DEEPEST.min(usize::from(walk.scope.depth)) {
            return Ok(());
        }
        let Walk { scope, session, positions, limit } = *walk;
        let own = self.order_of(dir);
        let mut kids = if positions || own.key == POSITION { self.family(dir) } else { self.kids(dir) };
        self.sort(&mut kids, scope.ordering.unwrap_or(own), scope.backward);
        let mut versions: std::collections::HashMap<Vec<u8>, (u16, u16)> = std::collections::HashMap::new();
        for (_, c) in &kids {
            let v = versions.entry(c.name().to_ascii_lowercase()).or_insert((c.version(), c.version()));
            *v = (v.0.min(c.version()), v.1.max(c.version()));
        }
        for (n, c) in kids {
            let span = versions.get(&c.name().to_ascii_lowercase()).copied().unwrap_or_default();
            way.push(Step { name: c.name().to_vec(), version: c.version(), versions: span });
            let pass = scope.filter.passes(&|k| self.attribute(&n, k, Some(&c)), way).map_err(scope_fail)?;
            if pass {
                out.push((n.clone(), c.clone()));
                if out.len() >= limit {
                    return Ok(());
                }
            }
            if c.is_dir && self.require(&n, session, crate::volumes::rights::READ).is_ok() {
                self.enumerate(&n, walk, way, out)?;
                if out.len() >= limit {
                    return Ok(());
                }
            }
            way.pop();
        }
        Ok(())
    }

    /// Do a call; `caller` is set to its session once that is known.
    fn serve(&self, version: u16, procedure: u16, r: &mut Reader, caller: &mut Option<u32>) -> Result<Result<Done>, Malformed> {
        macro_rules! session {
            () => {
                match self.session(r)? {
                    Ok(s) => {
                        *caller = Some(s);
                        self.activity.called(s, procedure);
                        // SetService and Open look for themselves.
                        if version < 4 && !matches!(procedure, 2 | 21) {
                            self.settle(s);
                        }
                        s
                    }
                    Err(f) => return Ok(Err(f)),
                }
            };
        }
        macro_rules! try_ {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(f) => return Ok(Err(f)),
                }
            };
        }
        let empty = || Writer::default().done();
        Ok(Ok(match procedure {
            // Logon [service, credentials, verifier] -> session; without the
            // service before Filing 4, whose session is on the first volume
            // until SetService or Open says another.
            0 => {
                let service = if version < 4 { Name::default() } else { Name::read(r)? };
                let (kind, value) = (r.word()?, r.words()?);
                if version >= 6 {
                    // Secondary credentials: none, simple items, or encrypted.
                    match r.word()? {
                        0 => {}
                        1 => {
                            let n = r.word()?;
                            for _ in 0..n {
                                r.long()?;
                                r.words()?;
                            }
                        }
                        // Encrypted ones are a sequence of blocks of four words.
                        2 => {
                            for _ in 0..r.word()? {
                                r.long()?;
                                r.long()?;
                            }
                        }
                        _ => return Err(Malformed),
                    }
                }
                let verifier = r.words()?;
                let creds = Credentials::from_parts(kind, &value, &verifier)?;
                // The volume named; with one volume, whatever name a client
                // gives. An unknown one is ServiceError [serviceUnavailable]
                // in every version (SDS FS_Logon: "Volume Unknown").
                let Some(volume) = self.tree().volume_named(&service.object) else {
                    return Ok(Err(Fail::Service(ServiceProblem::ServiceUnavailable)));
                };
                let recipient = self.tree().volumes.get(usize::from(volume)).map_or_else(|| self.dir.server.clone(), |v| Name::parse(v, &self.dir.server));
                let fresh = authentication::Freshness::NotOlderThan(VERIFIER_AGE);
                // SDS FS_Logon refuses nobody (simple credentials with an
                // empty name) and a conversation key whose first four bytes
                // lack odd parity: credentialsInvalid.
                if matches!(&creds, Credentials::Simple { name, .. } if name.object.is_empty() && name.domain.is_empty() && name.organization.is_empty()) {
                    return Ok(Err(Fail::Authentication(authentication::Problem::CredentialsInvalid)));
                }
                // Of simple credentials SDS ProcessSimpleAuth says only that a
                // password is wrong, credentialsInvalid; a user the
                // Authentication Service has no simple key for is
                // ServiceError [cannotAuthenticate].
                let agent = try_!(authentication::check_for(&self.dir, &creds, &recipient, fresh).map_err(|p| match &creds {
                    Credentials::Simple { name, .. } if self.dir.db.simple_key(&self.dir.db.complete(name)).is_none() => Fail::Service(ServiceProblem::CannotAuthenticate),
                    Credentials::Simple { .. } => Fail::Authentication(authentication::Problem::CredentialsInvalid),
                    Credentials::Strong { .. } => Fail::Authentication(p),
                }));
                if agent.conversation.is_some_and(|k| k[..4].iter().any(|b| b.count_ones() % 2 == 0)) {
                    return Ok(Err(Fail::Authentication(authentication::Problem::CredentialsInvalid)));
                }
                let reply = agent.reply_verifier(&self.dir).unwrap_or(verifier);
                let who = agent.name.unwrap_or_else(|| self.dir.db.complete(&Name::default()));
                let user = [who.organization, who.domain, who.object];
                let mut st = self.activity.state.lock().unwrap();
                if st.sessions.len() >= MAX_SESSIONS {
                    // SDS GarbageCollectSessions: sessions idle past 600 s
                    // go; if none did, ServiceError [serviceFull].
                    let stale: Vec<u32> = st.sessions.iter().filter(|(_, x)| x.last.is_some_and(|l| l.elapsed() > SESSION_COLLECTED)).map(|(k, _)| *k).collect();
                    drop(st);
                    self.activity.end(&stale, Some(&self.tree()));
                    st = self.activity.state.lock().unwrap();
                    if st.sessions.len() >= MAX_SESSIONS {
                        return Ok(Err(Fail::Service(ServiceProblem::ServiceFull)));
                    }
                }
                let token = st.fresh();
                let shown = format!("{}:{}:{}", user[2], user[1], user[0]);
                let volume_name = self.tree().volumes.get(usize::from(volume)).cloned().unwrap_or_default();
                st.sessions.insert(token, Session { user, volume, settled: version >= 4, last: Some(std::time::Instant::now()) });
                self.activity.opened(token, shown, volume_name);
                let mut w = Writer::default();
                w.long(token).words(&reply);
                Done::Return(w.done())
            }
            // Logoff [session].
            1 => {
                let s = session!();
                self.activity.end(&[s], Some(&self.tree()));
                Done::Return(empty())
            }
            // Open [attributes, directory, controls, session] -> file.
            2 => {
                let attrs = read_sequence(r)?;
                let dir = read_handle(r)?;
                let controls = read_controls(version, r)?;
                let s = session!();
                let attrs = self.given(version, if version < 4 { try_!(self.open_volume(s, attrs)) } else { attrs });
                let controls = try_!(controls);
                let base = try_!(self.handle(dir, s, true));
                let n = try_!(self.identify(dir, &base, &attrs));
                Done::Return(try_!(self.open_handle(n, s, controls)))
            }
            // Close [file, session]: a temporary file goes with its handle.
            3 => {
                let h = read_handle(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let temporary = self.activity.state.lock().unwrap().handles.remove(&h).is_some_and(|o| o.temporary);
                if temporary && matches!(n, Node::In { .. }) && !self.in_use(&n, s) {
                    let _ = self.delete(&n, s);
                }
                Done::Return(empty())
            }
            // Create [directory, attributes, controls, session] -> file.
            4 => {
                let dir = read_handle(r)?;
                let attrs = sized(version, procedure, self.given(version, read_sequence(r)?));
                let controls = read_controls(version, r)?;
                let s = session!();
                try_!(forbidden::check(forbidden::CREATE, &attrs));
                // SDS FS_Create: the null handle is HandleError
                // [nullDisallowed] (check_against_null_handle), then add on
                // the directory, then a directory; the controls are taken
                // only once the file is made, and a bad one unmakes it.
                if dir == 0 {
                    return Ok(Err(Fail::Handle(HandleProblem::NullDisallowed)));
                }
                let d = try_!(self.handle(dir, s, false));
                let by_pathname = attrs.iter().any(|a| a.kind == PATHNAME);
                if !by_pathname {
                    try_!(self.effective(dir, &d, s, crate::volumes::rights::ADD));
                }
                if !self.tree().is_dir(&d) {
                    return Ok(Err(Fail::Handle(HandleProblem::DirectoryRequired)));
                }
                if !by_pathname {
                    try_!(self.implicit(&[Some(&d)], s, true));
                }
                let (d, attrs) = try_!(self.at_pathname(&d, attrs, s));
                let n = try_!(self.create(&d, &attrs, s, None));
                let controls = match controls {
                    Ok(c) => c,
                    Err(f) => {
                        let _ = self.delete(&n, s);
                        return Ok(Err(f));
                    }
                };
                Done::Return(try_!(self.created_handle(n, s, controls)))
            }
            // Delete [file, session]: write on the file, remove on its
            // directory, nobody else having it open (SDS FS_Delete).
            5 => {
                let h = read_handle(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                try_!(self.effective(h, &n, s, crate::volumes::rights::WRITE));
                if let Some(p) = self.tree().parent(&n) {
                    try_!(self.require(&p, s, crate::volumes::rights::REMOVE));
                }
                if self.in_use(&n, s) {
                    return Ok(Err(Fail::Access(AccessProblem::FileInUse)));
                }
                try_!(self.delete(&n, s));
                Done::Return(empty())
            }
            // GetControls [file, types, session] -> controls; access is the
            // caller's rights to the file (SDS FS_GetControls).
            6 => {
                let h = read_handle(r)?;
                let n = r.word()?;
                let types: Vec<u16> = (0..n).map(|_| r.word()).collect::<Result<_, _>>()?;
                let s = session!();
                let node = try_!(self.handle(h, s, false));
                let c = self.activity.state.lock().unwrap().handles.get(&h).map(|h| h.controls).unwrap_or_default();
                let mut w = Writer::default();
                w.word(types.len() as u16);
                for t in types {
                    match t {
                        0 => w.word(0).word(c.lock),
                        1 => w.word(1).word(c.timeout),
                        2 if version <= 4 => {
                            let mask = ACCESS_TYPES.iter().copied().filter(|&b| self.effective(h, &node, s, b).is_ok()).fold(0u8, |a, b| a | b);
                            w.word(2).word(rights_to_v4_access(mask))
                        }
                        2 => {
                            // Each right the handle may use, one by one,
                            // never fullAccess (SDS CheckEffectiveAccess per type).
                            let types: Vec<u16> = (0u16..).zip(ACCESS_TYPES).filter(|&(_, b)| self.effective(h, &node, s, b).is_ok()).map(|(i, _)| i).collect();
                            w.word(2).word(types.len() as u16);
                            for t in types {
                                w.word(t);
                            }
                            &mut w
                        }
                        t => return Ok(Err(Fail::ControlType(Problem::Illegal, t))),
                    };
                }
                Done::Return(w.done())
            }
            // ChangeControls [file, controls, session].
            7 => {
                let h = read_handle(r)?;
                let given = read_named_controls(version, r, Controls::default())?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let (given, named) = try_!(given);
                // Only the controls the call names change (SDS
                // FS_ChangeControls walks the given sequence): a timeout
                // alone keeps the lock, a lock alone keeps the timeout.
                let mut controls = self.activity.state.lock().unwrap().handles.get(&h).map(|o| o.controls).unwrap_or_default();
                if named & 1 != 0 {
                    controls.lock = given.lock;
                }
                if named & 2 != 0 {
                    controls.timeout = given.timeout;
                }
                if named & 1 != 0 && !self.lockable(&n, controls.lock, s) {
                    return Ok(Err(Fail::Access(AccessProblem::FileInUse)));
                }
                // SDS FS_ChangeControls changes the lock and the timeout;
                // a handle's access stays what it was opened with.
                if let Some(o) = self.activity.state.lock().unwrap().handles.get_mut(&h) {
                    o.controls = Controls { access: o.controls.access, ..controls };
                }
                Done::Return(empty())
            }
            // GetAttributes [file, types, session] -> attributes: read on the
            // file or on its directory (SDS FS_GetAttributes).
            8 => {
                let h = read_handle(r)?;
                let types = read_types(r)?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                let read = crate::volumes::rights::READ;
                if self.effective(h, &n, s, read).is_err() {
                    try_!(self.tree().parent(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| self.require(&p, s, read)));
                }
                try_!(self.implicit(&[Some(&n), self.tree().parent(&n).as_ref()], s, false));
                let mut w = Writer::default();
                write_sequence(&mut w, &self.told(version, s, &n, &types, None));
                Done::Return(w.done())
            }
            // ChangeAttributes [file, attributes, session].
            9 => {
                let h = read_handle(r)?;
                let attrs = self.given(version, read_sequence(r)?);
                let s = session!();
                try_!(forbidden::check(forbidden::CHANGE, &attrs));
                let n = try_!(self.handle(h, s, false));
                try_!(self.implicit(&[Some(&n), self.tree().parent(&n).as_ref()], s, true));
                try_!(self.change_attributes(&n, Some(h), attrs, s));
                Done::Return(empty())
            }
            // Copy [file, destinationDirectory, attributes, controls, session] -> newFile.
            10 => {
                let h = read_handle(r)?;
                let dest = read_handle(r)?;
                let attrs = self.given(version, read_sequence(r)?);
                let controls = read_controls(version, r)?;
                let s = session!();
                try_!(forbidden::check(forbidden::COPY, &attrs));
                let controls = try_!(controls);
                let n = try_!(self.handle(h, s, false));
                // SDS FS_Copy: a null destination is HandleError
                // [nullDisallowed] too (check_against_null_handle).
                let d = try_!(self.handle(dest, s, false));
                if !self.tree().is_dir(&d) {
                    return Ok(Err(Fail::Handle(HandleProblem::DirectoryRequired)));
                }
                try_!(self.effective(dest, &d, s, crate::volumes::rights::ADD));
                try_!(self.require_subtree(&n, s, crate::volumes::rights::READ));
                try_!(self.implicit(&[Some(&n)], s, false));
                try_!(self.implicit(&[Some(&d)], s, true));
                let new = try_!(self.relocate(&n, &d, &attrs, Relocation::Copy, s));
                Done::Return(try_!(self.open_handle(new, s, controls)))
            }
            // Move [file, destinationDirectory, attributes, session].
            11 => {
                let h = read_handle(r)?;
                let dest = read_handle(r)?;
                let attrs = self.given(version, read_sequence(r)?);
                let s = session!();
                try_!(forbidden::check(forbidden::COPY, &attrs));
                let n = try_!(self.handle(h, s, false));
                // SDS FS_Move: the destination must be a directory before
                // the file's use by others is looked at.
                let d = try_!(self.directory(dest, s));
                if self.in_use(&n, s) {
                    return Ok(Err(Fail::Access(AccessProblem::FileInUse)));
                }
                try_!(self.effective(dest, &d, s, crate::volumes::rights::ADD));
                try_!(self.effective(h, &n, s, crate::volumes::rights::READ | crate::volumes::rights::WRITE));
                if let Some(p) = self.tree().parent(&n) {
                    try_!(self.require(&p, s, crate::volumes::rights::REMOVE));
                }
                try_!(self.implicit(&[Some(&n), self.tree().parent(&n).as_ref(), Some(&d)], s, true));
                try_!(self.relocate(&n, &d, &attrs, Relocation::Move, s));
                Done::Return(empty())
            }
            // Store [directory, attributes, controls, content, session] -> file;
            // Deserialize [directory, attributes, controls, serializedFile, session] -> file.
            12 | 16 => {
                let dir = read_handle(r)?;
                let attrs = sized(version, procedure, self.given(version, read_sequence(r)?));
                let controls = read_controls(version, r)?;
                let source = r.bulk()?;
                let s = session!();
                let serialized = procedure == 16;
                try_!(forbidden::check(if serialized { forbidden::DESERIALIZE } else { forbidden::CREATE }, &attrs));
                // SDS FS_Store: a null source stores nothing; the handle
                // it gives is null.
                if !serialized && source == Bulk::Null {
                    return Ok(Ok(Done::Return(Writer::default().long(0).done())));
                }
                try_!(immediate(source));
                let controls = try_!(controls);
                let d = try_!(self.directory(dir, s));
                if !attrs.iter().any(|a| a.kind == PATHNAME) {
                    try_!(self.effective(dir, &d, s, crate::volumes::rights::ADD));
                    try_!(self.implicit(&[Some(&d)], s, true));
                }
                // SDS FS_Store writes the stream to disk as it comes, with
                // no limit; space is looked at once it has all landed.
                let spool = try_!(self.tree().path(&d).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| Ok(Spool::create(&p)?)));
                Done::Spool(spool, Box::new(move |me: &Service, mut spool: Spool| -> Result<Vec<u8>> {
                    let (d, attrs) = me.at_pathname(&d, attrs, s)?;
                    me.room(&d, spool.len(), None)?;
                    if serialized {
                        // Read from the spool, of any size (SDS
                        // deserialize_main_file takes the stream as it comes).
                        spool.close()?;
                        me.open_handle(serial::deserialize_file(me, &d, &attrs, spool.path(), s)?, s, controls)
                    } else {
                        let n = me.create(&d, &attrs, s, Some(spool))?;
                        me.created_handle(n, s, controls)
                    }
                }))
            }
            // Retrieve [file, content, session], Serialize [file, serializedFile, session].
            13 | 15 => {
                let h = read_handle(r)?;
                let sink = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                // SDS FS_Retrieve: a null sink takes nothing, and that is
                // all, before any access is looked at.
                if procedure == 13 && sink == Bulk::Null {
                    return Ok(Ok(Done::Return(empty())));
                }
                // SDS FS_Serialize: read on the whole subtree first, then
                // the sink, a null one taking nothing.
                if procedure == 15 {
                    try_!(self.require_subtree(&n, s, crate::volumes::rights::READ));
                    if sink == Bulk::Null {
                        return Ok(Ok(Done::Return(empty())));
                    }
                }
                try_!(immediate(sink));
                try_!(self.implicit(&[Some(&n)], s, false));
                if procedure == 15 {
                    // Written to a spool beside it as it is read, then sent
                    // from there: a tree of any size.
                    let at = try_!(self.tree().path(&n).and_then(|p| p.parent().map(Path::to_path_buf)).ok_or(Fail::Access(AccessProblem::FileNotFound)));
                    let mut spool = try_!(Spool::create(&at).map_err(Fail::from));
                    try_!(serial::serialize_to(self, &n, Some(s), serial::Version::for_filing(version), &mut spool));
                    Done::File(try_!(FileSource::from_spool(spool).map_err(Fail::from)))
                } else {
                    try_!(self.effective(h, &n, s, crate::volumes::rights::READ));
                    // A directory's content is its content file's.
                    let source = try_!(self.content_source(&n));
                    self.mark_read(&n, s);
                    Done::File(source)
                }
            }
            // Replace [file, attributes, content, session]: the content is
            // new, so created and modified are now and the caller (SDS
            // FS_Replace); an aborted transfer keeps the old content.
            14 => {
                let h = read_handle(r)?;
                let attrs = sized(version, procedure, self.given(version, read_sequence(r)?));
                let source = r.bulk()?;
                let s = session!();
                try_!(forbidden::check(forbidden::REPLACE, &attrs));
                // SDS FS_Replace: a null source gives nothing, and that is
                // all; another not immediate is TransferError; only then the
                // handle and write on it.
                if source == Bulk::Null {
                    return Ok(Ok(Done::Return(empty())));
                }
                try_!(immediate(source));
                let n = try_!(self.handle(h, s, false));
                try_!(self.effective(h, &n, s, crate::volumes::rights::WRITE));
                try_!(self.implicit(&[Some(&n), self.tree().parent(&n).as_ref()], s, true));
                let spool = try_!(self.tree().path(&n).and_then(|p| p.parent().map(Path::to_path_buf)).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| Ok(Spool::create(&p)?)));
                Done::Spool(spool, Box::new(move |me: &Service, mut spool: Spool| -> Result<Vec<u8>> {
                    spool.close()?;
                    let _held = me.tree().hold_meta(&n);
                    // A directory's content is its content file (SDS
                    // FS_Replace: get_data_filename).
                    let path = me.tree().data_path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
                    let growth = spool.len().saturating_sub(path.metadata().map_or(0, |m| m.len()));
                    me.room(&n, growth, None)?;
                    // Created and modified are now and the caller unless
                    // the client gives them (SDS merges its defaults under
                    // the client's attributes).
                    let mut meta = me.tree().meta(&n);
                    me.touch_content(&mut meta, s);
                    me.apply(&mut meta, &attrs, Applied::WithContent)?;
                    spool.keep(&path)?;
                    me.tree().set_meta(&n, meta)?;
                    Ok(Vec::new())
                }))
            }
            // Find [directory, scope, controls, session] -> file.
            17 => {
                let dir = read_handle(r)?;
                let scope = self.scope(version, r)?;
                let controls = read_controls(version, r)?;
                let s = session!();
                let controls = try_!(controls);
                // SDS FS_Find: read access, then a directory, then the scope.
                let d = try_!(self.handle(dir, s, true));
                try_!(self.effective(dir, &d, s, crate::volumes::rights::READ));
                if !self.tree().is_dir(&d) {
                    return Ok(Err(Fail::Handle(HandleProblem::DirectoryRequired)));
                }
                let scope = try_!(scope.map_err(scope_fail));
                let found = try_!(self.select(&d, &scope, s, &[], 1));
                let (n, _) = try_!(found.into_iter().next().ok_or(Fail::Access(AccessProblem::FileNotFound)));
                Done::Return(try_!(self.open_handle(n, s, controls)))
            }
            // List [directory, types, scope, listing, session].
            18 => {
                let dir = read_handle(r)?;
                let types = read_types(r)?;
                let scope = self.scope(version, r)?;
                let sink = r.bulk()?;
                let s = session!();
                // SDS FS_List: read access, the sink, a directory, then the scope.
                let d = try_!(self.handle(dir, s, true));
                try_!(self.effective(dir, &d, s, crate::volumes::rights::READ));
                // A null sink takes nothing, and that is all.
                if sink == Bulk::Null {
                    return Ok(Ok(Done::Return(empty())));
                }
                try_!(immediate(sink));
                if !self.tree().is_dir(&d) {
                    return Ok(Err(Fail::Handle(HandleProblem::DirectoryRequired)));
                }
                let scope = try_!(scope.map_err(scope_fail));
                let mut w = Writer::default();
                let hits = try_!(self.select(&d, &scope, s, &types, scope.limit()));
                {
                    let mut st = self.activity.state.lock().unwrap();
                    for (n, c) in &hits {
                        let id = c.meta.id.unwrap_or_else(|| self.tree().file_id(n));
                        st.ids.insert(id, n.clone());
                    }
                }
                // Each file in a next segment of its own, then an empty
                // last segment (SDS send_attributes, put_last_attribute_sequence).
                for (n, c) in &hits {
                    w.word(0).word(1);
                    write_sequence(&mut w, &self.told(version, s, n, &types, Some(c)));
                }
                w.word(1).word(0);
                Done::Bulk(w.done(), empty())
            }
            // Continue [session] -> continuance.
            19 => {
                session!();
                Done::Return(Writer::default().word(CONTINUANCE).done())
            }
            // UnifyAccessLists [directory, session]: everything under the
            // directory takes its access list from it (SDS FS_UnifyAccessLists).
            20 => {
                let dir = read_handle(r)?;
                let s = session!();
                let d = try_!(self.handle(dir, s, false));
                if !self.tree().is_dir(&d) {
                    return Ok(Err(Fail::Handle(HandleProblem::DirectoryRequired)));
                }
                try_!(self.effective(dir, &d, s, crate::volumes::rights::WRITE));
                try_!(self.unify(&d, s));
                Done::Return(empty())
            }
            // SetService [service, session], up to version 4: once, before any
            // other call (Services 11.2; neither it nor SDS has it in
            // version 4, where Drongo takes it at any time).
            21 if version <= 4 => {
                let service = Name::read(r)?;
                let s = session!();
                if version < 4 && self.settled(s) {
                    return Ok(Err(Fail::ServiceAlreadySet));
                }
                let unknown = if version < 4 { ServiceProblem::ServiceUnknown } else { ServiceProblem::ServiceUnavailable };
                let volume = try_!(self.tree().volume_named(&service.object).ok_or(Fail::Service(unknown)));
                self.set_volume(s, volume);
                Done::Return(empty())
            }
            // RetrieveBytes [file, range, sink, session]: in Filing 4 too
            // (SDS p10.v4 serves 22 and 23), whose end of file is
            // 0x1FFFFFFF where Filing 5's is 0xFFFFFFFF.
            22 if version >= 4 => {
                let h = read_handle(r)?;
                let (first, count) = (r.long()?, r.long()?);
                let sink = r.bulk()?;
                let s = session!();
                let n = try_!(self.handle(h, s, false));
                // SDS FS_RetrieveBytes: the sink before read on the file.
                if sink == Bulk::Null {
                    return Ok(Ok(Done::Return(empty())));
                }
                try_!(immediate(sink));
                try_!(self.effective(h, &n, s, crate::volumes::rights::READ));
                try_!(self.implicit(&[Some(&n)], s, false));
                let path = try_!(self.tree().path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)));
                if path.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
                    return Ok(Err(Fail::Range(Problem::Unreasonable)));
                }
                let path = try_!(self.tree().data_path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)));
                let damaged = |f: Fail| if f == Fail::Access(AccessProblem::FileNotFound) { f } else { Fail::Access(AccessProblem::FileDamaged) };
                let whole = try_!(self.content_source(&n).map_err(damaged));
                // SDS FS_RetrieveBytes: the first byte must be in the file.
                let start = u64::from(first);
                if start >= whole.len() {
                    return Ok(Err(Fail::Range(Problem::Unreasonable)));
                }
                let count = if count == end_of_file(version) { u64::MAX } else { u64::from(count) };
                let text = !self.tree().is_dir(&n) && self.tree().meta(&n).file_type.is_none() && sniff_type(&path) == T_TEXT;
                let part = try_!(FileSource::open_range(&path, start, count, text).map_err(|e| damaged(Fail::from(e))));
                self.mark_read(&n, s);
                Done::File(part)
            }
            // ReplaceBytes [file, range, source, session].
            23 if version >= 4 => {
                let h = read_handle(r)?;
                let (first, _count) = (r.long()?, r.long()?);
                let source = r.bulk()?;
                let s = session!();
                // SDS FS_ReplaceBytes: the source before the handle and
                // write on it.
                if source == Bulk::Null {
                    return Ok(Ok(Done::Return(empty())));
                }
                try_!(immediate(source));
                let n = try_!(self.handle(h, s, false));
                try_!(self.effective(h, &n, s, crate::volumes::rights::WRITE));
                // SDS FS_ReplaceBytes takes only a shared implicit lock.
                try_!(self.implicit(&[Some(&n)], s, false));
                // The bytes go to a spool as they come, then into the file
                // in place: no limit but the disk's.
                let spool = try_!(self.tree().path(&n).and_then(|p| p.parent().map(Path::to_path_buf)).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient)).and_then(|p| Ok(Spool::create(&p)?)));
                Done::Spool(spool, Box::new(move |me: &Service, mut spool: Spool| -> Result<Vec<u8>> {
                    use std::io::{Seek, SeekFrom};
                    spool.close()?;
                    let _held = me.tree().hold_meta(&n);
                    let path = me.tree().data_path(&n).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
                    if me.tree().is_dir(&n) && !path.exists() {
                        std::fs::File::create(&path)?;
                    }
                    let had = path.metadata()?.len();
                    let start = if first == end_of_file(version) { had } else { u64::from(first) };
                    if start > had {
                        return Err(Fail::Range(Problem::Unreasonable));
                    }
                    // SDS FS_ReplaceBytes writes every byte the source
                    // sends, whatever the range's count says.
                    let end = start.saturating_add(spool.len());
                    me.room(&n, end.saturating_sub(had), None)?;
                    let mut from = spool.reopen()?;
                    let mut to = std::fs::OpenOptions::new().write(true).open(&path)?;
                    to.seek(SeekFrom::Start(start))?;
                    std::io::copy(&mut from, &mut to)?;
                    to.sync_all()?;
                    me.tree().change_meta(&n, |meta| me.touch_content(meta, s))?;
                    Ok(Vec::new())
                }))
            }
            _ => Done::NoSuchProcedure,
        }))
    }

    /// The host path of a node, for tests and serialization.
    pub fn host_path(&self, n: &Node) -> Option<PathBuf> {
        self.tree().path(n)
    }
}

/// A byte range's "to the end of the file" in `version`: SDS p10.v4's
/// FS_RetrieveBytes and FS_ReplaceBytes test 0x1FFFFFFF, p10.v5's
/// 0xFFFFFFFF.
fn end_of_file(version: u16) -> u32 {
    if version == 4 { 0x1fff_ffff } else { u32::MAX }
}

/// Attributes as a call of `version` gives them, in the service's (Filing
/// 5's) form. Filing 2 and 3's volumeID and systemElement say nothing of a
/// file (`Service::open_volume` looks at them first).
fn attrs_in(version: u16, attrs: Vec<Attribute>) -> Vec<Attribute> {
    if version <= 4 { attrs.into_iter().filter(|a| version == 4 || !matches!(a.kind, VOLUME_ID | SYSTEM_ELEMENT)).map(from_v4).collect() } else { attrs }
}

/// Those a new file or content comes with: up to Filing 4 a client gives
/// the size in storedSize, in pages, which counts as dataSize where that is
/// not given too (Services 11.2 AttributeConvertImpl 8, for Create, and in
/// Filing 4 Store and Replace). SDS refuses storedSize there.
fn sized(version: u16, procedure: u16, mut attrs: Vec<Attribute>) -> Vec<Attribute> {
    if matches!((version, procedure), (2..=4, 4) | (4, 12 | 14)) {
        if attrs.iter().any(|a| a.kind == DATA_SIZE) {
            attrs.retain(|a| a.kind != STORED_SIZE);
        }
        for a in attrs.iter_mut().filter(|a| a.kind == STORED_SIZE) {
            a.kind = DATA_SIZE;
        }
    }
    attrs
}

/// What a client's attributes come with: new content (Create, Store,
/// Deserialize, Replace) passes isDirectory, dataSize and checksum by
/// (SDS drops dataSize, the size is the content's, and GlobalView clients
/// send it in place of sizeInPages: NSFileCourierClientImpl
/// CorrectSizeInPages); a plain change refuses them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Applied {
    WithContent,
    Change,
}

/// A bulk data source or sink the SDS server takes: immediate only
/// ("bulk data transfert not immediate": TransferError `[aborted]`).
fn immediate(b: Bulk) -> Result<()> {
    match b {
        Bulk::Immediate => Ok(()),
        Bulk::Null | Bulk::Elsewhere => Err(Fail::Transfer(TransferProblem::Aborted)),
    }
}

fn scope_fail(p: ScopeProblem) -> Fail {
    if p.value { Fail::ScopeValue(p.problem, p.kind) } else { Fail::ScopeType(p.problem, p.kind) }
}

#[cfg(test)]
mod tests;
