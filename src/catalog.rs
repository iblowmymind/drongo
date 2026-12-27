//! The services a Drongo server offers, by the names the Services
//! Executive gives them and the acronyms of their contexts.

/// One service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Service {
    /// The Clearinghouse, and Authentication with it, as on a Services
    /// 10/11 server.
    Clearinghouse,
    File,
    /// Directories of the volumes as disks of IBM PCs.
    PcFile,
    Print,
    Mail,
    ExternalCommunication,
    Boot,
    InternetworkRouting,
    Time,
    ServerMonitor,
    /// Mail, filing and printing for plain terminals.
    InteractiveTerminal,
    /// Jobs to and from IBM hosts over a bisync line.
    RemoteBatch,
    /// Dial-in mail for Xerox 850 and 860 word processors.
    Gateway,
    /// Watches a communication service's RS-232-C line and logs it.
    CommunicationsMonitoring,
    /// Databases of libjects for XDE's Librarian.
    Librarian,
    /// Action-request databases for XDE's Adobe tools.
    Adobe,
    /// Pup (PARC Universal Packet) services: FTP, Leaf, Grapevine, name
    /// and time lookup, EFTP boot.
    Pup,
    /// The web client: files, mail and printing in a browser, for people
    /// without a Xerox workstation.
    Web,
    /// The management API and the web Manager.
    Manager,
}

impl Service {
    pub const ALL: [Service; 19] = [
        Service::Clearinghouse,
        Service::File,
        Service::PcFile,
        Service::Print,
        Service::Mail,
        Service::ExternalCommunication,
        Service::Boot,
        Service::InternetworkRouting,
        Service::Time,
        Service::ServerMonitor,
        Service::InteractiveTerminal,
        Service::RemoteBatch,
        Service::Gateway,
        Service::CommunicationsMonitoring,
        Service::Librarian,
        Service::Adobe,
        Service::Pup,
        Service::Web,
        Service::Manager,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Service::Clearinghouse => "Clearinghouse Service",
            Service::File => "File Service",
            Service::PcFile => "PC File Service",
            Service::Print => "Print Service",
            Service::Mail => "Mail Service",
            Service::ExternalCommunication => "External Communication Service",
            Service::Boot => "Boot Service",
            Service::InternetworkRouting => "Internetwork Routing Service",
            Service::Time => "Time Service",
            Service::ServerMonitor => "Server Monitor Service",
            Service::InteractiveTerminal => "Interactive Terminal Service",
            Service::RemoteBatch => "Remote Batch Service",
            Service::Gateway => "850/860 Gateway Service",
            Service::CommunicationsMonitoring => "Communications Monitoring Service",
            Service::Librarian => "Librarian Service",
            Service::Adobe => "Adobe Service",
            Service::Pup => "Pup Service",
            Service::Web => "Web Service",
            Service::Manager => "Manager Service",
        }
    }

    /// What goes before an address the service is reached at: a browser
    /// opens it, or for the Interactive Terminal Service a Telnet program.
    pub const fn scheme(self) -> &'static str {
        match self {
            Service::InteractiveTerminal => "telnet ",
            _ => "http://",
        }
    }

    /// The acronym before a context's prompt (`CHS>`).
    pub const fn acronym(self) -> &'static str {
        match self {
            Service::Clearinghouse => "CHS",
            Service::File => "FS",
            Service::PcFile => "PCFS",
            Service::Print => "PS",
            Service::Mail => "MS",
            Service::ExternalCommunication => "ECS",
            Service::Boot => "BS",
            Service::InternetworkRouting => "IRS",
            Service::Time => "TS",
            Service::ServerMonitor => "SMS",
            Service::InteractiveTerminal => "ITS",
            Service::RemoteBatch => "RBS",
            Service::Gateway => "GWS",
            Service::CommunicationsMonitoring => "CMS",
            Service::Librarian => "LS",
            Service::Adobe => "Adobe",
            Service::Pup => "PUP",
            Service::Web => "WS",
            Service::Manager => "MGR",
        }
    }

    /// Whether it is active in a new prefix.  Genesis enables the
    /// Clearinghouse Service, an administrator each of the others.
    pub fn starts_active(self) -> bool {
        self == Service::Manager
    }

    pub fn parse(name: &str) -> Option<Service> {
        Service::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(name.trim()))
    }
}
