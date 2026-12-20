//! GlobalView PC File Access files (the NSInterop format), for moving
//! files between a File Service drawer and a PC.  The layout follows
//! GlobalView's NSInterop modules as mesatools' `pcfa` reads and writes
//! them (iblowmymind/mesatools src/pcfa.rs); all numbers are big-endian
//! and times are Xerox seconds since 1901.
//!
//! A file is a 512-byte header and one serialized NS file (copy level 1):
//! a segment table, an attribute block, then the segments, segment 0 being
//! the data.  A folder (copy level 0) is a header followed by tar entries,
//! each a 512-byte tar header and a copy-level-1 entry, the folder first
//! and then everything below it in pre-order; a folder's entry says how
//! many children it has.

use crate::xns::filing::tree::User;

pub const SEAL: u16 = 0x17EE;
/// The seal GlobalView's header writer uses for NSFile type 0x1100.
const SEAL_1100: u16 = 0x0A65;
const HEADER: usize = 512;
/// The longest NS name.
pub const MAX_NAME: usize = 100;
/// The deepest folder tree taken.
const MAX_DEPTH: usize = 64;
/// The "no time" GlobalView puts in unset time attributes.
const NULL_TIME: u32 = 0x7E05_9280;

/// A file or folder, with what is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub name: Vec<u8>,
    pub file_type: u32,
    pub is_dir: bool,
    pub created: u32,
    pub modified: u32,
    pub created_by: Option<User>,
    pub modified_by: Option<User>,
    pub data: Vec<u8>,
    /// Segments besides the data (documents have them); a File Service
    /// file has only its data, so these are counted, not kept.
    pub other_segments: usize,
    pub children: Vec<Item>,
}

fn be16(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}
fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn put16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_be_bytes());
}
fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_be_bytes());
}
fn sz(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

const NOT_PCFA: &str = "This is not a PC File Access file.";
const DAMAGED: &str = "This PC File Access file is damaged.";

/// Read a PC File Access file.
pub fn parse(d: &[u8]) -> Result<Item, &'static str> {
    if d.len() < HEADER || !matches!(be16(d, 0), SEAL | SEAL_1100) {
        return Err(NOT_PCFA);
    }
    match d[0x88] {
        1 => {
            let (item, children, end) = entry(d, 0)?;
            if end != d.len() || children != 0 && !item.is_dir {
                return Err(DAMAGED);
            }
            Ok(item)
        }
        0 => {
            let mut flat = Vec::new();
            let mut q = HEADER;
            while q < d.len() {
                let tar = d.get(q..q + HEADER).ok_or(DAMAGED)?;
                if tar[148..156] != *b"        " || tar[156] != b'0' {
                    return Err("This folder was written in a layout Drongo does not read.");
                }
                let (item, children, end) = entry(d, q + HEADER)?;
                flat.push((item, children));
                q = end;
            }
            let mut it = flat.into_iter();
            let root = take(&mut it, 0)?;
            if it.next().is_some() || !root.is_dir {
                return Err(DAMAGED);
            }
            Ok(root)
        }
        _ => Err(DAMAGED),
    }
}

fn take(it: &mut impl Iterator<Item = (Item, u32)>, depth: usize) -> Result<Item, &'static str> {
    let (mut item, n) = it.next().ok_or(DAMAGED)?;
    if depth > MAX_DEPTH {
        return Err("This folder is nested too deeply.");
    }
    if item.is_dir {
        for _ in 0..n {
            item.children.push(take(it, depth + 1)?);
        }
    }
    Ok(item)
}

/// The copy-level-1 entry at `o`: the item, its number of children and
/// where it ends.
fn entry(d: &[u8], o: usize) -> Result<(Item, u32, usize), &'static str> {
    let h = d.get(o..o + HEADER).ok_or(DAMAGED)?;
    if !matches!(be16(h, 0), SEAL | SEAL_1100) || be16(h, 2) != 1 || h[0x88] != 1 {
        return Err(DAMAGED);
    }
    let end = o.checked_add(sz(be32(h, 8))).filter(|&e| e <= d.len() && e >= o + HEADER + 6).ok_or(DAMAGED)?;
    let name_len = usize::from(be16(h, 0x80));
    if name_len == 0 || name_len > MAX_NAME {
        return Err(DAMAGED);
    }
    let p = o + HEADER;
    let table = usize::from(be16(d, p));
    let attrs = sz(be32(d, p + 2));
    if table < 6 || !(table - 6).is_multiple_of(6) || p + table > end {
        return Err(DAMAGED);
    }
    let attr_end = (p + table).checked_add(attrs).filter(|&e| e <= end).ok_or(DAMAGED)?;
    let mut q = attr_end;
    let (mut data, mut other) = (Vec::new(), 0);
    for i in 0..(table - 6) / 6 {
        let len = sz(be32(d, p + 6 + 6 * i));
        let id = be16(d, p + 10 + 6 * i);
        let seg = q.checked_add(len).filter(|&e| e <= end).ok_or(DAMAGED)?;
        if id == 0 {
            data = d[q..seg].to_vec();
        } else {
            other += 1;
        }
        q = seg;
    }
    if q != end {
        return Err(DAMAGED);
    }
    let users = Attrs::users(&d[p + table..attr_end]);
    let item = Item {
        name: h[0x1C..0x1C + name_len].to_vec(),
        file_type: be32(h, 0x0C),
        is_dir: h[0x89] != 0,
        created: be32(h, 0x10),
        modified: be32(h, 0x14),
        created_by: users.0,
        modified_by: users.1,
        data,
        other_segments: other,
        children: Vec::new(),
    };
    Ok((item, be32(h, 0x8A), end))
}

/// The attribute block's variable attributes: a directory at 0x8A (a word
/// count, then a LONG type and a LONG of flags and value end for each)
/// and the values after it.
struct Attrs;

const ATTR_NAME: u32 = 0;
const ATTR_CREATED_BY: u32 = 2;
const ATTR_MODIFIED_BY: u32 = 7;
const ATTR_READ_BY: u32 = 0xE;
const ATTR_ACCESS_LIST: u32 = 0x13;
const ATTR_DEFAULT_ACCESS_LIST: u32 = 0x14;
const ATTR_FILED_BY: u32 = 0x18;

impl Attrs {
    /// createdBy and modifiedBy, when the block has them.
    fn users(b: &[u8]) -> (Option<User>, Option<User>) {
        let mut out = (None, None);
        if b.len() < 0x8C {
            return out;
        }
        let n = usize::from(be16(b, 0x8A));
        let base = 0x8C + 8 * n;
        if base > b.len() {
            return out;
        }
        let mut prev = 0;
        for k in 0..n {
            let t = be32(b, 0x8C + 8 * k);
            let end = sz(be32(b, 0x90 + 8 * k) & 0xFF_FFFF);
            if end < prev || base + end > b.len() {
                return out;
            }
            let v = &b[base + prev..base + end];
            match t {
                ATTR_CREATED_BY => out.0 = user(v),
                ATTR_MODIFIED_BY => out.1 = user(v),
                _ => {}
            }
            prev = end;
        }
        out
    }
}

/// Three string values: organization, domain, name.
fn user(v: &[u8]) -> Option<User> {
    let mut parts = Vec::new();
    let mut o = 0;
    for _ in 0..3 {
        let len = sz(be32(v.get(o..o + 8)?, 4));
        let s = v.get(o + 8..o + 8 + len)?;
        parts.push(String::from_utf8_lossy(s).into_owned());
        o += 8 + len.next_multiple_of(4);
    }
    let [org, domain, name] = <[String; 3]>::try_from(parts).ok()?;
    (!name.is_empty()).then_some([org, domain, name])
}

/// A string value: 4 bytes of XString context, a LONG length and the
/// bytes padded to a multiple of 4.
fn string_value(s: &[u8]) -> Vec<u8> {
    let mut v = vec![0; 4];
    v.extend_from_slice(&(s.len() as u32).to_be_bytes());
    v.extend_from_slice(s);
    v.resize(8 + s.len().next_multiple_of(4), 0);
    v
}

fn user_value(u: Option<&User>) -> Vec<u8> {
    // GlobalView's own default when it knows no user.
    let fallback = ["BWS".to_string(), "BWS".to_string(), "CatalogImpl".to_string()];
    u.unwrap_or(&fallback).iter().flat_map(|p| string_value(p.as_bytes())).collect()
}

/// The attribute block GlobalView writes for an item.
fn attribute_block(i: &Item, id: u32, parent: u32) -> Vec<u8> {
    let mut b = vec![0u8; 0x8A];
    put32(&mut b, 0x00, 0x000C_6363);
    put32(&mut b, 0x04, 0xFFFF_0000);
    put32(&mut b, 0x0C, id);
    put32(&mut b, 0x14, i.data.len() as u32);
    put32(&mut b, 0x18, if i.is_dir { 2 } else { 0 });
    put32(&mut b, 0x1C, if i.is_dir { 0xD } else { 9 });
    put32(&mut b, 0x20, 1);
    put16(&mut b, 0x24, 1);
    put16(&mut b, 0x26, 0xFFFF);
    put32(&mut b, 0x2C, parent);
    put32(&mut b, 0x34, i.file_type);
    put32(&mut b, 0x38, NULL_TIME);
    put32(&mut b, 0x3C, i.created);
    put32(&mut b, 0x40, i.modified);
    put32(&mut b, 0x44, i.modified);
    put32(&mut b, 0x48, NULL_TIME);
    put32(&mut b, 0x4C, i.children.len() as u32);
    put32(&mut b, 0x54, 0xFFFF_FFFF);
    let mut internal = vec![0u8; 32];
    for (k, w) in [8u16, 0, 0xD, 0, 1, 0, 0xFFFF, 0xFFFF, 0x4001, 0x7FFF, 0x4005].iter().enumerate() {
        put16(&mut internal, 2 * k, *w);
    }
    put32(&mut internal, 26, id);
    let list: [(u32, Vec<u8>); 9] = [
        (ATTR_NAME, string_value(&i.name)),
        (ATTR_CREATED_BY, user_value(i.created_by.as_ref())),
        (ATTR_FILED_BY, user_value(i.modified_by.as_ref())),
        (ATTR_MODIFIED_BY, user_value(i.modified_by.as_ref())),
        (ATTR_READ_BY, vec![0; 24]),
        (ATTR_ACCESS_LIST, Vec::new()),
        (ATTR_DEFAULT_ACCESS_LIST, Vec::new()),
        (6, Vec::new()),
        (0, internal),
    ];
    b.extend_from_slice(&(list.len() as u16).to_be_bytes());
    let mut end = 0usize;
    for (t, v) in &list {
        end += v.len();
        b.extend_from_slice(&t.to_be_bytes());
        b.extend_from_slice(&(end as u32).to_be_bytes());
    }
    for (_, v) in &list {
        b.extend_from_slice(v);
    }
    b.resize(b.len().div_ceil(1024) * 1024, 0);
    b
}

fn header(i: &Item, stored: u32, copy_level: u8) -> Vec<u8> {
    let mut h = vec![0u8; HEADER];
    put16(&mut h, 0, if i.file_type == 0x1100 { SEAL_1100 } else { SEAL });
    put16(&mut h, 2, 1);
    put32(&mut h, 0x04, stored);
    put32(&mut h, 0x0C, i.file_type);
    put32(&mut h, 0x10, i.created);
    put32(&mut h, 0x14, i.modified);
    let n = i.name.len().min(MAX_NAME);
    h[0x1C..0x1C + n].copy_from_slice(&i.name[..n]);
    put16(&mut h, 0x80, n as u16);
    put16(&mut h, 0x86, 1);
    h[0x88] = copy_level;
    h[0x89] = u8::from(i.is_dir);
    put32(&mut h, 0x8A, i.children.len() as u32);
    put16(&mut h, 0x1FE, 0xFFFF);
    h
}

/// One copy-level-1 entry.
fn write_entry(i: &Item, id: u32, parent: u32, stored: u32, out: &mut Vec<u8>) {
    let start = out.len();
    let mut h = header(i, stored, 1);
    if !i.is_dir {
        put32(&mut h, 0x18, (i.data.len().div_ceil(512) * 512) as u32);
    }
    out.extend_from_slice(&h);
    let attrs = attribute_block(i, id, parent);
    out.extend_from_slice(&12u16.to_be_bytes());
    out.extend_from_slice(&(attrs.len() as u32).to_be_bytes());
    out.extend_from_slice(&(i.data.len() as u32).to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&attrs);
    out.extend_from_slice(&i.data);
    let size = (out.len() - start) as u32;
    put32(out, start + 8, size);
}

/// The letters NSTranslateImpl writes after an escape, by the code
/// they stand for.
const CODE: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV_WXYZabcdefghijklmnopqrstuvwxyz.#%,+";
/// The characters a PC name can't hold, escaped as ':' and their place
/// here (in CODE).
const ESC: &[u8] = b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\
                     \x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f \
                     !\"$&'()*-/;<>?[\\]^`{|}~\x7f";

/// The NS name a PC-safe file name stands for (the inverse of
/// `tar_name`): "Xerox.XC1:e1:e1.Modern" is "Xerox.XC1-1-1.Modern".  A
/// stray escape is kept as it is.
pub fn name_from_pc(file: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(file.len());
    let mut i = 0;
    while let Some(&b) = file.get(i) {
        let next = file.get(i + 1).copied();
        let code = next.and_then(|n| CODE.iter().position(|&c| c == n));
        let decoded = match (b, next) {
            (b':' | b'=' | b'@', Some(n)) if n == b => Some(b),
            (b':', _) => code.and_then(|k| ESC.get(k).copied()),
            (b'=', _) => code.and_then(|k| u8::try_from(k).ok()).filter(|k| *k < 0x40).map(|k| 0xC0 + k),
            (b'@', _) => code.and_then(|k| u8::try_from(k).ok()).filter(|k| *k < 0x40).map(|k| 0x80 + k),
            _ => None,
        };
        match decoded {
            Some(d) => {
                out.push(d);
                i += 2;
            }
            None => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

/// NSTranslateImpl's PC-safe form of a name for a tar header.
fn tar_name(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &b in name {
        let unit: Vec<u8> = match b {
            b':' | b'=' | b'@' => vec![b, b],
            0xC0..=0xFF => vec![b'=', CODE[usize::from(b - 0xC0)]],
            0x80..=0xBF => vec![b'@', CODE[usize::from(b - 0x80)]],
            _ => match ESC.iter().position(|&c| c == b) {
                Some(k) => vec![b':', CODE[k]],
                None => vec![b],
            },
        };
        if out.len() + unit.len() > 100 {
            break;
        }
        out.extend(unit);
    }
    out
}

/// Write a PC File Access file; `stored` is when (Xerox time).
pub fn write(i: &Item, stored: u32) -> Vec<u8> {
    let mut out = Vec::new();
    if !i.is_dir {
        write_entry(i, 1, 0, stored, &mut out);
        return out;
    }
    let mut h = header(i, stored, 0);
    put32(&mut h, 0x18, 0);
    out.extend_from_slice(&h);
    let mut next = 1;
    fn walk(i: &Item, parent: u32, next: &mut u32, stored: u32, out: &mut Vec<u8>) {
        let id = *next;
        *next += 1;
        let mut tar = [0u8; HEADER];
        let n = tar_name(&i.name);
        tar[..n.len()].copy_from_slice(&n);
        tar[148..156].copy_from_slice(b"        ");
        tar[156] = b'0';
        out.extend_from_slice(&tar);
        write_entry(i, id, parent, stored, out);
        for c in &i.children {
            walk(c, id, next, stored, out);
        }
    }
    walk(i, 0, &mut next, stored, &mut out);
    let len = out.len() as u32;
    put32(&mut out, 0x08, len);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pc_file_name_reads_back_as_the_ns_name_it_was_made_from() {
        assert_eq!(super::name_from_pc(b"Xerox.XC1:e1:e1.Elite.Printwheel"), b"Xerox.XC1-1-1.Elite.Printwheel");
        for name in [&b"Report: draft (2) = final?"[..], b"Caf\xe9 \x80x", b"plain"] {
            assert_eq!(super::name_from_pc(&super::tar_name(name)), name, "{:?}", super::tar_name(name));
        }
        assert_eq!(super::name_from_pc(b"odd:"), b"odd:", "a stray escape stays");
    }

    use super::*;

    fn file(name: &str, data: &[u8]) -> Item {
        Item { name: name.into(), file_type: 2, created: 3_000_000_000, modified: 3_000_000_100, data: data.to_vec(), ..Item::default() }
    }

    #[test]
    fn a_file_and_a_folder_tree_come_back_as_they_were_written() {
        let mut f = file("Notes", b"Hello, world\r");
        f.created_by = Some(["Xerox".into(), "Dev".into(), "Test User".into()]);
        f.modified_by = f.created_by.clone();
        assert_eq!(parse(&write(&f, 3_000_000_200)), Ok(f.clone()));
        let tree = Item {
            name: b"Drawer: Things=1".to_vec(),
            file_type: 1,
            is_dir: true,
            children: vec![f.clone(), Item { name: b"Inner".to_vec(), file_type: 1, is_dir: true, children: vec![file("Deep", &[0xff; 1000])], ..Item::default() }, file("Empty", b"")],
            ..Item::default()
        };
        let mut back = parse(&write(&tree, 0)).unwrap();
        // A folder that was written without users reads back with
        // GlobalView's stand-in.
        fn clear(i: &mut Item) {
            if i.created_by.as_ref().is_some_and(|u| u[2] == "CatalogImpl") {
                i.created_by = None;
                i.modified_by = None;
            }
            i.children.iter_mut().for_each(clear);
        }
        clear(&mut back);
        assert_eq!(back, tree);
    }

    #[test]
    fn a_tar_name_doubles_colons_and_escapes_what_a_pc_cannot_hold() {
        assert_eq!(tar_name(b"A:B=C D/E"), b"A::B==C:_D:fE".to_vec());
    }

    #[test]
    fn cut_or_damaged_files_are_refused_without_panicking() {
        let f = write(&file("Notes", b"some data here"), 0);
        let tree = write(&Item { name: b"F".to_vec(), file_type: 1, is_dir: true, children: vec![file("A", b"x")], ..Item::default() }, 0);
        for d in [&f, &tree] {
            for n in 0..d.len() {
                assert!(parse(&d[..n]).is_err(), "cut at {n}");
            }
            for k in (0..d.len()).step_by(7) {
                let mut bad = d.clone();
                bad[k] ^= 0xff;
                let _ = parse(&bad);
            }
        }
        assert_eq!(parse(b"plain text, not an interop file at all"), Err(NOT_PCFA));
    }
}
