//! Filing attributes (SNSS 108605 section 4, and its Courier declaration):
//! each a type and a value in Courier's representation, the interpreted
//! ones known here by number, every other kept as the client gave it.
//! Also the filters and orderings of Find and List.

use super::tree::{FileId, User};
use crate::xns::courier::{Malformed, Reader, Writer};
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
pub const STORED_SIZE: u32 = 26;
pub const SUBTREE_SIZE: u32 = 27;
pub const SUBTREE_SIZE_LIMIT: u32 = 28;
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

/// A Position (SEQUENCE OF UNSPECIFIED) for a place number: one word
/// when it fits, else two.
pub fn position_value(n: u32) -> Vec<u16> {
    match u16::try_from(n) {
        Ok(w) => vec![1, w],
        Err(_) => vec![2, (n >> 16) as u16, n as u16],
    }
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
const FULL_ACCESS: u16 = 0xffff;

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

/// An access list granting everyone everything (`*:*:*`, fullAccess).
pub fn open_access_list() -> Vec<u16> {
    access_list_value(&vec![(["*".into(), "*".into(), "*".into()], crate::volumes::rights::ALL)], false)
}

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

fn access_list_4to5(value: &[u16]) -> Result<Vec<u16>, Malformed> {
    let b = bytes(value);
    let mut r = Reader::new(&b);
    let n = r.word()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let name = read_key(&mut r)?;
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
        let set = if *have == crate::volumes::rights::ALL { FULL_ACCESS } else { V4_BITS.iter().filter(|(_, r)| have & r != 0).fold(0, |s, (bit, _)| s | bit) };
        w.word(set);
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

impl Filter {
    pub fn read(r: &mut Reader) -> Result<Filter, Malformed> {
        Self::read_at(r, 0)
    }

    fn read_at(r: &mut Reader, depth: usize) -> Result<Filter, Malformed> {
        if depth > MAX_FILTER_DEPTH {
            return Err(Malformed);
        }
        let attr = |r: &mut Reader| -> Result<Attribute, Malformed> { Ok(Attribute { kind: r.long()?, value: r.words()? }) };
        Ok(match r.word()? {
            op @ 0..=5 => Filter::Relation { op, attr: attr(r)?, interpretation: Interpretation::from_word(r.word()?)? },
            k @ (6 | 7) => {
                let n = r.word()?;
                let v = (0..n).map(|_| Self::read_at(r, depth + 1)).collect::<Result<Vec<_>, _>>()?;
                if k == 6 { Filter::And(v) } else { Filter::Or(v) }
            }
            8 => Filter::Not(Box::new(Self::read_at(r, depth + 1)?)),
            9 => Filter::None,
            10 => Filter::All,
            11 => Filter::Matches(attr(r)?),
            _ => return Err(Malformed),
        })
    }

    /// Whether a file passes, given a way to find its attributes and the
    /// highest version of its name in its directory. A version relation
    /// on highestVersion (177777B) compares with that version, as the SDS
    /// File Service's evalue_version_filter does: ViewPoint's Installer
    /// lists "*.Dovescript" files whose version equals highestVersion.
    pub fn passes(&self, get: &dyn Fn(u32) -> Option<Vec<u16>>, highest: &dyn Fn() -> Option<u16>) -> bool {
        match self {
            Filter::All => true,
            Filter::None => false,
            Filter::And(v) => v.iter().all(|f| f.passes(get, highest)),
            Filter::Or(v) => v.iter().any(|f| f.passes(get, highest)),
            Filter::Not(f) => !f.passes(get, highest),
            Filter::Matches(a) => {
                let (Some(have), Ok(pattern)) = (get(a.kind), read_string(&a.value)) else { return false };
                read_string(&have).is_ok_and(|s| matches(&pattern, &s))
            }
            Filter::Relation { op, attr, interpretation } => {
                let Some(have) = get(attr.kind) else { return false };
                let how = if interpreted(attr.kind) { Interpretation::of(attr.kind) } else { *interpretation };
                let wanted = match (attr.kind, attr.value.as_slice()) {
                    (VERSION, [VERSION_HIGHEST]) => highest().map_or_else(|| attr.value.clone(), |v| vec![v]),
                    _ => attr.value.clone(),
                };
                let Some(o) = how.compare(&have, &wanted) else { return *op == 3 };
                match op {
                    0 => o == Ordering::Less,
                    1 => o != Ordering::Greater,
                    2 => o == Ordering::Equal,
                    3 => o != Ordering::Equal,
                    4 => o != Ordering::Less,
                    _ => o == Ordering::Greater,
                }
            }
        }
    }
}

/// Filing's pattern: `*` any run, `#` any one character, `'` quotes the
/// next; case ignored.
pub fn matches(pattern: &[u8], s: &[u8]) -> bool {
    #[derive(Clone, Copy)]
    enum P {
        Any,
        One,
        Byte(u8),
    }
    let mut ps = Vec::new();
    let mut i = 0;
    while i < pattern.len() {
        ps.push(match pattern[i] {
            b'*' => P::Any,
            b'#' => P::One,
            b'\'' if i + 1 < pattern.len() => {
                i += 1;
                P::Byte(pattern[i].to_ascii_lowercase())
            }
            c => P::Byte(c.to_ascii_lowercase()),
        });
        i += 1;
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
            Some(P::Byte(c)) if *c == s[k].to_ascii_lowercase() => {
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
    pub count: u16,
    pub backward: bool,
    pub filter: Filter,
    pub depth: u16,
}

impl Default for Scope {
    fn default() -> Scope {
        Scope { count: 0xffff, backward: false, filter: Filter::All, depth: 1 }
    }
}

/// Why a scope sequence was refused: the scope type, and the problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeProblem {
    pub value: bool,
    pub problem: u16,
    pub kind: u16,
}

pub fn read_scope(r: &mut Reader) -> Result<Result<Scope, ScopeProblem>, Malformed> {
    let n = r.word()?;
    let mut s = Scope::default();
    let mut seen = [false; 4];
    let mut problem = None;
    for _ in 0..n {
        let kind = r.word()?;
        if let Some(seen) = seen.get_mut(usize::from(kind)) {
            if *seen {
                problem.get_or_insert(ScopeProblem { value: false, problem: 4, kind });
            }
            *seen = true;
        }
        match kind {
            0 => s.count = r.word()?,
            1 => s.backward = match r.word()? {
                0 => false,
                1 => true,
                _ => return Err(Malformed),
            },
            2 => s.filter = Filter::read(r)?,
            3 => s.depth = r.word()?,
            _ => return Err(Malformed),
        }
    }
    if s.depth == 0 {
        problem.get_or_insert(ScopeProblem { value: true, problem: 2, kind: 3 });
    }
    Ok(problem.map_or(Ok(s), Err))
}

/// A directory's ordering of its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub key: u32,
    pub ascending: bool,
    pub interpretation: Interpretation,
}

impl Default for Order {
    fn default() -> Order {
        Order { key: NAME, ascending: true, interpretation: Interpretation::String }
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
            _ => None,
        };
        let rel = |op, kind, value| Filter::Relation { op, attr: Attribute { kind, value }, interpretation: Interpretation::None };
        assert!(rel(2, NAME, string_value(b"LETTERS")).passes(&get, &|| None));
        assert!(rel(5, VERSION, vec![2]).passes(&get, &|| None));
        assert!(rel(0, CREATED_ON, long_value(2_800_000_000)).passes(&get, &|| None));
        assert!(!Filter::And(vec![Filter::All, rel(2, VERSION, vec![1])]).passes(&get, &|| None));
        assert!(Filter::Not(Box::new(Filter::Matches(Attribute { kind: NAME, value: string_value(b"X*") }))).passes(&get, &|| None));
        assert!(!rel(2, 4938, vec![1]).passes(&get, &|| None), "a missing attribute never equals");
    }

    #[test]
    fn a_version_filter_on_highest_version_means_the_highest_version_of_that_name() {
        // ViewPoint 2.0's Installer lists its menus with
        // name matches "*.Dovescript" and version = highestVersion.
        let get = |k: u32| match k {
            VERSION => Some(vec![3]),
            _ => None,
        };
        let rel = |op, value| Filter::Relation { op, attr: Attribute { kind: VERSION, value }, interpretation: Interpretation::None };
        assert!(rel(2, vec![VERSION_HIGHEST]).passes(&get, &|| Some(3)));
        assert!(!rel(2, vec![VERSION_HIGHEST]).passes(&get, &|| Some(4)), "an older version is not the highest");
        assert!(rel(0, vec![VERSION_HIGHEST]).passes(&get, &|| Some(4)));
    }

    #[test]
    fn a_scope_takes_each_kind_once_and_refuses_depth_zero() {
        let mut w = Writer::default();
        w.word(2).word(0).word(5).word(3).word(0xffff);
        let s = read_scope(&mut Reader::new(&w.done())).unwrap().unwrap();
        assert_eq!((s.count, s.depth, s.backward), (5, 0xffff, false));
        let mut w = Writer::default();
        w.word(2).word(0).word(5).word(0).word(6);
        assert_eq!(read_scope(&mut Reader::new(&w.done())).unwrap(), Err(ScopeProblem { value: false, problem: 4, kind: 0 }));
        let mut w = Writer::default();
        w.word(1).word(3).word(0);
        assert!(read_scope(&mut Reader::new(&w.done())).unwrap().is_err());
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
