//! The server profile: what each section holds, its defaults, and what
//! an entry may be set to.  Sections and entries are named as the
//! Services Executive shows them (Show Profile, Change Profile); what
//! Drongo adds (its network attachment, its own ports) follows the same
//! style.

/// What an entry may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    /// A fully qualified name, `object:domain:organization`.
    Name,
    Number { min: u64, max: u64 },
    /// A network number, dashes or not.
    Network,
    /// One of a list, offered as numbered choices.
    Choice(&'static [&'static str]),
    /// `host:port` to listen on or dial.
    Address,
    /// One or more `host:port` to listen on, separated by commas; the host
    /// `0.0.0.0` is every address of this computer.
    Addresses,
    /// An Ethernet adapter of the server's computer, by the name
    /// `net::pcap` opens it by, or nothing.
    Adapter,
    /// A 48-bit processor (host) number.
    Processor,
    /// A clock offset (`-40y+2d-3h`), or nothing.
    Offset,
    /// A time zone (`-8:00`), or nothing for the host's.
    Zone,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub section: &'static str,
    pub entry: &'static str,
    pub default: &'static str,
    pub kind: Kind,
}

pub const SERVER: &str = "Server";
/// The section of a service people reach over TCP is named as the service
/// is, and this is the entry that says where.
pub const ADDRESSES: &str = "Addresses";
/// The most addresses one entry holds.
const MAX_ADDRESSES: usize = 16;
/// Where the server listens for people, by section and entry.  Those that
/// hold one address are read only when it starts.
pub const LISTENS: [(&str, &str); 4] = [(SERVER, "Executive Address"), (ITS, ADDRESSES), (MANAGER, ADDRESSES), (WEB, ADDRESSES)];
pub const NETWORK: &str = "Network";
pub const TIME: &str = "Time Service";
pub const PUP: &str = "Pup Service";
pub const CHS: &str = "Clearinghouse Service";
pub const ITS: &str = "Interactive Terminal Service";
pub const WEB: &str = "Web Service";
pub const MANAGER: &str = "Manager Service";

/// Whether Xerox's own servers may be Clearinghouse servers of this
/// server's network (chs/stored.rs).
pub const XEROX_SERVERS: &str = "Allow Xerox Servers";
pub const NO_YES: &[&str] = &["No", "Yes"];
/// What is asked before they may.
pub const XEROX_SERVERS_RISK: &str = "Anyone who knows the keys built into Xerox's servers can then pose as any user on this network.";

/// How the server reaches its Ethernet.
pub const ATTACHMENTS: &[&str] = &["Host NetHub", "Join NetHub", "Ethernet Adapter"];
pub const TERMINALS: &[&str] = &["ASCII", "VT100", "Xerox 3270"];

const fn e(section: &'static str, entry: &'static str, default: &'static str, kind: Kind) -> Entry {
    Entry { section, entry, default, kind }
}

/// Every known entry, sections in the order they are shown.
pub const PROFILE: &[Entry] = &[
    e(SERVER, "Server Name", "", Kind::Name),
    e(SERVER, "Server Description", "", Kind::Text),
    e(SERVER, "Network Number", "", Kind::Network),
    e(SERVER, "Processor Number", "00-00-AA-00-00-86", Kind::Processor),
    e(SERVER, "Number of Remote Execs", "4", Kind::Number { min: 0, max: 64 }),
    e(SERVER, "Local Terminal Type", "ASCII", Kind::Choice(TERMINALS)),
    e(SERVER, "Remote Terminal Type", "ASCII", Kind::Choice(TERMINALS)),
    e(SERVER, "Executive Address", "localhost:3334", Kind::Address),
    // A user or a group who may run services, and one who may only look.
    e(SERVER, "Management Operators", "", Kind::Text),
    e(SERVER, "Management Viewers", "", Kind::Text),
    e(NETWORK, "Attachment", "Host NetHub", Kind::Choice(ATTACHMENTS)),
    e(NETWORK, "NetHub Address", "localhost:3333", Kind::Address),
    e(NETWORK, "Ethernet Adapter", "", Kind::Adapter),
    e(CHS, XEROX_SERVERS, "No", Kind::Choice(NO_YES)),
    e(TIME, "Clock Offset", "", Kind::Offset),
    e(TIME, "Time Zone", "", Kind::Zone),
    e(TIME, "Daylight Savings Start", "0", Kind::Number { min: 0, max: 366 }),
    e(TIME, "Daylight Savings End", "0", Kind::Number { min: 0, max: 366 }),
    e(PUP, "Pup Network Number", "5", Kind::Number { min: 1, max: 0o377 }),
    e(PUP, "Client Name", "Workstation", Kind::Text),
    e(ITS, ADDRESSES, "localhost:3335", Kind::Addresses),
    e(WEB, ADDRESSES, "localhost:3337", Kind::Addresses),
    e(MANAGER, ADDRESSES, "localhost:3336", Kind::Addresses),
];

/// The known entry `section`/`entry`, by any case.
pub fn find(section: &str, entry: &str) -> Option<&'static Entry> {
    PROFILE.iter().find(|e| e.section.eq_ignore_ascii_case(section) && e.entry.eq_ignore_ascii_case(entry))
}

/// Whether an entry is the whole network's, kept in the Clearinghouse for
/// every server of it, and not this server's own.
pub fn is_system_wide(section: &str, entry: &str) -> bool {
    section.eq_ignore_ascii_case(CHS) && entry.eq_ignore_ascii_case(XEROX_SERVERS)
}

/// What has to be confirmed before an entry gets `value`, if anything.
pub fn risk(e: &Entry, value: &str) -> Option<&'static str> {
    (is_system_wide(e.section, e.entry) && value == NO_YES[1]).then_some(XEROX_SERVERS_RISK)
}

/// The profile's sections, in order.
pub fn sections() -> Vec<&'static str> {
    let mut v: Vec<&str> = Vec::new();
    for e in PROFILE {
        if !v.contains(&e.section) {
            v.push(e.section);
        }
    }
    v
}

/// The entries of `section`, in order.
pub fn entries(section: &str) -> impl Iterator<Item = &'static Entry> + '_ {
    PROFILE.iter().filter(move |e| e.section.eq_ignore_ascii_case(section))
}

fn is_address(v: &str) -> bool {
    v.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok())
}

/// The addresses a `Kind::Addresses` entry holds.
pub fn addresses(value: &str) -> Vec<String> {
    value.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect()
}

/// `value` as `kind` holds it, or why it can't be.
pub fn check(kind: Kind, value: &str) -> Result<String, &'static str> {
    let v = value.trim();
    match kind {
        Kind::Text | Kind::Adapter => Ok(v.to_string()),
        Kind::Name => {
            let parts: Vec<&str> = v.split(':').map(str::trim).collect();
            if parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 40) {
                Ok(parts.join(":"))
            } else {
                Err("Please enter fully qualified server name.")
            }
        }
        Kind::Number { min, max } => match crate::exec::format::parse_number(v) {
            Some(n) if (min..=max).contains(&n) => Ok(n.to_string()),
            _ => Err("Invalid number."),
        },
        Kind::Network => crate::genesis::parse_network(v).map(|n| n.to_string()),
        Kind::Choice(list) => list.iter().find(|c| c.eq_ignore_ascii_case(v)).map(|c| c.to_string()).ok_or("Invalid choice."),
        Kind::Address => {
            if is_address(v) { Ok(v.to_string()) } else { Err("Address must be host:port.") }
        }
        Kind::Addresses => {
            let mut all: Vec<&str> = Vec::new();
            for a in v.split(',').map(str::trim).filter(|a| !a.is_empty()) {
                if !is_address(a) {
                    return Err("Each address must be host:port.");
                }
                if !all.contains(&a) {
                    all.push(a);
                }
            }
            match all.len() {
                0 => Err("There must be an address."),
                1..=MAX_ADDRESSES => Ok(all.join(", ")),
                _ => Err("There are too many addresses."),
            }
        }
        Kind::Processor => parse_processor(v).map(format_processor).ok_or("Invalid processor number."),
        Kind::Offset => {
            if v.is_empty() || crate::time::ClockOffset::parse(v).is_some() {
                Ok(v.to_string())
            } else {
                Err("Offset is like -40y+2d-3h.")
            }
        }
        Kind::Zone => match crate::time::Zone::parse(v) {
            Some(_) => Ok(v.to_string()),
            None => Err("Time zone is like -8:00 (west) or +1:00 (east)."),
        },
    }
}

/// A processor number as `00-00-AA-00-00-86` (hex bytes) or as the
/// Xerox decimal form `2-852-132-141`.
pub fn parse_processor(s: &str) -> Option<[u8; 6]> {
    let parts: Vec<&str> = s.split(['-', ':']).collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit())) {
        let mut b = [0u8; 6];
        for (i, p) in parts.iter().enumerate() {
            b[i] = u8::from_str_radix(p, 16).ok()?;
        }
        return Some(b);
    }
    let n = crate::exec::format::parse_number(s)?;
    (n < 1 << 48).then(|| {
        let b = n.to_be_bytes();
        [b[2], b[3], b[4], b[5], b[6], b[7]]
    })
}

pub fn format_processor(b: [u8; 6]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_checked_against_what_they_hold() {
        assert_eq!(check(Kind::Name, " Foxdale : OurDomain:OurOrg").unwrap(), "Foxdale:OurDomain:OurOrg");
        assert!(check(Kind::Name, "Foxdale:OurDomain").is_err());
        assert_eq!(check(Kind::Number { min: 1, max: 9999 }, "8-056").unwrap(), "8056");
        assert!(check(Kind::Number { min: 0, max: 64 }, "65").is_err());
        assert_eq!(check(Kind::Network, "1-50").unwrap(), "150", "read as genesis reads it");
        assert!(check(Kind::Network, "0").is_err());
        assert_eq!(check(Kind::Choice(ATTACHMENTS), "join nethub").unwrap(), "Join NetHub");
        assert!(check(Kind::Address, "localhost").is_err());
        assert_eq!(check(Kind::Addresses, "localhost:80 ,0.0.0.0:3337,, localhost:80").as_deref(), Ok("localhost:80, 0.0.0.0:3337"));
        assert!(check(Kind::Addresses, " , ").is_err() && check(Kind::Addresses, "localhost:80, kestrel").is_err());
        assert!(check(Kind::Addresses, &vec!["a:1"; 40].iter().enumerate().map(|(i, _)| format!("a:{i}")).collect::<Vec<_>>().join(",")).is_err());
        assert_eq!(check(Kind::Processor, "2-852-132-141").unwrap(), "00-00-AA-00-15-2D");
        assert_eq!(parse_processor("00-00-aa-00-00-86"), Some([0, 0, 0xaa, 0, 0, 0x86]));
        assert!(check(Kind::Offset, "-40y").is_ok() && check(Kind::Offset, "soon").is_err());
    }

    #[test]
    fn by_default_the_nethub_executive_terminals_manager_and_client_are_at_ports_3333_to_3337() {
        let all: Vec<String> = [(NETWORK, "NetHub Address")].iter().chain(&LISTENS).flat_map(|(s, e)| addresses(find(s, e).unwrap().default)).collect();
        assert_eq!(all, [3333, 3334, 3335, 3336, 3337].map(|port| format!("localhost:{port}")));
    }

    #[test]
    fn every_default_is_a_value_its_entry_accepts_save_what_genesis_sets() {
        for e in PROFILE {
            let by_genesis = e.section == SERVER && ["Server Name", "Network Number"].contains(&e.entry);
            if by_genesis {
                assert_eq!(e.default, "", "{}: genesis sets it, so it has no default", e.entry);
            } else if !(e.default.is_empty() && matches!(e.kind, Kind::Text)) {
                assert_eq!(check(e.kind, e.default).as_deref(), Ok(e.default), "{}: {}", e.section, e.entry);
            }
        }
    }
}
