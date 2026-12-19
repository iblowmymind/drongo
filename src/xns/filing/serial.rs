//! Serialized files (Filing's SerializedFile, version 3): a file and all
//! its descendants as one stream of bulk data, each node its attributes,
//! its content as a stream of words with whether the last byte counts,
//! and its children.  Serialize writes one; Deserialize makes the tree
//! again in a directory.

use super::attributes::*;
use super::tree::Node;
use super::{Fail, Result, Service, SpaceProblem, TransferProblem};
use crate::xns::courier::{Malformed, Reader, Writer, MAX_BULK};

pub const CURRENT_VERSION: u32 = 3;
/// The deepest tree taken or given.
const MAX_DEPTH: usize = 64;
/// The most words in one segment of a stream.
const SEGMENT: usize = 0x7fff;

/// The attributes a serialized file keeps: none that name its place.
const KEPT: [u32; 17] = [
    CHILDREN_UNIQUELY_NAMED, CREATED_BY, CREATED_ON, IS_DIRECTORY, IS_TEMPORARY, MODIFIED_BY, MODIFIED_ON, NAME, ORDERING, READ_BY,
    READ_ON, DATA_SIZE, TYPE, VERSION, ACCESS_LIST, DEFAULT_ACCESS_LIST, SUBTREE_SIZE_LIMIT,
];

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

pub fn serialize(me: &Service, n: &Node) -> Result<Vec<u8>> {
    let mut w = Writer::default();
    w.long(CURRENT_VERSION);
    tree(me, n, &mut w, 0)?;
    Ok(w.done())
}

fn tree(me: &Service, n: &Node, w: &mut Writer, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH || w.b.len() > MAX_BULK {
        return Err(Fail::Space(SpaceProblem::MediumFull));
    }
    let mut kinds = KEPT.to_vec();
    kinds.extend(me.tree.meta(n).extra.keys().copied().filter(|k| !interpreted(*k)));
    let attrs = me.attributes(n, &kinds, None);
    write_sequence(w, &attrs);
    let is_dir = me.tree.is_dir(n);
    let data = if is_dir { Vec::new() } else { super::read_content(&me.tree.path(n).ok_or(Fail::Access(super::AccessProblem::FileNotFound))?)? };
    write_stream(w, &words(&data));
    w.bool(data.len() % 2 == 0);
    let kids: Vec<Node> = if is_dir { me.tree.children(n).iter().filter_map(|c| me.tree.child_node(n, &c.host)).collect() } else { Vec::new() };
    w.word(kids.len().min(0xffff) as u16);
    for k in kids.iter().take(0xffff) {
        tree(me, k, w, depth + 1)?;
    }
    Ok(())
}

/// One node of a serialized file as read.
struct Parsed {
    attrs: Vec<Attribute>,
    data: Vec<u8>,
    children: Vec<Parsed>,
}

fn parse(r: &mut Reader, depth: usize, budget: &mut usize) -> std::result::Result<Parsed, Malformed> {
    if depth > MAX_DEPTH {
        return Err(Malformed);
    }
    let attrs = read_sequence(r)?;
    let content = read_stream(r, *budget / 2)?;
    *budget = budget.saturating_sub(content.len() * 2);
    let last_significant = r.bool()?;
    let mut data = bytes(&content);
    if !last_significant {
        data.pop();
    }
    let n = r.word()?;
    let children = (0..n).map(|_| parse(r, depth + 1, budget)).collect::<std::result::Result<_, _>>()?;
    Ok(Parsed { attrs, data, children })
}

/// Make a serialized file's tree in `dir`; `over` replaces the top file's
/// attributes of the same types.
pub fn deserialize(me: &Service, dir: &Node, over: &[Attribute], data: &[u8], session: u32) -> Result<Node> {
    let mut r = Reader::new(data);
    let bad = |_| Fail::Transfer(TransferProblem::FormatIncorrect);
    let _version = r.long().map_err(bad)?;
    let mut budget = MAX_BULK;
    let top = parse(&mut r, 0, &mut budget).map_err(bad)?;
    make(me, dir, top, over, session)
}

fn make(me: &Service, dir: &Node, p: Parsed, over: &[Attribute], session: u32) -> Result<Node> {
    let mut attrs: Vec<Attribute> = p.attrs.into_iter().filter(|a| !over.iter().any(|o| o.kind == a.kind)).filter(|a| (a.kind != DATA_SIZE && KEPT.contains(&a.kind)) || !interpreted(a.kind)).collect();
    attrs.extend(over.iter().cloned());
    let node = me.create(dir, &attrs, session, Some(&p.data))?;
    for c in p.children {
        make(me, &node, c, &[], session)?;
    }
    Ok(node)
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
