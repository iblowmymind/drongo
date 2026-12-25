//! Several servers as one Clearinghouse system: what each has changed, so
//! that the others can take it up, and who is in the system.
//!
//! Every row the Clearinghouse keeps (a domain, an object or alias, a
//! property, a group's member, an object's keys, an access list's member,
//! a server of the system) has a stamp: when it last changed and at which
//! server.  The database's own triggers write them, so no change can be
//! made without one, and what is deleted leaves its stamp behind.  Of two
//! servers' word on the same row the later one counts, the higher
//! processor number between two of the same moment: the rule of the
//! Services Clearinghouse (SDS 14 GVDS `CHObjectHandler.MergeProperties`,
//! `CHTimeImpl.CompareTimestamps`), whose stamps are on the same things.
//!
//! A stamp also counts the change in its own server's order (`serial`),
//! which is how another server asks for what it has not seen yet
//! ([`Database::changes`]).

use super::{blob_item, item_blob, Database, Error, Name, Result};
use crate::prefix::secret::Sealer;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{json, Value as Json};

/// The organization and the domain that say who keeps what: an object of
/// `CHServers:CHServers` for each Clearinghouse server and each
/// organization, and one of `<organization>:CHServers` for each domain,
/// whose members are the servers that keep it (SDS 14 GVDS
/// `CHAdminBImpl.AddToGlue`).
pub const GLUE: &str = "CHServers";

/// Whether an organization is the Clearinghouse's own, left out of what
/// clients list (SDS 14 GVDS `CHReaderImpl.GotATypeHit`).
pub fn is_glue(organization: &str) -> bool {
    crate::xns::xchar::equivalent(organization, GLUE)
}

/// The object that names the servers of a domain.
pub fn glue_of(organization: &str, domain: &str) -> Name {
    if is_glue(organization) {
        return Name::new(domain, GLUE, GLUE);
    }
    Name::new(domain, organization, GLUE)
}

/// What a row is, in the order rows are taken up: each needs those before
/// it.
const KINDS: [Kind; 8] = [
    Kind { code: "d", table: "domains", key: "r.organization, r.name, '', 0, '', '', ''", from: "domains r", of: Of::Row },
    Kind { code: "o", table: "objects", key: "r.organization, r.domain, r.name, 0, '', '', ''", from: "objects r", of: Of::Row },
    Kind { code: "p", table: "properties", key: "o.organization, o.domain, o.name, r.property, '', '', ''", from: "properties r JOIN objects o ON o.id = r.object", of: Of::Object },
    Kind { code: "m", table: "members", key: "o.organization, o.domain, o.name, r.property, r.organization, r.domain, r.name", from: "members r JOIN objects o ON o.id = r.object", of: Of::Object },
    Kind { code: "k", table: "keys", key: "o.organization, o.domain, o.name, 0, '', '', ''", from: "keys r JOIN objects o ON o.id = r.object", of: Of::Object },
    Kind { code: "a", table: "acl", key: "'', '', r.scope, r.list, r.organization, r.domain, r.name", from: "acl r", of: Of::Row },
    Kind { code: "s", table: "servers", key: "r.organization, r.domain, r.name, 0, '', '', ''", from: "servers r", of: Of::Row },
    Kind { code: "g", table: "organizations", key: "r.name, '', '', 0, '', '', ''", from: "organizations r", of: Of::Row },
];

/// Where a row's name is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Row,
    /// In the object it belongs to.
    Object,
}

struct Kind {
    code: &'static str,
    table: &'static str,
    /// Its stamp's key, of a row `r` (and its object `o`).
    key: &'static str,
    from: &'static str,
    of: Of,
}

const KEY: &str = "organization, domain, object, property, member_organization, member_domain, member";

/// The tables, and the triggers that stamp each change.
pub(super) fn schema() -> String {
    let mut s = format!(
        "
CREATE TABLE IF NOT EXISTS servers (
    organization TEXT NOT NULL COLLATE XEROX,
    domain TEXT NOT NULL COLLATE XEROX,
    name TEXT NOT NULL COLLATE XEROX,
    network INTEGER NOT NULL,
    processor INTEGER NOT NULL,
    clearinghouse INTEGER NOT NULL,
    PRIMARY KEY (organization, domain, name)
);
CREATE TABLE IF NOT EXISTS stamps (
    kind TEXT NOT NULL,
    organization TEXT NOT NULL COLLATE XEROX,
    domain TEXT NOT NULL COLLATE XEROX,
    object TEXT NOT NULL COLLATE XEROX,
    property INTEGER NOT NULL,
    member_organization TEXT NOT NULL COLLATE XEROX,
    member_domain TEXT NOT NULL COLLATE XEROX,
    member TEXT NOT NULL COLLATE XEROX,
    time INTEGER NOT NULL,
    host INTEGER NOT NULL,
    serial INTEGER NOT NULL,
    alive INTEGER NOT NULL,
    PRIMARY KEY (kind, {KEY})
);
CREATE INDEX IF NOT EXISTS stamps_by_serial ON stamps (serial);
-- One row: this copy of the database, its last stamp and count of
-- changes, its server's processor number and the system's secret.
CREATE TABLE IF NOT EXISTS system (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    copy INTEGER NOT NULL,
    last INTEGER NOT NULL,
    serial INTEGER NOT NULL,
    host INTEGER NOT NULL,
    secret BLOB
);
INSERT OR IGNORE INTO system (id, copy, last, serial, host) VALUES (1, random(), 0, 0, 0);
-- How far each other server's changes have been taken up.
CREATE TABLE IF NOT EXISTS seen (
    server TEXT PRIMARY KEY COLLATE XEROX,
    copy INTEGER NOT NULL,
    serial INTEGER NOT NULL
);
"
    );
    // Xerox's servers count time in seconds, so a row is never changed twice
    // in one: the second change would look like the first to them.
    //
    // An `INSERT OR IGNORE` hands its rule to the triggers it fires, so a
    // stamp is deleted and inserted again, never replaced.
    let next = "UPDATE system SET serial = serial + 1, last = MAX(last + 1, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));";
    for k in &KINDS {
        let (code, table) = (k.code, k.table);
        for (event, row, alive) in [("INSERT", "NEW", 1), ("UPDATE", "NEW", 1), ("DELETE", "OLD", 0)] {
            let key = k.key.replace("r.", &format!("{row}."));
            let (from, only) = match k.of {
                Of::Row => (String::new(), String::new()),
                Of::Object => (", objects o".to_string(), format!(" WHERE o.id = {row}.object")),
            };
            let changed = match (event, table) {
                ("UPDATE", "properties") => " WHEN NEW.item IS NOT OLD.item",
                ("UPDATE", "servers") => " WHEN NEW.network <> OLD.network OR NEW.processor <> OLD.processor OR NEW.clearinghouse <> OLD.clearinghouse",
                _ => "",
            };
            // What goes with a deleted object or group is stamped before
            // it, while its name can still be told.
            let (when, first) = match (event, table) {
                ("DELETE", "objects") => ("BEFORE", "UPDATE stamps SET alive = 0, time = (SELECT last FROM system), host = (SELECT host FROM system), serial = (SELECT serial FROM system) WHERE kind IN ('p', 'm', 'k') AND organization = OLD.organization AND domain = OLD.domain AND object = OLD.name AND alive = 1;"),
                ("DELETE", "properties") => ("BEFORE", "UPDATE stamps SET alive = 0, time = (SELECT last FROM system), host = (SELECT host FROM system), serial = (SELECT serial FROM system) WHERE kind = 'm' AND (organization, domain, object) = (SELECT organization, domain, name FROM objects WHERE id = OLD.object) AND property = OLD.property AND alive = 1;"),
                _ => ("AFTER", ""),
            };
            s.push_str(&format!(
                "CREATE TRIGGER IF NOT EXISTS {table}_{event} {when} {event} ON {table}{changed} BEGIN
    {next}
    UPDATE system SET last = MAX(last, IFNULL((SELECT (time / 1000 + 1) * 1000 FROM stamps WHERE kind = '{code}' AND ({KEY}) = (SELECT {key} FROM system{from}{only})), 0));
    {first}
    DELETE FROM stamps WHERE kind = '{code}' AND ({KEY}) = (SELECT {key} FROM system{from}{only});
    INSERT INTO stamps SELECT '{code}', {key}, system.last, system.host, system.serial, {alive} FROM system{from}{only};
END;
"
            ));
        }
        // Rows from before there were stamps.
        s.push_str(&format!("INSERT INTO stamps SELECT '{code}', {key}, 0, 0, 1, 1 FROM {from} WHERE NOT EXISTS (SELECT 1 FROM stamps s WHERE s.kind = '{code}' AND ({s_key}) = ({key}));\n", key = k.key, from = k.from, s_key = KEY.split(", ").map(|c| format!("s.{c}")).collect::<Vec<_>>().join(", ")));
    }
    s.push_str("UPDATE system SET serial = MAX(serial, 1);\n");
    // A copy put back from a backup is another copy: the others read it from
    // the start, as it reads them.
    s.push_str("UPDATE system SET copy = random() WHERE EXISTS (SELECT 1 FROM meta WHERE key = 'restored');
DELETE FROM seen WHERE EXISTS (SELECT 1 FROM meta WHERE key = 'restored');
DELETE FROM meta WHERE key = 'restored';\n");
    s
}

/// A server of the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: Name,
    pub network: u32,
    pub processor: [u8; 6],
    /// Whether its Clearinghouse Service runs, so that clients can ask it.
    pub clearinghouse: bool,
}

pub(super) fn number(host: [u8; 6]) -> i64 {
    host.iter().fold(0, |n, b| n << 8 | i64::from(*b))
}

pub(super) fn processor(n: i64) -> [u8; 6] {
    let [_, _, host @ ..] = n.to_be_bytes();
    host
}

impl Member {
    pub fn address(&self) -> crate::xns::idp::Addr {
        crate::xns::idp::Addr { net: self.network.to_be_bytes(), host: self.processor, socket: crate::xns::COURIER_SOCKET }
    }
}

/// What one server has that another may not: how far it has counted, and
/// each row changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Changes {
    pub copy: i64,
    pub serial: i64,
    pub rows: Vec<Json>,
}

impl Changes {
    pub fn to_json(&self) -> Json {
        json!({"copy": self.copy, "serial": self.serial, "rows": self.rows})
    }

    pub fn from_json(j: &Json) -> Option<Changes> {
        Some(Changes { copy: j.get("copy")?.as_i64()?, serial: j.get("serial")?.as_i64()?, rows: j.get("rows")?.as_array()?.clone() })
    }
}

/// A stamp's key: its row's kind and name.
pub(super) struct Key {
    kind: usize,
    parts: [String; 3],
    property: i64,
    member: [String; 3],
}

impl Key {
    /// The key of a row of `kind` that is or belongs to `of`.
    pub(super) fn of(kind: &str, of: &Name, property: u32, member: &Name) -> Key {
        let parts = |n: &Name| [n.organization.clone(), n.domain.clone(), n.object.clone()];
        Key { kind: KINDS.iter().position(|k| k.code == kind).unwrap_or(0), parts: parts(of), property: i64::from(property), member: parts(member) }
    }

    fn read(row: &rusqlite::Row, at: usize) -> rusqlite::Result<Key> {
        let code: String = row.get(at)?;
        Ok(Key {
            kind: KINDS.iter().position(|k| k.code == code).unwrap_or(0),
            parts: [row.get(at + 1)?, row.get(at + 2)?, row.get(at + 3)?],
            property: row.get(at + 4)?,
            member: [row.get(at + 5)?, row.get(at + 6)?, row.get(at + 7)?],
        })
    }

    fn from_json(j: &Json) -> Option<Key> {
        let text = |i: usize| j.get(i)?.as_str().map(str::to_string);
        let code = text(0)?;
        Some(Key { kind: KINDS.iter().position(|k| k.code == code)?, parts: [text(1)?, text(2)?, text(3)?], property: j.get(4)?.as_i64()?, member: [text(5)?, text(6)?, text(7)?] })
    }

    fn code(&self) -> &'static str {
        KINDS[self.kind].code
    }

    fn params(&self) -> [&dyn rusqlite::ToSql; 7] {
        [&self.parts[0], &self.parts[1], &self.parts[2], &self.property, &self.member[0], &self.member[1], &self.member[2]]
    }

    /// The object it is or belongs to, in this database.
    fn object(&self, c: &Connection) -> rusqlite::Result<Option<(i64, Option<i64>)>> {
        c.prepare_cached("SELECT id, alias_of FROM objects WHERE organization = ?1 AND domain = ?2 AND name = ?3")?.query_row(params![self.parts[0], self.parts[1], self.parts[2]], |r| Ok((r.get(0)?, r.get(1)?))).optional()
    }
}

pub(super) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(super) fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    s.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

impl Database {
    /// The row's value as another server is sent it: an alias's object, an
    /// item (none: a group), the keys themselves, a server's place.
    pub(super) fn value_sent(&self, c: &Connection, k: &Key) -> rusqlite::Result<Json> {
        Ok(match k.code() {
            "o" => {
                let of: Option<(String, String, String)> = c.prepare_cached("SELECT t.organization, t.domain, t.name FROM objects o JOIN objects t ON t.id = o.alias_of WHERE o.organization = ?1 AND o.domain = ?2 AND o.name = ?3")?.query_row(params![k.parts[0], k.parts[1], k.parts[2]], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
                of.map_or(Json::Null, |(o, d, n)| json!([o, d, n]))
            }
            "p" => {
                let item: Option<Option<Vec<u8>>> = c.prepare_cached("SELECT item FROM properties p JOIN objects o ON o.id = p.object WHERE o.organization = ?1 AND o.domain = ?2 AND o.name = ?3 AND p.property = ?4")?.query_row(params![k.parts[0], k.parts[1], k.parts[2], k.property], |r| r.get(0)).optional()?;
                item.flatten().map_or(Json::Null, |b| Json::from(hex(&b)))
            }
            "k" => {
                let row: Option<[Option<Vec<u8>>; 3]> = c.prepare_cached("SELECT simple, strong, grapevine FROM keys k JOIN objects o ON o.id = k.object WHERE o.organization = ?1 AND o.domain = ?2 AND o.name = ?3")?.query_row(params![k.parts[0], k.parts[1], k.parts[2]], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?])).optional()?;
                Json::from(row.unwrap_or_default().map(|b| b.and_then(|b| self.sealer.open(&b)).map_or(Json::Null, |b| Json::from(hex(&b)))).to_vec())
            }
            "s" => c.prepare_cached("SELECT network, processor, clearinghouse FROM servers WHERE organization = ?1 AND domain = ?2 AND name = ?3")?.query_row(params![k.parts[0], k.parts[1], k.parts[2]], |r| Ok(json!([r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?]))).optional()?.unwrap_or(Json::Null),
            _ => Json::Null,
        })
    }

    /// Every change this server has counted past `serial` of its `copy`;
    /// everything, for one that has seen another copy or none.
    pub fn changes(&self, copy: i64, serial: i64) -> Result<Changes> {
        let c = self.db.lock();
        let (mine, last): (i64, i64) = c.query_row("SELECT copy, serial FROM system", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let after = if copy == mine { serial } else { 0 };
        let mut q = c.prepare(&format!("SELECT kind, {KEY}, time, host, alive FROM stamps WHERE serial > ?1 ORDER BY serial"))?;
        let stamps: Vec<(Key, i64, i64, bool)> = q.query_map([after], |r| Ok((Key::read(r, 0)?, r.get(8)?, r.get(9)?, r.get(10)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut rows = Vec::with_capacity(stamps.len());
        for (k, time, host, alive) in stamps {
            let value = if alive { self.value_sent(&c, &k)? } else { Json::Null };
            rows.push(json!([k.code(), k.parts[0], k.parts[1], k.parts[2], k.property, k.member[0], k.member[1], k.member[2], time, host, alive, value]));
        }
        Ok(Changes { copy: mine, serial: last, rows })
    }

    /// The copy this database is, and how many changes it has counted.
    pub fn counted(&self) -> (i64, i64) {
        self.db.lock().query_row("SELECT copy, serial FROM system", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap_or_default()
    }

    /// How far `server`'s changes have been taken up.
    pub fn seen(&self, server: &Name) -> (i64, i64) {
        self.db.lock().query_row("SELECT copy, serial FROM seen WHERE server = ?1", [server.to_string()], |r| Ok((r.get(0)?, r.get(1)?))).unwrap_or_default()
    }

    /// Take up another server's changes: each row whose stamp is later
    /// than what is here.  All or nothing; how many rows changed.
    pub fn take_up(&self, server: &Name, changes: &Changes) -> Result<usize> {
        self.take_rows(read_rows(changes)?, Some((server, changes.copy, changes.serial)))
    }

    /// Take up all that another database here says, as it is stamped there.
    pub fn take_over(&self, other: &Database) -> Result<usize> {
        self.take_rows(read_rows(&other.changes(0, 0)?)?, None)
    }

    /// Take up another server's rows (key, time, host, whether it is there,
    /// value), and note how far that server has now been `heard`.
    pub(super) fn take_rows(&self, mut rows: Vec<Row>, heard: Option<(&Name, i64, i64)>) -> Result<usize> {
        // What is there first, each after what it needs (an alias after
        // the objects); then what is gone, the other way around.
        rows.sort_by_key(|(k, _, _, alive, value)| match alive {
            true if k.code() == "g" => (0, 0),
            true => (1, 2 * k.kind + usize::from(k.code() == "o" && !value.is_null())),
            false => (2, KINDS.len() - k.kind),
        });
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let mut changed = 0;
        for (k, time, host, alive, value) in &rows {
            let here: Option<(i64, i64)> = t.prepare_cached(&format!("SELECT time, host FROM stamps WHERE kind = '{}' AND ({KEY}) = (?1, ?2, ?3, ?4, ?5, ?6, ?7)", k.code()))?.query_row(&k.params()[..], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            if here.is_some_and(|h| h >= (*time, *host)) {
                continue;
            }
            if !(if *alive { self.put(&t, k, value)? } else { remove(&t, k)? }) {
                continue;
            }
            // The triggers stamped it as this server's; it is the other's.
            t.prepare_cached(&format!("DELETE FROM stamps WHERE kind = '{}' AND ({KEY}) = (?1, ?2, ?3, ?4, ?5, ?6, ?7)", k.code()))?.execute(&k.params()[..])?;
            t.execute("UPDATE system SET serial = serial + 1, last = MAX(last, ?1)", [time])?;
            t.prepare_cached(&format!("INSERT INTO stamps SELECT '{}', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, serial, ?10 FROM system", k.code()))?.execute(params![k.parts[0], k.parts[1], k.parts[2], k.property, k.member[0], k.member[1], k.member[2], time, host, alive])?;
            changed += 1;
        }
        if let Some((server, copy, serial)) = heard {
            t.execute("INSERT OR REPLACE INTO seen (server, copy, serial) VALUES (?1, ?2, ?3)", params![server.to_string(), copy, serial])?;
        }
        t.commit()?;
        Ok(changed)
    }

    /// Make a row what another server says it is; false when what it
    /// belongs to is not here (it was deleted, which that server will hear).
    fn put(&self, t: &Transaction, k: &Key, value: &Json) -> Result<bool> {
        let [organization, domain, name] = &k.parts;
        match k.code() {
            "g" => {
                t.execute("INSERT OR IGNORE INTO organizations (name) VALUES (?1)", [organization])?;
            }
            "d" => {
                t.execute("INSERT OR IGNORE INTO organizations (name) VALUES (?1)", [organization])?;
                t.execute("INSERT OR IGNORE INTO domains (organization, name) VALUES (?1, ?2)", [organization, domain])?;
            }
            "o" => {
                let of = match value.as_array().map(Vec::as_slice) {
                    Some([o, d, n]) => match t.query_row("SELECT id FROM objects WHERE organization = ?1 AND domain = ?2 AND name = ?3 AND alias_of IS NULL", params![o.as_str(), d.as_str(), n.as_str()], |r| r.get::<_, i64>(0)).optional()? {
                        Some(id) => Some(id),
                        None => return Ok(false),
                    },
                    _ => None,
                };
                match k.object(t)? {
                    Some((_, is)) if is == of => {}
                    there => {
                        if let Some((id, _)) = there {
                            t.execute("DELETE FROM objects WHERE id = ?1", [id])?;
                        }
                        t.execute("INSERT INTO objects (organization, domain, name, alias_of) VALUES (?1, ?2, ?3, ?4)", params![organization, domain, name, of])?;
                    }
                }
            }
            "p" => {
                let Some((id, _)) = k.object(t)? else { return Ok(false) };
                let item = value.as_str().and_then(unhex).map(|b| item_blob(&blob_item(&b)));
                let is: Option<Option<Vec<u8>>> = t.query_row("SELECT item FROM properties WHERE object = ?1 AND property = ?2", params![id, k.property], |r| r.get(0)).optional()?;
                match (is, &item) {
                    (Some(None), None) => {}
                    (Some(Some(_)), Some(item)) => {
                        t.execute("UPDATE properties SET item = ?3 WHERE object = ?1 AND property = ?2", params![id, k.property, item])?;
                    }
                    (is, item) => {
                        if is.is_some() {
                            t.execute("DELETE FROM properties WHERE object = ?1 AND property = ?2", params![id, k.property])?;
                        }
                        t.execute("INSERT INTO properties (object, property, item) VALUES (?1, ?2, ?3)", params![id, k.property, item])?;
                    }
                }
            }
            "m" => {
                let Some((id, _)) = k.object(t)? else { return Ok(false) };
                let group = t.query_row("SELECT 1 FROM properties WHERE object = ?1 AND property = ?2 AND item IS NULL", params![id, k.property], |_| Ok(())).optional()?;
                if group.is_none() {
                    return Ok(false);
                }
                t.execute("INSERT OR IGNORE INTO members (object, property, organization, domain, name) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, k.property, k.member[0], k.member[1], k.member[2]])?;
            }
            "k" => {
                let Some((id, _)) = k.object(t)? else { return Ok(false) };
                let sealed = |i: usize| value.get(i).and_then(Json::as_str).and_then(unhex).map(|b| self.sealer.seal(&b));
                t.execute("INSERT OR REPLACE INTO keys (object, simple, strong, grapevine) VALUES (?1, ?2, ?3, ?4)", params![id, sealed(0), sealed(1), sealed(2)])?;
            }
            "a" => {
                t.execute("INSERT OR IGNORE INTO acl (scope, list, organization, domain, name) VALUES (?1, ?2, ?3, ?4, ?5)", params![name, k.property, k.member[0], k.member[1], k.member[2]])?;
            }
            _ => {
                let n = |i: usize| value.get(i).and_then(Json::as_i64).unwrap_or(0);
                t.execute("INSERT OR REPLACE INTO servers (organization, domain, name, network, processor, clearinghouse) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![organization, domain, name, n(0), n(1), n(2)])?;
            }
        }
        Ok(true)
    }

    // --- The servers ---

    /// Every server of the system, this one too.
    pub fn servers(&self) -> Vec<Member> {
        let c = self.db.lock();
        let read = || -> rusqlite::Result<Vec<Member>> {
            let mut q = c.prepare_cached("SELECT organization, domain, name, network, processor, clearinghouse FROM servers ORDER BY name COLLATE XEROX, domain COLLATE XEROX, organization COLLATE XEROX")?;
            let v = q.query_map([], |r| Ok(Member { name: Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }, network: r.get::<_, i64>(3)? as u32, processor: processor(r.get(4)?), clearinghouse: r.get(5)? }))?.collect();
            v
        };
        read().unwrap_or_default()
    }

    /// Say where a server of the system is.
    pub fn set_server(&self, m: &Member) -> Result<()> {
        self.db.lock().execute(
            "INSERT INTO servers (organization, domain, name, network, processor, clearinghouse) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT DO UPDATE SET network = ?4, processor = ?5, clearinghouse = ?6",
            params![m.name.organization, m.name.domain, m.name.object, m.network, number(m.processor), m.clearinghouse],
        )?;
        Ok(())
    }

    /// Take a server out of the system, and off every domain's servers.
    pub fn forget_server(&self, server: &Name) -> Result<()> {
        self.db.lock().execute("DELETE FROM servers WHERE organization = ?1 AND domain = ?2 AND name = ?3", params![server.organization, server.domain, server.object])?;
        for (o, d) in self.all_domains()? {
            let _ = self.delete_member(&glue_of(&o, &d), super::property::MEMBERS, &clearinghouse_name(server));
        }
        let _ = self.delete_object(&clearinghouse_name(server));
        Ok(())
    }

    /// The processor number this database's changes are stamped with.
    pub fn stamp_with(&self, host: [u8; 6]) -> Result<()> {
        self.db.lock().execute("UPDATE system SET host = ?1", [number(host)])?;
        Ok(())
    }

    // --- The system's secret ---

    /// What the servers of the system seal for one another with: made by
    /// the first, handed to each that joins.
    pub fn secret(&self) -> Result<[u8; 32]> {
        let c = self.db.lock();
        let kept: Option<Vec<u8>> = c.query_row("SELECT secret FROM system", [], |r| r.get(0))?;
        if let Some(s) = kept.and_then(|s| self.sealer.open(&s)).and_then(|s| s.try_into().ok()) {
            return Ok(s);
        }
        let s = crate::prefix::secret::random::<32>().map_err(|e| Error::Other(e.to_string()))?;
        c.execute("UPDATE system SET secret = ?1", [self.sealer.seal(&s)])?;
        Ok(s)
    }

    pub fn sealer_of_system(&self) -> Result<Sealer> {
        Ok(Sealer::from_key(self.secret()?))
    }

    /// Become part of another system: take its secret, and forget what
    /// this server alone said of who keeps what, which that system says.
    pub fn enter_system(&self, secret: [u8; 32]) -> Result<()> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        t.execute("DELETE FROM objects WHERE organization = ?1", [GLUE])?;
        t.execute("DELETE FROM domains WHERE organization = ?1", [GLUE])?;
        t.execute("DELETE FROM organizations WHERE name = ?1", [GLUE])?;
        t.execute("DELETE FROM servers", [])?;
        t.execute("DELETE FROM seen", [])?;
        t.execute("DELETE FROM stamps WHERE kind = 's' OR organization = ?1", [GLUE])?;
        t.execute("UPDATE system SET secret = ?1, copy = random()", [self.sealer.seal(&secret)])?;
        t.commit()?;
        Ok(())
    }

    /// Whether this server is one of a domain's servers, or nobody is.
    pub fn keeps(&self, organization: &str, domain: &str, server: &Name) -> bool {
        is_glue(organization) || self.keepers(organization, domain).is_none_or(|k| k.iter().any(|n| n.same(&clearinghouse_name(server))))
    }

    /// Whether this server answers clients about a domain: it keeps it, or
    /// none of those that do runs its Clearinghouse Service.
    pub fn answers_for(&self, organization: &str, domain: &str, server: &Name) -> bool {
        self.keeps(organization, domain, server) || {
            let running: Vec<Name> = self.servers().into_iter().filter(|m| m.clearinghouse).map(|m| clearinghouse_name(&m.name)).collect();
            self.keepers(organization, domain).is_none_or(|k| !k.iter().any(|n| running.iter().any(|r| r.same(n))))
        }
    }

    /// The domains this server answers clients about, the Clearinghouse's
    /// own left out.
    pub fn domains_served(&self, server: &Name) -> Result<Vec<(String, String)>> {
        let mut v = self.all_domains()?;
        v.retain(|(o, d)| !is_glue(o) && self.answers_for(o, d, server));
        Ok(v)
    }

    /// Whether clients are to ask this server: its Clearinghouse Service
    /// runs, or no other server's of the system does.
    pub fn is_asked(&self, server: &Name) -> bool {
        let servers = self.servers();
        let mut running = servers.iter().filter(|m| m.clearinghouse).peekable();
        running.peek().is_none() || running.any(|m| m.name.same(server))
    }

    /// The servers clients are to ask for the Clearinghouse: those that run
    /// it, or `alone` when none is known to.
    pub fn asked(&self, alone: &Member) -> Vec<Member> {
        let mut running = self.servers();
        running.retain(|m| m.clearinghouse);
        if running.is_empty() {
            running.push(alone.clone());
        }
        running
    }

    /// The Clearinghouse servers of a domain, if any are said to be.
    pub fn keepers(&self, organization: &str, domain: &str) -> Option<Vec<Name>> {
        self.retrieve_members(&glue_of(organization, domain), super::property::MEMBERS).ok().map(|(_, m)| m).filter(|m| !m.is_empty())
    }

    /// Say that `server` keeps a domain.
    pub fn add_keeper(&self, organization: &str, domain: &str, server: &Name) -> Result<()> {
        let me = clearinghouse_name(server);
        for glue in [glue_of(GLUE, organization), glue_of(organization, domain)] {
            self.enter(&glue, &[])?;
            let r = match self.retrieve_members(&glue, super::property::MEMBERS) {
                Ok(_) => self.add_member(&glue, super::property::MEMBERS, &me),
                Err(_) => self.add_group(&glue, super::property::MEMBERS, std::slice::from_ref(&me)),
            };
            match r {
                Ok(_) | Err(Error::Update { problem: super::UpdateProblem::NoChange, .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Take `server` off a domain's servers; the domain itself goes with
    /// the last of them.
    pub fn stop_keeping(&self, organization: &str, domain: &str, server: &Name) -> Result<()> {
        let glue = glue_of(organization, domain);
        let me = clearinghouse_name(server);
        if self.keepers(organization, domain).is_some_and(|k| k.iter().any(|n| !n.same(&me))) {
            return self.delete_member(&glue, super::property::MEMBERS, &me).map(drop);
        }
        self.delete_domain(organization, domain)?;
        if self.distinguished(&glue).is_some() {
            self.delete_object(&glue)?;
        }
        Ok(())
    }
}

type Row = (Key, i64, i64, bool, Json);

/// The rows of changes: key, time, host, whether it is there, value.
fn read_rows(changes: &Changes) -> Result<Vec<Row>> {
    let mut rows = Vec::with_capacity(changes.rows.len());
    for j in &changes.rows {
        let bad = || Error::Other("another server's change could not be read".into());
        let key = Key::from_json(j).ok_or_else(bad)?;
        let time = j.get(8).and_then(Json::as_i64).ok_or_else(bad)?;
        let host = j.get(9).and_then(Json::as_i64).ok_or_else(bad)?;
        let alive = j.get(10).and_then(Json::as_bool).ok_or_else(bad)?;
        rows.push((key, time, host, alive, j.get(11).cloned().unwrap_or(Json::Null)));
    }
    Ok(rows)
}

/// Take away a row another server says is gone.
fn remove(t: &Transaction, k: &Key) -> Result<bool> {
    let [organization, domain, name] = &k.parts;
    match k.code() {
        "g" => {
            t.execute("DELETE FROM organizations WHERE name = ?1 AND NOT EXISTS (SELECT 1 FROM domains WHERE organization = ?1)", [organization])?;
        }
        "d" => {
            t.execute("DELETE FROM objects WHERE organization = ?1 AND domain = ?2", [organization, domain])?;
            t.execute("DELETE FROM domains WHERE organization = ?1 AND name = ?2", [organization, domain])?;
        }
        "o" => {
            t.execute("DELETE FROM objects WHERE organization = ?1 AND domain = ?2 AND name = ?3", [organization, domain, name])?;
        }
        "a" => {
            t.execute("DELETE FROM acl WHERE scope = ?1 AND list = ?2 AND organization = ?3 AND domain = ?4 AND name = ?5", params![name, k.property, k.member[0], k.member[1], k.member[2]])?;
        }
        "s" => {
            t.execute("DELETE FROM servers WHERE organization = ?1 AND domain = ?2 AND name = ?3", [organization, domain, name])?;
        }
        code => {
            if let Some((id, _)) = k.object(t)? {
                match code {
                    "p" => t.execute("DELETE FROM properties WHERE object = ?1 AND property = ?2", params![id, k.property])?,
                    "m" => t.execute("DELETE FROM members WHERE object = ?1 AND property = ?2 AND organization = ?3 AND domain = ?4 AND name = ?5", params![id, k.property, k.member[0], k.member[1], k.member[2]])?,
                    _ => t.execute("DELETE FROM keys WHERE object = ?1", [id])?,
                };
            }
        }
    }
    Ok(true)
}

/// A server's name as a Clearinghouse server.
pub fn clearinghouse_name(server: &Name) -> Name {
    Name::new(&server.object, GLUE, GLUE)
}

#[cfg(test)]
mod tests {
    use super::super::{property, AccessList, Scope};
    use super::*;

    fn name(object: &str) -> Name {
        Name::new(object, "PARC", "Xerox")
    }

    fn server(host: u8) -> Database {
        let db = Database::memory(Name::new("", "PARC", "Xerox"));
        db.stamp_with([0, 0, 0xAA, 0, 0, host]).unwrap();
        db
    }

    /// Everything a database says, as one list: what two copies must agree
    /// on.
    fn said(db: &Database) -> Vec<String> {
        let mut v: Vec<String> = db.changes(0, 0).unwrap().rows.iter().filter(|r| r[10] == json!(true)).map(|r| format!("{} {} {} {} {} {} {} {} = {}", r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[11])).collect();
        v.sort();
        v
    }

    fn pull(to: &Database, from: &Database, called: &str) -> usize {
        let (copy, serial) = to.seen(&name(called));
        to.take_up(&name(called), &from.changes(copy, serial).unwrap()).unwrap()
    }

    /// Each server hears the other until neither has anything new.
    fn agree(a: &Database, b: &Database) {
        for _ in 0..10 {
            if pull(a, b, "B") + pull(b, a, "A") == 0 {
                assert_eq!(said(a), said(b));
                return;
            }
        }
        panic!("two servers never stop telling each other");
    }

    fn parc(db: &Database) {
        db.create_organization("Xerox").unwrap();
        db.create_domain("Xerox", "PARC").unwrap();
        crate::xns::add_user(db, &name("Ann"), "secret one", None, "Ann").unwrap();
        crate::xns::add_user(db, &name("Bob"), "secret two", None, "Bob").unwrap();
        crate::xns::add_group(db, &name("Staff"), "Everyone").unwrap();
        db.add_member(&name("Staff"), property::MEMBERS, &name("Ann")).unwrap();
        db.create_alias(&name("Annie"), &name("Ann")).unwrap();
        db.set_acl(&Scope::Domain("Xerox".into(), "PARC".into()), AccessList::Administrators, &name("Ann"), true).unwrap();
    }

    #[test]
    fn a_new_copy_of_a_domain_says_all_the_first_one_does_passwords_too() {
        let (a, b) = (server(1), server(2));
        parc(&a);
        agree(&a, &b);
        assert!(b.check_password(&name("Annie"), "secret one"));
        assert!(b.administers(&name("Ann"), "Xerox", "PARC"));
        assert_eq!(b.retrieve_members(&name("staff"), property::MEMBERS).unwrap().1, [name("Ann")]);
        assert_eq!(b.grapevine_key(&name("Bob")), a.grapevine_key(&name("Bob")));
        // Nothing more is sent once nothing more has changed.
        let (copy, serial) = b.seen(&name("A"));
        assert_eq!(a.changes(copy, serial).unwrap().rows.len(), 0);
    }

    #[test]
    fn changes_made_at_both_copies_meet_and_the_later_word_on_one_thing_wins() {
        let (a, b) = (server(1), server(2));
        parc(&a);
        agree(&a, &b);
        a.set_password(&name("Bob"), "from a").unwrap();
        a.delete_member(&name("Staff"), property::MEMBERS, &name("Ann")).unwrap();
        b.add_member(&name("Staff"), property::MEMBERS, &name("Bob")).unwrap();
        crate::xns::add_user(&b, &name("Cyd"), "secret three", None, "Cyd").unwrap();
        b.delete_alias(&name("Annie")).unwrap();
        agree(&a, &b);
        assert_eq!(a.retrieve_members(&name("Staff"), property::MEMBERS).unwrap().1, [name("Bob")]);
        assert!(b.check_password(&name("Bob"), "from a") && a.check_password(&name("Cyd"), "secret three"));
        assert!(a.distinguished(&name("Annie")).is_none());

        std::thread::sleep(std::time::Duration::from_millis(3));
        a.set_password(&name("Bob"), "earlier").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        b.set_password(&name("Bob"), "later").unwrap();
        agree(&a, &b);
        assert!(a.check_password(&name("Bob"), "later") && b.check_password(&name("Bob"), "later"));
    }

    #[test]
    fn what_one_copy_deletes_does_not_come_back_from_another() {
        let (a, b) = (server(1), server(2));
        parc(&a);
        agree(&a, &b);
        a.delete_object(&name("Ann")).unwrap();
        // Meanwhile the other one adds to what is being deleted.
        b.set_item(&name("Ann"), property::MAILBOXES, &[1]).unwrap();
        a.delete_property(&name("Staff"), property::MEMBERS).unwrap();
        b.add_member(&name("Staff"), property::MEMBERS, &name("Bob")).unwrap();
        agree(&a, &b);
        for db in [&a, &b] {
            assert!(db.distinguished(&name("Ann")).is_none() && db.distinguished(&name("Annie")).is_none());
            assert!(db.retrieve_members(&name("Staff"), property::MEMBERS).is_err());
        }
        // The name is free again, with nothing of the old object's.
        std::thread::sleep(std::time::Duration::from_millis(3));
        b.create_object(&name("Ann")).unwrap();
        agree(&a, &b);
        assert!(a.properties(&name("Ann")).unwrap().1.is_empty());
        a.delete_domain("Xerox", "PARC").unwrap();
        agree(&a, &b);
        assert!(!b.domain_exists("Xerox", "PARC"));
    }

    #[test]
    fn a_copy_put_back_from_a_backup_hears_what_it_missed() {
        let dir = std::env::temp_dir().join(format!("drongo-system-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (server(1), server(2));
        parc(&a);
        agree(&a, &b);
        b.backup_to(&dir.join("b.db")).unwrap();
        b.delete_object(&name("Bob")).unwrap();
        a.add_member(&name("Staff"), property::MEMBERS, &name("Cyd")).unwrap();
        agree(&a, &b);
        b.restore_from(&dir.join("b.db")).unwrap();
        assert!(b.distinguished(&name("Bob")).is_some());
        agree(&a, &b);
        assert!(b.distinguished(&name("Bob")).is_none());
        assert_eq!(b.retrieve_members(&name("Staff"), property::MEMBERS).unwrap().1.len(), 2);
        // A file put back while the server was down says so itself.
        let open = || Database::open(&dir.join("b.db"), b.sealer.clone(), Name::new("", "PARC", "Xerox")).unwrap();
        let before = { open().counted().0 };
        assert_eq!(open().counted().0, before);
        open().db.lock().execute("INSERT INTO meta (key, value) VALUES ('restored', '1')", []).unwrap();
        let again = open();
        assert_ne!(again.counted().0, before);
        assert_eq!(again.seen(&name("A")), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writing_what_is_there_already_tells_nobody() {
        let a = server(1);
        parc(&a);
        let before = a.counted();
        a.set_item(&name("Ann"), property::USER, &super::super::string_item("Ann")).unwrap();
        a.set_acl(&Scope::Domain("Xerox".into(), "PARC".into()), AccessList::Administrators, &name("Ann"), true).unwrap();
        assert_eq!(a.counted(), before);
    }

    #[test]
    fn a_domain_is_kept_by_the_servers_its_glue_names() {
        let a = server(1);
        parc(&a);
        assert!(a.keeps("Xerox", "PARC", &name("One")));
        a.add_keeper("Xerox", "PARC", &name("One")).unwrap();
        a.add_keeper("Xerox", "PARC", &name("One")).unwrap();
        assert!(a.keeps("xerox", "parc", &name("one")) && !a.keeps("Xerox", "PARC", &name("Two")));
        a.add_keeper("Xerox", "PARC", &name("Two")).unwrap();
        a.stop_keeping("Xerox", "PARC", &name("One")).unwrap();
        assert_eq!(a.keepers("Xerox", "PARC"), Some(vec![Name::new("Two", GLUE, GLUE)]));
    }
}
