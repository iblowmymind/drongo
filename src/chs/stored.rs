//! An entry as Xerox's Clearinghouses store it, compare it and send it to
//! one another (Services 11.2 `CHObjectHandler`, `CHObjectHandlerGroups`):
//! what a Drongo that lets them join gives them and takes from them.  Its
//! own database holds the same as rows with a stamp each (chs/system.rs).
//!
//! All words: a count of changes; the object's stamp; its properties by
//! number.  A property is ten words of header and its content: an item's
//! words, or a group's members by organization and domain.  Property 0 is
//! the object's name, 1 what an alias stands for, 6 and 7 the strong and
//! simple keys, sealed.  An access list is a property with the number of
//! what it guards.  What was deleted stays for 30 days, marked so.

use super::system::{glue_of, hex, is_glue, unhex, Key, GLUE};
use super::{crypto, property, AccessList, Database, Error, Name, Result, Scope};
use crate::xns::courier::{Malformed, Reader, Writer};
use crate::xns::xchar;
use rusqlite::{params, Connection};
use serde_json::{json, Value as Json};
use std::cmp::Ordering;

/// The keys built into every Xerox Clearinghouse, Authentication and Mail
/// Service, for the names these services share, and the one it seals
/// entries' keys with (Services 11.2 `SharedKeysKeysImpl`).
pub const AUTHENTICATION_KEY: crypto::Block = [0xf1, 0x13, 0xa1, 0xe6, 0x89, 0x23, 0xc4, 0xad];
pub const CLEARINGHOUSE_KEY: crypto::Block = [0xc8, 0x7a, 0xe3, 0x76, 0x85, 0xf1, 0xdf, 0xa7];
pub const MAIL_KEY: crypto::Block = [0x2f, 0x2c, 0x6b, 0x76, 0x5b, 0xa8, 0x19, 0x68];
const SEALING_KEY: crypto::Block = [0x3e, 0xf8, 0xf1, 0xea, 0x5d, 0x45, 0x75, 0x4c];

/// What is behind a strong and a simple key, sealed (`KeyStoreImpl.9`).
const STRONG_MARK: u16 = 12345;
const SIMPLE_MARK: u16 = 56789;

const NAME: u32 = 0;
const ALIAS_OF: u32 = 1;

/// The properties that hold an entry's keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyProperty {
    Strong = property::AUTH_KEYS as isize,
    Simple = 7,
}

impl KeyProperty {
    pub fn of(number: u32) -> Option<KeyProperty> {
        [KeyProperty::Strong, KeyProperty::Simple].into_iter().find(|k| *k as u32 == number)
    }

    /// A key as an entry holds it: when it was set, the key and its mark.
    fn seal(self, key: &[u8], set: u32) -> Vec<u16> {
        let mut w = Writer::default();
        w.long(set).bytes(key).word(self.mark());
        super::blob_item(&crypto::cbcc_encrypt(&SEALING_KEY, &w.done()))
    }

    fn unseal(self, words: &[u16]) -> Option<Vec<u8>> {
        let b = crypto::cbcc_decrypt(&SEALING_KEY, &super::item_blob(words))?;
        let end = 4 + match self {
            KeyProperty::Strong => 8,
            KeyProperty::Simple => 2,
        };
        (b.get(end..end + 2)? == self.mark().to_be_bytes()).then(|| b[4..end].to_vec())
    }

    fn mark(self) -> u16 {
        match self {
            KeyProperty::Strong => STRONG_MARK,
            KeyProperty::Simple => SIMPLE_MARK,
        }
    }
}

/// Which of a property's lists a value is: its own, or one of access
/// ([`AccessList`]'s words).
const OWN: u16 = 1;

const ALIVE: u16 = 1;
const DELETED: u16 = 2;
/// The last of its level.
const LAST: u16 = 4;

/// How long a deletion is told (`CHTimeImpl.5`), in seconds.
const KEPT: i64 = 30 * 24 * 60 * 60;
/// Xerox's clocks start here (1968), and an earlier time is a far later one.
const EARLIEST: i64 = 2_114_294_400;

/// Seconds a system's clock is ahead of this machine's.
#[derive(Clone, Copy, Debug)]
pub struct Clock(pub i64);

impl Clock {
    fn sent(self, ms: i64) -> u32 {
        (ms.div_euclid(1000) + self.0 + crate::xns::filing::tree::XEROX_EPOCH).clamp(EARLIEST, i64::from(u32::MAX)) as u32
    }

    fn taken(self, time: u32) -> i64 {
        (i64::from(time) - self.0 - crate::xns::filing::tree::XEROX_EPOCH) * 1000
    }

    fn now(self) -> i64 {
        crate::store::now_unix() + self.0 + crate::xns::filing::tree::XEROX_EPOCH
    }
}

/// When and at which machine something was last changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp {
    pub time: u32,
    pub host: [u8; 6],
}

impl Stamp {
    fn new(time: i64, host: i64, clock: Clock) -> Stamp {
        Stamp { time: clock.sent(time), host: super::system::processor(host) }
    }

    pub fn write(self, w: &mut Writer) {
        w.long(self.time).bytes(&self.host);
    }

    pub fn read(r: &mut Reader) -> std::result::Result<Stamp, Malformed> {
        let time = r.long()?;
        let mut host = [0; 6];
        host.copy_from_slice(r.take(6)?);
        Ok(Stamp { time, host })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Alive,
    Deleted,
}

impl State {
    fn of(alive: bool) -> State {
        if alive { State::Alive } else { State::Deleted }
    }

    fn word(self) -> u16 {
        match self {
            State::Alive => ALIVE,
            State::Deleted => DELETED,
        }
    }

    fn read(w: u16) -> std::result::Result<State, Malformed> {
        match w & 3 {
            ALIVE => Ok(State::Alive),
            DELETED => Ok(State::Deleted),
            _ => Err(Malformed),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Member {
    name: Name,
    state: State,
    stamp: Stamp,
}

#[derive(Clone, Debug, PartialEq)]
enum Content {
    Item(Vec<u16>),
    Group(Vec<Member>),
}

#[derive(Clone, Debug, PartialEq)]
struct Property {
    number: u32,
    list: u16,
    state: State,
    stamp: Stamp,
    content: Content,
}

/// What a server tells of an entry without sending it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub object: String,
    pub checksum: u16,
    pub stamp: Stamp,
}

impl Described {
    pub fn write(&self, w: &mut Writer) {
        w.string(&self.object).word(self.checksum);
        self.stamp.write(w);
    }

    pub fn read(r: &mut Reader) -> std::result::Result<Described, Malformed> {
        Ok(Described { object: r.string()?, checksum: r.word()?, stamp: Stamp::read(r)? })
    }
}

/// An entry's stored form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored(Vec<u8>);

impl Stored {
    pub fn from_bytes(b: Vec<u8>) -> Stored {
        Stored(b)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Everything but the count of changes is summed (`CHObjectHandler.36`).
    pub fn describe(&self, object: &str) -> Described {
        let stamp = self.0.get(2..).and_then(|b| Stamp::read(&mut Reader::new(b)).ok()).unwrap_or(Stamp { time: EARLIEST as u32, host: [0; 6] });
        Described { object: object.to_string(), checksum: crate::xns_checksum(self.0.get(2..).unwrap_or_default()), stamp }
    }
}

fn name_words(n: &Name) -> Vec<u16> {
    let mut w = Writer::default();
    n.write(&mut w);
    super::blob_item(&w.done())
}

fn words_name(words: &[u16]) -> std::result::Result<Name, Malformed> {
    Name::read(&mut Reader::new(&super::item_blob(words)))
}

fn in_order(a: &Name, b: &Name) -> Ordering {
    xchar::compare(&a.organization, &b.organization).then_with(|| xchar::compare(&a.domain, &b.domain)).then_with(|| xchar::compare(&a.object, &b.object))
}

/// One level of a group: the names in it, each with what is behind it.
struct Level(Vec<(u16, Stamp, String, Option<Vec<u8>>)>);

impl Level {
    fn write(self) -> Vec<u8> {
        let mut w = Writer::default();
        let n = self.0.len();
        for (i, (flags, stamp, name, inner)) in self.0.into_iter().enumerate() {
            w.word(flags | if i + 1 == n { LAST } else { 0 });
            stamp.write(&mut w);
            w.string(&name);
            if let Some(inner) = inner {
                w.word((inner.len() / 2) as u16).bytes(&inner);
            }
        }
        w.done()
    }
}

/// A group's members, by organization and domain.
fn write_members(mut members: Vec<Member>) -> Vec<u8> {
    members.sort_by(|a, b| in_order(&a.name, &b.name));
    let latest = |m: &[Member]| m.iter().map(|m| m.stamp).max().unwrap_or(Stamp { time: 0, host: [0; 6] });
    let organizations = members
        .chunk_by(|a, b| xchar::equivalent(&a.name.organization, &b.name.organization))
        .map(|o| {
            let domains = o
                .chunk_by(|a, b| xchar::equivalent(&a.name.domain, &b.name.domain))
                .map(|d| {
                    let names = d.iter().map(|m| (m.state.word(), m.stamp, m.name.object.clone(), None)).collect();
                    (0, latest(d), d[0].name.domain.clone(), Some(Level(names).write()))
                })
                .collect();
            (0, latest(o), o[0].name.organization.clone(), Some(Level(domains).write()))
        })
        .collect();
    Level(organizations).write()
}

/// What each name of a level holds, to its last.
fn each(b: &[u8], mut f: impl FnMut(u16, Stamp, String, &mut Reader) -> std::result::Result<(), Malformed>) -> std::result::Result<(), Malformed> {
    let r = &mut Reader::new(b);
    while !r.rest().is_empty() {
        let flags = r.word()?;
        let (stamp, name) = (Stamp::read(r)?, r.string()?);
        f(flags, stamp, name, r)?;
    }
    Ok(())
}

fn inner<'a>(r: &mut Reader<'a>) -> std::result::Result<&'a [u8], Malformed> {
    let n = r.word()?;
    r.take(2 * usize::from(n))
}

fn read_members(b: &[u8]) -> std::result::Result<Vec<Member>, Malformed> {
    let mut members = Vec::new();
    each(b, |_, _, organization, r| {
        each(inner(r)?, |_, _, domain, r| {
            each(inner(r)?, |flags, stamp, object, _| {
                members.push(Member { name: Name::new(&object, &domain, &organization), state: State::read(flags)?, stamp });
                Ok(())
            })
        })
    })?;
    Ok(members)
}

/// The stored form of properties, which go in the order of their numbers.
fn write(mut properties: Vec<Property>) -> Stored {
    properties.sort_by_key(|p| (p.number, p.list));
    let mut w = Writer::default();
    w.word(1);
    properties.iter().map(|p| p.stamp).max().unwrap_or(Stamp { time: EARLIEST as u32, host: [0; 6] }).write(&mut w);
    let n = properties.len();
    for (i, p) in properties.into_iter().enumerate() {
        let (kind, content) = match p.content {
            Content::Item(words) => (0, super::item_blob(&words)),
            Content::Group(members) => (1, write_members(members)),
        };
        w.word(p.list << 3 | p.state.word() | if i + 1 == n { LAST } else { 0 });
        p.stamp.write(&mut w);
        w.long(p.number).word(kind).word((content.len() / 2) as u16).bytes(&content);
    }
    Stored(w.done())
}

fn read(s: &Stored) -> std::result::Result<Vec<Property>, Malformed> {
    let r = &mut Reader::new(&s.0);
    r.word()?;
    Stamp::read(r)?;
    let mut properties = Vec::new();
    loop {
        let flags = r.word()?;
        let stamp = Stamp::read(r)?;
        let (number, kind) = (r.long()?, r.word()?);
        let content = inner(r)?;
        let content = if kind == 0 { Content::Item(super::blob_item(content)) } else { Content::Group(read_members(content)?) };
        properties.push(Property { number, list: flags >> 3 & 3, state: State::read(flags)?, stamp, content });
        if flags & LAST != 0 {
            return Ok(properties);
        }
    }
}

/// What an entry's access lists guard: a property of its own, or, for the
/// entry that names a domain's or an organization's servers, that domain or
/// organization (`CHReader.4`).
fn scope_of(name: &Name, number: u32) -> Scope {
    if number == property::MEMBERS && is_glue(&name.organization) {
        if is_glue(&name.domain) {
            return Scope::Organization(name.object.clone());
        }
        return Scope::Domain(name.domain.clone(), name.object.clone());
    }
    Scope::Property(name.clone(), number)
}

/// One stamped row of an entry, as chs/system.rs keeps it.
struct Row {
    property: u32,
    member: Name,
    state: State,
    stamp: Stamp,
}

/// The stamped rows of `kind` whose object is `parts`.
fn rows(c: &Connection, kind: &str, parts: [&str; 3], clock: Clock) -> Result<Vec<Row>> {
    let mut q = c.prepare_cached("SELECT property, member_organization, member_domain, member, time, host, alive FROM stamps WHERE kind = ?1 AND organization = ?2 AND domain = ?3 AND object = ?4")?;
    let v = q
        .query_map(params![kind, parts[0], parts[1], parts[2]], |r| {
            Ok(Row {
                property: r.get::<_, i64>(0)? as u32,
                member: Name { organization: r.get(1)?, domain: r.get(2)?, object: r.get(3)? },
                state: State::of(r.get(6)?),
                stamp: Stamp::new(r.get(4)?, r.get(5)?, clock),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

impl Database {
    /// The stored form of the entry of exactly this name, an alias's too;
    /// none if there never was one, or it is long deleted.
    pub fn stored(&self, name: &Name, clock: Clock) -> Result<Option<Stored>> {
        let c = self.db.lock();
        self.stored_in(&c, name, clock)
    }

    fn stored_in(&self, c: &Connection, name: &Name, clock: Clock) -> Result<Option<Stored>> {
        let parts = [name.organization.as_str(), &name.domain, &name.object];
        let told = |state: State, stamp: Stamp| state == State::Alive || clock.now() - i64::from(stamp.time) < KEPT;
        let Some(object) = rows(c, "o", parts, clock)?.into_iter().next().filter(|r| told(r.state, r.stamp)) else { return Ok(None) };
        let own = |number, state, stamp, content| Property { number, list: OWN, state, stamp, content };
        let key = |kind, property| Key::of(kind, name, property, &Name::default());
        // Its name as the object has it, not as the caller wrote it.
        let spelled = c.query_row("SELECT organization, domain, object FROM stamps WHERE kind = 'o' AND organization = ?1 AND domain = ?2 AND object = ?3", params![parts[0], parts[1], parts[2]], |r| Ok(Name { organization: r.get(0)?, domain: r.get(1)?, object: r.get(2)? }))?;
        let mut all = vec![own(NAME, object.state, object.stamp, Content::Item(name_words(&spelled)))];
        if object.state == State::Deleted {
            return Ok(Some(write(all)));
        }
        if let Json::Array(of) = self.value_sent(c, &key("o", 0))? {
            let part = |i: usize| of.get(i).and_then(Json::as_str).unwrap_or_default();
            all.push(own(ALIAS_OF, State::Alive, object.stamp, Content::Item(name_words(&Name::new(part(2), part(1), part(0))))));
            return Ok(Some(write(all)));
        }
        let members = rows(c, "m", parts, clock)?;
        for r in rows(c, "p", parts, clock)?.into_iter().filter(|r| told(r.state, r.stamp)) {
            if r.state == State::Deleted {
                all.push(own(r.property, r.state, r.stamp, Content::Item(Vec::new())));
                continue;
            }
            if let Some(item) = self.value_sent(c, &key("p", r.property))?.as_str().and_then(unhex) {
                all.push(own(r.property, r.state, r.stamp, Content::Item(super::blob_item(&item))));
            } else {
                let members: Vec<Member> = members.iter().filter(|m| m.property == r.property && told(m.state, m.stamp)).map(|m| Member { name: m.member.clone(), state: m.state, stamp: m.stamp }).collect();
                // A group is as new as the newest change to its members.
                let stamp = members.iter().map(|m| m.stamp).fold(r.stamp, Stamp::max);
                all.push(own(r.property, r.state, stamp, Content::Group(members)));
            }
            let scope = scope_of(&spelled, r.property).key();
            let lists = rows(c, "a", ["", "", &scope], clock)?;
            for list in [AccessList::Read, AccessList::Administrators, AccessList::SelfControl] {
                let members: Vec<Member> = lists.iter().filter(|m| m.property == list as u32 && told(m.state, m.stamp)).map(|m| Member { name: m.member.clone(), state: m.state, stamp: m.stamp }).collect();
                if let Some(stamp) = members.iter().map(|m| m.stamp).max() {
                    all.push(Property { number: r.property, list: list as u16, state: State::Alive, stamp, content: Content::Group(members) });
                }
            }
        }
        for r in rows(c, "k", parts, clock)? {
            let keys = self.value_sent(c, &key("k", 0))?;
            let kept = |i: usize| keys.get(i).and_then(Json::as_str).and_then(unhex);
            for (number, value) in [(KeyProperty::Strong, kept(1)), (KeyProperty::Simple, kept(0))] {
                let state = State::of(value.is_some());
                if told(state, r.stamp) {
                    all.push(own(number as u32, state, r.stamp, Content::Item(value.map(|k| number.seal(&k, r.stamp.time)).unwrap_or_default())));
                }
            }
        }
        Ok(Some(write(all)))
    }

    /// Every entry of a domain, those deleted lately too.
    pub fn described(&self, organization: &str, domain: &str, clock: Clock) -> Result<Vec<Described>> {
        let c = self.db.lock();
        let mut q = c.prepare_cached("SELECT object FROM stamps WHERE kind = 'o' AND organization = ?1 AND domain = ?2 ORDER BY object")?;
        let names: Vec<String> = q.query_map([organization, domain], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut v = Vec::with_capacity(names.len());
        for object in names {
            if let Some(s) = self.stored_in(&c, &Name::new(&object, domain, organization), clock)? {
                v.push(s.describe(&object));
            }
        }
        Ok(v)
    }

    /// Take up an entry another server stored: each part of it that was
    /// changed later than what is here.  How many rows that changed.
    pub fn take_up_stored(&self, s: &Stored, clock: Clock) -> Result<usize> {
        let bad = |_| Error::Other("another server's entry could not be read".into());
        let properties = read(s).map_err(bad)?;
        let named = |number| match properties.iter().find(|p| p.number == number && p.list == OWN) {
            Some(Property { state, stamp, content: Content::Item(words), .. }) => words_name(words).ok().map(|n| (n, *state, *stamp)),
            _ => None,
        };
        let (name, state, stamp) = named(NAME).ok_or(Malformed).map_err(bad)?;
        let mut taken = Vec::new();
        let mut take = |key: Key, state: State, stamp: Stamp, value: Json| taken.push((key, clock.taken(stamp.time), super::system::number(stamp.host), state == State::Alive, value));
        let nobody = Name::default();
        // A domain or an organization is there as long as an entry names its
        // servers, which those of the servers themselves do not.
        let names_servers = state == State::Deleted || properties.iter().any(|p| p.number == property::MEMBERS && p.state == State::Alive);
        if is_glue(&name.organization) && !is_glue(&name.object) && names_servers {
            let (organization, domain) = if is_glue(&name.domain) { (GLUE, name.object.as_str()) } else { (name.domain.as_str(), name.object.as_str()) };
            if !(state == State::Alive && self.domain_exists(organization, domain)) {
                take(Key::of("d", &Name::new("", domain, organization), 0, &nobody), state, stamp, Json::Null);
            }
            if is_glue(&name.domain) && state == State::Alive && !self.organization_exists(&name.object) {
                take(Key::of("g", &Name::new("", "", &name.object), 0, &nobody), state, stamp, Json::Null);
            }
        }
        if state == State::Deleted {
            // All of it goes, at that time.
            for (kind, property, member) in self.parts_of(&name)? {
                take(Key::of(kind, &name, property, &member), state, stamp, Json::Null);
            }
            take(Key::of("o", &name, 0, &nobody), state, stamp, Json::Null);
            return self.take_rows(taken, None);
        }
        let of = named(ALIAS_OF).filter(|(_, state, _)| *state == State::Alive);
        take(Key::of("o", &name, 0, &nobody), state, stamp, of.map_or(Json::Null, |(n, _, _)| json!([n.organization, n.domain, n.object])));
        let mut keys: Option<Stamp> = None;
        let (mut simple, mut strong) = (self.simple_key(&name).map(|k| k.to_be_bytes().to_vec()), self.strong_key(&name).map(|k| k.to_vec()));
        for p in properties.into_iter().filter(|p| p.number > ALIAS_OF) {
            let number = p.number;
            if let (OWN, Some(key), Content::Item(words)) = (p.list, KeyProperty::of(number), &p.content) {
                keys = keys.max(Some(p.stamp));
                let value = if p.state == State::Alive { key.unseal(words) } else { None };
                match key {
                    KeyProperty::Strong => strong = value,
                    KeyProperty::Simple => simple = value,
                }
                continue;
            }
            match (p.list, p.content) {
                (OWN, content) => {
                    let value = match &content {
                        Content::Item(words) if p.state == State::Alive => Json::from(hex(&super::item_blob(words))),
                        _ => Json::Null,
                    };
                    take(Key::of("p", &name, number, &nobody), p.state, p.stamp, value);
                    if let Content::Group(members) = content {
                        for m in members {
                            take(Key::of("m", &name, number, &m.name), m.state, m.stamp, Json::Null);
                        }
                    }
                }
                (list, Content::Group(members)) => {
                    let scope = Name::new(&scope_of(&name, number).key(), "", "");
                    for m in members {
                        take(Key::of("a", &scope, u32::from(list), &m.name), m.state, m.stamp, Json::Null);
                    }
                }
                (_, Content::Item(_)) => {}
            }
        }
        if let Some(stamp) = keys {
            let hexed = |k: Option<Vec<u8>>| k.map_or(Json::Null, |k| Json::from(hex(&k)));
            // The key Grapevine checks was made from the same password.
            let same = self.simple_key(&name).map(|k| k.to_be_bytes().to_vec()) == simple;
            let grapevine = self.grapevine_key(&name).filter(|_| same).map(|k| k.iter().flat_map(|w| w.to_be_bytes()).collect());
            take(Key::of("k", &name, 0, &nobody), State::Alive, stamp, json!([hexed(simple), hexed(strong), hexed(grapevine)]));
        }
        self.take_rows(taken, None)
    }

    /// The entry a pattern names and one of its keys, as an item.
    pub fn key_item(&self, pattern: &Name, property: KeyProperty) -> Result<(Name, Option<Vec<u16>>)> {
        let name = self.lookup(&self.strongly_keyed(pattern))?;
        let set = Clock(0).sent(0);
        let item = match property {
            KeyProperty::Strong => self.strong_key(&name).map(|k| property.seal(&k, set)),
            KeyProperty::Simple => self.simple_key(&name).map(|k| property.seal(&k.to_be_bytes(), set)),
        };
        Ok((name, item))
    }

    /// Set one of an entry's keys from such an item, or take it away.
    pub fn set_key_item(&self, name: &Name, property: KeyProperty, item: Option<&[u16]>) -> Result<()> {
        let bad = || Error::Other("a key could not be read".into());
        let key = item.map(|i| property.unseal(i).ok_or_else(bad)).transpose()?;
        match property {
            KeyProperty::Strong => self.set_strong_key(name, key.map(|k| k.try_into().map_err(|_| bad())).transpose()?),
            KeyProperty::Simple => self.set_simple_key(name, key.map(|k| k.try_into().map(u16::from_be_bytes).map_err(|_| bad())).transpose()?),
        }
    }

    /// What an entry here holds: its rows' kinds, properties and members.
    fn parts_of(&self, name: &Name) -> Result<Vec<(&'static str, u32, Name)>> {
        let c = self.db.lock();
        let mut v = Vec::new();
        for kind in ["p", "m", "k"] {
            v.extend(rows(&c, kind, [&name.organization, &name.domain, &name.object], Clock(0))?.into_iter().filter(|r| r.state == State::Alive).map(|r| (kind, r.property, r.member)));
        }
        Ok(v)
    }

    // --- Xerox's own servers ---

    /// Whether Xerox's own Clearinghouses can be servers of this system:
    /// the names its services share then have the keys built into those,
    /// which every server of the system hears of as of any key.
    pub fn admits_xerox(&self) -> bool {
        self.strong_key(&crate::xns::authentication::clearinghouse_well_known()) == Some(CLEARINGHOUSE_KEY)
    }

    /// Let Xerox's own servers join, or no longer: then the shared names
    /// get keys nobody else has, and those servers keep no domain any more.
    pub fn admit_xerox(&self, admitted: bool) -> Result<()> {
        use crate::xns::authentication::{clearinghouse_well_known, mail_well_known, well_known};
        if admitted == self.admits_xerox() {
            return Ok(());
        }
        for (name, key) in [(well_known(), AUTHENTICATION_KEY), (clearinghouse_well_known(), CLEARINGHOUSE_KEY), (mail_well_known(), MAIL_KEY)] {
            let key = if admitted { key } else { crypto::odd_parity(crate::prefix::secret::random::<8>().map_err(|e| Error::Other(e.to_string()))?) };
            self.enter(&name, &[])?;
            self.set_strong_key(&name, Some(key))?;
        }
        if !admitted {
            for server in self.xerox_servers() {
                for (o, d) in self.all_domains()? {
                    let _ = self.delete_member(&glue_of(&o, &d), property::MEMBERS, &server);
                }
                let _ = self.delete_object(&server);
            }
        }
        Ok(())
    }

    /// The Clearinghouse servers of this system that are no Drongo, by
    /// their names in `CHServers:CHServers`.
    pub fn xerox_servers(&self) -> Vec<Name> {
        let own: Vec<Name> = self.servers().iter().map(|m| super::system::clearinghouse_name(&m.name)).collect();
        let kept = self.all_domains().unwrap_or_default().into_iter().flat_map(|(o, d)| self.keepers(&o, &d).unwrap_or_default());
        // One that has just made itself known keeps nothing yet.
        let known = self.list_objects(&Name::new("*", GLUE, GLUE), property::ADDRESS_LIST).unwrap_or_default().into_iter().map(|o| Name::new(&o, GLUE, GLUE)).filter(|n| !crate::xns::authentication::is_well_known(n));
        let mut v: Vec<Name> = Vec::new();
        for n in kept.chain(known) {
            if !own.iter().chain(&v).any(|k| k.same(&n)) {
                v.push(n);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: Clock = Clock(0);

    fn name(object: &str) -> Name {
        Name::new(object, "PARC", "Xerox")
    }

    fn server(host: u8) -> Database {
        let db = Database::memory(Name::new("", "PARC", "Xerox"));
        db.stamp_with([0, 0, 0xAA, 0, 0, host]).unwrap();
        db
    }

    /// `to` takes up what `from` describes otherwise, as two of Xerox's
    /// servers do; how many entries that were.
    fn copy(to: &Database, from: &Database) -> usize {
        let mut n = 0;
        for (o, d) in [(GLUE, GLUE), (GLUE, "Xerox"), ("Xerox", "PARC")] {
            let here = to.described(o, d, CLOCK).unwrap();
            for e in from.described(o, d, CLOCK).unwrap().iter().filter(|e| !here.contains(e)) {
                let s = from.stored(&Name::new(&e.object, d, o), CLOCK).unwrap().unwrap();
                to.take_up_stored(&s, CLOCK).unwrap();
                n += 1;
            }
        }
        n
    }

    fn parc() -> Database {
        let db = server(1);
        db.create_organization("Xerox").unwrap();
        db.create_domain("Xerox", "PARC").unwrap();
        db.add_keeper("Xerox", "PARC", &name("Drongo")).unwrap();
        crate::xns::add_user(&db, &name("Zoe"), "secret one", None, "Zoë").unwrap();
        crate::xns::add_user(&db, &name("Bob"), "secret two", None, "Bob").unwrap();
        crate::xns::add_group(&db, &name("Staff"), "Everyone").unwrap();
        for m in [name("Zoe"), Name::new("*", "KSP", "Fuji Xerox"), name("Bob")] {
            db.add_member(&name("Staff"), property::MEMBERS, &m).unwrap();
        }
        db.create_alias(&name("Annie"), &name("Zoe")).unwrap();
        db.set_acl(&Scope::Domain("Xerox".into(), "PARC".into()), AccessList::Administrators, &name("Zoe"), true).unwrap();
        db.set_acl(&Scope::Property(name("Staff"), property::MEMBERS), AccessList::SelfControl, &name("Bob"), true).unwrap();
        db
    }

    #[test]
    fn a_domain_copied_entry_by_entry_says_all_the_first_one_does_passwords_too() {
        let (a, b) = (parc(), server(2));
        // An alias met before its object is told again.
        copy(&b, &a);
        copy(&b, &a);
        assert!(b.check_password(&name("Annie"), "secret one") && b.check_password(&name("Bob"), "secret two"));
        assert!(b.administers(&name("Zoe"), "Xerox", "PARC") && !b.administers(&name("Bob"), "Xerox", "PARC"));
        assert_eq!(b.retrieve_members(&name("staff"), property::MEMBERS).unwrap().1.len(), 3);
        assert_eq!(b.acl(&Scope::Property(name("Staff"), property::MEMBERS), AccessList::SelfControl).unwrap(), [name("Bob")]);
        assert_eq!(b.keepers("Xerox", "PARC").unwrap(), a.keepers("Xerox", "PARC").unwrap());
        assert_eq!(copy(&b, &a), 0, "both describe every entry alike");
    }

    #[test]
    fn what_is_changed_or_deleted_at_either_copy_reaches_the_other() {
        let (a, b) = (parc(), server(2));
        copy(&b, &a);
        copy(&b, &a);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        b.delete_object(&name("Zoe")).unwrap();
        b.delete_member(&name("Staff"), property::MEMBERS, &name("Bob")).unwrap();
        b.set_password(&name("Bob"), "from b").unwrap();
        a.add_member(&name("Staff"), property::MEMBERS, &name("Cyd")).unwrap();
        for _ in 0..2 {
            copy(&a, &b);
            copy(&b, &a);
        }
        for db in [&a, &b] {
            assert!(db.distinguished(&name("Zoe")).is_none() && db.distinguished(&name("Annie")).is_none());
            assert!(db.check_password(&name("Bob"), "from b"));
            assert_eq!(db.retrieve_members(&name("Staff"), property::MEMBERS).unwrap().1, [Name::new("*", "KSP", "Fuji Xerox"), name("Cyd"), name("Zoe")]);
        }
        assert_eq!(copy(&a, &b), 0);
    }

    #[test]
    fn an_entry_is_stored_word_for_word_as_services_does() {
        let s = write(vec![
            Property { number: 3, list: OWN, state: State::Alive, stamp: Stamp { time: 0x9000_0002, host: [0, 0, 0xAA, 0, 0, 1] }, content: Content::Group(vec![Member { name: Name::new("Cat", "B", "A"), state: State::Alive, stamp: Stamp { time: 0x9000_0002, host: [0, 0, 0xAA, 0, 0, 1] } }]) },
            Property { number: 0, list: OWN, state: State::Alive, stamp: Stamp { time: 0x9000_0001, host: [0, 0, 0xAA, 0, 0, 2] }, content: Content::Item(vec![1, 0x4100]) },
        ]);
        #[rustfmt::skip]
        assert_eq!(super::super::blob_item(s.bytes()), [
            1, 0x9000, 2, 0, 0xAA00, 1,
            // The name: alive, of its own list.
            0o11, 0x9000, 1, 0, 0xAA00, 2, 0, 0, 0, 2, 1, 0x4100,
            // The group: also the last; an organization, a domain, a member.
            0o15, 0x9000, 2, 0, 0xAA00, 1, 0, 3, 1, 27,
            4, 0x9000, 2, 0, 0xAA00, 1, 1, 0x4100, 18,
            4, 0x9000, 2, 0, 0xAA00, 1, 1, 0x4200, 9,
            5, 0x9000, 2, 0, 0xAA00, 1, 3, 0x4361, 0x7400,
        ]);
        assert_eq!(write(read(&s).unwrap()), s);
    }

    #[test]
    fn letting_xerox_servers_join_is_known_to_every_server_and_can_be_taken_back() {
        let db = parc();
        assert!(!db.admits_xerox());
        db.admit_xerox(true).unwrap();
        assert!(db.admits_xerox());
        let real = Name::new("Real", GLUE, GLUE);
        db.create_object(&real).unwrap();
        db.add_member(&glue_of("Xerox", "PARC"), property::MEMBERS, &real).unwrap();
        assert_eq!(db.xerox_servers().iter().filter(|n| n.same(&real)).count(), 1);
        db.admit_xerox(false).unwrap();
        assert!(!db.admits_xerox() && !db.xerox_servers().iter().any(|n| n.same(&real)));
        assert_ne!(db.strong_key(&crate::xns::authentication::well_known()), Some(AUTHENTICATION_KEY));
    }

    #[test]
    fn a_servers_own_entry_is_no_organization_and_names_no_domain() {
        let (a, b) = (parc(), server(2));
        a.enter(&super::super::system::clearinghouse_name(&name("Real")), &[]).unwrap();
        a.add_keeper("Xerox", "PARC", &name("Real")).unwrap();
        for _ in 0..2 {
            copy(&b, &a);
        }
        let of_servers: Vec<String> = b.all_domains().unwrap().into_iter().filter(|(o, _)| o == GLUE).map(|(_, d)| d).collect();
        assert_eq!(of_servers, ["Xerox"]);
        assert!(!b.organization_exists("Real") && b.organization_exists("Xerox"));
    }
}
