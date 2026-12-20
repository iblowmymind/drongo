//! The Adobe Service's Courier program (75, version 2).
//!
//! The procedures and their numbers are Adobe2.cr's (PARC, from the Mesa
//! 14.0 Adobe sources).  The real service does not follow Courier's
//! standard representation everywhere: PARC's hand-edited client stub
//! (AdobeP75V2ClientImpl.mesa, written to talk to the XDE service) shows
//! where it differs, and those layouts are what Drongo answers with:
//!
//! - A field list in results: each field's six tool records carry a word
//!   for `required`, and for an enumerated field the last tool's word is
//!   the number of possibilities.  After the depends-on index of an
//!   enumerated field comes a word (the first possibility's item count),
//!   and each possibility's item count follows the last item name of the
//!   possibility before it.
//! - A set of ARs (runs of AR numbers) repeats its length two or three
//!   times, and each run carries its 16-bit length twice and a zero.
//! - AboutToStore and UpdateAcceleratorField give the AR number before
//!   the description version; CompletedUpdate has two more words.
//! - LookupARs gives the relation twice and the value's type, and the
//!   value carries the bound set's length; a numeric value is two words,
//!   low first.
//! - GetSystemDefaultUserFile and GetAcceleratorInfo read no bulk data
//!   descriptor: the data goes on the connection at once.
//!
//! Field lists in arguments are taken in either layout.  Every error is
//! Adobe2.cr's `Error [why: Problem]` (99).

use super::courier::{Bulk, Finish, Malformed, Outcome, Reader, Reject, Writer};
use crate::adobe::{expand, read_field, read_fields, runs, write_field, Field, Info, Item, Kind, Possibility, Store, System, Value, MAX_FIELDS, MAX_ITEMS, MAX_USER_FILE};
use std::sync::Arc;

pub use crate::adobe::{PROGRAM, VERSION};

/// The most ARs a call names or a lookup returns.
pub const MAX_ARS: usize = 100_000;

/// Adobe2.cr's Problem.
pub mod problem {
    pub const UNKNOWN_SYSTEM: u16 = 1;
    pub const CANT_DETERMINE_LOC_OF_ARS: u16 = 2;
    pub const SYSTEM_ALREADY_EXISTS: u16 = 4;
    pub const FILE_NOT_FOUND: u16 = 5;
    pub const PARAMETER_INCONSISTENCY: u16 = 10;
    pub const OBSOLETE_VERSION: u16 = 11;
    pub const OTHERS: u16 = 14;
}

/// Adobe2.cr's `Error: ERROR [why: Problem] = 99`.
pub const ERROR: u16 = 99;

fn fail(why: u16) -> Outcome {
    Outcome::Abort { error: ERROR, args: Writer::default().word(why).done() }
}

/// The layout a field list arrived in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    /// The XDE service's own (see the module comment).
    Service,
    Standard,
}

/// A field in the service's layout.
fn write_field_service(w: &mut Writer, f: &Field) {
    w.word(f.kind.ordinal()).string(&f.name);
    let possibilities: &[Possibility] = match &f.kind {
        Kind::Enumerated { possibilities, .. } => possibilities,
        _ => &[],
    };
    for (i, t) in f.tools.iter().enumerate() {
        let required = if i == 5 && matches!(f.kind, Kind::Enumerated { .. }) { possibilities.len() as u16 } else { u16::from(t.required) };
        w.string(&t.default).word(required).word(t.ord as u16).word(t.co as u16).word(t.width);
    }
    match &f.kind {
        Kind::Bounded(n) => {
            w.word(*n);
        }
        Kind::Enumerated { depends_on, .. } => {
            let first = possibilities.first().map_or(0, |p| p.items.len() as u16);
            w.word(first).word(*depends_on).word(first);
            for (i, p) in possibilities.iter().enumerate() {
                w.word(p.key);
                for (j, it) in p.items.iter().enumerate() {
                    w.string(&it.name);
                    if j + 1 == p.items.len() {
                        if let Some(next) = possibilities.get(i + 1) {
                            w.word(next.items.len() as u16);
                        }
                    }
                    w.word(it.key);
                }
            }
        }
        _ => {}
    }
}

fn read_field_service(r: &mut Reader) -> Result<Field, Malformed> {
    let tag = r.word()?;
    let name = r.string()?;
    let mut tools: [Info; 6] = Default::default();
    let mut last = 0;
    for t in &mut tools {
        let default = r.string()?;
        last = r.word()?;
        *t = Info { default, required: last != 0, ord: r.word()? as i16, co: r.word()? as i16, width: r.word()? };
    }
    let kind = match tag {
        0 => Kind::ArId,
        1 => Kind::DateTime,
        2 => Kind::Numeric,
        3 => Kind::Bounded(r.word()?),
        4 => {
            tools[5].required = false;
            let _ = r.word()?;
            let depends_on = r.word()?;
            let n = usize::from(last);
            let mut count = usize::from(r.word()?);
            if n > MAX_ITEMS {
                return Err(Malformed);
            }
            let mut possibilities = Vec::with_capacity(n);
            for i in 0..n {
                let key = r.word()?;
                if count > MAX_ITEMS {
                    return Err(Malformed);
                }
                let mut items = Vec::with_capacity(count);
                let mut next = count;
                for j in 0..count {
                    let name = r.string()?;
                    if j + 1 == count && i + 1 != n {
                        next = usize::from(r.word()?);
                    }
                    items.push(Item { name, key: r.word()? });
                }
                count = next;
                possibilities.push(Possibility { key, items });
            }
            Kind::Enumerated { depends_on, possibilities }
        }
        5 => Kind::Unbounded,
        _ => return Err(Malformed),
    };
    Ok(Field { name, tools, kind })
}

fn read_fields_as(r: &mut Reader, layout: Layout) -> Result<Vec<Field>, Malformed> {
    match layout {
        Layout::Standard => read_fields(r),
        Layout::Service => {
            let n = usize::from(r.word()?);
            if n > MAX_FIELDS {
                return Err(Malformed);
            }
            (0..n).map(|_| read_field_service(r)).collect()
        }
    }
}

fn write_fields_service(w: &mut Writer, fields: &[Field]) {
    w.word(fields.len() as u16);
    for f in fields {
        write_field_service(w, f);
    }
}

/// The rest of the arguments read in the service's layout, else in the
/// standard one; each must take every word.
fn either<T>(rest: &[u8], read: impl Fn(&mut Reader, Layout) -> Result<T, Malformed>) -> Result<T, Malformed> {
    for layout in [Layout::Service, Layout::Standard] {
        let mut r = Reader::new(rest);
        if let Ok(v) = read(&mut r, layout) {
            if r.rest().is_empty() {
                return Ok(v);
            }
        }
    }
    Err(Malformed)
}

/// One field change (ChangeType: modify 0, add 1, remove 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Modify(String, Field),
    Add(Field),
    Remove(String),
}

/// A set of ARs as runs, `n` of them, each `start, length, length, 0`.
fn read_runs(r: &mut Reader, n: usize) -> Result<Vec<(u32, u32)>, Malformed> {
    if n > MAX_ARS {
        return Err(Malformed);
    }
    (0..n)
        .map(|_| {
            let start = r.long()?;
            let len = r.word()?;
            r.word()?;
            r.word()?;
            Ok((start, u32::from(len)))
        })
        .collect()
}

/// A result set of ARs (the client's UProc7): the length three times,
/// then runs of at most 65535.
fn write_runs(w: &mut Writer, ars: &[u32]) {
    let mut rs = Vec::new();
    for (s, mut n) in runs(ars) {
        let mut at = s;
        while n > 0 {
            let k = n.min(0xFFFF);
            rs.push((at, k as u16));
            at = at.wrapping_add(k);
            n -= k;
        }
    }
    let n = rs.len() as u16;
    w.word(n).word(n).word(n);
    for (s, k) in rs {
        w.long(s).word(k).word(k).word(0);
    }
}

/// A query's relation (Adobe2.cr's Relation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    In,
    NotIn,
}

impl Relation {
    fn from(n: u16) -> Option<Relation> {
        Some(match n {
            0 => Relation::Equal,
            1 => Relation::NotEqual,
            2 => Relation::Less,
            3 => Relation::LessOrEqual,
            4 => Relation::Greater,
            5 => Relation::GreaterOrEqual,
            6 => Relation::In,
            7 => Relation::NotIn,
            _ => return None,
        })
    }

    /// Whether a stored value stands in this relation to the query's.
    /// Strings compare without regard to case; In is containment.
    pub fn holds(self, have: &Value, want: &Value) -> bool {
        use std::cmp::Ordering;
        let (ord, contains) = match (have, want) {
            (Value::Bounded(a), Value::Bounded(b)) => {
                let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
                (a.cmp(&b), a.contains(&b))
            }
            (Value::Ar(a), Value::Ar(b)) | (Value::Time(a), Value::Time(b)) | (Value::Numeric(a), Value::Numeric(b)) => (a.cmp(b), a == b),
            (Value::Enumerated(a), Value::Enumerated(b)) => (a.cmp(b), a == b),
            _ => return false,
        };
        match self {
            Relation::Equal => ord == Ordering::Equal,
            Relation::NotEqual => ord != Ordering::Equal,
            Relation::Less => ord == Ordering::Less,
            Relation::LessOrEqual => ord != Ordering::Greater,
            Relation::Greater => ord == Ordering::Greater,
            Relation::GreaterOrEqual => ord != Ordering::Less,
            Relation::In => contains,
            Relation::NotIn => !contains,
        }
    }
}

pub struct Service {
    store: Arc<Store>,
}

fn name_parts(n: &str) -> [String; 3] {
    let mut p = n.split(':').map(str::trim);
    let local = p.next().unwrap_or("").to_string();
    let domain = p.next().unwrap_or("").to_string();
    let org = p.next().unwrap_or("").to_string();
    [org, domain, local]
}

impl Service {
    pub fn new(store: Arc<Store>) -> Service {
        Service { store }
    }

    pub fn call(&self, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if version != VERSION {
            return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
        }
        self.store.client(true);
        let mut r = Reader::new(args);
        let out = match self.dispatch(procedure, &mut r) {
            Ok(o) => o,
            Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
        };
        self.store.client(false);
        out
    }

    fn system(&self, name: &str) -> Result<System, Outcome> {
        self.store.system(name).ok_or_else(|| fail(problem::UNKNOWN_SYSTEM))
    }

    /// A StaticTarget's system, at the version given.
    fn at_version(&self, name: &str, version: u32) -> Result<System, Outcome> {
        let s = self.system(name)?;
        if s.version != version {
            return Err(fail(problem::OBSOLETE_VERSION));
        }
        Ok(s)
    }

    fn done(r: Result<(), crate::prefix::Error>) -> Outcome {
        match r {
            Ok(()) => Outcome::Return(Vec::new()),
            Err(_) => fail(problem::OTHERS),
        }
    }

    fn dispatch(&self, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        // GetResidentSystems is the one procedure without a target.
        if procedure == 17 {
            let systems = self.store.systems();
            let mut w = Writer::default();
            w.word(systems.len() as u16);
            for s in &systems {
                w.string(&s.name);
            }
            return Ok(Outcome::Return(w.done()));
        }
        if procedure > 22 {
            return Ok(Outcome::Reject(Reject::NoSuchProcedure));
        }
        let target = r.string()?;
        Ok(match self.procedure(procedure, &target, r)? {
            Ok(o) | Err(o) => o,
        })
    }

    fn procedure(&self, procedure: u16, target: &str, r: &mut Reader) -> Result<Result<Outcome, Outcome>, Malformed> {
        let store = &self.store;
        Ok(match procedure {
            // GetNextSubmitNumber
            0 => self.system(target).and_then(|s| match store.take_submit(&s.name) {
                Ok(Some(n)) => Ok(Outcome::Return(Writer::default().long(n).done())),
                _ => Err(fail(problem::OTHERS)),
            }),
            // PutSubmitNumber
            1 => {
                let n = r.long()?;
                self.system(target).map(|s| Self::done(store.set_next_submit(&s.name, n.clamp(1, crate::adobe::MAX_SUBMIT))))
            }
            // ReadLastARNumber
            2 => self.system(target).map(|s| Outcome::Return(Writer::default().long(s.last_ar).done())),
            // SubmitFailed
            3 => {
                let ar = r.long()?;
                let _version = r.long()?;
                self.system(target).map(|s| {
                    store.submit_failed(&s.name, ar);
                    Outcome::Return(Vec::new())
                })
            }
            // LookupARs
            4 => self.lookup(target, r)?,
            // UpdateAccelerators
            5 => {
                let n = usize::from(r.word()?);
                let _ = r.word()?;
                let set = read_runs(r, n)?;
                self.system(target).map(|s| {
                    let mut r = Ok(());
                    for (start, len) in set {
                        if len > 0 && r.is_ok() {
                            r = store.queue(&s.name, start..=start.saturating_add(len - 1));
                        }
                    }
                    Self::done(r)
                })
            }
            // AboutToStore
            6 => {
                let ar = r.long()?;
                let version = r.long()?;
                self.at_version(target, version).map(|s| {
                    store.about_to_store(&s.name, ar, crate::store::now_unix());
                    Outcome::Return(Vec::new())
                })
            }
            // UpdateAcceleratorField
            7 => {
                let ar = r.long()?;
                let version = r.long()?;
                let field = r.string()?;
                let tag = r.word()?;
                let value = match tag {
                    0 => Some(Value::Ar(r.long()?)),
                    1 => Some(Value::Time(r.long()?)),
                    2 => Some(Value::Numeric(r.long()?)),
                    3 => {
                        let s = r.string()?;
                        let _max = r.word()?;
                        Some(Value::Bounded(s))
                    }
                    4 => Some(Value::Enumerated(r.word()?)),
                    5 => None,
                    _ => return Err(Malformed),
                };
                self.at_version(target, version).and_then(|s| {
                    let f = s.field(&field).ok_or_else(|| fail(problem::PARAMETER_INCONSISTENCY))?;
                    if f.kind.ordinal() != tag {
                        return Err(fail(problem::PARAMETER_INCONSISTENCY));
                    }
                    let value = match value {
                        Some(Value::Time(0)) => None,
                        Some(Value::Bounded(b)) if b.is_empty() => None,
                        Some(Value::Bounded(b)) => Some(Value::Bounded(match f.kind {
                            Kind::Bounded(max) => b.chars().take(usize::from(max)).collect(),
                            _ => b,
                        })),
                        v => v,
                    };
                    let name = f.name.clone();
                    Ok(Self::done(store.with_accelerators(&s.name, true, || store.set_value(&s.name, ar, &name, value.as_ref()))))
                })
            }
            // CompletedUpdate
            8 => {
                let ar = r.long()?;
                self.system(target).map(|s| Self::done(store.completed(&s.name, ar)))
            }
            // GetLocationOfARs
            9 => self.system(target).map(|s| {
                let id = store.locate(&s.host, &s.directory).unwrap_or([0; 5]);
                let mut w = Writer::default();
                for x in id {
                    w.word(x);
                }
                for p in name_parts(&s.host) {
                    w.string(&p);
                }
                Outcome::Return(w.done())
            }),
            // ChangeLocationOfARs
            10 => {
                let host = r.string()?;
                let directory = r.string()?;
                self.system(target).map(|s| Self::done(store.set_location(&s.name, &host, &directory)))
            }
            // ChangeFieldList
            11 => {
                let version = r.long()?;
                let changes = either(r.rest(), read_changes)?;
                self.at_version(target, version).and_then(|s| {
                    let fields = apply(&s.fields, &changes).ok_or_else(|| fail(problem::PARAMETER_INCONSISTENCY))?;
                    for c in &changes {
                        let _ = match c {
                            Change::Modify(old, f) if !old.eq_ignore_ascii_case(&f.name) => store.rename_values(&s.name, old, Some(&f.name)),
                            Change::Remove(old) => store.rename_values(&s.name, old, None),
                            _ => Ok(()),
                        };
                    }
                    Ok(Self::done(store.set_fields(&s.name, &fields)))
                })
            }
            // GetVersion
            12 => self.system(target).map(|s| Outcome::Return(Writer::default().long(s.version).done())),
            // PutSystemDescription
            13 => {
                let d = either(r.rest(), |r, layout| {
                    let name = r.string()?;
                    let host = r.string()?;
                    let directory = r.string()?;
                    let _refs = r.word()?;
                    let version = r.long()?;
                    let fields = read_fields_as(r, layout)?;
                    Ok(crate::adobe::Description { name, host, directory, version, fields })
                })?;
                if d.fields.iter().filter(|f| f.kind == Kind::ArId).count() != 1 {
                    Err(fail(problem::PARAMETER_INCONSISTENCY))
                } else {
                    match store.put(&d) {
                        Ok(true) => Ok(Outcome::Return(Vec::new())),
                        Ok(false) => Err(fail(problem::SYSTEM_ALREADY_EXISTS)),
                        Err(_) => Err(fail(problem::OTHERS)),
                    }
                }
            }
            // GetSystemDescription
            14 => self.system(target).map(|s| {
                let mut w = Writer::default();
                w.string(&s.name).string(&s.host).string(&s.directory).word(store.client_count() as u16).long(s.version);
                write_fields_service(&mut w, &s.fields);
                Outcome::Return(w.done())
            }),
            // PutSystemDefaultUserFile
            15 => {
                let bulk = r.bulk()?;
                self.system(target).map(|s| match bulk {
                    Bulk::Immediate => {
                        let store = self.store.clone();
                        Finish::outcome(move |data| match data {
                            Ok(d) if d.len() <= MAX_USER_FILE => Self::done(store.set_default_user(&s.name, &d)),
                            Ok(_) => fail(problem::OTHERS),
                            Err(_) => fail(problem::OTHERS),
                        })
                    }
                    _ => fail(problem::PARAMETER_INCONSISTENCY),
                })
            }
            // GetSystemDefaultUserFile
            16 => {
                if !r.rest().is_empty() {
                    let _ = r.bulk()?;
                }
                self.system(target).and_then(|s| {
                    let data = store.default_user(&s.name).ok_or_else(|| fail(problem::FILE_NOT_FOUND))?;
                    let n = data.len().min(0xFFFF) as u16;
                    Ok(Outcome::ReturnWithBulk { bulk: data, results: Writer::default().word(n).done() })
                })
            }
            // PutStartOrStopTime
            19 => {
                let which = r.word()?;
                let t = r.long()?;
                self.system(target).map(|s| {
                    let clock = (t != 0).then(|| (i64::from(t) - crate::xns::filing::tree::XEROX_EPOCH + crate::time::host_utc_offset()).rem_euclid(86_400) as u32);
                    Self::done(store.set_time(&s.name, which == 0, clock))
                })
            }
            // GetStartOrStopTime: today's time of day, as Xerox time.
            20 => {
                let which = r.word()?;
                self.system(target).map(|s| {
                    let clock = if which == 0 { s.start } else { s.stop };
                    let t = clock.map_or(0, |c| {
                        let now = crate::store::now_unix() + crate::time::host_utc_offset();
                        let midnight = now - now.rem_euclid(86_400);
                        (midnight + i64::from(c) - crate::time::host_utc_offset() + crate::xns::filing::tree::XEROX_EPOCH) as u32
                    });
                    Outcome::Return(Writer::default().long(t).done())
                })
            }
            // VerifyVersion
            18 => {
                let version = r.long()?;
                self.system(target).map(|s| Outcome::Return(Writer::default().bool(s.version == version).done()))
            }
            // GetAcceleratorInfo
            21 => self.accelerator_info(target, r)?,
            // MakeAcceleratorFileForField
            22 => {
                let field = r.string()?;
                let _fields = either(r.rest(), read_fields_as)?;
                self.system(target).and_then(|s| {
                    let f = s.field(&field).ok_or_else(|| fail(problem::PARAMETER_INCONSISTENCY))?;
                    if !f.accelerated() {
                        return Err(fail(problem::PARAMETER_INCONSISTENCY));
                    }
                    let name = f.name.clone();
                    let r = store.rename_values(&s.name, &name, None).and_then(|()| if s.last_ar > 0 { store.queue(&s.name, 1..=s.last_ar) } else { Ok(()) });
                    Ok(Self::done(r))
                })
            }
            _ => Err(Outcome::Reject(Reject::NoSuchProcedure)),
        })
    }

    /// LookupARs: name, the relation twice, the value's type, the value
    /// (with the bound set's length in it), the bound set, a zero.
    fn lookup(&self, target: &str, r: &mut Reader) -> Result<Result<Outcome, Outcome>, Malformed> {
        let version = r.long()?;
        let field = r.string()?;
        let op = r.word()?;
        let _ = r.word()?;
        let tag = r.word()?;
        let value = match tag {
            0 => {
                let v = Value::Ar(r.long()?);
                r.word()?;
                v
            }
            1 => {
                r.word()?;
                Value::Time(r.long()?)
            }
            2 => {
                r.word()?;
                let lo = r.word()?;
                let hi = r.word()?;
                Value::Numeric(u32::from(hi) << 16 | u32::from(lo))
            }
            3 => {
                let s = r.string()?;
                r.word()?;
                r.word()?;
                Value::Bounded(s)
            }
            4 => {
                r.word()?;
                Value::Enumerated(r.word()?)
            }
            _ => return Ok(Err(fail(problem::PARAMETER_INCONSISTENCY))),
        };
        let n = usize::from(r.word()?);
        let _ = r.word()?;
        let bound = read_runs(r, n)?;
        let Some(relation) = Relation::from(op) else { return Err(Malformed) };
        let s = match self.at_version(target, version) {
            Ok(s) => s,
            Err(o) => return Ok(Err(o)),
        };
        let Some(f) = s.field(&field) else { return Ok(Err(fail(problem::PARAMETER_INCONSISTENCY))) };
        if f.kind.ordinal() != tag {
            return Ok(Err(fail(problem::PARAMETER_INCONSISTENCY)));
        }
        let within = expand(&bound, MAX_ARS);
        let name = f.name.clone();
        let found: Vec<u32> = self.store.with_accelerators(&s.name, false, || {
            let mut have: Vec<(u32, Value)> = self.store.values(&s, &name);
            if f.kind == Kind::ArId {
                // The ARId field's accelerator is the ARs themselves.
                have = (1..=s.last_ar).take(MAX_ARS).map(|a| (a, Value::Ar(a))).collect();
            }
            have.into_iter().filter(|(ar, _)| within.is_empty() || within.binary_search(ar).is_ok()).filter(|(_, v)| relation.holds(v, &value)).map(|(ar, _)| ar).take(MAX_ARS).collect()
        });
        let mut w = Writer::default();
        write_runs(&mut w, &found);
        Ok(Ok(Outcome::Return(w.done())))
    }

    /// GetAcceleratorInfo: the ARs (length three times, each run's start
    /// and length, then a length and a zero between runs), the fields
    /// (count, the last run's length, a zero, the count twice, the
    /// names).  The bulk data: for each AR its number and then each
    /// field's value, as strings.
    fn accelerator_info(&self, target: &str, r: &mut Reader) -> Result<Result<Outcome, Outcome>, Malformed> {
        let version = r.long()?;
        let _ = r.word()?;
        let _ = r.word()?;
        let n = usize::from(r.word()?);
        if n > MAX_ARS {
            return Err(Malformed);
        }
        let mut set = Vec::with_capacity(n);
        for i in 0..n {
            let start = r.long()?;
            let len = r.word()?;
            if i + 1 != n {
                r.word()?;
                r.word()?;
            }
            set.push((start, u32::from(len)));
        }
        let count = usize::from(r.word()?);
        let _ = r.word()?;
        let _ = r.word()?;
        let _ = r.word()?;
        let _ = r.word()?;
        if count > MAX_FIELDS {
            return Err(Malformed);
        }
        let names = (0..count).map(|_| r.string()).collect::<Result<Vec<_>, _>>()?;
        if !r.rest().is_empty() {
            let _ = r.bulk()?;
        }
        let s = match self.at_version(target, version) {
            Ok(s) => s,
            Err(o) => return Ok(Err(o)),
        };
        let mut w = Writer::default();
        self.store.with_accelerators(&s.name, false, || {
            for ar in expand(&set, MAX_ARS) {
                w.string(&ar.to_string());
                for name in &names {
                    let text = match s.field(name) {
                        Some(f) if f.kind == Kind::ArId => ar.to_string(),
                        Some(f) => self.store.value(&s, ar, &f.name).map(|v| v.text(&f.kind)).unwrap_or_default(),
                        None => String::new(),
                    };
                    w.string(&text);
                }
            }
        });
        Ok(Ok(Outcome::ReturnWithBulk { bulk: w.done(), results: Vec::new() }))
    }
}

fn read_changes(r: &mut Reader, layout: Layout) -> Result<Vec<Change>, Malformed> {
    let n = usize::from(r.word()?);
    if n > MAX_FIELDS {
        return Err(Malformed);
    }
    let field = |r: &mut Reader| match layout {
        Layout::Service => read_field_service(r),
        Layout::Standard => read_field(r),
    };
    (0..n)
        .map(|_| {
            let old = r.string()?;
            Ok(match r.word()? {
                0 => Change::Modify(old, field(r)?),
                1 => Change::Add(field(r)?),
                2 => Change::Remove(old),
                _ => return Err(Malformed),
            })
        })
        .collect()
}

/// A field list with changes made; None if one cannot be (an unknown
/// field, a second ARId, the ARId removed, a type changed, a name taken).
pub fn apply(fields: &[Field], changes: &[Change]) -> Option<Vec<Field>> {
    let mut out = fields.to_vec();
    for c in changes {
        let at = |out: &[Field], n: &str| out.iter().position(|f| f.name.eq_ignore_ascii_case(n));
        match c {
            Change::Modify(old, f) => {
                let i = at(&out, old)?;
                if out[i].kind.ordinal() != f.kind.ordinal() || at(&out, &f.name).is_some_and(|j| j != i) {
                    return None;
                }
                out[i] = f.clone();
            }
            Change::Add(f) => {
                if f.kind == Kind::ArId || at(&out, &f.name).is_some() || out.len() >= MAX_FIELDS {
                    return None;
                }
                out.push(f.clone());
            }
            Change::Remove(old) => {
                let i = at(&out, old)?;
                if out[i].kind == Kind::ArId || out.iter().any(|f| matches!(f.kind, Kind::Enumerated { depends_on, .. } if usize::from(depends_on) == i + 1)) {
                    return None;
                }
                out.remove(i);
                for f in &mut out {
                    if let Kind::Enumerated { depends_on, .. } = &mut f.kind {
                        if usize::from(*depends_on) > i + 1 {
                            *depends_on -= 1;
                        }
                    }
                }
            }
        }
    }
    Some(out)
}

/// A field list in the standard layout, for a client.
pub fn standard_fields(fields: &[Field]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(fields.len() as u16);
    for f in fields {
        write_field(&mut w, f);
    }
    w.done()
}

/// A field list in the service's layout (GetSystemDescription's).
pub fn service_fields(fields: &[Field]) -> Vec<u8> {
    let mut w = Writer::default();
    write_fields_service(&mut w, fields);
    w.done()
}

#[cfg(test)]
mod tests;
