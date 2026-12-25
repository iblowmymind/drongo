//! What a manager asks of a Clearinghouse holding thousands of objects:
//! a search over every domain, a page at a time with its counts, and the
//! groups a name belongs to.  The Clearinghouse protocols look in one
//! domain at a time and return every name.

use super::system::GLUE;
use super::{covers, item_string, blob_item, property, Database, Name, Result};
use crate::xns::KINDS;
use rusqlite::types::Value as Sql;

/// What a list of objects is ordered by; the rest of the name follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Name,
    Domain,
    Organization,
    Kind,
}

/// Which objects to find.
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// Part of a name or alias; `*` matches any run of characters, and
    /// what follows a `:` is part of the domain, then the organization.
    pub text: String,
    /// Empty: every one.
    pub organization: String,
    pub domain: String,
    /// The properties of the kinds wanted (`xns::KINDS`), None for an
    /// object of none of them; empty: every one.
    pub kinds: Vec<Option<u32>>,
    pub order: Order,
    pub descending: bool,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub name: Name,
    /// The property of its kind.
    pub kind: Option<u32>,
    pub description: Option<String>,
    /// The alias the text matched, when the name itself did not.
    pub alias: Option<Name>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// How many objects of the kinds wanted match.
    pub total: usize,
    /// How many of each kind match, whatever kinds are wanted.
    pub kinds: Vec<(Option<u32>, usize)>,
    pub hits: Vec<Hit>,
}

/// A group a name belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Membership {
    pub group: Name,
    /// The member of the group that lets the name in: the name itself, a
    /// pattern, or another group the name is in.
    pub through: Name,
}

/// `part` as a LIKE pattern that finds it anywhere.
fn like(part: &str) -> String {
    let mut p = String::from("%");
    for c in part.trim().chars() {
        match c {
            '*' => p.push('%'),
            '%' | '_' | '\\' => p.extend(['\\', c]),
            c => p.push(c),
        }
    }
    p.push('%');
    p
}

impl Database {
    /// The Clearinghouse's own organization is only searched when `q` names it.
    pub fn search(&self, q: &Query) -> Result<Page> {
        // The kinds, in the order that decides which one an object is.
        let kinds = KINDS.iter().enumerate().map(|(i, (p, _))| format!("({p},{i})")).collect::<Vec<_>>().join(",");
        let mut parts = q.text.splitn(3, ':');
        let mut part = || Sql::Text(like(parts.next().unwrap_or("")));
        let (object, domain, organization) = (part(), part(), part());
        let base = format!(
            "WITH kinds(property, rank) AS (VALUES {kinds}),
             hit AS (
                SELECT o.id, o.organization, o.domain, o.name, o.name LIKE ?1 ESCAPE '\\' AS named,
                    (SELECT MIN(k.rank) FROM properties p JOIN kinds k ON k.property = p.property WHERE p.object = o.id) AS rank
                FROM objects o
                WHERE o.alias_of IS NULL
                    AND CASE ?4 WHEN '' THEN o.organization <> '{GLUE}' COLLATE XEROX ELSE o.organization = ?4 COLLATE XEROX END AND (?5 = '' OR o.domain = ?5 COLLATE XEROX)
                    AND ((o.name LIKE ?1 ESCAPE '\\' AND o.domain LIKE ?2 ESCAPE '\\' AND o.organization LIKE ?3 ESCAPE '\\')
                        OR EXISTS (SELECT 1 FROM objects a WHERE a.alias_of = o.id AND a.name LIKE ?1 ESCAPE '\\' AND a.domain LIKE ?2 ESCAPE '\\' AND a.organization LIKE ?3 ESCAPE '\\'))
             )"
        );
        let given = [object, domain, organization, Sql::Text(q.organization.trim().into()), Sql::Text(q.domain.trim().into())];
        let property_of = |rank: Option<i64>| rank.and_then(|r| usize::try_from(r).ok()).and_then(|r| KINDS.get(r)).map(|(p, _)| *p);
        let c = self.db.lock();
        let mut counts = c.prepare(&format!("{base} SELECT rank, COUNT(*) FROM hit GROUP BY rank ORDER BY rank IS NULL, rank"))?;
        let kinds: Vec<(Option<u32>, usize)> = counts
            .query_map(rusqlite::params_from_iter(given.iter()), |r| Ok((property_of(r.get(0)?), usize::try_from(r.get::<_, i64>(1)?).unwrap_or(0))))?
            .collect::<std::result::Result<_, _>>()?;
        let wanted = |k: &Option<u32>| q.kinds.is_empty() || q.kinds.contains(k);
        let total = kinds.iter().filter(|(k, _)| wanted(k)).map(|(_, n)| n).sum();
        // An object of no kind is after every rank.
        let ranks = KINDS.iter().map(|(p, _)| Some(*p)).chain([None]).enumerate().filter(|(_, k)| wanted(k));
        let only = ranks.map(|(rank, _)| rank.to_string()).collect::<Vec<_>>().join(",");
        let unknown = KINDS.len();
        let way = if q.descending { "DESC" } else { "ASC" };
        let order = match q.order {
            Order::Name => format!("name {way}, domain, organization"),
            Order::Domain => format!("domain {way}, organization, name"),
            Order::Organization => format!("organization {way}, domain, name"),
            Order::Kind => format!("rank IS NULL, rank {way}, name, domain, organization"),
        };
        let mut page = c.prepare(&format!("{base} SELECT id, organization, domain, name, rank, named FROM hit WHERE COALESCE(rank, {unknown}) IN ({only}) ORDER BY {order} LIMIT {} OFFSET {}", q.limit, q.offset))?;
        let rows: Vec<(i64, Name, Option<i64>, bool)> = page
            .query_map(rusqlite::params_from_iter(given.iter()), |r| Ok((r.get(0)?, Name { organization: r.get(1)?, domain: r.get(2)?, object: r.get(3)? }, r.get(4)?, r.get(5)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let mut item = c.prepare("SELECT item FROM properties WHERE object = ?1 AND property = ?2")?;
        let mut alias = c.prepare("SELECT organization, domain, name FROM objects WHERE alias_of = ?1 AND name LIKE ?2 ESCAPE '\\' ORDER BY name LIMIT 1")?;
        let mut hits = Vec::with_capacity(rows.len());
        for (id, name, rank, named) in rows {
            let kind = property_of(rank);
            let description = match kind {
                Some(p) => item.query_map(rusqlite::params![id, p], |r| r.get::<_, Option<Vec<u8>>>(0))?.next().transpose()?.flatten().and_then(|b| item_string(&blob_item(&b))),
                None => None,
            };
            let alias = if named {
                None
            } else {
                alias.query_map(rusqlite::params![id, given[0]], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?.next().transpose()?
            };
            hits.push(Hit { name, kind, description, alias });
        }
        Ok(Page { total, kinds, hits })
    }

    /// Every domain, and how many objects it holds (aliases not counted).
    pub fn domain_sizes(&self) -> Result<Vec<(String, String, usize)>> {
        let c = self.db.lock();
        let mut q = c.prepare(
            "SELECT d.organization, d.name, (SELECT COUNT(*) FROM objects o WHERE o.organization = d.organization AND o.domain = d.name AND o.alias_of IS NULL)
             FROM domains d ORDER BY d.organization COLLATE XEROX, d.name COLLATE XEROX",
        )?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, usize::try_from(r.get::<_, i64>(2)?).unwrap_or(0))))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The bytes the objects of a domain take: their names, and each
    /// property with its value, as Courier writes them.
    pub fn domain_size(&self, organization: &str, domain: &str) -> Result<u32> {
        // A string is its length and its bytes, made even.
        const SIZE: &str = "WITH o AS (SELECT * FROM objects WHERE organization = ?1 AND domain = ?2),
             s(bytes) AS (
                 SELECT 6 + (LENGTH(CAST(organization AS BLOB)) + 1) / 2 * 2 + (LENGTH(CAST(domain AS BLOB)) + 1) / 2 * 2 + (LENGTH(CAST(name AS BLOB)) + 1) / 2 * 2 FROM o
                 UNION ALL SELECT 6 + COALESCE(LENGTH(p.item), 0) FROM properties p JOIN o ON o.id = p.object
                 UNION ALL SELECT 6 + (LENGTH(CAST(m.organization AS BLOB)) + 1) / 2 * 2 + (LENGTH(CAST(m.domain AS BLOB)) + 1) / 2 * 2 + (LENGTH(CAST(m.name AS BLOB)) + 1) / 2 * 2
                     FROM members m JOIN o ON o.id = m.object)
             SELECT COALESCE(SUM(bytes), 0) FROM s";
        let bytes: i64 = self.db.lock().query_row(SIZE, [organization, domain], |r| r.get(0))?;
        Ok(u32::try_from(bytes).unwrap_or(u32::MAX))
    }

    /// Every object that has an item property, with the item.
    pub fn items(&self, prop: u32) -> Result<Vec<(Name, Vec<u16>)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT o.organization, o.domain, o.name, p.item FROM properties p JOIN objects o ON o.id = p.object WHERE p.property = ?1 AND p.item IS NOT NULL ORDER BY o.name")?;
        let v = q.query_map([prop], |r| Ok((Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }, blob_item(&r.get::<_, Vec<u8>>(3)?))))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Every group `who` is in, as `is_member` (through groups' members)
    /// says of each: named, matched by a pattern, or in a group that is a
    /// member of it.  Nearest first.
    pub fn groups_of(&self, who: &Name) -> Result<Vec<Membership>> {
        let who = self.complete(who);
        let c = self.db.lock();
        let name = |r: &rusqlite::Row, at: usize| -> rusqlite::Result<Name> { Ok(Name { organization: r.get(at)?, domain: r.get(at + 1)?, object: r.get(at + 2)? }) };
        // Each member of each group, by the group's row.
        let mut q = c.prepare("SELECT m.object, m.organization, m.domain, m.name FROM members m WHERE m.property = ?1 ORDER BY m.object")?;
        let members: Vec<(i64, Name)> = q.query_map([property::MEMBERS], |r| Ok((r.get(0)?, name(r, 1)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut names = c.prepare("SELECT organization, domain, name FROM objects WHERE id = ?1 OR alias_of = ?1 ORDER BY alias_of IS NOT NULL")?;
        let mut found: Vec<(i64, Membership)> = Vec::new();
        // A pattern covers the name asked about, never a group on the way.
        let mut next: Vec<(i64, Name)> = members.iter().filter(|(_, m)| covers(m, &who)).cloned().collect();
        while !next.is_empty() {
            let mut inside = Vec::new();
            for (id, through) in std::mem::take(&mut next) {
                if found.iter().any(|(f, _)| *f == id) {
                    continue;
                }
                let called: Vec<Name> = names.query_map([id], |r| name(r, 0))?.collect::<std::result::Result<_, _>>()?;
                let Some(group) = called.first().cloned() else { continue };
                found.push((id, Membership { group, through }));
                inside.extend(called);
            }
            next = members.iter().filter(|(_, m)| inside.iter().any(|g| g.same(m))).cloned().collect();
        }
        Ok(found.into_iter().map(|(_, m)| m).collect())
    }
}

#[cfg(test)]
mod tests;
