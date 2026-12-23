//! Long lists for a manager, searched, sorted, counted and cut into
//! pages on the server: the Clearinghouse's objects over every domain,
//! the drawers of one volume, the entries of every access list, and what
//! one name can reach.

use super::{bad, ch, refused, Call, Fault};
use crate::chs::search::{Order, Query};
use crate::chs::{covers, item_string, property, AccessList, Name, Scope};
use crate::server::peers::Reach;
use crate::volumes::{rights, Entries, Grant, EVERYONE};
use crate::xns::KINDS;
use serde_json::{json, Value};

/// The rows of a page when a call gives no `limit`, and the most it may ask.
const PAGE: u64 = 100;
const LARGEST_PAGE: u64 = 1000;
/// The kind of an object that is none of `xns::KINDS`.
const OTHER: &str = "Other";
/// A drawer with a page limit is listed with its volume from this full.
const FILLING: f64 = 0.5;

/// `offset` and `limit` of a call.
pub(super) fn page(c: &Call) -> Result<(usize, usize), Fault> {
    let whole = |n: u64| usize::try_from(n).unwrap_or(usize::MAX);
    Ok((whole(c.number("offset")?.unwrap_or(0)), whole(c.number("limit")?.unwrap_or(PAGE).clamp(1, LARGEST_PAGE))))
}

fn store(e: &crate::prefix::Error) -> Fault {
    refused(e.to_string())
}

fn kind_text(kind: Option<u32>) -> &'static str {
    kind.and_then(|p| KINDS.iter().find(|(k, _)| *k == p)).map_or(OTHER, |(_, name)| name)
}

/// The property of the kind a call names; None for `OTHER`.
fn kind_named(v: &Value) -> Result<Option<u32>, Fault> {
    let k = v.as_str().ok_or_else(|| bad("a kind of object must be a string"))?;
    if k == OTHER {
        return Ok(None);
    }
    KINDS.iter().find(|(_, name)| name.eq_ignore_ascii_case(k)).map(|(p, _)| Some(*p)).ok_or_else(|| bad(format!("no kind of object \"{k}\"")))
}

pub fn chs_search(c: &Call) -> Result<Value, Fault> {
    let kinds = match c.params.get("kinds") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(all)) => all.iter().map(kind_named).collect::<Result<_, _>>()?,
        Some(_) => return Err(bad("\"kinds\" must be a list of kinds")),
    };
    let order = match c.text_or("order", "name")? {
        "name" => Order::Name,
        "domain" => Order::Domain,
        "organization" => Order::Organization,
        "kind" => Order::Kind,
        _ => return Err(bad("\"order\" is name, domain, organization or kind")),
    };
    let (offset, limit) = page(c)?;
    let q = Query {
        text: c.text_or("text", "")?.to_string(),
        organization: c.text_or("organization", "")?.to_string(),
        domain: c.text_or("domain", "")?.to_string(),
        kinds,
        order,
        descending: c.flag("descending")?.unwrap_or(false),
        offset,
        limit,
    };
    let found = c.server.chs.search(&q).map_err(|e| ch(&e))?;
    let objects = found
        .hits
        .iter()
        .map(|h| {
            let name = h.name.to_string();
            let (entries, owned) = c.server.fs.named(&name).map_err(|e| store(&e))?;
            Ok(json!({"name": name, "kind": kind_text(h.kind), "description": h.description, "alias": h.alias.as_ref().map(ToString::to_string), "accessEntries": entries, "drawersOwned": owned}))
        })
        .collect::<Result<Vec<Value>, Fault>>()?;
    let kinds: Vec<Value> = found.kinds.iter().map(|(k, n)| json!({"kind": kind_text(*k), "count": n})).collect();
    Ok(json!({"total": found.total, "kinds": kinds, "objects": objects}))
}

pub fn chs_domains(c: &Call) -> Result<Value, Fault> {
    let all = c.server.chs.domain_sizes().map_err(|e| ch(&e))?;
    let servers = |o: &str, d: &str| -> Vec<Value> { c.server.served_by(&Scope::Domain(o.into(), d.into())).iter().map(|(n, reach)| json!({"name": n.to_string(), "up": *reach == Reach::Up})).collect() };
    Ok(all.into_iter().filter(|(o, _, _)| !crate::chs::system::is_glue(o)).map(|(o, d, n)| json!({"servers": servers(&o, &d), "organization": o, "domain": d, "objects": n})).collect())
}

/// The groups a name is in and the drawers its rights reach, as the File
/// Service decides them (`filing::rights`).
pub fn chs_reach(c: &Call) -> Result<Value, Fault> {
    let db = &c.server.chs;
    let who = db.distinguished(&c.name("name")?).ok_or_else(|| refused("No such name."))?;
    let groups = db.groups_of(&who).map_err(|e| ch(&e))?;
    let (domain, organization) = c.server.domain();
    let administrator = [Scope::Domain(organization.clone(), domain), Scope::Organization(organization)].iter().any(|s| db.in_acl(s, AccessList::Administrators, &who));
    // The names an access list may call each group by.
    let called: Vec<Name> = groups.iter().flat_map(|m| std::iter::once(m.group.clone()).chain(db.aliases_of(&m.group).map(|(_, a)| a).unwrap_or_default())).collect();
    let (_, entries) = c.server.fs.entries(&Entries { limit: usize::MAX, ..Entries::default() }).map_err(|e| store(&e))?;
    let mut drawers: Vec<(Grant, Vec<String>)> = Vec::new();
    for g in entries {
        let member = Name::parse(&g.member, &Name::default());
        if !covers(&member, &who) && !called.iter().any(|n| n.same(&member)) {
            continue;
        }
        match drawers.last_mut().filter(|(d, _)| (&d.volume, &d.drawer) == (&g.volume, &g.drawer)) {
            Some((d, through)) => {
                d.rights |= g.rights;
                through.push(g.member);
            }
            None => {
                let through = vec![g.member.clone()];
                drawers.push((g, through));
            }
        }
    }
    let owned = c.server.fs.owned(&who.to_string()).map_err(|e| store(&e))?;
    let mine = |g: &Grant| owned.iter().any(|(v, d)| v.eq_ignore_ascii_case(&g.volume) && d.eq_ignore_ascii_case(&g.drawer));
    Ok(json!({
        "name": who.to_string(),
        "administrator": administrator,
        "groups": groups.iter().map(|m| json!({"group": m.group.to_string(), "through": m.through.to_string()})).collect::<Vec<_>>(),
        "drawers": drawers.iter().map(|(g, through)| json!({"volume": g.volume, "drawer": g.drawer, "rights": g.rights, "through": through, "owner": mine(g)})).collect::<Vec<_>>(),
    }))
}

/// Every volume, without its drawers but for those near their page limits.
pub fn fs_volumes(c: &Call) -> Result<Value, Fault> {
    let fs = &c.server.fs;
    let counts = fs.drawer_counts().map_err(|e| store(&e))?;
    let limited = fs.limited().map_err(|e| store(&e))?;
    let volumes = fs.volumes().map_err(|e| store(&e))?;
    Ok(volumes
        .iter()
        .map(|v| {
            let filling: Vec<Value> = limited
                .iter()
                .filter(|(volume, _, _)| *volume == v.name)
                .map(|(volume, drawer, limit)| (drawer, *limit, fs.pages_lately(volume, drawer)))
                .filter(|(_, limit, pages)| *pages as f64 >= f64::from(*limit) * FILLING)
                .map(|(drawer, limit, pages)| json!({"name": drawer, "pages": pages, "pageLimit": limit}))
                .collect();
            let description = c.server.chs.retrieve_item(&Name::parse(&v.name, &Name::default()), property::FILE_SERVICE).ok().and_then(|(_, w)| item_string(&w));
            json!({"name": v.name, "state": v.state.text(), "description": description, "drawers": counts.get(&v.name).copied().unwrap_or(0), "filling": filling})
        })
        .collect())
}

/// The volume a call names, by its name on the server.
fn volume(c: &Call) -> Result<String, Fault> {
    let name = c.name("volume")?.to_string();
    c.server.fs.volume(&name).map_err(|e| store(&e))?.map(|v| v.name).ok_or_else(|| refused(format!("No volume {name}.")))
}

pub fn fs_drawers(c: &Call) -> Result<Value, Fault> {
    let volume = volume(c)?;
    let drawers = c.server.fs.summaries(&volume).map_err(|e| store(&e))?;
    Ok(drawers
        .into_iter()
        .map(|d| {
            json!({"name": d.name, "owner": d.owner, "pageLimit": d.page_limit, "pages": c.server.fs.pages_lately(&volume, &d.name),
                "entries": d.entries, "everyone": d.everyone, "path": d.host.map(|h| h.to_string_lossy().into_owned())})
        })
        .collect())
}

pub fn fs_drawer(c: &Call) -> Result<Value, Fault> {
    let volume = volume(c)?;
    let name = c.text("drawer")?;
    let d = c.server.fs.drawer(&volume, name).map_err(|e| store(&e))?.ok_or_else(|| refused(format!("There is no file drawer {name}.")))?;
    let access: Vec<Value> = d.access.iter().map(|(who, r)| json!({"member": who, "rights": r})).collect();
    Ok(json!({"name": d.name, "owner": d.owner, "pageLimit": d.page_limit, "pages": c.server.fs.pages_lately(&volume, &d.name), "access": access, "path": d.host.map(|h| h.to_string_lossy().into_owned())}))
}

pub fn fs_access(c: &Call) -> Result<Value, Fault> {
    let everyone = c.flag("everyone")?.unwrap_or(false);
    let bits = match c.number("rights")? {
        None => 0,
        Some(r) => u8::try_from(r).ok().filter(|r| r & !rights::ALL == 0).ok_or_else(|| bad("\"rights\" adds up read 1, write 2, owner 4, add 8 and remove 16"))?,
    };
    let on = match c.text_or("volume", "")? {
        "" => String::new(),
        _ => volume(c)?,
    };
    let (offset, limit) = page(c)?;
    let member = if everyone { EVERYONE } else { c.text_or("member", "")? };
    let (total, found) = c.server.fs.entries(&Entries { member: member.to_string(), exactly: everyone, rights: bits, volume: on, offset, limit }).map_err(|e| store(&e))?;
    let entries: Vec<Value> = found.iter().map(|g| json!({"volume": g.volume, "drawer": g.drawer, "member": g.member, "rights": g.rights})).collect();
    Ok(json!({"total": total, "entries": entries}))
}
