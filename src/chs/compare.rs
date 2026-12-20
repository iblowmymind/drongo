//! Compare Databases: this Clearinghouse's copies of the domains it
//! shares with another Clearinghouse are reconciled with that one's, over
//! the Clearinghouse protocol.  Drongo keeps no update times, so an
//! object or property one side lacks is copied to it; one both have but
//! with different values is counted and left as it is.

use super::{Database, Name};
use crate::xns::client::clearinghouse::Remote;
use crate::xns::client::Error;

/// What a comparison did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Domains both serve.
    pub domains: usize,
    /// Objects or properties copied here, and there.
    pub pulled: usize,
    pub pushed: usize,
    /// Properties both have, with different values.
    pub differing: usize,
    /// Copies the other Clearinghouse refused (access controls).
    pub refused: usize,
}

/// A property's value: an item or a group's members.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Item(Vec<u16>),
    Group(Vec<Name>),
}

fn local_value(db: &Database, n: &Name, prop: u32) -> Option<Value> {
    if let Ok((_, item)) = db.retrieve_item(n, prop) {
        return Some(Value::Item(item));
    }
    db.retrieve_members(n, prop).ok().map(|(_, mut m)| {
        m.sort_by_key(key);
        Value::Group(m)
    })
}

fn remote_value(r: &mut Remote, n: &Name, prop: u32) -> Result<Option<Value>, Error> {
    if let Some(item) = r.item(n, prop)? {
        return Ok(Some(Value::Item(item)));
    }
    Ok(r.members(n, prop)?.map(|mut m| {
        m.sort_by_key(key);
        Value::Group(m)
    }))
}

fn key(n: &Name) -> (String, String, String) {
    (n.organization.to_ascii_lowercase(), n.domain.to_ascii_lowercase(), n.object.to_ascii_lowercase())
}

/// Reconcile every domain both Clearinghouses serve.
pub fn compare(db: &Database, r: &mut Remote) -> Result<Outcome, Error> {
    let mut out = Outcome::default();
    let mine = db.all_domains().unwrap_or_default();
    for (org, domain) in r.domains_served()? {
        if !mine.iter().any(|(o, d)| o.eq_ignore_ascii_case(&org) && d.eq_ignore_ascii_case(&domain)) {
            continue;
        }
        out.domains += 1;
        let theirs = r.objects(&org, &domain)?;
        let ours = db.list_objects(&Name::new("*", &domain, &org), 0).unwrap_or_default();
        let mut all: Vec<String> = theirs.clone();
        for o in &ours {
            if !all.iter().any(|t| t.eq_ignore_ascii_case(o)) {
                all.push(o.clone());
            }
        }
        for object in all {
            let n = Name::new(&object, &domain, &org);
            let here = ours.iter().any(|o| o.eq_ignore_ascii_case(&object));
            let there = theirs.iter().any(|o| o.eq_ignore_ascii_case(&object));
            if !here && db.create_object(&n).is_ok() {
                out.pulled += 1;
            }
            if !there {
                if r.create(&n)? {
                    out.pushed += 1;
                } else {
                    out.refused += 1;
                    continue;
                }
            }
            let mut props = r.properties(&n)?;
            for p in db.properties(&n).map(|(_, v)| v).unwrap_or_default() {
                if !props.contains(&p) {
                    props.push(p);
                }
            }
            for p in props {
                match (local_value(db, &n, p), remote_value(r, &n, p)?) {
                    (Some(a), Some(b)) if a != b => out.differing += 1,
                    (Some(_), Some(_)) | (None, None) => {}
                    (None, Some(v)) => {
                        let ok = match &v {
                            Value::Item(i) => db.add_item(&n, p, i).is_ok(),
                            Value::Group(m) => db.add_group(&n, p, m).is_ok(),
                        };
                        out.pulled += usize::from(ok);
                    }
                    (Some(v), None) => {
                        let ok = match &v {
                            Value::Item(i) => r.add_item(&n, p, i)?,
                            Value::Group(m) => r.add_group(&n, p, m)?,
                        };
                        if ok {
                            out.pushed += 1;
                        } else {
                            out.refused += 1;
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}
