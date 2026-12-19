//! Software options (Services "product factoring"): which products the
//! server may run, as Set Software Options configures them.  The option
//! names and groups are those of Services 11.2.  A new prefix has every
//! option on; an option turned off keeps its service from being
//! activated or run.

use super::{Prefix, Result};
use crate::catalog::Service;

/// The profile section the options are kept in.
pub const SECTION: &str = "Software Options";
/// When Set Software Options last locked them (Unix seconds).
pub const LOCKED: &str = "Locked On";

/// A product group, with its options in the order Services lists them.
pub struct Group {
    pub name: &'static str,
    pub options: &'static [&'static str],
}

pub static GROUPS: &[Group] = &[
    Group {
        name: "Services Group I",
        options: &[
            "Standard Services Software",
            "Formatting Print Service",
            "Remote Batch Service",
            "Teletex Gateway Service",
            "Server Monitor Service",
            "X.25 Communication Protocol",
            "Clusternet Communication",
            "3270 SDLC/SNA Communication Protocol",
            "Siemens 8171 Emulation Protocol",
            "External Mail Gateway with XNS",
            "Electronic Printer Print Service",
            "Write-Once Volume Backup",
            "Facsimile Print Service",
            "Boot Service",
            "3270 BSC Communication Protocol",
            "Asynchronous Communication Protocol",
            "Mail Service",
            "File Service",
            "850/860 Gateway Service",
            "Internetwork Routing Service",
            "Interactive Terminal Service",
            "Laser CP Print Service",
            "Adobe Service",
            "Librarian Service",
            "Communications Monitoring Service",
            "Network Statistics Service",
        ],
    },
    Group { name: "Services Group II", options: &["Fujitsu 6650 Terminal Emulation", "Hitachi 560 Terminal Emulation", "NEC 6300 Terminal Emulation", "Univac 50 Terminal Emulation"] },
    Group { name: "Printer Fonts", options: &["300 DPI Printer Fonts", "200 DPI Printer Fonts"] },
];

/// The option a service needs, if any: the Clearinghouse and External
/// Communication Services are Standard Services Software; Time and Pup
/// are Drongo's own and need none.
pub fn option_of(s: Service) -> Option<&'static str> {
    match s {
        Service::Clearinghouse | Service::ExternalCommunication => Some("Standard Services Software"),
        Service::File => Some("File Service"),
        Service::Print => Some("Laser CP Print Service"),
        Service::Mail => Some("Mail Service"),
        Service::Boot => Some("Boot Service"),
        Service::InternetworkRouting => Some("Internetwork Routing Service"),
        Service::Time | Service::Pup => None,
    }
}

impl Prefix {
    /// Whether `option` is enabled (every option is, until set otherwise).
    pub fn option_enabled(&self, option: &str) -> bool {
        self.get(SECTION, option).is_none_or(|v| v.eq_ignore_ascii_case("Yes"))
    }

    pub fn set_option(&self, option: &str, on: bool) -> Result<()> {
        self.set(SECTION, option, if on { "Yes" } else { "No" })
    }

    /// Whether the server may run `s`.
    pub fn licensed(&self, s: Service) -> bool {
        option_of(s).is_none_or(|o| self.option_enabled(o))
    }
}
