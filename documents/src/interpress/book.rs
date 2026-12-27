//! Masters of a book's documents made one, as GlobalView makes a book that is
//! printed as a single job.
use super::master::{op, Master, NEWEST};

/// Where a token ends that begins a master's rest, and which operator it is.
fn token(rest: &[u8]) -> Option<(usize, Option<u16>)> {
    let &[first, ref more @ ..] = rest else { return None };
    let byte = |n: usize| more.get(n).map(|&b| usize::from(b));
    let (len, operator) = match first >> 5 {
        0..4 => (2, None),
        4 => (1, Some(u16::from(first & 0x1F))),
        5 => (2, Some(u16::from(first & 0x1F) << 8 | u16::from(*more.first()?))),
        6 => (2 + byte(0)?, None),
        _ => (4 + (byte(0)? << 16 | byte(1)? << 8 | byte(2)?), None),
    };
    (len <= rest.len()).then_some((len, operator))
}

/// A master's version and its pages with what they share, without what it says
/// of itself.
fn block(master: &[u8]) -> Option<(&str, &[u8])> {
    let header = master.strip_prefix(b"Interpress/Xerox/")?;
    let space = header.iter().position(|&b| b == b' ')?;
    let version = std::str::from_utf8(&header[..space]).ok()?;
    let mut rest = &header[space + 1..];
    let (mut depth, mut end) = (0, 0);
    loop {
        let (len, operator) = token(&rest[end..])?;
        match operator {
            Some(op::BEGIN) => {
                if depth == 0 {
                    rest = &rest[end..];
                    end = 0;
                }
                depth += 1;
            }
            Some(op::END) if depth <= 1 => return (depth == 1).then(|| (version, &rest[..end + len])),
            Some(op::END) => depth -= 1,
            _ => {}
        }
        end += len;
    }
}

/// One master of several, each of which keeps its own fonts. None if one of
/// them is none.
pub fn bound(masters: &[Vec<u8>]) -> Option<Vec<u8>> {
    let blocks = masters.iter().map(|master| block(master)).collect::<Option<Vec<_>>>()?;
    let mut out = Master::new(blocks.iter().map(|(version, _)| *version).max().unwrap_or(NEWEST));
    for operator in [op::BEGIN, op::LBRACE, op::RBRACE] {
        out.op(operator);
    }
    for (_, block) in blocks {
        out.raw(block);
    }
    out.op(op::END);
    Some(out.finish())
}
