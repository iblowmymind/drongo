//! The session protocol X.410 uses (ISO 8327, X.225): messages cross as
//! activities, with confirmed points in them.

/// What a unit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Connect,
    Accept,
    Refuse,
    Finish,
    Disconnect,
    Abort,
    AbortAccept,
    Data,
    GiveTokens,
    PleaseTokens,
    MinorSync,
    MinorSyncAck,
    ActivityStart,
    ActivityResume,
    ActivityInterrupt,
    ActivityInterruptAck,
    ActivityDiscard,
    ActivityDiscardAck,
    ActivityEnd,
    ActivityEndAck,
    /// The receiver of an activity cannot go on with it.
    Exception,
    Other(u8),
}

use Kind::{Abort, AbortAccept, Accept, ActivityDiscard, ActivityDiscardAck, ActivityEnd, ActivityEndAck, ActivityInterrupt, ActivityInterruptAck, ActivityResume, ActivityStart, Connect, Data, Disconnect, Exception, Finish, GiveTokens, MinorSync, MinorSyncAck, PleaseTokens, Refuse};

/// The units that others go behind in a packet: who has the turn gives
/// tokens, though none, and who hasn't asks for them.
const GIVE: Option<u8> = Some(1);
const PLEASE: Option<u8> = Some(2);

/// The units, their codes, and which other each goes behind, which three
/// codes that stand for two units depend on.
const KINDS: [(Kind, u8, Option<u8>); 21] = [
    (Connect, 0x0D, None),
    (Accept, 0x0E, None),
    (Refuse, 0x0C, None),
    (Finish, 0x09, None),
    (Disconnect, 0x0A, None),
    (Abort, 0x19, None),
    (AbortAccept, 0x1A, None),
    (GiveTokens, 0x01, None),
    (PleaseTokens, 0x02, None),
    (Data, 0x01, GIVE),
    (MinorSync, 0x31, GIVE),
    (MinorSyncAck, 0x32, PLEASE),
    (ActivityStart, 0x2D, GIVE),
    (ActivityResume, 0x1D, GIVE),
    (ActivityInterrupt, 0x19, GIVE),
    (ActivityInterruptAck, 0x1A, PLEASE),
    (ActivityDiscard, 0x39, GIVE),
    (ActivityDiscardAck, 0x3A, PLEASE),
    (ActivityEnd, 0x29, GIVE),
    (ActivityEndAck, 0x2A, PLEASE),
    (Exception, 0x30, PLEASE),
];

/// The parameters used, and the two groups others are in.
pub const CALLED_REFERENCE: u8 = 9;
pub const CALLING_REFERENCE: u8 = 10;
pub const COMMON_REFERENCE: u8 = 11;
pub const TRANSPORT: u8 = 17;
pub const OPTIONS: u8 = 19;
pub const REQUIREMENTS: u8 = 20;
pub const VERSION: u8 = 22;
pub const TOKENS: u8 = 26;
pub const ACTIVITY: u8 = 41;
pub const SERIAL: u8 = 42;
pub const REASON: u8 = 50;
pub const USER_DATA: u8 = 193;
const CONNECTION: u8 = 1;
const ITEMS: u8 = 5;
const LINK: u8 = 33;

const fn group(code: u8) -> Option<u8> {
    match code {
        9..=12 => Some(CONNECTION),
        19 | 21..=23 | 26 => Some(ITEMS),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub kind: Kind,
    pub parameters: Vec<(u8, Vec<u8>)>,
    /// What a data unit carries.
    pub data: Vec<u8>,
}

fn field(code: u8, value: &[u8]) -> Vec<u8> {
    let mut out = vec![code];
    match value.len() {
        n @ 0..255 => out.push(n as u8),
        n => {
            out.push(255);
            out.extend((n as u16).to_be_bytes());
        }
    }
    out.extend(value);
    out
}

/// A field and what follows it.
fn take(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (code, n, rest) = match b {
        [code, 255, a, b, rest @ ..] => (*code, usize::from(u16::from_be_bytes([*a, *b])), rest),
        [code, n, rest @ ..] => (*code, usize::from(*n), rest),
        _ => return None,
    };
    let (value, rest) = rest.split_at_checked(n)?;
    Some((code, value, rest))
}

impl Unit {
    pub fn new(kind: Kind) -> Unit {
        Unit { kind, parameters: Vec::new(), data: Vec::new() }
    }

    pub fn data(data: &[u8]) -> Unit {
        Unit { data: data.to_vec(), ..Unit::new(Data) }
    }

    /// Parameters go in the order of their codes, groups among them.
    #[must_use]
    pub fn with(mut self, code: u8, value: impl Into<Vec<u8>>) -> Unit {
        self.parameters.push((code, value.into()));
        self
    }

    pub fn get(&self, code: u8) -> &[u8] {
        self.parameters.iter().find(|p| p.0 == code).map_or(&[], |p| &p.1)
    }

    /// A point's number, which goes as digits.
    pub fn serial(&self) -> Option<u32> {
        std::str::from_utf8(self.get(SERIAL)).ok()?.parse().ok()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut body = Vec::new();
        for run in self.parameters.chunk_by(|a, b| group(a.0).is_some() && group(a.0) == group(b.0)) {
            let fields: Vec<u8> = run.iter().flat_map(|(c, v)| field(*c, v)).collect();
            match group(run[0].0) {
                Some(g) => body.extend(field(g, &fields)),
                None => body.extend(fields),
            }
        }
        let (code, behind) = match self.kind {
            Kind::Other(code) => (code, GIVE),
            k => KINDS.iter().find(|e| e.0 == k).map_or((0, GIVE), |e| (e.1, e.2)),
        };
        let mut out = behind.map_or_else(Vec::new, |b| vec![b, 0]);
        out.extend(field(code, &body));
        out.extend(&self.data);
        out
    }
}

/// The units of one packet.
pub fn decode(packet: &[u8]) -> Option<Vec<Unit>> {
    let mut units = Vec::new();
    let mut rest = packet;
    let mut behind = false;
    while !rest.is_empty() {
        let (code, mut body, after) = take(rest)?;
        rest = after;
        let kind = KINDS.iter().find(|k| k.1 == code && k.2.is_some() == behind).map_or(Kind::Other(code), |k| k.0);
        let mut unit = Unit::new(kind);
        while !body.is_empty() {
            let (code, value, more) = take(body)?;
            body = more;
            if matches!(code, CONNECTION | ITEMS) {
                let mut inner = value;
                while !inner.is_empty() {
                    let (code, value, more) = take(inner)?;
                    inner = more;
                    unit.parameters.push((code, value.to_vec()));
                }
            } else if code != LINK {
                unit.parameters.push((code, value.to_vec()));
            }
        }
        if kind == Data {
            unit.data = std::mem::take(&mut rest).to_vec();
        }
        if !matches!(kind, GiveTokens | PleaseTokens) || !unit.parameters.is_empty() {
            units.push(unit);
        }
        behind = matches!(code, 1 | 2) || behind;
    }
    Some(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_that_shares_its_code_is_told_by_its_place_in_the_packet() {
        for kind in [Abort, ActivityInterrupt, AbortAccept, ActivityInterruptAck] {
            assert_eq!(decode(&Unit::new(kind).encode()).unwrap(), [Unit::new(kind)]);
        }
        let data = Unit::data(b"mail");
        assert_eq!(data.encode(), b"\x01\0\x01\0mail");
        assert_eq!(decode(&data.encode()).unwrap(), [data]);
    }

    #[test]
    fn parameters_of_a_group_go_in_it() {
        let u = Unit::new(Connect).with(COMMON_REFERENCE, *b"now").with(OPTIONS, [0]).with(VERSION, [1]).with(REQUIREMENTS, [2, 0x49]).with(USER_DATA, vec![7; 300]);
        let b = u.encode();
        assert_eq!(b[..4], [0x0D, 255, 1, 0x43]);
        assert_eq!(b[4..24], [1, 5, 11, 3, b'n', b'o', b'w', 5, 6, 19, 1, 0, 22, 1, 1, 20, 2, 2, 0x49, 193]);
        assert_eq!(decode(&b).unwrap(), [u]);
    }

    #[test]
    fn a_packet_cut_short_is_refused() {
        assert_eq!(decode(&[0x0D, 5, 1]), None);
        assert_eq!(decode(&[0x0D, 2, 1, 9]), None);
    }
}
