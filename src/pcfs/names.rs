//! File names between Xerox and PCs: a PC knows names of eight characters
//! and three more, so what does not fit is shown under a translated name
//! (Services 11.0 `PCFileOpsBImpl`; the 1988 Guide to System
//! Administration Activities, "Filename translation").

use super::smb::Fail;

/// The characters of PC names, in the order the translation counts them.
const VALID: &[u8; 52] = b"!#$%&'()-0123456789@ABCDEFGHIJKLMNOPQRSTUVWXYZ^_`{}~";
/// The longest a service's name and a shortname may be.
pub const MAX_SERVICE: usize = 15;
const STEM: usize = 8;
const EXTENSION: usize = 3;

fn is_valid(c: u8) -> bool {
    VALID.contains(&c.to_ascii_uppercase())
}

/// Whether a PC could name something `name` itself: eight characters, and
/// a point and three more, of those PC names may have.  Characters past
/// ASCII pass where `foreign` lets them (PC code pages have some).
fn fits(name: &[u8], foreign: bool) -> bool {
    let (stem, extension) = split(name);
    let good = |part: &[u8]| part.iter().all(|&c| is_valid(c) || (foreign && c >= 128 && c != 255));
    !stem.is_empty() && stem.len() <= STEM && extension.len() <= EXTENSION && name.last() != Some(&b'.') && good(stem) && good(extension)
}

/// A name's parts before and after its first point.
fn split(name: &[u8]) -> (&[u8], &[u8]) {
    name.iter().position(|&c| c == b'.').map_or((name, &[]), |at| (&name[..at], &name[at + 1..]))
}

/// Whether PCs can be given `name` for the service.
pub fn is_service_name(name: &str) -> bool {
    (1..=MAX_SERVICE).contains(&name.len()) && name.bytes().all(is_valid)
}

/// Whether PCs can be given `name` for a net share: a path whose every
/// part is a PC name.
pub fn is_share_name(name: &str) -> bool {
    name.len() <= 128 && name.split('\\').all(|part| fits(&latin(part), true))
}

/// A name's characters as the bytes a PC sends.
pub fn latin(name: &str) -> Vec<u8> {
    name.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect()
}

/// The name a file is translated to: its first eight characters that PC
/// names may have, then a point, a character for the rest of them and two
/// digits of the version.  None if it has no such character: PCs cannot
/// see the file.
pub fn translated(name: &[u8], version: u16) -> Option<String> {
    let mut valid = name.iter().map(u8::to_ascii_uppercase).filter(|&c| is_valid(c));
    let stem: String = valid.by_ref().take(STEM).map(char::from).collect();
    let rest: usize = valid.map(usize::from).sum();
    (!stem.is_empty()).then(|| format!("{stem}.{}{:02}", char::from(VALID[rest % VALID.len()]), version % 100))
}

/// The name PCs see a file by, `newest` being the highest version of its
/// name: its own if it is a PC name, else its translation.
pub fn shown(name: &[u8], version: u16, newest: bool) -> Option<String> {
    if newest && fits(name, false) {
        return Some(name.iter().map(|c| char::from(c.to_ascii_uppercase())).collect());
    }
    translated(name, version)
}

/// The parts of a path a PC asks for, from the net share's directory
/// down; none for the directory itself.  Longer names are cut to what a PC
/// name holds, as DOS does.
pub fn path(asked: &[u8]) -> Result<Vec<Vec<u8>>, Fail> {
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let inside = asked.strip_prefix(b"\\").ok_or(Fail::BadPath)?;
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for part in inside.split(|&c| c == b'\\') {
        match part {
            b"" | b"." => {}
            b".." => drop(parts.pop().ok_or(Fail::BadPath)?),
            _ => {
                let (stem, extension) = split(part);
                if stem.is_empty() || extension.contains(&b'.') {
                    return Err(Fail::BadPath);
                }
                let mut name: Vec<u8> = stem.iter().take(STEM).map(u8::to_ascii_uppercase).collect();
                if !extension.is_empty() {
                    name.push(b'.');
                    name.extend(extension.iter().take(EXTENSION).map(u8::to_ascii_uppercase));
                }
                parts.push(name);
            }
        }
    }
    Ok(parts)
}

/// Whether a new file may have this name, a part of [`path`].
pub fn may_be_made(name: &[u8]) -> bool {
    fits(name, true)
}

pub fn has_wildcards(name: &[u8]) -> bool {
    name.iter().any(|c| matches!(c, b'*' | b'?'))
}

/// Whether a PC's pattern takes a name: `*` the rest of its part, `?` one
/// character or, at the end, none; nothing at all takes every name.
pub fn matches(pattern: &[u8], name: &[u8]) -> bool {
    fn part(pattern: &[u8], name: &[u8]) -> bool {
        match (pattern, name) {
            ([b'*', ..], _) | ([], []) => true,
            ([b'?', rest @ ..], []) => part(rest, name),
            ([b'?', rest @ ..], [_, name @ ..]) => part(rest, name),
            ([p, rest @ ..], [n, name @ ..]) => p.eq_ignore_ascii_case(n) && part(rest, name),
            _ => false,
        }
    }
    let ((stem, extension), (name_stem, name_extension)) = (split(pattern), split(name));
    pattern.is_empty() || (part(stem, name_stem) && part(extension, name_extension))
}

/// The name a rename to `pattern` gives a file: `?` keeps the character
/// that was there, `*` the rest of its part.
pub fn renamed(pattern: &[u8], name: &[u8]) -> Vec<u8> {
    fn part(pattern: &[u8], name: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for (at, &p) in pattern.iter().enumerate() {
            match p {
                b'*' => {
                    out.extend(name.iter().skip(at));
                    break;
                }
                b'?' => out.extend(name.get(at)),
                _ => out.push(p),
            }
        }
        out
    }
    let ((stem, extension), (name_stem, name_extension)) = (split(pattern), split(name));
    let mut out = part(stem, name_stem);
    let extension = part(extension, name_extension);
    if !extension.is_empty() {
        out.push(b'.');
        out.extend(extension);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_no_pc_could_have_is_translated_as_the_1988_guide_says() {
        assert_eq!(translated(b"Gem;SystemCo", 1).as_deref(), Some("GEMSYSTE.601"));
        assert_eq!(shown(b"85 Report", 1, true).as_deref(), Some("85REPORT.!01"));
        assert_eq!(shown(b"Memo.txt", 3, true).as_deref(), Some("MEMO.TXT"));
        assert_eq!(shown(b"Memo.txt", 102, false).as_deref(), Some("MEMOTXT.!02"));
        assert_eq!(shown(b"* + ,", 1, true), None);
    }

    #[test]
    fn a_path_goes_down_from_the_net_share_and_never_above_it() {
        assert_eq!(path(b"\\a\\.\\b\\..\\longername.text\\\\c").unwrap(), [b"A".to_vec(), b"LONGERNA.TEX".to_vec(), b"C".to_vec()]);
        assert_eq!(path(b"").unwrap(), Vec::<Vec<u8>>::new());
        for bad in [&b"\\.."[..], b"\\a\\..\\..", b"a", b"\\a.b.c", b"\\.x"] {
            assert_eq!(path(bad), Err(Fail::BadPath), "{bad:?}");
        }
    }

    #[test]
    fn wildcards_take_what_dos_takes_and_rename_what_they_took() {
        assert!(matches(b"????????.???", b"A") && matches(b"*.*", b"A.B") && matches(b"", b"A"));
        assert!(matches(b"m?mo*.t*", b"MEMO12.TXT"));
        assert!(!matches(b"m?mo.t*", b"MEMO12.TXT") && !matches(b"*", b"A.B"));
        assert_eq!(renamed(b"*.BAK", b"MEMO.TXT"), b"MEMO.BAK");
        assert_eq!(renamed(b"X??.*", b"MEMO.TXT"), b"XEM.TXT");
    }
}
