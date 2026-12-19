use super::*;

/// A raw 8-inch image holding `files` (name, created, bytes), laid out as
/// a Pilot floppy is: the file list at page 32, each file's leader and
/// data after it.
pub(crate) fn image(label: &str, files: &[(&str, i64, &[u8])]) -> Vec<u8> {
    let per_track = 15;
    let pages = 77 * 2 * per_track;
    let mut disk = vec![vec![0u8; 512]; pages + 1];
    let put = |b: &mut [u8], at: usize, w: u16| b[at..at + 2].copy_from_slice(&w.to_be_bytes());
    let put_long = |b: &mut [u8], at: usize, v: u32| {
        b[at..at + 2].copy_from_slice(&(v as u16).to_be_bytes());
        b[at + 2..at + 4].copy_from_slice(&((v >> 16) as u16).to_be_bytes());
    };
    let mut list = vec![0u8; 512];
    put(&mut list, 0, FILE_LIST_SEAL);
    put(&mut list, 4, files.len() as u16);
    let mut page = 34;
    for (i, (name, created, data)) in files.iter().enumerate() {
        let n = data.len().div_ceil(512);
        let e = 8 + i * 10;
        put(&mut list, e + 4, ORDINARY_FILE);
        put(&mut list, e + 6, page as u16);
        put(&mut list, e + 8, (n + 1) as u16);
        let l = &mut disk[page];
        put(l, 0, LEADER_SEAL);
        put_long(l, 6, (created + PILOT_EPOCH) as u32);
        put_long(l, 14, n as u32);
        put_long(l, 22, n as u32);
        put_long(l, 26, data.len() as u32);
        l[31] = name.len() as u8;
        l[34..34 + name.len()].copy_from_slice(name.as_bytes());
        l[141] = 2;
        for (k, c) in data.chunks(512).enumerate() {
            disk[page + 1 + k][..c.len()].copy_from_slice(c);
        }
        page += n + 1;
    }
    disk[32] = list;
    let mut nine = vec![0u8; 128];
    put(&mut nine, 0, SECTOR_NINE_SEAL);
    nine[5] = 77;
    nine[7] = 2;
    nine[9] = per_track as u8;
    put(&mut nine, 10, 32);
    nine[17] = 1;
    nine[43] = label.len() as u8;
    nine[44..44 + label.len()].copy_from_slice(label.as_bytes());
    let mut out = Vec::new();
    for r in 1..=26 {
        out.extend_from_slice(if r == 9 { &nine } else { &[0u8; 128] });
    }
    out.extend_from_slice(&[0u8; 26 * 256]);
    for p in 2 * per_track + 1..=pages {
        out.extend_from_slice(&disk[p]);
    }
    out
}

#[test]
fn a_pilot_floppy_lists_its_files_and_gives_back_their_bytes() {
    let data: Vec<u8> = (0..1300u32).map(|i| i as u8).collect();
    let img = image("Standard Etherboot Files #1", &[("DLion.germ", 470_000_000, &data), ("BootService.profile", 0, b"Key: DLion Germ 25200000030 DLion.germ\r")]);
    let f = Floppy::parse(&img).unwrap();
    assert_eq!(f.label, "Standard Etherboot Files #1");
    assert_eq!(f.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["DLion.germ", "BootService.profile"]);
    let germ = f.find("dlion.GERM").unwrap();
    assert_eq!(germ.created, 470_000_000);
    assert_eq!(f.read(germ).unwrap(), data);
    assert_eq!(f.find("Mesa.db"), Err(Problem::NotFound));
}

#[test]
fn a_damaged_or_foreign_image_is_refused_without_panicking() {
    let img = image("x", &[("a", 0, b"abc")]);
    for cut in [0, 10, 3000, 20_000, img.len() / 2] {
        let _ = Floppy::parse(&img[..cut]);
    }
    let mut seed = 7u32;
    for _ in 0..200 {
        let mut m = img.clone();
        for _ in 0..20 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let at = (seed as usize >> 4) % 40_000;
            m[at] = (seed >> 8) as u8;
        }
        if let Ok(f) = Floppy::parse(&m) {
            for x in &f.files {
                let _ = f.read(x);
            }
        }
    }
    assert!(Floppy::parse(b"IMD 1.18\x1a\x00\x00").is_err());
    let mut one = img.clone();
    one[8 * 128 + 7] = 1;
    assert_eq!(Floppy::parse(&one).err(), Some(Problem::OneSided));
}

