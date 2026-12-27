//! Serialized files (Filing's SerializedFile, version 3, or version 2 for
//! Filing 4): a file and all its descendants as one stream of bulk data,
//! each node its attributes, its content as a stream of words with whether
//! the last byte counts, and its children.  Serialize writes one; Deserialize makes the tree
//! again in a directory.

use super::attributes::*;
use super::position;
use super::tree::{Node, User};
use super::{AccessProblem, Fail, Result, Service, SpaceProblem, TransferProblem};
use crate::pcfa::{Item, EXTENDED};
use crate::xns::courier::{FileSource, Malformed, Reader, Writer};
use crate::xns::spool::Spool;
use std::cell::Cell;
use std::io::{BufRead, Read, Write};
use std::path::Path;

/// The serialized-file versions the SDS File Service writes and reads
/// (check_serialize_version): Filing 5 and 6 calls get version 3, Filing 4
/// calls version 2, whose attributes are in Filing 4's form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Two,
    Three,
}

impl Version {
    /// The version a call of Filing `filing` serializes in (SDS p10.v4
    /// FS_Serialize writes 2, p10.v5 writes 3).
    pub fn for_filing(filing: u16) -> Version {
        if filing <= 4 { Version::Two } else { Version::Three }
    }

    pub fn number(self) -> u32 {
        match self {
            Version::Two => 2,
            Version::Three => 3,
        }
    }

    /// The interpreted attributes this version keeps, in SDS's order
    /// (GetSerInterpretedAttributes).
    fn kept(self) -> &'static [u32] {
        match self {
            Version::Two => &KEPT_V2,
            Version::Three => &KEPT,
        }
    }
}
/// The deepest tree taken or given.
const MAX_DEPTH: usize = 64;
/// The most words in one segment of a stream.
const SEGMENT: usize = 0x7fff;

/// The interpreted attributes a serialized file keeps, in the SDS File
/// Service's order (GetSerInterpretedAttributes, version 3): none that
/// name its place, its version, or when it was modified or read.
const KEPT: [u32; 9] = [ACCESS_LIST, 23, CHECKSUM, CREATED_BY, CREATED_ON, DATA_SIZE, IS_DIRECTORY, NAME, TYPE];
/// Version 2's (Filing 4's) list: storedSize and subtreeSize as well, in
/// its own order.
const KEPT_V2: [u32; 11] = [ACCESS_LIST, 23, CHECKSUM, CREATED_BY, CREATED_ON, IS_DIRECTORY, NAME, DATA_SIZE, STORED_SIZE, SUBTREE_SIZE, TYPE];
/// What a directory keeps besides.
const KEPT_DIR: [u32; 4] = [CHILDREN_UNIQUELY_NAMED, DEFAULT_ACCESS_LIST, ORDERING, SUBTREE_SIZE_LIMIT];
/// Uninterpreted attributes SDS GetSerAttributes leaves out too: filed
/// by and on, and 4122.
const DROPPED: [u32; 3] = [FILED_BY, FILED_ON, 0x101a];
/// When and by whom a file was last changed and read: SDS never writes
/// them (GetSerInterpretedAttributes) but keeps them when a serialized
/// file carries them, as a workstation's own Serialize does: the bulk
/// data's attributes are merged over its modification defaults
/// (deserialize_main_file).
const TAKEN: [u32; 4] = [MODIFIED_BY, MODIFIED_ON, READ_BY, READ_ON];

/// The words of a stream of unspecified: segments, the last marked.
pub fn write_stream(w: &mut Writer, data: &[u16]) {
    let mut chunks = data.chunks(SEGMENT).peekable();
    if chunks.peek().is_none() {
        w.word(1).word(0);
        return;
    }
    while let Some(c) = chunks.next() {
        w.word(if chunks.peek().is_some() { 0 } else { 1 }).words(c);
    }
}

pub fn read_stream(r: &mut Reader, limit: usize) -> std::result::Result<Vec<u16>, Malformed> {
    let mut out = Vec::new();
    loop {
        let last = match r.word()? {
            0 => false,
            1 => true,
            _ => return Err(Malformed),
        };
        let n = usize::from(r.word()?);
        if out.len() + n > limit {
            return Err(Malformed);
        }
        for _ in 0..n {
            out.push(r.word()?);
        }
        if last {
            return Ok(out);
        }
    }
}

/// Serialize `n` and everything under it; for a Filing caller (`session`),
/// each file serialized is read now by them (SDS serialize_file).
pub fn serialize(me: &Service, n: &Node, session: Option<u32>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    serialize_to(me, n, session, Version::Three, &mut out)?;
    Ok(out)
}

/// The same, written to `out` as it goes: each file's content is read
/// from the disk a segment at a time, so a tree of any size serializes
/// (SDS serialize_file has no limit either).
pub fn serialize_to(me: &Service, n: &Node, session: Option<u32>, version: Version, out: &mut dyn Write) -> Result<()> {
    out.write_all(&version.number().to_be_bytes())?;
    tree(me, n, out, 0, session, version)
}

fn tree(me: &Service, n: &Node, out: &mut dyn Write, depth: usize, session: Option<u32>, version: Version) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Fail::Space(SpaceProblem::MediumFull));
    }
    // Each file is share-locked while it is serialized (SDS
    // serialize_file, AcquireSharedImplicitLock): another session's
    // exclusive lock on it is AccessError [fileInUse].
    if let Some(s) = session {
        me.implicit(&[Some(n)], s, false)?;
    }
    let is_dir = me.tree().is_dir(n);
    let mut kinds = version.kept().to_vec();
    if is_dir {
        kinds.extend(KEPT_DIR);
    }
    // Merged, so that an attribute in both is written once (SDS
    // MergeAttributeSequences): 23 is kept and stored as given.
    let kept = version.kept();
    kinds.extend(me.tree().meta(n).extra.keys().copied().filter(|k| !interpreted(*k) && !DROPPED.contains(k) && !kept.contains(k)));
    let attrs: Vec<Attribute> = me.present(n, &kinds)
        .into_iter()
        .map(|a| {
            let mut a = carried(a, version);
            a.shift(|t| me.clock().out(t));
            a
        })
        .collect();
    let attrs: Vec<Attribute> = match version {
        Version::Two => attrs.into_iter().map(to_v4).collect(),
        Version::Three => attrs,
    };
    let mut w = Writer::default();
    write_sequence(&mut w, &attrs);
    out.write_all(&w.done())?;
    // A directory sends its content file's, or nothing when it has none
    // (SDS serialize_file: `.XNSDirContent`, else put_null_contents).
    let len = if is_dir && !me.tree().data_path(n).is_some_and(|p| p.exists()) {
        write_empty_stream(out)?;
        0
    } else {
        let mut source = me.content_source(n)?;
        let len = source.len();
        write_content(&mut source, out)?;
        len
    };
    if let Some(s) = session {
        me.mark_read(n, s);
    }
    out.write_all(&u16::from(len % 2 == 0).to_be_bytes())?;
    let kids: Vec<Node> = if is_dir { me.tree().children(n).iter().filter_map(|c| me.tree().child_node(n, &c.host)).collect() } else { Vec::new() };
    out.write_all(&(kids.len().min(0xffff) as u16).to_be_bytes())?;
    for k in kids.iter().take(0xffff) {
        tree(me, k, out, depth + 1, session, version)?;
    }
    Ok(())
}

/// An attribute as a serialized file carries it (SDS CheckOrderingAttr,
/// CheckUserNameAttr): an ordering by one of the service's own attributes
/// has no interpretation, and in version 3 a user's name with a part
/// missing is no name.
fn carried(a: Attribute, version: Version) -> Attribute {
    match a.kind {
        ORDERING => match Order::from_value(&a.value) {
            Ok(o) if interpreted(o.key) => Attribute { value: Order { interpretation: Interpretation::None, ..o }.value(), ..a },
            _ => a,
        },
        CREATED_BY if version == Version::Three => match read_user(&a.value) {
            Ok(u) if u.iter().any(String::is_empty) => Attribute { value: user_value(&Default::default()), ..a },
            _ => a,
        },
        _ => a,
    }
}

fn write_empty_stream(out: &mut dyn Write) -> Result<()> {
    out.write_all(&[0, 1, 0, 0])?;
    Ok(())
}

/// A file's content as a stream of words in segments, as `write_stream`
/// writes them, read from the file a segment at a time.
fn write_content(source: &mut FileSource, out: &mut dyn Write) -> Result<()> {
    let mut words_left = source.len().div_ceil(2);
    if words_left == 0 {
        return write_empty_stream(out);
    }
    while words_left > 0 {
        let n = words_left.min(SEGMENT as u64);
        words_left -= n;
        out.write_all(&u16::from(words_left == 0).to_be_bytes())?;
        out.write_all(&(n as u16).to_be_bytes())?;
        let (mut piece, _) = source.read_piece(n as usize * 2).map_err(|_| Fail::Access(AccessProblem::FileDamaged))?;
        // The last word of an odd file is padded.
        piece.resize(n as usize * 2, 0);
        out.write_all(&piece)?;
    }
    Ok(())
}

/// Words read from a serialized file as it is taken in.
struct In<'a> {
    r: &'a mut dyn BufRead,
}

impl In<'_> {
    fn word(&mut self) -> std::result::Result<u16, Malformed> {
        let mut b = [0; 2];
        self.r.read_exact(&mut b).map_err(|_| Malformed)?;
        Ok(u16::from_be_bytes(b))
    }

    fn long(&mut self) -> std::result::Result<u32, Malformed> {
        Ok(u32::from(self.word()?) << 16 | u32::from(self.word()?))
    }

    fn attributes(&mut self) -> std::result::Result<Vec<Attribute>, Malformed> {
        let n = self.word()?;
        (0..n)
            .map(|_| {
                let kind = self.long()?;
                let len = self.word()?;
                let value = (0..len).map(|_| self.word()).collect::<std::result::Result<_, _>>()?;
                Ok(Attribute { kind, value })
            })
            .collect()
    }

    /// A content stream, its bytes given to `to` as they come, all but
    /// the last, which is returned (None for an empty stream).
    fn content(&mut self, to: &mut dyn FnMut(&[u8]) -> Result<()>) -> std::result::Result<Option<u8>, Fail> {
        let bad = |_| Fail::Transfer(TransferProblem::FormatIncorrect);
        let mut held: Option<u8> = None;
        let mut piece = Vec::new();
        loop {
            let last = match self.word().map_err(bad)? {
                0 => false,
                1 => true,
                _ => return Err(bad(Malformed)),
            };
            let n = usize::from(self.word().map_err(bad)?);
            piece.resize(n * 2, 0);
            self.r.read_exact(&mut piece).map_err(|_| bad(Malformed))?;
            if let Some((&end, rest)) = piece.split_last() {
                if let Some(h) = held.take() {
                    to(&[h])?;
                }
                to(rest)?;
                held = Some(end);
            }
            if last {
                return Ok(held);
            }
        }
    }
}

/// A serialized file as a Filing 4 server takes it: one of version 3 made
/// version 2, its attributes in Filing 4's form, as the Services 11.2
/// client sends it (`NSFileCourierClientImpl8` 41 and 6).  None if it is
/// not a serialized file.
pub fn for_filing_4(data: &[u8]) -> Option<Vec<u8>> {
    fn node(i: &mut In, w: &mut Writer, depth: usize) -> std::result::Result<(), Malformed> {
        if depth > MAX_DEPTH {
            return Err(Malformed);
        }
        let attributes: Vec<Attribute> = i.attributes()?.into_iter().map(to_v4).collect();
        write_sequence(w, &attributes);
        loop {
            let (last, n) = (i.word()?, i.word()?);
            w.word(last).word(n);
            for _ in 0..n {
                w.word(i.word()?);
            }
            if last == 1 {
                break;
            }
        }
        // Whether the last byte counts, then the children.
        w.word(i.word()?);
        let n = i.word()?;
        w.word(n);
        (0..n).try_for_each(|_| node(i, w, depth + 1))
    }
    let mut rest = data;
    let mut i = In { r: &mut rest };
    if i.long().ok()? != Version::Three.number() {
        return Some(data.to_vec());
    }
    let mut w = Writer::default();
    w.long(Version::Two.number());
    node(&mut i, &mut w, 0).ok()?;
    Some(w.done())
}

/// Make a serialized file's tree in `dir`; `over` replaces the top file's
/// attributes of the same types.
pub fn deserialize(me: &Service, dir: &Node, over: &[Attribute], data: &[u8], session: u32) -> Result<Node> {
    deserialize_from(me, dir, over, &mut &data[..], session)
}

/// The same, from a serialized file on disk (`path`) of any size: it is
/// read through once to check its form, so a malformed one makes nothing,
/// then again to make the tree, each file's content written to disk as it
/// is read.
pub fn deserialize_file(me: &Service, dir: &Node, over: &[Attribute], path: &Path, session: u32) -> Result<Node> {
    let open = || -> Result<std::io::BufReader<std::fs::File>> { Ok(std::io::BufReader::with_capacity(1 << 16, std::fs::File::open(path)?)) };
    check(&mut open()?)?;
    make_from(me, dir, over, &mut open()?, session)
}

fn deserialize_from(me: &Service, dir: &Node, over: &[Attribute], r: &mut dyn BufRead, session: u32) -> Result<Node> {
    let mut all = Vec::new();
    r.read_to_end(&mut all)?;
    check(&mut &all[..])?;
    make_from(me, dir, over, &mut &all[..], session)
}

/// Read a serialized file through, making nothing: Err if it is not one.
fn check(r: &mut dyn BufRead) -> Result<()> {
    fn node(i: &mut In, depth: usize) -> Result<()> {
        let bad = |_| Fail::Transfer(TransferProblem::FormatIncorrect);
        if depth > MAX_DEPTH {
            return Err(bad(Malformed));
        }
        i.attributes().map_err(bad)?;
        i.content(&mut |_| Ok(()))?;
        i.word().map_err(bad)?;
        let n = i.word().map_err(bad)?;
        (0..n).try_for_each(|_| node(i, depth + 1))
    }
    let mut i = In { r };
    i.long().map_err(|_| Fail::Transfer(TransferProblem::FormatIncorrect))?;
    node(&mut i, 0)
}

fn make_from(me: &Service, dir: &Node, over: &[Attribute], r: &mut dyn BufRead, session: u32) -> Result<Node> {
    let mut i = In { r };
    let version = i.long().map_err(|_| Fail::Transfer(TransferProblem::FormatIncorrect))?;
    // A version 2 file's attributes are in Filing 4's form
    // (deserialize_main_file: convert_attributes_4to5).
    let form = if version == 2 { Version::Two } else { Version::Three };
    make(me, dir, &mut i, over, session, 0, form, None)
}

/// A serialized file of either version, read whole, as a PC File Access
/// file has it; None if it is not one or something follows it.
pub fn read(data: &[u8]) -> Option<Item> {
    fn node(i: &mut In, depth: usize) -> Option<Item> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut it = Item::default();
        for a in i.attributes().ok()? {
            match a.kind {
                NAME => it.name = read_string(&a.value).ok()?,
                TYPE => it.file_type = read_long(&a.value).ok()?,
                IS_DIRECTORY => it.is_dir = a.value.first() == Some(&1),
                CREATED_ON => it.created = read_long(&a.value).ok()?,
                MODIFIED_ON => it.modified = read_long(&a.value).ok()?,
                CREATED_BY => it.created_by = read_user(&a.value).ok(),
                MODIFIED_BY => it.modified_by = read_user(&a.value).ok(),
                EXTENDED.. => {
                    it.extended.insert(a.kind, a.value);
                }
                _ => {}
            }
        }
        let held = i.content(&mut |b| { it.data.extend_from_slice(b); Ok(()) }).ok()?;
        if i.word().ok()? != 0 {
            it.data.extend(held);
        }
        for _ in 0..i.word().ok()? {
            it.children.push(node(i, depth + 1)?);
        }
        Some(it)
    }
    let mut rest = data;
    let mut i = In { r: &mut rest };
    if !matches!(i.long().ok()?, 2 | 3) {
        return None;
    }
    let it = node(&mut i, 0)?;
    rest.is_empty().then_some(it)
}

/// `it` with everything in it as a serialized file, as [`read`] reads one;
/// `fallback` made and changed what does not say who did.
pub fn write(it: &Item, fallback: &User) -> Vec<u8> {
    fn subtree(it: &Item) -> u32 {
        it.children.iter().map(subtree).fold(it.data.len() as u32, u32::saturating_add)
    }
    fn node(it: &Item, fallback: &User, w: &mut Writer) {
        let mut attrs = vec![
            Attribute { kind: NAME, value: string_value(&it.name) },
            Attribute { kind: TYPE, value: long_value(it.file_type) },
            Attribute { kind: IS_DIRECTORY, value: bool_value(it.is_dir) },
            Attribute { kind: CREATED_BY, value: user_value(it.created_by.as_ref().unwrap_or(fallback)) },
            Attribute { kind: MODIFIED_BY, value: user_value(it.modified_by.as_ref().or(it.created_by.as_ref()).unwrap_or(fallback)) },
        ];
        if it.created != 0 {
            attrs.push(Attribute { kind: CREATED_ON, value: long_value(it.created) });
        }
        if it.modified != 0 {
            attrs.push(Attribute { kind: MODIFIED_ON, value: long_value(it.modified) });
        }
        let size = it.data.len() as u32;
        attrs.extend([(DATA_SIZE, size), (STORED_SIZE, size), (SUBTREE_SIZE, subtree(it))].map(|(kind, n)| Attribute { kind, value: long_value(n) }));
        if it.is_dir {
            // GlobalView lists a book, or another folder of its own kind, in
            // the order its files are in, and can't if the folder has another.
            let order = if it.file_type == T_DIRECTORY { Order::default() } else { Order { key: POSITION, ..Order::default() } };
            attrs.push(Attribute { kind: ORDERING, value: order.value() });
            attrs.push(Attribute { kind: CHILDREN_UNIQUELY_NAMED, value: bool_value(false) });
            attrs.push(Attribute { kind: SUBTREE_SIZE_LIMIT, value: long_value(u32::MAX) });
        }
        attrs.extend(it.extended.iter().map(|(&kind, value)| Attribute { kind, value: value.clone() }));
        write_sequence(w, &attrs);
        write_stream(w, &words(&it.data));
        w.bool(it.data.len().is_multiple_of(2));
        w.word(it.children.len().min(0xffff) as u16);
        for k in it.children.iter().take(0xffff) {
            node(k, fallback, w);
        }
    }
    let mut w = Writer::default();
    w.long(Version::Three.number());
    node(it, fallback, &mut w);
    w.done()
}

/// Where each time in a serialized file's attributes is, those of the files
/// in it too, and what it is; None if it is not one, or something follows
/// it.
pub fn times(r: &mut dyn BufRead) -> Option<Vec<(u64, u32)>> {
    /// `r`, counting what is read.
    struct Counted<'a> {
        r: &'a mut dyn BufRead,
        n: &'a Cell<u64>,
    }
    impl Read for Counted<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.r.read(buf)?;
            self.n.set(self.n.get() + n as u64);
            Ok(n)
        }
    }
    impl BufRead for Counted<'_> {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            self.r.fill_buf()
        }
        fn consume(&mut self, n: usize) {
            self.n.set(self.n.get() + n as u64);
            self.r.consume(n);
        }
    }
    fn node(i: &mut In, n: &Cell<u64>, found: &mut Vec<(u64, u32)>, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        for _ in 0..i.word().ok()? {
            let (kind, len) = (i.long().ok()?, i.word().ok()?);
            if len == 2 {
                let at = n.get();
                let value = i.long().ok()?;
                if TIMES.contains(&kind) {
                    found.push((at, value));
                }
            } else {
                (0..len).try_for_each(|_| i.word().ok().map(drop))?;
            }
        }
        i.content(&mut |_| Ok(())).ok()?;
        i.word().ok()?;
        (0..i.word().ok()?).try_for_each(|_| node(i, n, found, depth + 1))
    }
    let n = Cell::new(0);
    let mut r = Counted { r, n: &n };
    let mut found = Vec::new();
    {
        let mut i = In { r: &mut r };
        if !matches!(i.long().ok()?, 2 | 3) {
            return None;
        }
        node(&mut i, &n, &mut found, 0)?;
    }
    r.fill_buf().ok()?.is_empty().then_some(found)
}

/// The attributes of a serialized file itself, every one it has there.
pub fn attributes(data: &[u8]) -> Option<Vec<Attribute>> {
    let mut rest = data.get(4..)?;
    In { r: &mut rest }.attributes().ok()
}

/// What is directly inside a serialized folder, each a serialized file of
/// the same version with every attribute it has there.
pub fn children(data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (version, mut rest) = data.split_at_checked(4)?;
    let mut i = In { r: &mut rest };
    i.attributes().ok()?;
    i.content(&mut |_| Ok(())).ok()?;
    i.word().ok()?;
    let n = i.word().ok()?;
    (0..n)
        .map(|_| {
            let from = rest;
            skip(&mut In { r: &mut rest }, 0).ok()?;
            Some([version, &from[..from.len() - rest.len()]].concat())
        })
        .collect()
}

/// Read one serialized file and its children through, making nothing
/// (a data file's children: `deserialize_data_file` logs them and makes
/// none).
fn skip(i: &mut In, depth: usize) -> Result<()> {
    let bad = |_| Fail::Transfer(TransferProblem::FormatIncorrect);
    if depth > MAX_DEPTH {
        return Err(bad(Malformed));
    }
    i.attributes().map_err(bad)?;
    i.content(&mut |_| Ok(()))?;
    i.word().map_err(bad)?;
    let n = i.word().map_err(bad)?;
    (0..n).try_for_each(|_| skip(i, depth + 1))
}

/// Make one serialized file in `dir`; `place` is its index among its
/// siblings inside the tree (None for the top file).
#[allow(clippy::too_many_arguments, reason = "the tree walk carries its whole context")]
fn make(me: &Service, dir: &Node, i: &mut In, over: &[Attribute], session: u32, depth: usize, form: Version, place: Option<u16>) -> Result<Node> {
    let bad = |_| Fail::Transfer(TransferProblem::FormatIncorrect);
    if depth > MAX_DEPTH {
        return Err(bad(Malformed));
    }
    let mut attrs = i.attributes().map_err(bad)?;
    attrs.iter_mut().for_each(|a| a.shift(|t| me.clock().back(t)));
    let attrs: Vec<Attribute> = match form {
        Version::Two => attrs.into_iter().map(from_v4).collect(),
        Version::Three => attrs,
    };
    let mut attrs: Vec<Attribute> = attrs.into_iter().filter(|a| !over.iter().any(|o| o.kind == a.kind)).filter(|a| (!matches!(a.kind, DATA_SIZE | CHECKSUM) && (KEPT.contains(&a.kind) || KEPT_DIR.contains(&a.kind) || TAKEN.contains(&a.kind))) || !interpreted(a.kind)).collect();
    attrs.extend(over.iter().cloned());
    // A file inside the tree takes its index + 1 as its position, under
    // every other attribute (`deserialize_file`: get_position_attributes,
    // merged beneath the rest).
    if let Some(k) = place {
        if !attrs.iter().any(|a| a.kind == POSITION) {
            attrs.push(Attribute { kind: POSITION, value: position::value(&[k + 1]) });
        }
    }
    // The content goes to a spool in the directory it lands in.
    let host = me.tree().path(dir).ok_or(Fail::Access(AccessProblem::AccessRightsInsufficient))?;
    let mut spool = Spool::create(&host)?;
    let held = i.content(&mut |b| Ok(spool.write(b)?))?;
    let significant = i.word().map_err(bad)? != 0;
    if let (Some(b), true) = (held, significant) {
        spool.write(&[b])?;
    }
    let node = me.create(dir, &attrs, session, Some(spool))?;
    let filled = fill(me, &node, i, session, depth, form);
    me.or_nothing(&node, filled)?;
    Ok(node)
}

/// Give a file just made its children.
fn fill(me: &Service, node: &Node, i: &mut In, session: u32, depth: usize, form: Version) -> Result<()> {
    let is_dir = me.tree().is_dir(node);
    let n = i.word().map_err(|_| Fail::Transfer(TransferProblem::FormatIncorrect))?;
    for k in 0..n {
        if is_dir {
            make(me, node, i, &[], session, depth + 1, form, Some(k))?;
        } else {
            skip(i, depth + 1)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_stream_is_cut_into_segments_and_read_back_whole() {
        let data: Vec<u16> = (0..70_000u32).map(|x| x as u16).collect();
        let mut w = Writer::default();
        write_stream(&mut w, &data);
        let b = w.done();
        assert_eq!(u16::from_be_bytes([b[0], b[1]]), 0, "a next segment first");
        assert_eq!(read_stream(&mut Reader::new(&b), usize::MAX).unwrap(), data);
        assert!(read_stream(&mut Reader::new(&b), 1000).is_err(), "a stream past its bound is refused");
    }
}
