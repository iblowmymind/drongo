//! The Clearinghouse database: organizations, their domains, and each
//! domain's objects, every object's properties (items, a sequence of
//! words, or groups of names), aliases, access control lists, and the
//! Authentication keys of users and services.
//!
//! It lives in a prefix's `chs/config.db` and changes while the server
//! runs, by Courier calls (Clearinghouse 2, versions 2 and 3, and the ACL
//! program 127) and by the Executive's CHS commands.  Keys are never
//! kept in the clear: a password is turned into its simple key (the
//! hash) and strong key (DES) when it is set, and both are sealed with
//! the prefix's key.
//!
//! Names are three-part, `object:domain:organization`, compared without
//! regard to case; a pattern's `*` matches any run of characters, in the
//! object part only.  An empty domain or organization means the default
//! (the server's).

pub mod compare;
pub mod crypto;
pub mod search;
pub mod stored;
pub mod system;
pub mod workstation;

use crate::prefix::secret::Sealer;
use crate::prefix::Db;
use crate::xns::xchar::equivalent;
pub use crate::xns::xchar::matches;
use rusqlite::{params, OptionalExtension};
use std::sync::Arc;

/// Bytes of each part of a name (Clearinghouse2.cr).
pub const MAX_ORGANIZATION: usize = 20;
pub const MAX_DOMAIN: usize = 20;
pub const MAX_OBJECT: usize = 40;
/// An object's property limit and an item's word limit.
pub const MAX_PROPERTIES: usize = 250;
pub const MAX_ITEM_WORDS: usize = 500;

/// Properties (CHEntries0.cr) the database itself uses.
pub mod property {
    pub const ALL: u32 = 0;
    /// An alias's object and an object's aliases, kept by Services as
    /// properties and by Drongo as rows of their own.
    pub const ALIASES: u32 = 1;
    pub const ALIAS_OF: u32 = 2;
    pub const MEMBERS: u32 = 3;
    pub const ADDRESS_LIST: u32 = 4;
    pub const AUTH_KEYS: u32 = 6;
    pub const AUTHENTICATION_LEVEL: u32 = 8;
    pub const MAILBOXES: u32 = 31;
    /// A group's moderators, a group: SDS 14's Mail Service expands a
    /// moderated group only for mail from one of them
    /// (`MSQueueReaderImpl.ProcessModerateDL`).
    pub const MODERATORS: u32 = 32;
    pub const FILE_SERVICE: u32 = 10000;
    pub const PRINT_SERVICE: u32 = 10001;
    pub const INTERNETWORK_ROUTING_SERVICE: u32 = 10002;
    pub const USER: u32 = 10003;
    pub const MAIL_SERVICE: u32 = 10004;
    pub const WORKSTATION: u32 = 10005;
    pub const EXTERNAL_COMMUNICATIONS_SERVICE: u32 = 10006;
    pub const RS232C_PORT: u32 = 10007;
    pub const INTERACTIVE_TERMINAL_SERVICE: u32 = 10008;
    pub const GATEWAY_SERVICE: u32 = 10009;
    pub const IBM3270_HOST: u32 = 10010;
    pub const MAIL_GATEWAY: u32 = 10011;
    pub const SIEMENS_9750_HOST: u32 = 10012;
    pub const ADOBE_SERVICE: u32 = 10013;
    pub const LIBRARIAN_SERVICE: u32 = 10014;
    pub const REMOTE_BATCH_SERVICE: u32 = 10017;
    pub const NETWORK: u32 = 10018;
    pub const COMMUNICATIONS_INTERFACE_UNIT: u32 = 10020;
    pub const CLEARINGHOUSE_SERVICE: u32 = 10021;
    pub const USER_GROUP: u32 = 10022;
    pub const AUTHENTICATION_SERVICE: u32 = 10016;
    pub const USER_DATA: u32 = 20000;
    pub const RS232C_DATA: u32 = 20001;
    /// Of a foreign mail domain's entry (`mail::gateway::registration`):
    /// the Mail Services that are gateways to it, and its own name.
    pub const FOREIGN_DOMAIN_GATEWAYS: u32 = 20006;
    pub const FOREIGN_DOMAIN_NAME: u32 = 20007;
    pub const IBM3270_HOST_DATA: u32 = 20002;
    pub const SIEMENS_9750_HOST_DATA: u32 = 20003;
    /// The later host families' types (FujiHostSvcUserInterfaceImpl
    /// passes 0x272D-0x2730 to UpdateCH): a host is registered with its
    /// family's type holding its description, as ibm3270Host is.  No
    /// CHEntries file names them.
    pub const FUJITSU_6650_HOST: u32 = 10029;
    pub const HITACHI_560_HOST: u32 = 10030;
    pub const NEC_6300_HOST: u32 = 10031;
    pub const UNIVAC_50_HOST: u32 = 10032;
    /// A TCP-IP service: VP TCP 2.0.7 lists the objects that have it in
    /// the Directory's TCP-IP Services divider.  No CHEntries file names
    /// it.
    pub const TCP_IP_SERVICE: u32 = 10041;
    /// Those hosts' controllers, in ibm3270HostData's layout
    /// (FujiHostSvcUtilitiesImpl entries 11 and 13 write property 60 with
    /// `CHEntries[7]`).  No CHEntries file names it.
    pub const FUJI_HOST_DATA: u32 = 60;
    pub const ASSOCIATED_WORKSTATION: u32 = 30005;
    pub const USER_PASSWORD: u32 = 20101;
    /// The name of the RS-232-C port an IBM 3270 host is reached through.
    pub const IBM3270_HOST_BACK: u32 = 20103;
    /// Services with no CHEntries name; Services 11.2's Clearinghouse
    /// lists, shows and names them by these (`ChSvcTop`'s commands,
    /// `ChSvcUtilities` entry 12).
    pub const TELETEX_GATEWAY_SERVICE: u32 = 10015;
    pub const BOOT_SERVICE: u32 = 10026;
    /// A database of the Librarian Service, and one of the Adobe Service
    /// (what Register Database and Register System pass `AccessCHImpl`).
    pub const LIBRARIAN_DATABASE: u32 = 10025;
    pub const ADOBE_DATABASE: u32 = 10027;
    pub const OUTPUT_SERVICE: u32 = 10028;
    pub const PASSTHRU_PRINT_SERVICE: u32 = 10034;
    pub const COMMUNICATIONS_MONITORING_SERVICE: u32 = 10035;
    pub const DATA_BASE_SERVICE: u32 = 10036;
    /// A Services server itself: Services 11.2 registers every server
    /// with it (SelfRegImpl, called from NSNameImpl with 10024), and
    /// GlobalView's Remote System Administration lists the objects that
    /// have it in a domain's Network Management divider
    /// (SetUpRSADivider). No CHEntries file names it.
    pub const SERVER: u32 = 10024;
    /// Every object a Services server registers for itself carries this,
    /// with the String "SalientServer" (SDS 14 SE Core SelfRegImpl,
    /// AddSalientServer); Remote System Administration asks for it
    /// beside each Network Management divider's property.
    pub const SALIENT_SERVER: u32 = 10066;
    /// A print service's extended support ("PS ES PID"): GlobalView's
    /// Printer Registration Tool sets it (`PrinterRegCommandsImpl`, GVX 1.0
    /// and 2.1, adds it after the address list) and Remote Printing's
    /// back end reads it to know a printer with color or extended
    /// capabilities.  One word: 0 extended, 1 color, 2 both.  No CHEntries
    /// file names it; SDS 12 and 14's Print Service never set it.
    pub const PRINT_SERVICE_EXTENDED_SUPPORT: u32 = 20037;
    /// Its value for a printer with color.
    pub const EXTENDED_SUPPORT_COLOR: u16 = 1;
    /// The workarounds a machine needs (`workstation::Workaround`): a
    /// sequence of names.  Drongo's own, far from every number Xerox gave
    /// out, so that clients pass over it as any they don't know.
    pub const WORKAROUNDS: u32 = 0x4452_0001;
    /// How far a machine's clock is from the server's
    /// (`workstation::Clock`), beside the workaround that turns it on.
    pub const CLOCK_OFFSET: u32 = 0x4452_0002;

    /// The number a property had before Services 10 renumbered the
    /// service types, as the new number.  A Services Clearinghouse still
    /// takes the old numbers from older clients: SDS 14 GVDS
    /// `CHEntryConvertImpl.OldToNewPropertyID`, used by the dispatcher
    /// for ListObjects and RetrieveItem.
    pub fn renumbered(old: u32) -> Option<u32> {
        Some(match old {
            10 => FILE_SERVICE,
            11 => PRINT_SERVICE,
            12 => INTERNETWORK_ROUTING_SERVICE,
            14 => USER,
            15 => MAIL_SERVICE,
            17 => WORKSTATION,
            20 => EXTERNAL_COMMUNICATIONS_SERVICE,
            23 => INTERACTIVE_TERMINAL_SERVICE,
            24 => GATEWAY_SERVICE,
            25 => CLEARINGHOUSE_SERVICE,
            27 => RS232C_PORT,
            28 => COMMUNICATIONS_INTERFACE_UNIT,
            30 => MAILBOXES,
            54 => IBM3270_HOST,
            _ => return None,
        })
    }
}

/// A string as an item holds it (Courier: its length, then its bytes, one
/// for each character as `courier::Reader::string` reads them).
pub fn string_item(s: &str) -> Vec<u16> {
    let b: Vec<u8> = s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
    let mut w = vec![b.len() as u16];
    w.extend(b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])));
    w
}

/// The string an item holds, if it is one.
pub fn item_string(w: &[u16]) -> Option<String> {
    let n = usize::from(*w.first()?);
    let bytes: Vec<u8> = w[1..].iter().flat_map(|x| x.to_be_bytes()).collect();
    bytes.get(..n).map(|b| b.iter().map(|&c| char::from(c)).collect())
}

/// A name as an item holds it (three strings: organization, domain, object).
pub fn name_item(n: &Name) -> Vec<u16> {
    let mut w = string_item(&n.organization);
    w.extend(string_item(&n.domain));
    w.extend(string_item(&n.object));
    w
}

/// The name an item holds (`name_item`), if it is one.
pub fn item_name(w: &[u16]) -> Option<Name> {
    let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_be_bytes()).collect();
    Name::read(&mut crate::xns::courier::Reader::new(&bytes)).ok()
}

/// A three-part name.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name {
    pub organization: String,
    pub domain: String,
    pub object: String,
}

impl Name {
    pub fn new(object: &str, domain: &str, organization: &str) -> Name {
        Name { organization: organization.into(), domain: domain.into(), object: object.into() }
    }

    /// `object:domain:organization`, with missing parts from `default`.
    pub fn parse(s: &str, default: &Name) -> Name {
        let mut p = s.splitn(3, ':').map(str::trim);
        let object = p.next().unwrap_or("").to_string();
        let domain = p.next().filter(|d| !d.is_empty()).unwrap_or(&default.domain).to_string();
        let organization = p.next().filter(|o| !o.is_empty()).unwrap_or(&default.organization).to_string();
        Name { organization, domain, object }
    }

    /// Whether a part is longer than any name's in a Clearinghouse.
    pub fn too_long(&self) -> bool {
        [(&self.organization, MAX_ORGANIZATION), (&self.domain, MAX_DOMAIN), (&self.object, MAX_OBJECT)].iter().any(|(part, max)| part.chars().count() > *max)
    }

    pub fn same(&self, o: &Name) -> bool {
        equivalent(&self.organization, &o.organization) && equivalent(&self.domain, &o.domain) && equivalent(&self.object, &o.object)
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.object, self.domain, self.organization)
    }
}

/// The rights an access list gives someone (`volumes::rights` bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Granted {
    pub rights: u8,
    /// Those it may give as well, by a group that could not be looked into.
    pub doubtful: u8,
}

/// Whether a member pattern (which may have `*` in any part) covers a name.
pub fn covers(pattern: &Name, n: &Name) -> bool {
    matches(&pattern.organization, &n.organization) && matches(&pattern.domain, &n.domain) && matches(&pattern.object, &n.object)
}

/// Which argument a problem concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    First = 1,
    Second = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentProblem {
    IllegalProperty = 10,
    IllegalOrganizationName = 11,
    IllegalDomainName = 12,
    IllegalObjectName = 13,
    NoSuchOrganization = 14,
    NoSuchDomain = 15,
    NoSuchObject = 16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyProblem {
    Missing = 20,
    WrongType = 21,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateProblem {
    NoChange = 30,
    OutOfDate = 31,
    ObjectOverflow = 32,
    DatabaseOverflow = 33,
}

/// Why a Clearinghouse operation failed, as its remote errors say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Argument(ArgumentProblem, Which),
    Property(PropertyProblem, Name),
    Update { problem: UpdateProblem, found: bool, which: Which, name: Name },
    /// CallError accessRightsInsufficient.
    Access,
    /// CallError other: the database failed.
    Other(String),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        Error::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A property's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Item(Vec<u16>),
    Group(Vec<Name>),
}

/// The access control lists (CHACLOps1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessList {
    Read = 0,
    Administrators = 2,
    SelfControl = 3,
}

impl AccessList {
    pub fn from_word(w: u16) -> Option<AccessList> {
        match w {
            0 => Some(AccessList::Read),
            2 => Some(AccessList::Administrators),
            3 => Some(AccessList::SelfControl),
            _ => None,
        }
    }
}

/// A part of a name with its letters small, as `Scope::key` has it: a
/// character for each code.
fn small(s: &str) -> String {
    crate::xns::xchar::folded(s).map(|c| char::from_u32(u32::from(c)).unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// What an access list belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Organization(String),
    Domain(String, String),
    /// A property of an object (by its distinguished name).
    Property(Name, u32),
}

impl Scope {
    fn key(&self) -> String {
        match self {
            Scope::Organization(o) => format!("O:{}", small(o)),
            Scope::Domain(o, d) => format!("D:{}:{}", small(o), small(d)),
            Scope::Property(n, p) => format!("P:{}:{}:{}:{p}", small(&n.organization), small(&n.domain), small(&n.object)),
        }
    }
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS organizations (
    name TEXT PRIMARY KEY COLLATE XEROX
);
CREATE TABLE IF NOT EXISTS domains (
    organization TEXT NOT NULL COLLATE XEROX,
    name TEXT NOT NULL COLLATE XEROX,
    PRIMARY KEY (organization, name)
);
CREATE TABLE IF NOT EXISTS objects (
    id INTEGER PRIMARY KEY,
    organization TEXT NOT NULL COLLATE XEROX,
    domain TEXT NOT NULL COLLATE XEROX,
    name TEXT NOT NULL COLLATE XEROX,
    alias_of INTEGER REFERENCES objects(id) ON DELETE CASCADE,
    UNIQUE (organization, domain, name)
);
CREATE TABLE IF NOT EXISTS properties (
    object INTEGER NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    property INTEGER NOT NULL,
    item BLOB,
    PRIMARY KEY (object, property)
);
CREATE TABLE IF NOT EXISTS members (
    object INTEGER NOT NULL,
    property INTEGER NOT NULL,
    organization TEXT NOT NULL COLLATE XEROX,
    domain TEXT NOT NULL COLLATE XEROX,
    name TEXT NOT NULL COLLATE XEROX,
    PRIMARY KEY (object, property, organization, domain, name),
    FOREIGN KEY (object, property) REFERENCES properties(object, property) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS acl (
    scope TEXT NOT NULL,
    list INTEGER NOT NULL,
    organization TEXT NOT NULL COLLATE XEROX,
    domain TEXT NOT NULL COLLATE XEROX,
    name TEXT NOT NULL COLLATE XEROX,
    PRIMARY KEY (scope, list, organization, domain, name)
);
CREATE TABLE IF NOT EXISTS keys (
    object INTEGER PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
    simple BLOB,
    strong BLOB,
    grapevine BLOB
);
CREATE INDEX IF NOT EXISTS objects_by_alias ON objects (alias_of);
CREATE INDEX IF NOT EXISTS properties_by_property ON properties (property);
";

fn item_blob(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_be_bytes()).collect()
}

fn blob_item(b: &[u8]) -> Vec<u16> {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// A part of a name that is to be created: not empty, not too long, and
/// no `*` (that makes a pattern). Nothing else is refused: the SDS 14
/// Clearinghouse stub's `CheckName` and `CheckString` look only at the
/// length and the `*`, so "Smith, John" is a name.
fn check_part(s: &str, max: usize, problem: ArgumentProblem, which: Which) -> Result<()> {
    if s.is_empty() || s.len() > max || s.contains('*') {
        return Err(Error::Argument(problem, which));
    }
    Ok(())
}

pub fn check_name(n: &Name, which: Which) -> Result<()> {
    check_part(&n.organization, MAX_ORGANIZATION, ArgumentProblem::IllegalOrganizationName, which)?;
    check_part(&n.domain, MAX_DOMAIN, ArgumentProblem::IllegalDomainName, which)?;
    check_part(&n.object, MAX_OBJECT, ArgumentProblem::IllegalObjectName, which)
}

/// A name with a legal organization and domain; its object part may hold
/// `*` (`CheckName` as the reads and the member arguments call it).
fn check_pattern(n: &Name, which: Which) -> Result<()> {
    check_part(&n.organization, MAX_ORGANIZATION, ArgumentProblem::IllegalOrganizationName, which)?;
    check_part(&n.domain, MAX_DOMAIN, ArgumentProblem::IllegalDomainName, which)?;
    check_part(&n.object.replace('*', "?"), MAX_OBJECT, ArgumentProblem::IllegalObjectName, which)
}

/// A member of a group or access list: `*` may stand in any part.
pub fn check_member(n: &Name) -> Result<()> {
    let open = |s: &str| s.replace('*', "?");
    check_pattern(&Name::new(&open(&n.object), &open(&n.domain), &open(&n.organization)), Which::Second)
}

/// A property an update may name: not "all" (0) nor all-ones, which
/// Services 11.2 refuses as illegalProperty of the first property
/// argument before it looks the object up (CHADC).
pub fn check_update_property(prop: u32) -> Result<()> {
    if prop == property::ALL || prop == u32::MAX {
        return Err(Error::Argument(ArgumentProblem::IllegalProperty, Which::First));
    }
    Ok(())
}

/// ChangeItem and DeleteProperty refuse the alias properties as CallError
/// other (SDS 14 `CHADCImpl`).
pub fn check_changeable(prop: u32) -> Result<()> {
    match prop {
        property::ALIASES | property::ALIAS_OF => Err(Error::Other("aliases are changed as objects".into())),
        _ => check_update_property(prop),
    }
}

/// The Clearinghouse database.
pub struct Database {
    db: Db,
    sealer: Arc<Sealer>,
    /// The server's domain and organization, for names that leave them out.
    pub default: Name,
}

/// An object found: its row and distinguished name.
#[derive(Clone, Debug)]
struct Found {
    id: i64,
    name: Name,
}

impl Database {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(path: &std::path::Path, sealer: Arc<Sealer>, default: Name) -> std::result::Result<Database, crate::prefix::Error> {
        Ok(Database { db: Db::open(path, &format!("{SCHEMA}{}", system::schema()))?, sealer, default })
    }

    pub fn memory(default: Name) -> Database {
        let key = crate::prefix::secret::random::<32>().unwrap_or([7; 32]);
        Database { db: Db::memory(&format!("{SCHEMA}{}", system::schema())).expect("in-memory database"), sealer: Arc::new(Sealer::from_key(key)), default }
    }

    /// Write the whole database to `path` (a new file), as Backup does.
    pub fn backup_to(&self, path: &std::path::Path) -> std::result::Result<(), crate::prefix::Error> {
        self.db.copy_to(path)
    }

    /// Replace every entry with those of the database at `path` (one
    /// Backup wrote), as Restore does; nothing changes if it cannot be
    /// read.  Secrets stay sealed with the prefix key they were sealed
    /// with, so a backup restores whole only into the prefix it came from.
    pub fn restore_from(&self, path: &std::path::Path) -> std::result::Result<(), crate::prefix::Error> {
        let mut c = self.db.lock();
        c.execute("ATTACH DATABASE ?1 AS backup", [path.to_string_lossy()])?;
        let r = (|| -> rusqlite::Result<()> {
            let t = c.transaction()?;
            for table in ["members", "acl", "keys", "properties", "objects", "domains", "organizations"] {
                t.execute(&format!("DELETE FROM main.{table}"), [])?;
            }
            for table in ["organizations", "domains", "objects", "properties", "members", "acl", "keys"] {
                t.execute(&format!("INSERT INTO main.{table} SELECT * FROM backup.{table}"), [])?;
            }
            // Its rows are as old as they were when it was written, so what
            // the other servers have changed since comes back from them.
            t.execute("DELETE FROM main.stamps WHERE kind <> 's'", [])?;
            t.execute("INSERT INTO main.stamps SELECT * FROM backup.stamps WHERE kind <> 's'", [])?;
            t.execute("DELETE FROM main.seen", [])?;
            t.execute("UPDATE main.system SET copy = random(), serial = MAX(serial, (SELECT MAX(serial) FROM main.stamps))", [])?;
            t.commit()
        })();
        let _ = c.execute("DETACH DATABASE backup", []);
        r?;
        Ok(())
    }

    /// A name as given, empty domain and organization made the default's.
    pub fn complete(&self, n: &Name) -> Name {
        Name {
            organization: if n.organization.is_empty() { self.default.organization.clone() } else { n.organization.clone() },
            domain: if n.domain.is_empty() { self.default.domain.clone() } else { n.domain.clone() },
            object: n.object.clone(),
        }
    }

    // --- Organizations and domains ---

    pub fn create_organization(&self, org: &str) -> Result<bool> {
        check_part(org, MAX_ORGANIZATION, ArgumentProblem::IllegalOrganizationName, Which::First)?;
        Ok(self.db.lock().execute("INSERT OR IGNORE INTO organizations (name) VALUES (?1)", params![org])? > 0)
    }

    /// Take away an organization that has no domain; one that has any stays.
    pub fn delete_empty_organization(&self, org: &str) -> Result<()> {
        let c = self.db.lock();
        let gone = c.execute("DELETE FROM organizations WHERE name = ?1 AND NOT EXISTS (SELECT 1 FROM domains WHERE organization = ?1)", params![org])?;
        if gone > 0 {
            c.execute("DELETE FROM acl WHERE scope = ?1", params![Scope::Organization(org.into()).key()])?;
        }
        Ok(())
    }

    pub fn create_domain(&self, org: &str, domain: &str) -> Result<bool> {
        check_part(domain, MAX_DOMAIN, ArgumentProblem::IllegalDomainName, Which::First)?;
        if !self.organization_exists(org) {
            return Err(Error::Argument(ArgumentProblem::NoSuchOrganization, Which::First));
        }
        Ok(self.db.lock().execute("INSERT OR IGNORE INTO domains (organization, name) VALUES (?1, ?2)", params![org, domain])? > 0)
    }

    /// Delete a domain and everything in it; the organization too if it
    /// was its last.
    pub fn delete_domain(&self, org: &str, domain: &str) -> Result<()> {
        if !self.domain_exists(org, domain) {
            return Err(Error::Argument(ArgumentProblem::NoSuchDomain, Which::First));
        }
        let mut c = self.db.lock();
        let t = c.transaction()?;
        t.execute("DELETE FROM objects WHERE organization = ?1 AND domain = ?2", params![org, domain])?;
        t.execute("DELETE FROM domains WHERE organization = ?1 AND name = ?2", params![org, domain])?;
        t.execute("DELETE FROM acl WHERE scope = ?1", params![Scope::Domain(org.into(), domain.into()).key()])?;
        // The access lists of its objects' properties go too, or a group
        // made later under the same name would have the old administrators.
        t.execute("DELETE FROM acl WHERE substr(scope, 1, length(?1)) = ?1", params![format!("P:{}:{}:", small(org), small(domain))])?;
        t.commit()?;
        drop(c);
        self.delete_empty_organization(org)
    }

    pub fn organization_exists(&self, org: &str) -> bool {
        self.db.lock().query_row("SELECT 1 FROM organizations WHERE name = ?1", params![org], |_| Ok(())).optional().ok().flatten().is_some()
    }

    pub fn domain_exists(&self, org: &str, domain: &str) -> bool {
        self.db.lock().query_row("SELECT 1 FROM domains WHERE organization = ?1 AND name = ?2", params![org, domain], |_| Ok(())).optional().ok().flatten().is_some()
    }

    pub fn organizations(&self, pattern: &str) -> Result<Vec<String>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name FROM organizations ORDER BY name COLLATE XEROX")?;
        let all: Vec<String> = q.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(all.into_iter().filter(|o| matches(pattern, o)).collect())
    }

    /// Domains matching `pattern` (wildcards in the domain only) of `org`
    /// (empty: the default's).
    pub fn domains(&self, org: &str, pattern: &str) -> Result<Vec<(String, String)>> {
        let org = if org.is_empty() { self.default.organization.clone() } else { org.to_string() };
        check_part(&org, MAX_ORGANIZATION, ArgumentProblem::IllegalOrganizationName, Which::First)?;
        if !self.organization_exists(&org) {
            return Err(Error::Argument(ArgumentProblem::NoSuchOrganization, Which::First));
        }
        let c = self.db.lock();
        let mut q = c.prepare("SELECT organization, name FROM domains WHERE organization = ?1 ORDER BY name COLLATE XEROX")?;
        let all: Vec<(String, String)> = q.query_map(params![org], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(all.into_iter().filter(|(_, d)| matches(pattern, d)).collect())
    }

    /// Every domain this database holds (ListDomainsServed).
    pub fn all_domains(&self) -> Result<Vec<(String, String)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT organization, name FROM domains ORDER BY organization COLLATE XEROX, name COLLATE XEROX")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The domain of a name must exist (wildcards are not allowed there).
    fn check_domain(&self, n: &Name, which: Which) -> Result<()> {
        check_pattern(n, which)?;
        if !self.organization_exists(&n.organization) {
            return Err(Error::Argument(ArgumentProblem::NoSuchOrganization, which));
        }
        if !self.domain_exists(&n.organization, &n.domain) {
            return Err(Error::Argument(ArgumentProblem::NoSuchDomain, which));
        }
        Ok(())
    }

    // --- Objects and aliases ---

    fn rows(&self, n: &Name) -> Result<Vec<(i64, String, Option<i64>)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT id, name, alias_of FROM objects WHERE organization = ?1 AND domain = ?2 ORDER BY name COLLATE XEROX")?;
        let v = q.query_map(params![n.organization, n.domain], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    fn name_of(&self, id: i64) -> Result<Name> {
        Ok(self.db.lock().query_row("SELECT organization, domain, name FROM objects WHERE id = ?1", params![id], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?)
    }

    /// The first object (or alias, followed) a pattern names, with every
    /// part of its name as the object has it, not as the caller wrote it
    /// (SDS 14 `CHReaderImpl.ReadNameFromObject`).
    fn find(&self, pattern: &Name, which: Which) -> Result<Found> {
        let p = self.complete(pattern);
        self.check_domain(&p, which)?;
        let hit = self.rows(&p)?.into_iter().find(|(_, n, _)| matches(&p.object, n));
        match hit {
            Some((id, _, alias_of)) => {
                let id = alias_of.unwrap_or(id);
                Ok(Found { id, name: self.name_of(id)? })
            }
            None => Err(Error::Argument(ArgumentProblem::NoSuchObject, which)),
        }
    }

    /// The object a literal name (or alias) names.
    fn exact(&self, name: &Name, which: Which) -> Result<Found> {
        if name.object.contains('*') {
            return Err(Error::Argument(ArgumentProblem::IllegalObjectName, which));
        }
        self.find(name, which)
    }

    /// The checks an update makes before the caller's access rights, as
    /// Services 11.2 makes them (CHADC): the name must name an object.
    pub fn target(&self, name: &Name) -> Result<Name> {
        Ok(self.exact(name, Which::First)?.name)
    }

    /// CreateObject's checks before access rights: a legal name in a
    /// domain that exists, naming nothing yet.
    pub fn creatable(&self, name: &Name) -> Result<()> {
        let n = self.complete(name);
        check_name(&n, Which::First)?;
        self.check_domain(&n, Which::First)?;
        match self.find(&n, Which::First) {
            Ok(f) => Err(Error::Update { problem: UpdateProblem::NoChange, found: true, which: Which::First, name: f.name }),
            Err(_) => Ok(()),
        }
    }

    /// CreateAlias's checks before access rights.
    pub fn alias_creatable(&self, alias: &Name, same_as: &Name) -> Result<()> {
        // SDS 14 `CHADCImpl.AddAlias` calls the object the first name and
        // the alias the second, whatever their order in the call.
        let a = self.complete(alias);
        check_name(&self.complete(same_as), Which::First)?;
        check_name(&a, Which::Second)?;
        self.exact(same_as, Which::First)?;
        self.check_domain(&a, Which::Second)?;
        match self.find(&a, Which::Second) {
            Ok(f) => Err(Error::Update { problem: UpdateProblem::NoChange, found: true, which: Which::Second, name: f.name }),
            Err(_) => Ok(()),
        }
    }

    pub fn lookup(&self, pattern: &Name) -> Result<Name> {
        Ok(self.find(pattern, Which::First)?.name)
    }

    pub fn create_object(&self, name: &Name) -> Result<Name> {
        let n = self.complete(name);
        self.creatable(&n)?;
        self.db.lock().execute("INSERT INTO objects (organization, domain, name) VALUES (?1, ?2, ?3)", params![n.organization, n.domain, n.object])?;
        Ok(n)
    }

    pub fn delete_object(&self, name: &Name) -> Result<Name> {
        let f = self.exact(name, Which::First)?;
        let mut c = self.db.lock();
        let t = c.transaction()?;
        t.execute("DELETE FROM objects WHERE id = ?1 OR alias_of = ?1", params![f.id])?;
        t.execute("DELETE FROM acl WHERE substr(scope, 1, length(?1)) = ?1", params![format!("P:{}:{}:{}:", small(&f.name.organization), small(&f.name.domain), small(&f.name.object))])?;
        t.commit()?;
        drop(c);
        if self.servers().iter().any(|m| m.name.same(&f.name)) {
            self.forget_server(&f.name)?;
        }
        Ok(f.name)
    }

    /// Object names (not aliases) matching a pattern that have `property`
    /// (or any, for ALL).
    pub fn list_objects(&self, pattern: &Name, prop: u32) -> Result<Vec<String>> {
        let p = self.complete(pattern);
        self.check_domain(&p, Which::First)?;
        let c = self.db.lock();
        let sql = if prop == property::ALL {
            "SELECT name FROM objects o WHERE organization = ?1 AND domain = ?2 AND alias_of IS NULL AND ?3 = ?3 ORDER BY name COLLATE XEROX"
        } else {
            "SELECT name FROM objects o WHERE organization = ?1 AND domain = ?2 AND alias_of IS NULL AND EXISTS (SELECT 1 FROM properties p WHERE p.object = o.id AND p.property = ?3) ORDER BY name COLLATE XEROX"
        };
        let mut q = c.prepare(sql)?;
        let all: Vec<String> = q.query_map(params![p.organization, p.domain, prop], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(all.into_iter().filter(|n| matches(&p.object, n)).collect())
    }

    pub fn create_alias(&self, alias: &Name, same_as: &Name) -> Result<Name> {
        let a = self.complete(alias);
        self.alias_creatable(&a, same_as)?;
        let target = self.exact(same_as, Which::First)?;
        self.db.lock().execute("INSERT INTO objects (organization, domain, name, alias_of) VALUES (?1, ?2, ?3, ?4)", params![a.organization, a.domain, a.object, target.id])?;
        Ok(target.name)
    }

    /// The alias row a name names and the object it stands for.
    fn alias_row(&self, alias: &Name) -> Result<(i64, Name)> {
        let a = self.complete(alias);
        self.check_domain(&a, Which::First)?;
        let row = self.rows(&a)?.into_iter().find(|(_, n, t)| equivalent(n, &a.object) && t.is_some());
        let Some((id, _, Some(target))) = row else { return Err(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)) };
        Ok((id, self.name_of(target)?))
    }

    /// The object an alias stands for.
    pub fn alias_target(&self, alias: &Name) -> Result<Name> {
        Ok(self.alias_row(alias)?.1)
    }

    /// DeleteAlias's checks before access rights: a legal name in a domain
    /// that exists.
    pub fn alias_deletable(&self, alias: &Name) -> Result<()> {
        let a = self.complete(alias);
        check_name(&a, Which::First)?;
        self.check_domain(&a, Which::First)
    }

    pub fn delete_alias(&self, alias: &Name) -> Result<Name> {
        let (id, name) = self.alias_row(alias)?;
        self.db.lock().execute("DELETE FROM objects WHERE id = ?1", params![id])?;
        Ok(name)
    }

    /// Aliases matching a pattern.
    pub fn list_aliases(&self, pattern: &Name) -> Result<Vec<String>> {
        let p = self.complete(pattern);
        self.check_domain(&p, Which::First)?;
        Ok(self.rows(&p)?.into_iter().filter(|(_, n, t)| t.is_some() && matches(&p.object, n)).map(|(_, n, _)| n).collect())
    }

    /// The object a pattern names and its aliases.
    pub fn aliases_of(&self, pattern: &Name) -> Result<(Name, Vec<Name>)> {
        let f = self.find(pattern, Which::First)?;
        let c = self.db.lock();
        let mut q = c.prepare("SELECT organization, domain, name FROM objects WHERE alias_of = ?1 ORDER BY name COLLATE XEROX")?;
        let v = q.query_map(params![f.id], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok((f.name, v))
    }

    // --- Properties ---

    pub fn properties(&self, pattern: &Name) -> Result<(Name, Vec<u32>)> {
        let f = self.find(pattern, Which::First)?;
        let c = self.db.lock();
        let mut q = c.prepare("SELECT property FROM properties WHERE object = ?1 ORDER BY property")?;
        let v = q.query_map(params![f.id], |r| r.get::<_, i64>(0).map(|p| p as u32))?.collect::<std::result::Result<_, _>>()?;
        Ok((f.name, v))
    }

    fn value_of(&self, f: &Found, prop: u32) -> Result<Value> {
        if prop == property::ALL {
            return Err(Error::Argument(ArgumentProblem::IllegalProperty, Which::Second));
        }
        let c = self.db.lock();
        let row: Option<Option<Vec<u8>>> = c.query_row("SELECT item FROM properties WHERE object = ?1 AND property = ?2", params![f.id, prop], |r| r.get(0)).optional()?;
        match row {
            None => Err(Error::Property(PropertyProblem::Missing, f.name.clone())),
            Some(Some(item)) => Ok(Value::Item(blob_item(&item))),
            Some(None) => {
                let mut q = c.prepare("SELECT organization, domain, name FROM members WHERE object = ?1 AND property = ?2 ORDER BY organization COLLATE XEROX, domain COLLATE XEROX, name COLLATE XEROX")?;
                let v = q.query_map(params![f.id, prop], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
                Ok(Value::Group(v))
            }
        }
    }

    /// The object a pattern names for reading `prop`: the first match that
    /// has the property, then the first alias whose object has it, or the
    /// first match of all when none has (SDS 14 `CHReaderImpl.Lookup`,
    /// `GotATypeHit`, `GotAnAliasHit`).
    fn find_with(&self, pattern: &Name, prop: u32) -> Result<Found> {
        let first = self.find(pattern, Which::First)?;
        if !pattern.object.contains('*') {
            return Ok(first);
        }
        let p = self.complete(pattern);
        if let Some(object) = self.list_objects(pattern, prop)?.into_iter().next() {
            return self.find(&Name { object, ..p }, Which::First);
        }
        for alias in self.list_aliases(pattern)? {
            let f = self.find(&Name { object: alias, ..p.clone() }, Which::First)?;
            if self.value_of(&f, prop).is_ok() {
                return Ok(f);
            }
        }
        Ok(first)
    }

    pub fn retrieve_item(&self, pattern: &Name, prop: u32) -> Result<(Name, Vec<u16>)> {
        let f = self.find_with(pattern, prop)?;
        match self.value_of(&f, prop)? {
            Value::Item(w) => Ok((f.name, w)),
            Value::Group(_) => Err(Error::Property(PropertyProblem::WrongType, f.name)),
        }
    }

    pub fn retrieve_members(&self, pattern: &Name, prop: u32) -> Result<(Name, Vec<Name>)> {
        let f = self.find_with(pattern, prop)?;
        match self.value_of(&f, prop)? {
            Value::Group(m) => Ok((f.name, m)),
            Value::Item(_) => Err(Error::Property(PropertyProblem::WrongType, f.name)),
        }
    }

    /// The checks before access rights of an update that adds `prop`: the
    /// object is there and has no such property yet.
    pub fn property_creatable(&self, name: &Name, prop: u32) -> Result<()> {
        check_update_property(prop)?;
        let f = self.exact(name, Which::First)?;
        self.check_new_property(&f, prop)
    }

    /// The checks before access rights of an update to `prop`: the object
    /// is there and has it.
    pub fn property_target(&self, name: &Name, prop: u32) -> Result<()> {
        check_update_property(prop)?;
        let f = self.exact(name, Which::First)?;
        self.value_of(&f, prop).map(drop)
    }

    fn check_new_property(&self, f: &Found, prop: u32) -> Result<()> {
        check_update_property(prop)?;
        if matches!(prop, property::ALIASES | property::ALIAS_OF | property::AUTH_KEYS) {
            return Err(Error::Argument(ArgumentProblem::IllegalProperty, Which::First));
        }
        let c = self.db.lock();
        let exists = c.query_row("SELECT 1 FROM properties WHERE object = ?1 AND property = ?2", params![f.id, prop], |_| Ok(())).optional()?.is_some();
        if exists {
            return Err(Error::Update { problem: UpdateProblem::NoChange, found: true, which: Which::First, name: f.name.clone() });
        }
        let n: i64 = c.query_row("SELECT COUNT(*) FROM properties WHERE object = ?1", params![f.id], |r| r.get(0))?;
        if n as usize >= MAX_PROPERTIES {
            return Err(Error::Update { problem: UpdateProblem::ObjectOverflow, found: false, which: Which::First, name: f.name.clone() });
        }
        Ok(())
    }

    pub fn add_item(&self, name: &Name, prop: u32, item: &[u16]) -> Result<Name> {
        let f = self.exact(name, Which::First)?;
        self.check_new_property(&f, prop)?;
        if item.len() > MAX_ITEM_WORDS {
            return Err(Error::Update { problem: UpdateProblem::ObjectOverflow, found: false, which: Which::Second, name: f.name });
        }
        self.db.lock().execute("INSERT INTO properties (object, property, item) VALUES (?1, ?2, ?3)", params![f.id, prop, item_blob(item)])?;
        Ok(f.name)
    }

    pub fn change_item(&self, name: &Name, prop: u32, item: &[u16]) -> Result<Name> {
        let f = self.exact(name, Which::First)?;
        match self.value_of(&f, prop)? {
            Value::Group(_) => Err(Error::Property(PropertyProblem::WrongType, f.name)),
            Value::Item(_) => {
                self.db.lock().execute("UPDATE properties SET item = ?3 WHERE object = ?1 AND property = ?2", params![f.id, prop, item_blob(item)])?;
                Ok(f.name)
            }
        }
    }

    /// Enter an object with these items, its organization and domain too if
    /// they are not known here; one there already has the items set.
    pub fn enter(&self, name: &Name, items: &[(u32, Vec<u16>)]) -> Result<()> {
        self.create_organization(&name.organization)?;
        self.create_domain(&name.organization, &name.domain)?;
        if self.distinguished(name).is_none() {
            self.create_object(name)?;
        }
        for (property, item) in items {
            self.set_item(name, *property, item)?;
        }
        Ok(())
    }

    /// Whether an object is there with these items as they are.
    pub fn says(&self, name: &Name, items: &[(u32, Vec<u16>)]) -> bool {
        items.iter().all(|(property, item)| self.retrieve_item(name, *property).is_ok_and(|(_, i)| i == *item))
    }

    /// Add an item, or change it if the object has it already.
    pub fn set_item(&self, name: &Name, prop: u32, item: &[u16]) -> Result<Name> {
        match self.add_item(name, prop, item) {
            Err(Error::Update { problem: UpdateProblem::NoChange, .. }) => match self.change_item(name, prop, item) {
                Err(Error::Update { problem: UpdateProblem::NoChange, name, .. }) => Ok(name),
                r => r,
            },
            r => r,
        }
    }

    pub fn delete_property(&self, name: &Name, prop: u32) -> Result<Name> {
        let f = self.exact(name, Which::First)?;
        check_update_property(prop)?;
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let n = t.execute("DELETE FROM properties WHERE object = ?1 AND property = ?2", params![f.id, prop])?;
        if n == 0 {
            return Err(Error::Property(PropertyProblem::Missing, f.name));
        }
        t.execute("DELETE FROM acl WHERE scope = ?1", params![Scope::Property(f.name.clone(), prop).key()])?;
        t.commit()?;
        Ok(f.name)
    }

    /// Add a group with its first members; one illegal name among them, and
    /// nothing is added (SDS 14 `CHADCImpl.EachName`).
    pub fn add_group(&self, name: &Name, prop: u32, members: &[Name]) -> Result<Name> {
        let f = self.exact(name, Which::First)?;
        self.check_new_property(&f, prop)?;
        let members: Vec<Name> = members.iter().map(|m| self.complete(m)).collect();
        if members.iter().any(|m| check_member(m).is_err()) {
            return Err(Error::Other("a member's name is illegal".into()));
        }
        let mut c = self.db.lock();
        let t = c.transaction()?;
        t.execute("INSERT INTO properties (object, property, item) VALUES (?1, ?2, NULL)", params![f.id, prop])?;
        for m in members {
            t.execute("INSERT OR IGNORE INTO members (object, property, organization, domain, name) VALUES (?1, ?2, ?3, ?4, ?5)", params![f.id, prop, m.organization, m.domain, m.object])?;
        }
        t.commit()?;
        Ok(f.name)
    }

    fn group_of(&self, name: &Name, prop: u32) -> Result<Found> {
        let f = self.exact(name, Which::First)?;
        match self.value_of(&f, prop)? {
            Value::Group(_) => Ok(f),
            Value::Item(_) => Err(Error::Property(PropertyProblem::WrongType, f.name)),
        }
    }

    pub fn add_member(&self, name: &Name, prop: u32, member: &Name) -> Result<Name> {
        let f = self.group_of(name, prop)?;
        let m = self.complete(member);
        check_member(&m)?;
        let n = self.db.lock().execute("INSERT OR IGNORE INTO members (object, property, organization, domain, name) VALUES (?1, ?2, ?3, ?4, ?5)", params![f.id, prop, m.organization, m.domain, m.object])?;
        if n == 0 {
            return Err(Error::Update { problem: UpdateProblem::NoChange, found: true, which: Which::Second, name: f.name });
        }
        Ok(f.name)
    }

    pub fn delete_member(&self, name: &Name, prop: u32, member: &Name) -> Result<Name> {
        let f = self.group_of(name, prop)?;
        let m = self.complete(member);
        check_member(&m)?;
        let n = self.db.lock().execute("DELETE FROM members WHERE object = ?1 AND property = ?2 AND organization = ?3 AND domain = ?4 AND name = ?5", params![f.id, prop, m.organization, m.domain, m.object])?;
        if n == 0 {
            return Err(Error::Update { problem: UpdateProblem::NoChange, found: false, which: Which::Second, name: f.name });
        }
        Ok(f.name)
    }

    /// Whether `who` is in the group `prop` of the object a pattern names:
    /// directly, by a member pattern, or (through `secondary`) as a member
    /// of a member that is itself a group.
    pub fn is_member(&self, pattern: &Name, prop: u32, secondary: u32, who: &Name) -> Result<(bool, Name)> {
        let f = self.find_with(pattern, prop)?;
        // SDS 14 `CHIsMemberClosureImpl.IsMemberClosure` turns only the
        // group lookup's noSuchObject (0x10) and missing (0x14) into errors;
        // an item property's wrongType (0x15) leaves the answer FALSE.
        let Value::Group(members) = self.value_of(&f, prop)? else { return Ok((false, f.name)) };
        let who = self.complete(who);
        let mut seen = vec![f.name.clone()];
        let is = self.in_group(&members, secondary, &who, &mut seen);
        Ok((is, f.name))
    }

    /// The rights an access list's `entries` give `who`: those of the
    /// entries naming them, then of the groups they are in (SDS 14
    /// p10.v5 CheckAccessListNames, CheckAccessListGroups).  What the
    /// Clearinghouse has no answer for leaves the entry's rights in doubt:
    /// a name in an organization not known here may be a group elsewhere,
    /// while a name that names nothing, or no group, is none (SDS
    /// IsMemberOfGroup's table of results).
    pub fn granted(&self, entries: &[(Name, u8)], who: &Name) -> Granted {
        let all = entries.iter().fold(0, |h, (_, r)| h | r);
        let named = entries.iter().filter(|(m, _)| covers(m, who)).fold(0, |h, (_, r)| h | r);
        let mut has = Granted { rights: named, doubtful: 0 };
        if named == all {
            return has;
        }
        let who = self.complete(who);
        for (m, r) in entries.iter().filter(|(m, _)| !m.object.contains('*') && !covers(m, &who)) {
            match self.is_member(m, property::MEMBERS, property::MEMBERS, &who) {
                Ok((true, _)) => has.rights |= r,
                // An alias of the user: the answer names them (SDS
                // IsMemberOfGroup, "is an alias of").
                Ok((false, name)) | Err(Error::Property(_, name)) if name.same(&who) => has.rights |= r,
                Ok((false, _)) | Err(Error::Property(..)) => {}
                Err(Error::Argument(problem, _)) if problem != ArgumentProblem::NoSuchOrganization => {}
                Err(_) => has.doubtful |= r,
            }
        }
        has.doubtful &= !has.rights;
        has
    }

    /// SDS 14 GVDS `CHIsMemberClosureImpl`: breadth first, each member
    /// matched as a pattern (`ProcessChild`), then each member with no
    /// wildcard in any part (`ThereAreWildcardsIn`) looked into once
    /// (the name tree), however many there are; a member that is not a
    /// group, or not there, is passed over.
    fn in_group(&self, members: &[Name], secondary: u32, who: &Name, seen: &mut Vec<Name>) -> bool {
        let mut queue: std::collections::VecDeque<Vec<Name>> = std::collections::VecDeque::from([members.to_vec()]);
        while let Some(members) = queue.pop_front() {
            if members.iter().any(|m| covers(m, who)) {
                return true;
            }
            if secondary == property::ALL || secondary == u32::MAX {
                continue;
            }
            for m in members {
                if [&m.organization, &m.domain, &m.object].iter().any(|p| p.contains('*')) || seen.iter().any(|s| s.same(&m)) {
                    continue;
                }
                seen.push(m.clone());
                if let Ok((_, inner)) = self.retrieve_members(&m, secondary) {
                    queue.push_back(inner);
                }
            }
        }
        false
    }

    // --- Access control ---

    pub fn acl(&self, scope: &Scope, list: AccessList) -> Result<Vec<Name>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT organization, domain, name FROM acl WHERE scope = ?1 AND list = ?2 ORDER BY organization COLLATE XEROX, domain COLLATE XEROX, name COLLATE XEROX")?;
        let v = q.query_map(params![scope.key(), list as i64], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Add or take away a member of an access list; whether it changed.
    pub fn set_acl(&self, scope: &Scope, list: AccessList, member: &Name, present: bool) -> Result<bool> {
        let m = self.complete(member);
        let c = self.db.lock();
        let n = if present {
            c.execute("INSERT OR IGNORE INTO acl (scope, list, organization, domain, name) VALUES (?1, ?2, ?3, ?4, ?5)", params![scope.key(), list as i64, m.organization, m.domain, m.object])?
        } else {
            c.execute("DELETE FROM acl WHERE scope = ?1 AND list = ?2 AND organization = ?3 AND domain = ?4 AND name = ?5", params![scope.key(), list as i64, m.organization, m.domain, m.object])?
        };
        Ok(n > 0)
    }

    /// The names an access list admits: its own, or, while it has none,
    /// those of the list it takes after: the self-control list its
    /// property's administrators, a property its domain, a domain its
    /// organization, and reading an organization is open to `*:*:*` (SDS
    /// 14 `CHReaderImpl.LookupDefaultAccessGroup`).
    pub fn acl_or_default(&self, scope: &Scope, list: AccessList) -> Result<Vec<Name>> {
        let own = self.acl(scope, list)?;
        if !own.is_empty() {
            return Ok(own);
        }
        match (scope, list) {
            (_, AccessList::SelfControl) => self.acl_or_default(scope, AccessList::Administrators),
            (Scope::Property(n, _), _) => self.acl_or_default(&Scope::Domain(n.organization.clone(), n.domain.clone()), list),
            (Scope::Domain(o, _), _) => self.acl_or_default(&Scope::Organization(o.clone()), list),
            (Scope::Organization(_), AccessList::Read) => Ok(vec![Name::new("*", "*", "*")]),
            (Scope::Organization(_), AccessList::Administrators) => Ok(Vec::new()),
        }
    }

    /// The access-list IsMember procedures: whether `who` is on the list,
    /// its members looked into for `secondary` (all-ones: not at all).
    pub fn is_in_acl(&self, scope: &Scope, list: AccessList, secondary: u32, who: &Name) -> Result<bool> {
        Ok(self.in_group(&self.acl_or_default(scope, list)?, secondary, &self.complete(who), &mut Vec::new()))
    }

    /// Whether `who` may change property `prop` of `name`: on the
    /// property's administrators list, or while that is empty an
    /// administrator of the domain ("After the Domain Administrator sets
    /// explicit administrative access to a group, all implicit rights are
    /// canceled": Guide to System Administration Activities, and SDS 14
    /// `AuthenticateAndCheckAccessRights`). `myself`: changing only their
    /// own membership, which the self-control list allows too.
    pub fn may_change_property(&self, who: &Name, name: &Name, prop: u32, myself: bool) -> bool {
        let n = self.distinguished(name).unwrap_or_else(|| self.complete(name));
        let scope = Scope::Property(n.clone(), prop);
        let set = self.acl(&scope, AccessList::Administrators).is_ok_and(|l| !l.is_empty());
        self.genesis()
            || if set { self.in_acl(&scope, AccessList::Administrators, who) } else { self.administers(who, &n.organization, &n.domain) }
            || (myself && self.in_acl(&scope, AccessList::SelfControl, who))
    }

    /// Whether a property can carry the list: it must be there, and, as
    /// SDS 14 `CHADCImpl.AddOrDeleteTheMember` has it, reading is
    /// controlled for domains and organizations only and self control for
    /// groups only (CallError other).
    pub fn check_property_list(&self, name: &Name, prop: u32, list: AccessList) -> Result<()> {
        let value = self.value_of(&self.exact(name, Which::First)?, prop)?;
        match (list, value) {
            (AccessList::Administrators, _) | (AccessList::SelfControl, Value::Group(_)) => Ok(()),
            (AccessList::Read, _) => Err(Error::Other("a property has no read access list".into())),
            (AccessList::SelfControl, Value::Item(_)) => Err(Error::Other("only a group has a self-control list".into())),
        }
    }

    /// Whether `who` is on an access list: named, matched by a pattern,
    /// or a member of a group on it (through groups' members), by the
    /// name given or, when that is an alias, by its object's name. SDS 14
    /// GVDS `CHReader.AuthenticateAndCheckAccessRights` asks IsMember with
    /// secondary property members, then again with the caller's
    /// distinguished name.
    pub fn in_acl(&self, scope: &Scope, list: AccessList, who: &Name) -> bool {
        let Ok(members) = self.acl(scope, list) else { return false };
        let who = self.complete(who);
        let real = self.distinguished(&who).filter(|d| !d.same(&who));
        std::iter::once(who).chain(real).any(|w| self.in_group(&members, property::MEMBERS, &w, &mut Vec::new()))
    }

    /// Whether anyone administers anything yet; until then the server is
    /// in Genesis and every operation is open.
    pub fn genesis(&self) -> bool {
        self.db.lock().query_row("SELECT COUNT(*) FROM acl WHERE list = ?1 AND (scope LIKE 'O:%' OR scope LIKE 'D:%')", params![AccessList::Administrators as i64], |r| r.get::<_, i64>(0)).map_or(true, |n| n == 0)
    }

    /// Whether `who` administers the domain of `n` (as a domain or an
    /// organization administrator).  Another Clearinghouse, which calls by
    /// the name they share, may do anything (Services 11.2 `CHReader.1`).
    pub fn administers(&self, who: &Name, org: &str, domain: &str) -> bool {
        self.genesis()
            || who.same(&crate::xns::authentication::clearinghouse_well_known())
            || self.in_acl(&Scope::Domain(org.into(), domain.into()), AccessList::Administrators, who)
            || self.in_acl(&Scope::Organization(org.into()), AccessList::Administrators, who)
            // Who serves an organization's domains is up to who administers
            // it: both lists are of one entry, `Org:CHServers:CHServers`.
            || system::is_glue(org) && self.in_acl(&Scope::Organization(domain.into()), AccessList::Administrators, who)
    }

    pub fn administers_organization(&self, who: &Name, org: &str) -> bool {
        self.genesis() || who.same(&crate::xns::authentication::clearinghouse_well_known()) || self.in_acl(&Scope::Organization(org.into()), AccessList::Administrators, who)
    }

    // --- Keys ---

    fn key_row(&self, name: &Name) -> Result<(i64, Option<Vec<u8>>, Option<Vec<u8>>)> {
        let f = self.exact(name, Which::First)?;
        let row = self.db.lock().query_row("SELECT simple, strong FROM keys WHERE object = ?1", params![f.id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (simple, strong) = row.unwrap_or((None, None));
        Ok((f.id, simple, strong))
    }

    /// Set a user's password: its simple and strong keys, and the key
    /// Grapevine checks (GVBasics.MakeKey), sealed. All three or none.
    pub fn set_password(&self, name: &Name, password: &str) -> Result<()> {
        let (id, _, _) = self.key_row(name)?;
        let gv: Vec<u8> = crate::gv::make_key(password).iter().flat_map(|w| w.to_be_bytes()).collect();
        let simple = self.sealer.seal(&crate::xns::authentication::hash(password).to_be_bytes());
        let strong = self.sealer.seal(&crypto::strong_key(password));
        self.db.lock().execute("INSERT OR REPLACE INTO keys (object, simple, strong, grapevine) VALUES (?1, ?2, ?3, ?4)", params![id, simple, strong, self.sealer.seal(&gv)])?;
        Ok(())
    }

    /// The key Grapevine checks for a user, if their password was set here:
    /// a client that changes its own sends keys no Grapevine key can be made
    /// from, and the old password then no longer opens Grapevine either.
    pub fn grapevine_key(&self, name: &Name) -> Option<[u16; 4]> {
        let f = self.exact(name, Which::First).ok()?;
        let sealed: Vec<u8> = self.db.lock().query_row("SELECT grapevine FROM keys WHERE object = ?1", params![f.id], |r| r.get(0)).optional().ok()??;
        let b = self.sealer.open(&sealed)?;
        let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        w.try_into().ok()
    }

    pub fn set_simple_key(&self, name: &Name, key: Option<u16>) -> Result<()> {
        let old = self.simple_key(name);
        self.set_key(name, "simple", key.map(|k| k.to_be_bytes()).as_ref().map(<[u8; 2]>::as_slice), old != key)
    }

    pub fn set_strong_key(&self, name: &Name, key: Option<crypto::Block>) -> Result<()> {
        let old = self.strong_key(name);
        self.set_key(name, "strong", key.as_ref().map(<[u8; 8]>::as_slice), old != key)
    }

    fn set_key(&self, name: &Name, column: &str, key: Option<&[u8]>, changed: bool) -> Result<()> {
        let (id, _, _) = self.key_row(name)?;
        let sealed = key.map(|k| self.sealer.seal(k));
        self.db.lock().execute(
            &format!("INSERT INTO keys (object, {column}) VALUES (?1, ?2) ON CONFLICT (object) DO UPDATE SET {column} = ?2, grapevine = iif(?3, NULL, grapevine)"),
            params![id, sealed, changed],
        )?;
        Ok(())
    }

    pub fn simple_key(&self, name: &Name) -> Option<u16> {
        let (_, simple, _) = self.key_row(name).ok()?;
        let b = self.sealer.open(&simple?)?;
        Some(u16::from_be_bytes(b.get(..2)?.try_into().ok()?))
    }

    /// The object an Authentication Service call names, as a pattern: the
    /// first match that has a strong key, or `pattern` as it is.  Services
    /// 11.2 asks for credentials as `*` of a domain to learn whether any
    /// Clearinghouse serves it (`NSExecAImpl.35`).
    pub fn strongly_keyed(&self, pattern: &Name) -> Name {
        let p = self.complete(pattern);
        if !p.object.contains('*') {
            return p;
        }
        self.rows(&p)
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, object, _)| matches(&p.object, object))
            .map(|(_, object, _)| Name { object, ..p.clone() })
            .find(|n| self.strong_key(n).is_some())
            .unwrap_or(p)
    }

    pub fn strong_key(&self, name: &Name) -> Option<crypto::Block> {
        let (_, _, strong) = self.key_row(name).ok()?;
        self.sealer.open(&strong?)?.try_into().ok()
    }

    /// The keys of a user's password, which are others once it changes.
    pub fn keys(&self, name: &Name) -> Keys {
        Keys(self.simple_key(name), self.strong_key(name))
    }

    /// Whether `password` is the user's: it gives the strong key if there
    /// is one, else the simple key.
    pub fn check_password(&self, name: &Name, password: &str) -> bool {
        match (self.strong_key(name), self.simple_key(name)) {
            (Some(k), _) if k == crypto::strong_key(password) => true,
            (Some(_), _) => false,
            (None, Some(h)) => h == crate::xns::authentication::hash(password),
            (None, None) => false,
        }
    }

    pub fn distinguished(&self, name: &Name) -> Option<Name> {
        self.exact(name, Which::First).ok().map(|f| f.name)
    }
}

/// What `Database::keys` gives, only to be compared.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys(Option<u16>, Option<crypto::Block>);

#[cfg(test)]
mod tests;
