//! Floppies made here, laid out as Pilot does, in every form of image.

use super::parts::{Contents, Head, Identity, Mismatch, NotWhole, Parts, Size};
use super::{open, BootRole, File, Floppy, Unreadable, PAGE};
use std::collections::BTreeMap;

/// Cylinders, heads and sectors to a track.
type Geometry = (u32, u32, u32);
const EIGHT_INCH: Geometry = (77, 2, 15);
const FIVE_INCH: Geometry = (40, 2, 9);
const THREE_INCH: Geometry = (80, 2, 18);

const CREATED: u32 = 0xa000_0001;
const WRITTEN: u32 = 0xa000_0002;

fn long(v: u32) -> [u8; 4] {
    let [a, b, c, d] = v.to_be_bytes();
    [c, d, a, b]
}

/// A file's pages, each different.
pub(crate) fn pages(n: u32) -> Vec<Vec<u8>> {
    (0..n).map(|p| (0..PAGE as u32).map(|b| (b * 7 + p * 13 + p / 256) as u8).collect()).collect()
}

/// `bytes` cut into pages, the last one filled with zeros.
pub(crate) fn cut(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes.chunks(PAGE).map(|c| { let mut p = c.to_vec(); p.resize(PAGE, 0); p }).collect()
}

/// The part of a file of `total` pages and `bytes` bytes that starts at
/// page `offset`.
pub(crate) fn part(name: &str, client: &[u16], offset: u32, held: &[Vec<u8>], total: u32, bytes: u32) -> Parts {
    let held: BTreeMap<u32, Vec<u8>> = (offset..).zip(held.iter().cloned()).collect();
    let last_part = offset + held.len() as u32 == total;
    Parts { file: Identity { name: name.into(), file_type: 4353, created: CREATED, client: client.to_vec() }, written: WRITTEN, size: Size { pages: total, bytes, last_part }, held }
}

/// The client data of a binary, a text and a serialized file.
pub(crate) const BINARY: [u16; 2] = [2222, 2];
const TEXT: [u16; 2] = [2222, 1];
pub(crate) const SERIALIZED: [u16; 4] = [2222, 0, 0, 1];

fn leader(p: &Parts) -> Vec<u8> {
    let mut l = Vec::new();
    for w in [0xaaaa, 1, p.file.file_type] {
        l.extend(u16::to_be_bytes(w));
    }
    let offset = p.held.first_key_value().map_or(0, |f| *f.0);
    for v in [p.file.created, p.written, p.held.len() as u32, offset, p.size.pages, p.size.bytes] {
        l.extend(long(v));
    }
    l.extend((p.file.name.len() as u16).to_be_bytes());
    l.extend(100u16.to_be_bytes());
    l.extend(&p.file.name);
    l.resize(134, 0);
    l.extend((p.file.client.len() as u16).to_be_bytes());
    l.extend(187u16.to_be_bytes());
    l.extend(p.file.client.iter().flat_map(|w| w.to_be_bytes()));
    l.resize(PAGE, 0);
    l
}

/// The sectors of a floppy, in order: cylinder, head, number, contents.
type Sectors = Vec<(u32, u32, u32, Vec<u8>)>;

/// A floppy with a germ and `files`.
fn floppy(geometry: Geometry, files: &[Parts]) -> Sectors {
    let germ = (7, 0xffff, vec![vec![0x47; PAGE]; 2]);
    let named = (8..).zip(files).map(|(n, p)| (n, 0x0804, std::iter::once(leader(p)).chain(p.held.values().cloned()).collect()));
    lay_out(geometry, "Office", 0, &std::iter::once(germ).chain(named).collect::<Vec<_>>())
}

/// A floppy as Star's Copy to Floppy leaves it: a file with the serialized
/// object, more of it than the object fills, and the root file, which says
/// how much counts and ends in what was in memory.
fn star_floppy(geometry: Geometry, object: &[u8], version: u16) -> Sectors {
    let mut pages = cut(object);
    pages.extend(vec![vec![0xe5; PAGE]; 3]);
    let mut root = [version.to_be_bytes().as_slice(), &long(4), &long(object.len() as u32), &[0, 1, 0, 0]].concat();
    root.resize(PAGE, 0x81);
    lay_out(geometry, "Samples", 5, &[(4, 0, pages), (5, 0, vec![root])])
}

/// A floppy with files of these IDs, types and pages, the root file's ID
/// being `root`.
fn lay_out((cylinders, heads, per_track): Geometry, label: &str, root: u32, files: &[(u32, u16, Vec<Vec<u8>>)]) -> Sectors {
    let track = heads * per_track;
    let mut disk = vec![vec![0u8; PAGE]; (cylinders * track) as usize];
    let list_page = track + 1;
    let mut next = list_page + 2;
    let mut entries = Vec::new();
    let mut germ = 0;
    for (id, kind, contents) in files {
        // A marker page before each file, which nothing reads.
        next += 1;
        if *kind == 0xffff {
            germ = next;
        }
        entries.extend([long(*id).as_slice(), &kind.to_be_bytes(), &(next as u16).to_be_bytes(), &(contents.len() as u16).to_be_bytes()].concat());
        for p in contents {
            disk[next as usize - 1] = p.clone();
            next += 1;
        }
    }
    let count = files.len() as u16;
    let mut list: Vec<u8> = [0xb2cb, 1, count, 100].into_iter().flat_map(u16::to_be_bytes).collect();
    list.extend(entries);
    list.resize(2 * PAGE, 0);
    disk[list_page as usize - 1] = list[..PAGE].to_vec();
    disk[list_page as usize] = list[PAGE..].to_vec();
    let mut nine: Vec<u8> = [0xc30c, 1, cylinders as u16, heads as u16, per_track as u16, list_page as u16, 1, 0, 2, 0, 0, 0, 0, 0, germ as u16].into_iter().flat_map(u16::to_be_bytes).collect();
    nine[18..22].copy_from_slice(&long(root));
    nine.resize(42, 0);
    nine.extend((label.len() as u16).to_be_bytes());
    nine.extend(label.as_bytes());
    nine.resize(128, 0);
    // Track 0 is of smaller sectors but on the 3.5" floppy.
    let small = per_track != 18;
    let mut out = Vec::new();
    for h in 0..heads {
        let (n, size) = match (small, h) {
            (false, _) => (per_track, PAGE),
            (true, 0) => (if per_track == 9 { 16 } else { 26 }, 128),
            (true, _) => (if per_track == 9 { 16 } else { 26 }, 256),
        };
        for s in 1..=n {
            let mut data = if (h, s) == (0, 9) { nine.clone() } else { Vec::new() };
            data.resize(size, 0);
            out.push((0, h, s, data));
        }
    }
    let rest = disk.into_iter().enumerate().skip(track as usize).map(|(n, p)| {
        let n = n as u32;
        (n / track, n / per_track % heads, n % per_track + 1, p)
    });
    out.extend(rest);
    out
}

fn raw(s: &Sectors) -> Vec<u8> {
    s.iter().flat_map(|x| x.3.iter().copied()).collect()
}

/// The sectors of each track.
fn tracks(s: &Sectors) -> BTreeMap<(u32, u32), Vec<(u32, &[u8])>> {
    let mut t: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (c, h, n, d) in s {
        t.entry((*c, *h)).or_default().push((*n, d.as_slice()));
    }
    t
}

/// An ImageDisk image; the sector at `bad` was read with an error.
fn imd(s: &Sectors, bad: Option<(u32, u32, u32)>) -> Vec<u8> {
    let mut out = b"IMD 1.18: 01/01/1988 12:00:00\r\n\x1a".to_vec();
    for ((c, h), sectors) in tracks(s) {
        out.extend([3, c as u8, h as u8, sectors.len() as u8, (sectors[0].1.len() / 128).ilog2() as u8]);
        out.extend(sectors.iter().map(|x| x.0 as u8));
        for (n, d) in sectors {
            match d.iter().all(|b| *b == d[0]) {
                true => out.extend([2, d[0]]),
                false => {
                    out.push(if bad == Some((c, h, n)) { 5 } else { 1 });
                    out.extend(d);
                }
            }
        }
    }
    out
}

fn crc(b: &[u8]) -> [u8; 2] {
    let mut c = 0xffffu16;
    for x in b {
        c ^= u16::from(*x) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
        }
    }
    c.to_be_bytes()
}

/// A DMK image: track 0 head 0 in single density, its bytes twice.
fn dmk(s: &Sectors) -> Vec<u8> {
    const LENGTH: usize = 0x3000;
    let tracks = tracks(s);
    let cylinders = tracks.len() / 2;
    let mut out = vec![0, cylinders as u8, LENGTH as u8, (LENGTH >> 8) as u8];
    out.resize(16, 0);
    for ((c, h), sectors) in tracks {
        let single = (c, h) == (0, 0) && sectors[0].1.len() == 128;
        let marks: &[u8] = if single { &[] } else { &[0xa1; 3] };
        let (mut table, mut body) = (Vec::new(), Vec::new());
        let mut write = |bytes: &[u8]| {
            let at = 128 + body.len();
            for b in bytes {
                body.extend(std::iter::repeat_n(*b, if single { 2 } else { 1 }));
            }
            at
        };
        for (n, d) in sectors {
            let id = [&[0xfe, c as u8, h as u8, n as u8, (d.len() / 128).ilog2() as u8][..]].concat();
            write(marks);
            let at = write(&id) | if single { 0 } else { 0x8000 };
            table.extend((at as u16).to_le_bytes());
            write(&crc(&[marks, &id].concat()));
            write(&[0x4e; 22]);
            write(marks);
            let data = [&[0xfb], d].concat();
            write(&data);
            write(&crc(&[marks, &data].concat()));
            write(&[0x4e; 4]);
        }
        table.resize(128, 0);
        table.extend(body);
        assert!(table.len() <= LENGTH);
        table.resize(LENGTH, 0x4e);
        out.extend(table);
    }
    out
}

/// A 5.25" floppy with `files` in every form of image, for tests elsewhere.
pub(crate) fn images(files: &[Parts]) -> [Vec<u8>; 3] {
    let s = floppy(FIVE_INCH, files);
    [raw(&s), imd(&s, None), dmk(&s)]
}

/// Star's floppy with `object` in every form of image, for tests elsewhere.
pub(crate) fn star_images(object: &[u8]) -> [Vec<u8>; 3] {
    let s = star_floppy(FIVE_INCH, object, 2);
    [raw(&s), imd(&s, None), dmk(&s)]
}

/// The floppies the manager's tests open: `office.imd`, a text, a folder
/// ViewPoint wrote and the first half of a file; `lisp.imd`, files named
/// with their folders and versions, one of them split; `star.imd`, what
/// Star copied.  Made by this; run the test with OFFICE=write to make them
/// again.
#[test]
fn the_managers_test_floppies_are_the_ones_made_here() {
    let bytes = serialized();
    let folder = cut(&bytes);
    let half = pages(2);
    let office = [
        part("Memo", &TEXT, 0, &pages(1), 1, 300),
        part("Big", &SERIALIZED, 0, &folder, folder.len() as u32, bytes.len() as u32),
        part("Split", &BINARY, 0, &half[..1], 5, 512),
        part("Split", &BINARY, 1, &half[1..], 2, 1000),
    ];
    let lisp = [
        part("<XAVIER>FTP.BOOT;3", &BINARY, 0, &pages(1), 1, 400),
        part("<Xavier>Sources>Sort.run;1", &BINARY, 0, &pages(1), 1, 500),
        part("Peek.run;1", &TEXT, 0, &pages(1), 1, 300),
        part("Peek.run;2", &TEXT, 0, &pages(1), 1, 301),
        part("<XAVIER>Big.sources;4", &BINARY, 0, &half[..1], 5, 512),
        part("<XAVIER>Big.sources;4", &BINARY, 1, &half[1..], 2, 1000),
    ];
    for (name, floppy, kept) in [
        ("office.imd", floppy(FIVE_INCH, &office), include_bytes!("office.imd").as_slice()),
        ("lisp.imd", floppy(FIVE_INCH, &lisp), include_bytes!("lisp.imd")),
        ("star.imd", star_floppy(FIVE_INCH, &bytes, 2), include_bytes!("star.imd")),
    ] {
        let made = imd(&floppy, None);
        if std::env::var_os("OFFICE").is_some() {
            std::fs::write(format!("{}/src/floppy/{name}", env!("CARGO_MANIFEST_DIR")), &made).unwrap();
            continue;
        }
        assert!(made == kept, "{name}");
    }
}

fn named(f: &Floppy) -> Vec<&Parts> {
    f.files.iter().filter_map(|f| match f { File::Named(p) => Some(p), File::Boot { .. } => None }).collect()
}

#[test]
fn a_floppy_of_every_size_opens_from_every_kind_of_image_with_its_files_as_written() {
    let files = [part("Memo", &TEXT, 0, &pages(3), 3, 1200), part("Fonts>Classic", &BINARY, 0, &pages(40), 40, 40 * 512)];
    for geometry in [EIGHT_INCH, FIVE_INCH, THREE_INCH] {
        let s = floppy(geometry, &files);
        for (kind, image) in [("raw", raw(&s)), ("imd", imd(&s, None)), ("dmk", dmk(&s))] {
            let f = open(&image).unwrap_or_else(|e| panic!("{geometry:?} {kind}: {e:?}"));
            assert_eq!(f.label, "Office", "{geometry:?} {kind}");
            assert_eq!(f.files[0], File::Boot { role: BootRole::Germ, data: vec![0x47; 2 * PAGE] }, "{geometry:?} {kind}");
            assert_eq!(named(&f), files.iter().collect::<Vec<_>>(), "{geometry:?} {kind}");
        }
    }
}

#[test]
fn an_image_of_another_system_is_not_xerox_and_a_xerox_one_without_its_file_list_is_damaged() {
    let mut dos = vec![0u8; 1_474_560];
    dos[..11].copy_from_slice(b"\xeb\x3c\x90MSDOS5.0");
    for d in [dos, Vec::new(), b"Just a text file.".to_vec()] {
        assert_eq!(open(&d), Err(Unreadable::NotXerox));
    }
    let s = floppy(FIVE_INCH, &[]);
    assert_eq!(open(&raw(&s)[..8000]), Err(Unreadable::Damaged), "the image ends before the file list");
}

#[test]
fn a_page_the_floppy_could_not_give_is_missing_and_a_second_copy_fills_it_in() {
    let file = part("Memo", &BINARY, 0, &pages(20), 20, 20 * 512);
    let s = floppy(FIVE_INCH, std::slice::from_ref(&file));
    let page = s.iter().find(|x| x.3 == file.held[&5]).map(|x| (x.0, x.1, x.2));
    let f = open(&imd(&s, page)).unwrap();
    let mut hurt = named(&f)[0].clone();
    assert_eq!(hurt.runs(), [(0, 4), (6, 19)]);
    assert_eq!(hurt.item(), None);
    // Two sectors changed places in the middle of a track leave a DMK's CRCs wrong.
    let mut d = dmk(&s);
    let at = d.windows(PAGE).position(|w| w == file.held[&5]).unwrap();
    d[at + 100] ^= 1;
    assert_eq!(named(&open(&d).unwrap())[0].runs(), [(0, 4), (6, 19)]);
    hurt.add(file.clone()).unwrap();
    assert_eq!(hurt, file);
    assert!(hurt.whole().is_some());
}

/// ViewPoint writes the file as it makes it: every part but the last says
/// a size that was a guess.
#[test]
fn parts_make_the_file_in_any_order_and_only_the_last_one_knows_its_size() {
    let all = pages(1500);
    let parts = [
        Parts { written: 1, ..part("Big", &BINARY, 0, &all[..688], 3001, 688 * 512) },
        Parts { written: 2, ..part("Big", &BINARY, 688, &all[688..1376], 3001, 1376 * 512) },
        Parts { written: 3, ..part("Big", &BINARY, 1376, &all[1376..], 1500, 1499 * 512 + 17) },
    ];
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut file = parts[order[0]].clone();
        for (k, &n) in order.iter().enumerate().skip(1) {
            assert_eq!(file.item(), None, "{order:?} after {k}");
            file.add(parts[n].clone()).unwrap();
        }
        assert_eq!(file.runs(), [(0, 1499)]);
        let it = file.item().unwrap().unwrap();
        assert_eq!(it.data, all.concat()[..1499 * 512 + 17], "{order:?}");
        assert_eq!((it.name.as_slice(), it.file_type, it.created, it.modified), (b"Big".as_slice(), 4353, CREATED, 1), "{order:?}: the first floppy says when it was written");
    }
}

#[test]
fn a_part_of_another_file_of_the_same_name_or_of_another_edition_is_refused() {
    let all = pages(100);
    let first = part("Big", &BINARY, 0, &all[..50], 100, 100 * 512);
    let second = part("Big", &BINARY, 50, &all[50..], 100, 100 * 512);
    let mut later = second.clone();
    later.file.created += 1;
    let mut other_type = second.clone();
    other_type.file.file_type = 2;
    let mut edition = part("Big", &BINARY, 49, &all[49..], 100, 100 * 512);
    edition.held.insert(49, vec![0; PAGE]);
    for wrong in [later, other_type, edition, part("Big", &TEXT, 50, &all[50..], 100, 100 * 512)] {
        let mut file = first.clone();
        assert_eq!(file.add(wrong), Err(Mismatch::OtherFile));
        assert_eq!(file, first, "nothing of it is kept");
    }
    let mut file = first;
    assert_eq!(file.add(part("Big", &BINARY, 0x1_0000, &all[..1], 0x1_0001, 1)), Err(Mismatch::TooLarge));
}

#[test]
fn an_incomplete_file_is_kept_with_its_pages_as_they_are_and_read_back_the_same() {
    let all = pages(100);
    let mut file = part("Big", &SERIALIZED, 10, &all[10..20], 300, 20 * 512);
    file.add(part("Big", &SERIALIZED, 90, &all[90..], 100, 99 * 512 + 1)).unwrap();
    let kept = file.encode();
    assert_eq!(kept.len(), PAGE + 20 * PAGE);
    assert_eq!(kept[PAGE..2 * PAGE], all[10], "nothing is packed or changed");
    assert_eq!(Parts::decode(&kept), Some(file.clone()));
    let (head, start) = Head::read(&kept).unwrap();
    assert_eq!((head.runs.as_slice(), head.pages(), head.size, start), ([(10, 19), (90, 99)].as_slice(), 20, file.size, PAGE));
    assert_eq!(Parts::decode(&kept[..kept.len() - 1]), None, "cut short");
    assert_eq!(Parts::decode(&[kept, vec![0]].concat()), None, "something after it");
}

/// The bytes of a serialized file (Filing, version 2): a folder with a
/// document in it.
pub(crate) fn serialized() -> Vec<u8> {
    serialized_with(&[5; 1501])
}

/// The same, of an odd number of bytes in the document.
fn serialized_with(letter: &[u8]) -> Vec<u8> {
    use crate::xns::filing::attributes::{self as fa, Attribute};
    use crate::xns::filing::serial::write_stream;
    let mut w = crate::xns::courier::Writer::default();
    let file = |w: &mut crate::xns::courier::Writer, name: &[u8], kind: u32, folder: bool, data: &[u8], odd: bool, children: u16| {
        let attrs = [
            Attribute { kind: fa::NAME, value: fa::string_value(name) },
            Attribute { kind: fa::TYPE, value: fa::long_value(kind) },
            Attribute { kind: fa::IS_DIRECTORY, value: fa::bool_value(folder) },
            Attribute { kind: fa::CREATED_ON, value: fa::long_value(CREATED) },
            Attribute { kind: 4400, value: vec![1, 2, 3] },
        ];
        fa::write_sequence(w, &attrs);
        write_stream(w, &fa::words(data));
        w.bool(!odd);
        w.word(children);
    };
    w.long(2);
    file(&mut w, b"Big", 4353, true, b"", false, 1);
    file(&mut w, b"Letter", 4353, false, letter, true, 0);
    w.done()
}

#[test]
fn a_file_from_viewpoint_unpacks_into_the_folder_and_documents_it_was() {
    let bytes = serialized();
    let cut = cut(&bytes);
    let whole = part("Big", &SERIALIZED, 0, &cut, cut.len() as u32, bytes.len() as u32);
    assert_eq!(whole.file.contents(), Contents::Serialized);
    let it = whole.item().unwrap().unwrap();
    assert!(it.is_dir);
    assert_eq!((it.name.as_slice(), it.file_type, it.created), (b"Big".as_slice(), 4353, CREATED));
    assert_eq!((it.children.len(), it.children[0].name.as_slice(), it.children[0].data.as_slice()), (1, b"Letter".as_slice(), [5; 1501].as_slice()));
    // What is in it is a file too, with the attributes only its own
    // application knows.
    let letter = whole.children().remove(0);
    let bytes = letter.whole().unwrap();
    assert_eq!(letter.item().unwrap().unwrap(), it.children[0]);
    assert!(bytes.windows(12).any(|w| w == [0, 0, 0x11, 0x30, 0, 3, 0, 1, 0, 2, 0, 3]), "attribute 4400");
    assert_eq!(Parts::decode(&letter.encode()).as_ref(), Some(&letter));
    assert!(letter.children().is_empty());
    // Pages of two editions put together make no file.
    let short = part("Big", &SERIALIZED, 0, &cut, cut.len() as u32, bytes.len() as u32 - 2);
    assert_eq!(short.item(), Some(Err(NotWhole)));
}

/// Seen in GVWin: a script of XDE's copied from a floppy to a drawer.
#[test]
fn a_file_of_xdes_keeps_the_type_it_has_on_the_floppy() {
    let mut p = part("Install.script", &TEXT, 0, &pages(1), 1, 512);
    p.file.file_type = 0xffff;
    assert_eq!(p.item().unwrap().unwrap().file_type, 0xffff);
}

#[test]
fn what_star_copied_to_a_floppy_opens_as_the_folder_it_was_from_every_kind_of_image() {
    // Long enough to lie where the initial microcode does on others.
    let bytes = serialized_with(&[5; 90_001]);
    for geometry in [EIGHT_INCH, FIVE_INCH, THREE_INCH] {
        let s = star_floppy(geometry, &bytes, 2);
        for (kind, image) in [("raw", raw(&s)), ("imd", imd(&s, None)), ("dmk", dmk(&s))] {
            let f = open(&image).unwrap();
            assert_eq!((f.label.as_str(), f.files.len()), ("Samples", 1), "{geometry:?} {kind}: the root file is not shown");
            let object = named(&f)[0];
            assert_eq!(object.whole().as_deref(), Some(bytes.as_slice()), "{geometry:?} {kind}: nothing after it");
            assert_eq!((object.file.name.as_slice(), object.file.file_type, object.file.created, object.written), (b"Big".as_slice(), 4353, CREATED, 0), "{geometry:?} {kind}");
            assert_eq!(object.children()[0].item().unwrap().unwrap().data, [5; 90_001]);
        }
    }
}

#[test]
fn a_page_missing_from_a_star_floppy_leaves_its_object_incomplete_until_another_copy_gives_it() {
    let bytes = serialized_with(&pages(18).concat()[..9001]);
    let s = star_floppy(FIVE_INCH, &bytes, 2);
    let sixth = s.iter().filter(|x| x.0 > 0 && x.3.iter().any(|b| *b != 0)).nth(6).map(|x| (x.0, x.1, x.2));
    let (hurt, good) = (open(&imd(&s, sixth)).unwrap(), open(&raw(&s)).unwrap());
    let mut object = named(&hurt)[0].clone();
    assert_eq!(object.item(), None);
    object.add(named(&good)[0].clone()).unwrap();
    assert_eq!(object.whole().as_deref(), Some(bytes.as_slice()));
}

#[test]
fn a_star_floppy_of_another_version_is_shown_as_the_files_it_has() {
    let f = open(&raw(&star_floppy(FIVE_INCH, &serialized(), 3))).unwrap();
    assert_eq!(named(&f).len(), 0);
    assert_eq!(f.files.len(), 2);
}

#[test]
fn a_name_on_a_floppy_gives_the_folders_and_the_version_of_its_file() {
    let of = |name: &str, client: &[u16]| {
        let p = part(name, client, 0, &[], 0, 0);
        let at = p.file.place();
        (at.folders.iter().map(|f| String::from_utf8_lossy(f).into_owned()).collect::<Vec<_>>().join("/"), String::from_utf8_lossy(at.name).into_owned(), at.version)
    };
    for (name, folders, file, version) in [
        ("peek.run;1", "", "peek.run", Some(1)),
        ("<XAVIER>FTP.BOOT;12", "XAVIER", "FTP.BOOT", Some(12)),
        ("<Lisp>Library>Fonts>Classic", "Lisp/Library/Fonts", "Classic", None),
        ("Fonts>Classic", "Fonts", "Classic", None),
        ("Memo;65534", "", "Memo", Some(65534)),
        // None of these is a version or a path.
        ("Memo;0", "", "Memo;0", None),
        ("Memo;65535", "", "Memo;65535", None),
        ("Memo;01", "", "Memo;01", None),
        ("Memo;*", "", "Memo;*", None),
        (";1", "", ";1", None),
        ("<XAVIER>", "", "<XAVIER>", None),
        ("<>Memo", "", "<>Memo", None),
        ("a>>b", "", "a>>b", None),
        ("12/19 Notes", "", "12/19 Notes", None),
    ] {
        assert_eq!(of(name, &BINARY), (folders.into(), file.into(), version), "{name}");
    }
    // A name ViewPoint or Star gave is a title.
    assert_eq!(of("Before > After;2", &SERIALIZED), (String::new(), "Before > After;2".into(), None));
    assert_eq!(part("<A>Memo;2", &TEXT, 0, &pages(1), 1, 9).item().unwrap().unwrap().name, b"Memo");
}
