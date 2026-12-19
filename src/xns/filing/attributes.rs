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

/// An access list granting everyone everything (`*:*:*`, fullAccess).
pub fn open_access_list() -> Vec<u16> {
    let mut w = Writer::default();
    w.word(1).string("*").string("*").string("*").word(1).word(0xffff).bool(false);
    words(&w.done())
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

    /// Whether a file passes, given a way to find its attributes.
    pub fn passes(&self, get: &dyn Fn(u32) -> Option<Vec<u16>>) -> bool {
        match self {
            Filter::All => true,
            Filter::None => false,
            Filter::And(v) => v.iter().all(|f| f.passes(get)),
            Filter::Or(v) => v.iter().any(|f| f.passes(get)),
            Filter::Not(f) => !f.passes(get),
            Filter::Matches(a) => {
                let (Some(have), Ok(pattern)) = (get(a.kind), read_string(&a.value)) else { return false };
                read_string(&have).is_ok_and(|s| matches(&pattern, &s))
            }
            Filter::Relation { op, attr, interpretation } => {
                let Some(have) = get(attr.kind) else { return false };
                let how = if interpreted(attr.kind) { Interpretation::of(attr.kind) } else { *interpretation };
                let Some(o) = how.compare(&have, &attr.value) else { return *op == 3 };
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
        assert!(rel(2, NAME, string_value(b"LETTERS")).passes(&get));
        assert!(rel(5, VERSION, vec![2]).passes(&get));
        assert!(rel(0, CREATED_ON, long_value(2_800_000_000)).passes(&get));
        assert!(!Filter::And(vec![Filter::All, rel(2, VERSION, vec![1])]).passes(&get));
        assert!(Filter::Not(Box::new(Filter::Matches(Attribute { kind: NAME, value: string_value(b"X*") }))).passes(&get));
        assert!(!rel(2, 4938, vec![1]).passes(&get), "a missing attribute never equals");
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
