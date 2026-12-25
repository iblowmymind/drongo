//! Several files as one ZIP, to download together: each stored as it is.

/// A file in it, by its path there, last changed at `modified` (seconds
/// since 1970, in the person's own time zone's reckoning).
pub struct Entry {
    pub path: String,
    pub modified: i64,
    pub bytes: std::rc::Rc<Vec<u8>>,
}

/// The date and time as DOS keeps them, from 1980 on.
fn dos_time(unix: i64) -> (u16, u16) {
    let t = jiff::Timestamp::from_second(unix).unwrap_or_default().to_zoned(jiff::tz::TimeZone::system());
    let n = |v: i8| u16::try_from(v).unwrap_or(0);
    match u16::try_from(i32::from(t.year()) - 1980) {
        Ok(year) if year < 128 => (n(t.hour()) << 11 | n(t.minute()) << 5 | (n(t.second()) / 2), year << 9 | n(t.month()) << 5 | n(t.day())),
        Ok(_) | Err(_) => (0, 1 << 5 | 1),
    }
}

/// None when they are too much for one (4 GB, or 65,535 files).
pub fn write(entries: &[Entry]) -> Option<Vec<u8>> {
    let count = u16::try_from(entries.len()).ok()?;
    let (mut out, mut index) = (Vec::new(), Vec::new());
    for e in entries {
        let at = u32::try_from(out.len()).ok()?;
        let size = u32::try_from(e.bytes.len()).ok()?;
        let (time, date) = dos_time(e.modified);
        // Version 2.0, names in UTF-8, stored.
        let mut facts = Vec::new();
        for v in [20_u16, 0x800, 0, time, date] {
            facts.extend(v.to_le_bytes());
        }
        for v in [crc32fast::hash(&e.bytes), size, size] {
            facts.extend(v.to_le_bytes());
        }
        facts.extend(u16::try_from(e.path.len()).ok()?.to_le_bytes());
        facts.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&facts);
        out.extend(e.path.as_bytes());
        out.extend(e.bytes.iter());
        index.extend(b"PK\x01\x02\x14\0");
        index.extend(&facts);
        index.extend([0; 10]);
        index.extend(at.to_le_bytes());
        index.extend(e.path.as_bytes());
    }
    let at = u32::try_from(out.len()).ok()?;
    let size = u32::try_from(index.len()).ok()?;
    out.extend(index);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_is_found_from_the_end_of_the_zip_with_its_bytes_and_path() {
        let files = [("Out/Memo.pcfa", b"memo".as_slice()), ("Out/Plans/\u{5b9f}", b"")];
        let zip = write(&files.map(|(path, bytes)| Entry { path: path.into(), modified: 1_700_000_000, bytes: std::rc::Rc::new(bytes.to_vec()) })).unwrap();
        let n = |at: usize, len: usize| zip[at..at + len].iter().rev().fold(0, |v, b| v << 8 | usize::from(*b));
        let end = zip.len() - 22;
        assert_eq!((&zip[end..end + 4], n(end + 10, 2)), (b"PK\x05\x06".as_slice(), 2));
        let mut at = n(end + 16, 4);
        for (path, bytes) in files {
            assert_eq!(&zip[at..at + 4], b"PK\x01\x02");
            let (size, name, file) = (n(at + 24, 4), n(at + 28, 2), n(at + 42, 4));
            assert_eq!((&zip[at + 46..at + 46 + name], &zip[file..file + 4]), (path.as_bytes(), b"PK\x03\x04".as_slice()));
            let data = file + 30 + n(file + 26, 2);
            assert_eq!((&zip[data..data + size], n(file + 14, 4)), (bytes, crc32fast::hash(bytes) as usize));
            at += 46 + name;
        }
        assert_eq!(at, end);
    }
}
