//! Filing attributes (SNSS 108605 section 4, and its Courier declaration):
//! each a type and a value in Courier's representation, the interpreted
//! ones known here by number, every other kept as the client gave it.
//! Also the filters and orderings of Find and List.

use super::pathname::{Pattern, Step};
use super::position;
use super::tree::{FileId, User};
use crate::xns::courier::{Malformed, Reader, Writer};
use crate::xns::xchar;
use std::cmp::Ordering;

pub const CHECKSUM: u32 = 0;
pub const CHILDREN_UNIQUELY_NAMED: u32 = 1;
pub const CREATED_BY: u32 = 2;
pub const CREATED_ON: u32 = 3;
pub const FILE_ID: u32 = 4;
pub const IS_DIRECTORY: u32 = 5;
pub const IS_TEMPORARY: u32 = 6;
pub const MODIFIED_BY: u32 = 7;
pub const MODIFIED_ON: u32 = 8;
pub const NAME: u32 = 9;
pub const NUMBER_OF_CHILDREN: u32 = 10;
pub const ORDERING: u32 = 11;
pub const PARENT_ID: u32 = 12;
pub const POSITION: u32 = 13;
pub const READ_BY: u32 = 14;
pub const READ_ON: u32 = 15;
pub const DATA_SIZE: u32 = 16;
pub const TYPE: u32 = 17;
pub const VERSION: u32 = 18;
pub const ACCESS_LIST: u32 = 19;
pub const DEFAULT_ACCESS_LIST: u32 = 20;
pub const PATHNAME: u32 = 21;
/// In Filing 2 and 3 only: the volume a file is on and the machine that has
/// it.
pub const VOLUME_ID: u32 = 22;
pub const SYSTEM_ELEMENT: u32 = 29;
pub const STORED_SIZE: u32 = 26;
pub const SUBTREE_SIZE: u32 = 27;
pub const SUBTREE_SIZE_LIMIT: u32 = 28;
/// Filed by and on: uninterpreted (Star's), but SDS gives every file it
/// makes the caller and now unless the client gives them.
pub const FILED_BY: u32 = 24;
pub const FILED_ON: u32 = 25;
/// Backed up on: uninterpreted too, and a time like the others.
pub const BACKED_UP_ON: u32 = 23;
/// The attributes that are times.
pub const TIMES: [u32; 5] = [CREATED_ON, MODIFIED_ON, READ_ON, BACKED_UP_ON, FILED_ON];
/// `allAttributeTypes`: a sequence holding only this asks for all.
pub const ALL: u32 = 0xffff_ffff;

/// The interpreted attributes a listing of "all" gives.
pub const INTERPRETED: [u32; 25] = [
    CHECKSUM, CHILDREN_UNIQUELY_NAMED, CREATED_BY, CREATED_ON, FILE_ID, IS_DIRECTORY, IS_TEMPORARY, MODIFIED_BY, MODIFIED_ON, NAME,
    NUMBER_OF_CHILDREN, ORDERING, PARENT_ID, POSITION, READ_BY, READ_ON, DATA_SIZE, TYPE, VERSION, ACCESS_LIST, DEFAULT_ACCESS_LIST,
    PATHNAME, STORED_SIZE, SUBTREE_SIZE, SUBTREE_SIZE_LIMIT,
];

/// Whether the service keeps the attribute itself (a client may not store
/// it as it likes).
pub fn interpreted(t: u32) -> bool {
    INTERPRETED.contains(&t)
}

pub const T_UNSPECIFIED: u32 = 0;
pub const T_DIRECTORY: u32 = 1;
/// A file drawer: the type the SDS File Service gives each drawer it
/// makes (fsadmin CreateFileDrawer), and the one GlobalView lists a
/// volume's root for (List with type = 4098).
pub const T_FILE_DRAWER: u32 = 0x1002;
/// A drawer's owner, a string (fsadmin CreateFileDrawer gives it the
/// owner the administrator named, beside type 4098).
pub const DRAWER_OWNER: u32 = 0x10ff;
/// A volume's Desktops directory (fsadmin CreateDesktopsDirAttributes).
pub const T_DESKTOPS: u32 = 0x1100;
pub const T_TEXT: u32 = 2;
pub const T_SERIALIZED: u32 = 3;

pub const VERSION_HIGHEST: u16 = 0xffff;
pub const VERSION_LOWEST: u16 = 0;

/// One attribute: its type and its value's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub kind: u32,
    pub value: Vec<u16>,
}

impl Attribute {
    /// Put it through `f` if it is a time.
    pub fn shift(&mut self, f: impl Fn(u32) -> u32) {
        if let (true, 2, Ok(t)) = (TIMES.contains(&self.kind), self.value.len(), read_long(&self.value)) {
            self.value = long_value(f(t));
        }
    }
}

pub fn read_sequence(r: &mut Reader) -> Result<Vec<Attribute>, Malformed> {
    let n = r.word()?;
    (0..n).map(|_| Ok(Attribute { kind: r.long()?, value: r.words()? })).collect()
}

pub fn write_sequence(w: &mut Writer, attrs: &[Attribute]) {
    w.word(attrs.len() as u16);
    for a in attrs {
        w.long(a.kind).words(&a.value);
    }
}

pub fn read_types(r: &mut Reader) -> Result<Vec<u32>, Malformed> {
    let n = r.word()?;
    (0..n).map(|_| r.long()).collect()
}

/// Bytes as words, the last padded.
pub fn words(b: &[u8]) -> Vec<u16> {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

pub fn bytes(w: &[u16]) -> Vec<u8> {
    w.iter().flat_map(|x| x.to_be_bytes()).collect()
}

pub fn string_value(s: &[u8]) -> Vec<u16> {
    let mut w = Writer::default();
    w.word(s.len() as u16).bytes(s);
    words(&w.done())
}

/// A STRING value's bytes.
pub fn read_string(value: &[u16]) -> Result<Vec<u8>, Malformed> {
    let b = bytes(value);
    let n = usize::from(*value.first().ok_or(Malformed)?);
    b.get(2..2 + n).map(<[u8]>::to_vec).ok_or(Malformed)
}

pub fn long_value(l: u32) -> Vec<u16> {
    vec![(l >> 16) as u16, l as u16]
}

pub fn read_long(value: &[u16]) -> Result<u32, Malformed> {
    match value {
        [h, l, ..] => Ok(u32::from(*h) << 16 | u32::from(*l)),
        _ => Err(Malformed),
    }
}

pub fn read_word(value: &[u16]) -> Result<u16, Malformed> {
    value.first().copied().ok_or(Malformed)
}

pub fn bool_value(b: bool) -> Vec<u16> {
    vec![u16::from(b)]
}

pub fn read_file_id(value: &[u16]) -> Result<FileId, Malformed> {
    value.get(..5).and_then(|w| w.try_into().ok()).ok_or(Malformed)
}

pub fn user_value(u: &User) -> Vec<u16> {
    let mut w = Writer::default();
    w.string(&u[0]).string(&u[1]).string(&u[2]);
    words(&w.done())
}

pub fn read_user(value: &[u16]) -> Result<User, Malformed> {
    let b = bytes(value);
    let mut r = Reader::new(&b);
    Ok([r.string()?, r.string()?, r.string()?])
}

/// An access list's entries: names (patterns allowed) as object, domain
/// and organization, and their rights as `volumes::rights` bits.
pub type Entries = Vec<([String; 3], u8)>;

/// An entry's key as the wire has it, a Clearinghouse name (organization,
/// domain, object), in the entries' order.
fn read_key(r: &mut Reader) -> Result<[String; 3], Malformed> {
    let [organization, domain, object] = [r.string()?, r.string()?, r.string()?];
    Ok([object, domain, organization])
}

fn write_key(w: &mut Writer, key: &[String; 3]) {
    w.string(&key[2]).string(&key[1]).string(&key[0]);
}

/// `fullAccess`, the one-element AccessSequence that grants every right.
pub(super) const FULL_ACCESS: u16 = 0xffff;

/// The rights an AccessType (Filing 5: read 0, write 1, owner 2, add 3,
/// remove 4) grants.
fn right(t: u16) -> u8 {
    use crate::volumes::rights;
    match t {
        0 => rights::READ,
        1 => rights::WRITE,
        2 => rights::OWNER,
        3 => rights::ADD,
        4 => rights::REMOVE,
        FULL_ACCESS => rights::ALL,
        _ => 0,
    }
}

/// A Filing 5 AccessList value: its entries and whether it is defaulted.
pub fn read_access_list(value: &[u16]) -> Result<(Entries, bool), Malformed> {
    let b = bytes(value);
    let mut r = Reader::new(&b);
    let n = r.word()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let name = read_key(&mut r)?;
        let k = r.word()?;
        let mut have = 0;
        for _ in 0..k {
            have |= right(r.word()?);
        }
        out.push((name, have));
    }
    Ok((out, r.word()? != 0))
}

/// A Filing 5 AccessList value.
pub fn access_list_value(entries: &Entries, defaulted: bool) -> Vec<u16> {
    use crate::volumes::rights;
    let mut w = Writer::default();
    w.word(entries.len().min(0xffff) as u16);
    for (name, have) in entries.iter().take(0xffff) {
        write_key(&mut w, name);
        if *have == rights::ALL {
            w.word(1).word(FULL_ACCESS);
        } else {
            let types: Vec<u16> = (0..5).filter(|t| have & right(*t) != 0).collect();
            w.word(types.len() as u16);
            for t in types {
                w.word(t);
            }
        }
    }
    w.bool(defaulted);
    words(&w.done())
}

/// The AccessEntryType (individual 0, alias 1, group 2, other 3) Filing 4
/// has after an entry's name: the service takes any and gives `other`
/// (SDS convert_access_entry_5to4).
const V4_ENTRY_OTHER: u16 = 3;

/// Filing 4 gives an entry's rights as one word, a set with read in
/// 0x10, write 0x08, owner 0x04, add 0x02 and remove 0x01, or 0xffff
/// for all (SDS convert_access_entry_4to5, _5to4).
const V4_BITS: [(u16, u8); 5] = [
    (0x10, crate::volumes::rights::READ),
    (0x08, crate::volumes::rights::WRITE),
    (0x04, crate::volumes::rights::OWNER),
    (0x02, crate::volumes::rights::ADD),
    (0x01, crate::volumes::rights::REMOVE),
];

/// All five Filing 4 access bits combined.
const V4_ALL_BITS: u16 = 0x1f;

/// Decode a Filing 4 one-word access bitmask into `volumes::rights` bits.
/// Returns `None` if bits outside `V4_BITS` (other than `FULL_ACCESS`) are set.
pub fn v4_access_to_rights(set: u16) -> Option<u8> {
    if set == FULL_ACCESS {
        return Some(crate::volumes::rights::ALL);
    }
    if set & !V4_ALL_BITS != 0 {
        return None;
    }
    Some(V4_BITS.iter().filter(|(bit, _)| set & bit != 0).fold(0, |h, (_, r)| h | r))
}

/// Encode `volumes::rights` bits as a Filing 4 one-word access bitmask.
pub fn rights_to_v4_access(have: u8) -> u16 {
    if have == crate::volumes::rights::ALL {
        FULL_ACCESS
    } else {
        V4_BITS.iter().filter(|(_, r)| have & r != 0).fold(0, |s, (bit, _)| s | bit)
    }
}

fn access_list_4to5(value: &[u16]) -> Result<Vec<u16>, Malformed> {
    let b = bytes(value);
    let mut r = Reader::new(&b);
    let n = r.word()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let name = read_key(&mut r)?;
        r.word()?; // its AccessEntryType
        let set = r.word()?;
        let have = if set == FULL_ACCESS { crate::volumes::rights::ALL } else { V4_BITS.iter().filter(|(bit, _)| set & bit != 0).fold(0, |h, (_, r)| h | r) };
        out.push((name, have));
    }
    Ok(access_list_value(&out, r.word()? != 0))
}

fn access_list_5to4(value: &[u16]) -> Result<Vec<u16>, Malformed> {
    let (entries, defaulted) = read_access_list(value)?;
    let mut w = Writer::default();
    w.word(entries.len() as u16);
    for (name, have) in &entries {
        write_key(&mut w, name);
        w.word(V4_ENTRY_OTHER).word(rights_to_v4_access(*have));
    }
    w.bool(defaulted);
    Ok(words(&w.done()))
}

/// Filing 4 counts storedSize, subtreeSize and subtreeSizeLimit in
/// 512-byte pages, Filing 5 in bytes (nullSubtreeSizeLimit, all ones,
/// stays as it is).
fn is_size(kind: u32) -> bool {
    matches!(kind, STORED_SIZE | SUBTREE_SIZE | SUBTREE_SIZE_LIMIT)
}

/// An attribute a Filing 4 client gave, as Filing 5 has it (the service
/// keeps Filing 5's form).
pub fn from_v4(a: Attribute) -> Attribute {
    let value = match a.kind {
        ACCESS_LIST | DEFAULT_ACCESS_LIST => access_list_4to5(&a.value).unwrap_or(a.value),
        k if is_size(k) => match read_long(&a.value) {
            Ok(u32::MAX) | Err(_) => a.value,
            Ok(pages) => long_value(pages.saturating_mul(512)),
        },
        _ => a.value,
    };
    Attribute { kind: a.kind, value }
}

/// A Filing 5 attribute as a Filing 4 client takes it.
pub fn to_v4(a: Attribute) -> Attribute {
    let value = match a.kind {
        ACCESS_LIST | DEFAULT_ACCESS_LIST => access_list_5to4(&a.value).unwrap_or(a.value),
        k if is_size(k) => match read_long(&a.value) {
            Ok(u32::MAX) | Err(_) => a.value,
            Ok(n) => long_value(n.div_ceil(512)),
        },
        _ => a.value,
    };
    Attribute { kind: a.kind, value }
}

/// How a filter compares a value (Filing's Interpretation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpretation {
    None,
    Boolean,
    Cardinal,
    LongCardinal,
    Time,
    Integer,
    LongInteger,
    String,
}

impl Interpretation {
    fn from_word(w: u16) -> Result<Interpretation, Malformed> {
        Ok(match w {
            0 => Interpretation::None,
            1 => Interpretation::Boolean,
            2 => Interpretation::Cardinal,
            3 => Interpretation::LongCardinal,
            4 => Interpretation::Time,
            5 => Interpretation::Integer,
            6 => Interpretation::LongInteger,
            7 => Interpretation::String,
            _ => return Err(Malformed),
        })
    }

    /// The interpretation the service gives its own attributes.
    pub fn of(kind: u32) -> Interpretation {
        match kind {
            CHILDREN_UNIQUELY_NAMED | IS_DIRECTORY | IS_TEMPORARY => Interpretation::Boolean,
            CHECKSUM | NUMBER_OF_CHILDREN | VERSION => Interpretation::Cardinal,
            DATA_SIZE | TYPE | STORED_SIZE | SUBTREE_SIZE | SUBTREE_SIZE_LIMIT => Interpretation::LongCardinal,
            CREATED_ON | MODIFIED_ON | READ_ON => Interpretation::Time,
            NAME | PATHNAME => Interpretation::String,
            _ => Interpretation::None,
        }
    }

    /// Compare two values; None where they cannot be ordered.
    pub fn compare(self, a: &[u16], b: &[u16]) -> Option<Ordering> {
        match self {
            Interpretation::None => (a == b).then_some(Ordering::Equal),
            Interpretation::Boolean | Interpretation::Cardinal => Some(read_word(a).ok()?.cmp(&read_word(b).ok()?)),
            Interpretation::Integer => Some((read_word(a).ok()? as i16).cmp(&(read_word(b).ok()? as i16))),
            Interpretation::LongCardinal | Interpretation::Time => Some(read_long(a).ok()?.cmp(&read_long(b).ok()?)),
            Interpretation::LongInteger => Some((read_long(a).ok()? as i32).cmp(&(read_long(b).ok()? as i32))),
            Interpretation::String => {
                let (x, y) = (read_string(a).ok()?, read_string(b).ok()?);
                Some(x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase()))
            }
        }
    }
}

/// A filter of a scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filter {
    Relation { op: u16, attr: Attribute, interpretation: Interpretation },
    And(Vec<Filter>),
    Or(Vec<Filter>),
    Not(Box<Filter>),
    None,
    All,
    Matches(Attribute),
}

/// The deepest filters nest.
const MAX_FILTER_DEPTH: usize = 16;

/// `matches` as a relation, the way the SDS File Service passes it on.
const MATCHES: u16 = 11;

/// How the SDS File Service compares an interpreted attribute in a filter
/// (FilterToFilterLeaveNode, EvaluateFilterLeafNode and its Eval* helpers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaf {
    /// childrenUniquelyNamed, isDirectory, isTemporary: equal and
    /// notEqual only.
    Boolean,
    /// createdBy, modifiedBy, readBy and attribute 24: the name as the
    /// string "object:domain:organization", without case.
    User,
    /// name, without case.
    Text,
    /// Dates, sizes and type: unsigned 32 bits.
    Long,
    /// numberOfChildren.
    Card,
    /// version: highestVersion and lowestVersion stand for the file's name's.
    Version,
    /// position: a sequence of words, compared word by word.
    Position,
    /// An attribute the service does not interpret: compared by the
    /// filter's own interpretation (a Drongo extension; SDS refuses these
    /// with ScopeValueError unimplemented).
    Uninterpreted,
}

impl Leaf {
    /// None for an interpreted attribute SDS will not filter on
    /// (checksum, fileID, ordering, parentID, the access lists; pathname
    /// but for `matches`, which Services 11.2 takes).
    fn of(kind: u32) -> Option<Leaf> {
        Some(match kind {
            CHILDREN_UNIQUELY_NAMED | IS_DIRECTORY | IS_TEMPORARY => Leaf::Boolean,
            CREATED_BY | MODIFIED_BY | READ_BY | 24 => Leaf::User,
            NAME => Leaf::Text,
            CREATED_ON | MODIFIED_ON | READ_ON | DATA_SIZE | TYPE | 23 | 25 | STORED_SIZE | SUBTREE_SIZE | SUBTREE_SIZE_LIMIT => Leaf::Long,
            NUMBER_OF_CHILDREN => Leaf::Card,
            VERSION => Leaf::Version,
            POSITION => Leaf::Position,
            k if interpreted(k) => return None,
            _ => Leaf::Uninterpreted,
        })
    }
}

/// ScopeValueError [unreasonable, filter]: a relation an attribute cannot
/// be compared by (SDS EvalBooleanOp, EvalLongCardinalOp).
const UNREASONABLE_FILTER: ScopeProblem = ScopeProblem { value: true, problem: 2, kind: 2 };
/// ScopeValueError [unimplemented, filter]: a filter on an attribute the
/// service does not filter on.
const UNIMPLEMENTED_FILTER: ScopeProblem = ScopeProblem { value: true, problem: 3, kind: 2 };

/// A relation's outcome for an ordering of the file's value against the
/// filter's.
fn relation(op: u16, o: Ordering) -> Result<bool, ScopeProblem> {
    Ok(match op {
        0 => o == Ordering::Less,
        1 => o != Ordering::Greater,
        2 => o == Ordering::Equal,
        3 => o != Ordering::Equal,
        4 => o != Ordering::Less,
        5 => o == Ordering::Greater,
        _ => return Err(UNREASONABLE_FILTER),
    })
}

/// A user name as SDS CH_NameToString writes it.
fn user_string(value: &[u16]) -> Option<Vec<u8>> {
    let [organization, domain, object] = read_user(value).ok()?;
    Some(format!("{object}:{domain}:{organization}").into_bytes())
}

impl Filter {
    /// Put every time it compares with through `f`.
    pub fn shift(&mut self, f: &dyn Fn(u32) -> u32) {
        match self {
            Filter::Relation { attr, .. } | Filter::Matches(attr) => attr.shift(f),
            Filter::And(all) | Filter::Or(all) => all.iter_mut().for_each(|x| x.shift(f)),
            Filter::Not(x) => x.shift(f),
            Filter::None | Filter::All => {}
        }
    }

    /// Whether it asks about an attribute anywhere.
    pub fn names(&self, kind: u32) -> bool {
        match self {
            Filter::Relation { attr, .. } | Filter::Matches(attr) => attr.kind == kind,
            Filter::And(all) | Filter::Or(all) => all.iter().any(|f| f.names(kind)),
            Filter::Not(f) => f.names(kind),
            Filter::None | Filter::All => false,
        }
    }

    pub fn read(r: &mut Reader) -> Result<Filter, Malformed> {
        Self::read_for(5, r)
    }

    pub fn read_for(version: u16, r: &mut Reader) -> Result<Filter, Malformed> {
        Self::read_at(version, r, 0)
    }

    fn read_at(version: u16, r: &mut Reader, depth: usize) -> Result<Filter, Malformed> {
        if depth > MAX_FILTER_DEPTH {
            return Err(Malformed);
        }
        let attr = |r: &mut Reader| -> Result<Attribute, Malformed> {
            let a = Attribute { kind: r.long()?, value: r.words()? };
            Ok(if version <= 4 { from_v4(a) } else { a })
        };
        Ok(match r.word()? {
            op @ 0..=5 => Filter::Relation { op, attr: attr(r)?, interpretation: Interpretation::from_word(r.word()?)? },
            k @ (6 | 7) => {
                let n = r.word()?;
                let v = (0..n).map(|_| Self::read_at(version, r, depth + 1)).collect::<Result<Vec<_>, _>>()?;
                if k == 6 { Filter::And(v) } else { Filter::Or(v) }
            }
            8 => Filter::Not(Box::new(Self::read_at(version, r, depth + 1)?)),
            9 => Filter::None,
            10 => Filter::All,
            11 => Filter::Matches(attr(r)?),
            _ => return Err(Malformed),
        })
    }

    /// Refuse a filter on an attribute the service does not filter on,
    /// before any file is looked at (SDS BuildFilterTree).
    pub fn check(&self) -> Result<(), ScopeProblem> {
        match self {
            Filter::All | Filter::None => Ok(()),
            Filter::And(v) | Filter::Or(v) => v.iter().try_for_each(Filter::check),
            Filter::Not(f) => f.check(),
            Filter::Matches(attr) if attr.kind == PATHNAME => pathname_pattern(attr).map(|_| ()),
            Filter::Relation { attr, .. } | Filter::Matches(attr) => Leaf::of(attr.kind).map(|_| ()).ok_or(UNIMPLEMENTED_FILTER),
        }
    }

    /// Whether a file passes, given a way to find its attributes and the
    /// way down to it from the directory listed, itself the last. A
    /// relation an attribute cannot be compared by fails only when a file
    /// is tried, as in SDS.
    pub fn passes(&self, get: &dyn Fn(u32) -> Option<Vec<u16>>, way: &[Step]) -> Result<bool, ScopeProblem> {
        Ok(match self {
            Filter::All => true,
            Filter::None => false,
            Filter::And(v) => {
                for f in v {
                    if !f.passes(get, way)? {
                        return Ok(false);
                    }
                }
                true
            }
            Filter::Or(v) => {
                for f in v {
                    if f.passes(get, way)? {
                        return Ok(true);
                    }
                }
                false
            }
            Filter::Not(f) => !f.passes(get, way)?,
            Filter::Matches(a) if a.kind == PATHNAME => pathname_pattern(a)?.matches(way),
            Filter::Matches(a) => leaf(MATCHES, a, Interpretation::String, get, way)?,
            Filter::Relation { op, attr, interpretation } => leaf(*op, attr, *interpretation, get, way)?,
        })
    }
}

/// The pattern of a filter on the pathname; ScopeValueError [illegal,
/// filter] for one that is no pathname.
fn pathname_pattern(attr: &Attribute) -> Result<Pattern, ScopeProblem> {
    read_string(&attr.value).ok().and_then(|p| Pattern::parse(&p)).ok_or(ScopeProblem { value: true, problem: 0, kind: 2 })
}

/// One relation (or `matches`) on one attribute of a file. A file without
/// the attribute (or with an empty value) passes only `less`, as in SDS;
/// a boolean it lacks passes nothing.
fn leaf(op: u16, attr: &Attribute, interpretation: Interpretation, get: &dyn Fn(u32) -> Option<Vec<u16>>, way: &[Step]) -> Result<bool, ScopeProblem> {
    let class = Leaf::of(attr.kind).ok_or(UNIMPLEMENTED_FILTER)?;
    let have = get(attr.kind).filter(|v| !v.is_empty());
    let Some(have) = have else {
        return Ok(match class {
            Leaf::Boolean => false,
            Leaf::Uninterpreted => op == 3,
            _ => op == 0,
        });
    };
    let strings = |f: fn(&[u16]) -> Option<Vec<u8>>| -> Result<bool, ScopeProblem> {
        let (Some(s), Some(wanted)) = (f(&have), f(&attr.value)) else { return Ok(false) };
        if op == MATCHES {
            return Ok(matches(&wanted, &s));
        }
        relation(op, s.to_ascii_lowercase().cmp(&wanted.to_ascii_lowercase()))
    };
    let numbers = |x: Option<u32>, y: Option<u32>| -> Result<bool, ScopeProblem> {
        if op == MATCHES {
            return Err(UNREASONABLE_FILTER);
        }
        let (Some(x), Some(y)) = (x, y) else { return Ok(false) };
        relation(op, x.cmp(&y))
    };
    match class {
        Leaf::Boolean => {
            let (Ok(x), Ok(y)) = (read_word(&have), read_word(&attr.value)) else { return Ok(false) };
            match op {
                2 => Ok((x != 0) == (y != 0)),
                3 => Ok((x != 0) != (y != 0)),
                _ => Err(UNREASONABLE_FILTER),
            }
        }
        Leaf::User => strings(user_string),
        Leaf::Text => strings(|v| read_string(v).ok()),
        Leaf::Long => numbers(read_long(&have).ok(), read_long(&attr.value).ok()),
        Leaf::Position => {
            if op == MATCHES {
                return Err(UNREASONABLE_FILTER);
            }
            // A null position is before every other (SDS ComparePosition).
            relation(op, position::words(&have).cmp(&position::words(&attr.value)))
        }
        Leaf::Card => numbers(read_word(&have).ok().map(u32::from), read_word(&attr.value).ok().map(u32::from)),
        Leaf::Version => {
            let (lowest, highest) = way.last().map(|s| s.versions).unwrap_or_default();
            let wanted = read_word(&attr.value).ok().map(|v| match v {
                VERSION_HIGHEST => highest,
                VERSION_LOWEST => lowest,
                v => v,
            });
            numbers(read_word(&have).ok().map(u32::from), wanted.map(u32::from))
        }
        Leaf::Uninterpreted => {
            if op == MATCHES {
                let (Ok(s), Ok(pattern)) = (read_string(&have), read_string(&attr.value)) else { return Ok(false) };
                return Ok(matches(&pattern, &s));
            }
            let Some(o) = interpretation.compare(&have, &attr.value) else { return Ok(op == 3) };
            relation(op, o)
        }
    }
}

/// Filing's pattern: `*` any run, `#` any one character, `'` quotes the
/// next; case ignored. A `'` that ends the pattern quotes nothing, so the
/// pattern matches no name (SDS match). In another character set these
/// bytes are letters, as Services 11.2 has them and SDS has not.
pub fn matches(pattern: &[u8], s: &[u8]) -> bool {
    #[derive(Clone, Copy)]
    enum P {
        Any,
        One,
        Letter(u16),
    }
    const ANY: u16 = b'*' as u16;
    const ONE: u16 = b'#' as u16;
    const QUOTE: u16 = b'\'' as u16;
    let s = xchar::letters(s);
    let mut ps = Vec::new();
    let mut letters = xchar::letters(pattern).into_iter();
    while let Some(c) = letters.next() {
        ps.push(match c {
            ANY => P::Any,
            ONE => P::One,
            QUOTE => {
                let Some(c) = letters.next() else { return false };
                P::Letter(c)
            }
            c => P::Letter(c),
        });
    }
    // Iterative matching with one backtrack point for the last `*`.
    let (mut p, mut k, mut star, mut mark) = (0, 0, None, 0);
    while k < s.len() {
        match ps.get(p) {
            Some(P::Any) => {
                star = Some(p);
                mark = k;
                p += 1;
            }
            Some(P::One) => {
                p += 1;
                k += 1;
            }
            Some(P::Letter(c)) if *c == s[k] => {
                p += 1;
                k += 1;
            }
            _ => match star {
                Some(sp) => {
                    p = sp + 1;
                    mark += 1;
                    k = mark;
                }
                None => return false,
            },
        }
    }
    ps[p..].iter().all(|x| matches!(x, P::Any))
}

/// A scope of Find or List.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    /// How many files at most; 0 and 177777B set no limit (SDS
    /// send_attributes counts 0 down past zero).
    pub count: u16,
    pub backward: bool,
    pub filter: Filter,
    /// How many levels down; 0 lists nothing.
    pub depth: u16,
    /// The order to give each directory's children in, else its own.
    pub ordering: Option<Order>,
}

impl Default for Scope {
    fn default() -> Scope {
        Scope { count: 0xffff, backward: false, filter: Filter::All, depth: 1, ordering: None }
    }
}

impl Scope {
    /// How many files the scope lets through.
    pub fn limit(&self) -> usize {
        match self.count {
            0 | 0xffff => usize::MAX,
            n => usize::from(n),
        }
    }
}

/// Why a scope sequence was refused: the scope type, and the problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeProblem {
    pub value: bool,
    pub problem: u16,
    pub kind: u16,
}

/// A scope sequence as SDS interprete_scope takes it: each type may come
/// more than once, the last one counting, and a filter on an attribute
/// the service does not filter on is refused.
///
/// In Filing 4 ScopeType tags 3 and 4 are swapped relative to Filing 5
/// and 6: 3 is `ordering` and 4 is `depth`. Its ordering has five more
/// words after Filing 5's four, the Mesa record's own, which Services
/// 11.2 (NSFileCourierUtilityBImpl8) sends and SDS p10.v4 takes and
/// ignores. Filing 2 and 3 have 3 for `ordering`, those four words, and no
/// depth (NSFileCourierUtilityBImpl5 21).
pub fn read_scope(r: &mut Reader) -> Result<Result<Scope, ScopeProblem>, Malformed> {
    read_scope_for(5, r)
}

/// The words of the Mesa ordering record after a Filing 4 scope ordering.
const V4_ORDERING_RECORD: usize = 5;

pub fn read_scope_for(version: u16, r: &mut Reader) -> Result<Result<Scope, ScopeProblem>, Malformed> {
    let n = r.word()?;
    let mut s = Scope::default();
    let read_order = |r: &mut Reader| -> Result<Order, Malformed> {
        let key = r.long()?;
        let ascending = r.word()? != 0;
        Ok(Order { key, ascending, interpretation: Interpretation::from_word(r.word()?)? })
    };
    for _ in 0..n {
        let tag = r.word()?;
        match (version <= 4, tag) {
            (_, 0) => s.count = r.word()?,
            (_, 1) => {
                s.backward = match r.word()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Malformed),
                }
            }
            (_, 2) => s.filter = Filter::read_for(version, r)?,
            (true, 4) if version < 4 => return Err(Malformed),
            (false, 3) | (true, 4) => s.depth = r.word()?,
            (false, 4) => s.ordering = Some(read_order(r)?),
            (true, 3) => {
                s.ordering = Some(read_order(r)?);
                let record = if version == 4 { V4_ORDERING_RECORD } else { 0 };
                for _ in 0..record {
                    r.word()?;
                }
            }
            _ => return Err(Malformed),
        }
    }
    Ok(s.filter.check().map(|()| s))
}

/// A directory's ordering of its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub key: u32,
    pub ascending: bool,
    pub interpretation: Interpretation,
}

impl Default for Order {
    /// By name (SDS FS_defaultOrdering); the service's own attributes have
    /// no interpretation in an ordering.
    fn default() -> Order {
        Order { key: NAME, ascending: true, interpretation: Interpretation::None }
    }
}

impl Order {
    pub fn value(&self) -> Vec<u16> {
        let mut v = long_value(self.key);
        v.push(u16::from(self.ascending));
        v.push(self.interpretation as u16);
        v
    }

    pub fn from_value(v: &[u16]) -> Result<Order, Malformed> {
        Ok(Order { key: read_long(v)?, ascending: *v.get(2).ok_or(Malformed)? != 0, interpretation: Interpretation::from_word(*v.get(3).ok_or(Malformed)?)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filing_patterns_take_stars_hashes_and_quotes_without_case() {
        assert!(matches(b"*", b""));
        assert!(matches(b"Re*", b"recent purchases"));
        assert!(matches(b"*ase#", b"Purchases"));
        assert!(!matches(b"*ase#", b"Purchase"));
        assert!(matches(b"a'*b", b"A*B"));
        assert!(!matches(b"a'*b", b"axb"));
        assert!(matches(b"*a*b*c", b"xxaxxbxxc"));
    }

    #[test]
    fn a_filter_compares_interpreted_attributes_by_their_own_meaning() {
        let get = |k: u32| match k {
            NAME => Some(string_value(b"Letters")),
            VERSION => Some(vec![3]),
            CREATED_ON => Some(long_value(2_700_000_000)),
            CREATED_BY => Some(user_value(&["Xerox".into(), "Dunnock".into(), "John Smith".into()])),
            _ => None,
        };
        let rel = |op, kind, value| Filter::Relation { op, attr: Attribute { kind, value }, interpretation: Interpretation::None };
        let none: [Step; 0] = [];
        assert_eq!(rel(2, NAME, string_value(b"LETTERS")).passes(&get, &none), Ok(true));
        assert_eq!(rel(5, VERSION, vec![2]).passes(&get, &none), Ok(true));
        assert_eq!(rel(0, CREATED_ON, long_value(2_800_000_000)).passes(&get, &none), Ok(true));
        assert_eq!(Filter::And(vec![Filter::All, rel(2, VERSION, vec![1])]).passes(&get, &none), Ok(false));
        assert_eq!(Filter::Not(Box::new(Filter::Matches(Attribute { kind: NAME, value: string_value(b"X*") }))).passes(&get, &none), Ok(true));
        assert_eq!(rel(2, 4938, vec![1]).passes(&get, &none), Ok(false), "a missing attribute never equals");
        let smith = user_value(&["XEROX".into(), "dunnock".into(), "john smith".into()]);
        assert_eq!(rel(2, CREATED_BY, smith).passes(&get, &none), Ok(true), "a user compares as one string without case");
        let pattern = Filter::Matches(Attribute { kind: CREATED_BY, value: user_value(&["*".into(), "dunnock".into(), "John*".into()]) });
        assert_eq!(pattern.passes(&get, &none), Ok(true), "a pattern on a user is the string John*:dunnock:*");
    }

    #[test]
    fn a_file_lacking_an_attribute_passes_only_less_and_no_boolean_relation() {
        let get = |_: u32| Some(Vec::new());
        let rel = |op, kind, value| Filter::Relation { op, attr: Attribute { kind, value }, interpretation: Interpretation::None };
        let none: [Step; 0] = [];
        for kind in [NAME, CREATED_BY, CREATED_ON, DATA_SIZE, NUMBER_OF_CHILDREN, VERSION] {
            assert_eq!(rel(0, kind, vec![0, 0]).passes(&get, &none), Ok(true), "{kind}: less");
            for op in 1..=5 {
                assert_eq!(rel(op, kind, vec![0, 0]).passes(&get, &none), Ok(false), "{kind}: {op}");
            }
        }
        assert_eq!(rel(3, IS_TEMPORARY, vec![1]).passes(&get, &none), Ok(false));
    }

    #[test]
    fn a_boolean_takes_only_equal_and_not_equal_and_only_strings_match_patterns() {
        let get = |k: u32| match k {
            IS_DIRECTORY => Some(vec![1]),
            DATA_SIZE => Some(long_value(10)),
            _ => None,
        };
        let rel = |op, kind, value| Filter::Relation { op, attr: Attribute { kind, value }, interpretation: Interpretation::None };
        let none: [Step; 0] = [];
        assert_eq!(rel(3, IS_DIRECTORY, vec![0]).passes(&get, &none), Ok(true));
        assert_eq!(rel(4, IS_DIRECTORY, vec![0]).passes(&get, &none), Err(ScopeProblem { value: true, problem: 2, kind: 2 }));
        let m = Filter::Matches(Attribute { kind: DATA_SIZE, value: string_value(b"1*") });
        assert_eq!(m.passes(&get, &none), Err(ScopeProblem { value: true, problem: 2, kind: 2 }));
    }

    #[test]
    fn a_filter_on_checksum_file_id_parent_access_lists_or_pathname_is_unimplemented() {
        for kind in [CHECKSUM, FILE_ID, ORDERING, PARENT_ID, ACCESS_LIST, DEFAULT_ACCESS_LIST, PATHNAME] {
            let f = Filter::Not(Box::new(Filter::Relation { op: 2, attr: Attribute { kind, value: vec![0] }, interpretation: Interpretation::None }));
            assert_eq!(f.check(), Err(ScopeProblem { value: true, problem: 3, kind: 2 }), "{kind}");
        }
        assert_eq!(Filter::Matches(Attribute { kind: 4938, value: string_value(b"*") }).check(), Ok(()));
        let pathname = |p: &[u8]| Filter::Matches(Attribute { kind: PATHNAME, value: string_value(p) }).check();
        assert_eq!(pathname(b"Memos/*"), Ok(()), "Services 11.2 matches pathnames");
        assert_eq!(pathname(b"/Memos"), Err(ScopeProblem { value: true, problem: 0, kind: 2 }));
    }

    #[test]
    fn a_version_filter_on_highest_or_lowest_version_means_that_of_the_files_name() {
        // ViewPoint 2.0's Installer lists its menus with
        // name matches "*.Dovescript" and version = highestVersion.
        let get = |k: u32| match k {
            VERSION => Some(vec![3]),
            _ => None,
        };
        let versions = |lowest, highest| [Step { name: b"Menu".to_vec(), version: 3, versions: (lowest, highest) }];
        let rel = |op, value| Filter::Relation { op, attr: Attribute { kind: VERSION, value }, interpretation: Interpretation::None };
        assert_eq!(rel(2, vec![VERSION_HIGHEST]).passes(&get, &versions(1, 3)), Ok(true));
        assert_eq!(rel(2, vec![VERSION_HIGHEST]).passes(&get, &versions(1, 4)), Ok(false), "an older version is not the highest");
        assert_eq!(rel(0, vec![VERSION_HIGHEST]).passes(&get, &versions(1, 4)), Ok(true));
        assert_eq!(rel(2, vec![VERSION_LOWEST]).passes(&get, &versions(3, 4)), Ok(true));
        assert_eq!(rel(2, vec![VERSION_LOWEST]).passes(&get, &versions(2, 4)), Ok(false));
    }

    #[test]
    fn a_scope_takes_the_last_of_each_kind_a_zero_depth_and_an_ordering() {
        let mut w = Writer::default();
        w.word(4).word(0).word(5).word(0).word(6).word(3).word(0).word(4).long(CREATED_ON).word(0).word(4);
        let s = read_scope(&mut Reader::new(&w.done())).unwrap().unwrap();
        assert_eq!((s.count, s.depth, s.backward), (6, 0, false));
        assert_eq!(s.ordering, Some(Order { key: CREATED_ON, ascending: false, interpretation: Interpretation::Time }));
        assert_eq!(Scope { count: 0, ..Scope::default() }.limit(), usize::MAX, "count 0 sets no limit");
    }

    #[test]
    fn a_position_filter_compares_word_by_word() {
        let get = |_: u32| Some(position::value(&[3, 0x8000]));
        let rel = |op, words: &[u16]| Filter::Relation { op, attr: Attribute { kind: POSITION, value: position::value(words) }, interpretation: Interpretation::None };
        assert_eq!(rel(5, &[3]).passes(&get, &[]), Ok(true), "past [3]");
        assert_eq!(rel(5, &[4]).passes(&get, &[]), Ok(false), "though it has more words than [4]");
        assert_eq!(rel(2, &[3, 0x8000]).passes(&get, &[]), Ok(true));
    }

    #[test]
    fn a_pattern_ending_in_a_quote_matches_nothing() {
        assert!(!matches(b"abc'", b"abc'"));
        assert!(!matches(b"abc'", b"abc"));
        assert!(matches(b"abc''", b"ABC'"));
    }

    /// Japanese has letters whose bytes are those of `'`, `*` and `#`.
    #[test]
    fn a_pattern_in_another_character_set_matches_its_own_letters_only() {
        let name = b"\xff\x30\x27\x2a\x23";
        assert!(matches(name, name));
        assert!(!matches(name, b"\xff\x30\x2a\x41\x23"));
        assert!(matches(b"\xff\x30\x27\xff\x00*", name));
    }

    #[test]
    fn filters_nest_only_so_deep() {
        let mut w = Writer::default();
        for _ in 0..40 {
            w.word(8);
        }
        w.word(10);
        assert_eq!(Filter::read(&mut Reader::new(&w.done())), Err(Malformed));
    }
}
