//! The pages.  Fleet-wide ones (dashboard, alarms, activity, API
//! console, preferences) take every server; a server's own pages take
//! its `Here` and keep their state in `ServerPages`.

pub mod activity;
pub mod adobe;
pub mod alarms;
pub mod backup;
pub mod boot;
pub mod boot_add;
pub mod boot_presets;
mod boot_profile;
pub mod browse;
pub mod chs;
pub mod cms;
pub mod config;
pub mod console;
pub mod dashboard;
pub mod ecs;
pub mod executive;
pub mod files;
pub mod genesis;
pub mod gws;
pub mod irs;
pub mod librarian;
pub mod log;
pub mod logon;
pub mod mail;
pub mod manager;
pub mod network;
pub mod overview;
pub mod pcfs;
pub mod preferences;
pub mod print;
pub mod rbs;
pub mod security;
pub mod services;
pub mod sms;
pub mod terminal;
pub mod trends;
pub mod web_service;

use super::icons::Icon;
use super::kit::Here;
use super::{widgets, Managed, View};
use crate::fleet::{Connection, Link};
use eframe::egui;

/// A server's pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Services,
    Clearinghouse,
    Files,
    PcFiles,
    Print,
    Mail,
    Web,
    Communication,
    Routing,
    Boot,
    ServerMonitor,
    InteractiveTerminal,
    Librarian,
    RemoteBatch,
    Gateway,
    CommsMonitoring,
    Adobe,
    Manager,
    Network,
    Configuration,
    Executive,
    Log,
    Security,
}

impl Page {
    /// In the order they are listed: the server's own, then the services'.
    /// The Services page and Overview's services keep to it too, by `place`.
    pub const ALL: [Page; 24] = [
        Page::Overview,
        Page::Services,
        Page::Network,
        Page::Configuration,
        Page::Executive,
        Page::Security,
        Page::Log,
        Page::Clearinghouse,
        Page::Files,
        Page::Print,
        Page::Mail,
        Page::Boot,
        Page::Communication,
        Page::Manager,
        Page::Web,
        Page::InteractiveTerminal,
        Page::Routing,
        Page::PcFiles,
        Page::ServerMonitor,
        Page::CommsMonitoring,
        Page::Librarian,
        Page::Adobe,
        Page::RemoteBatch,
        Page::Gateway,
    ];

    pub fn label(self) -> String {
        match self {
            Page::Overview => t!("page-names-overview"),
            Page::Services => t!("page-names-services"),
            Page::Clearinghouse => t!("page-names-clearinghouse"),
            Page::Files => t!("page-names-files"),
            Page::PcFiles => t!("page-names-pc-files"),
            Page::Print => t!("page-names-print"),
            Page::Mail => t!("page-names-mail"),
            Page::Web => t!("page-names-web-service"),
            Page::Communication => t!("page-names-communication"),
            Page::Routing => t!("page-names-routing"),
            Page::Boot => t!("page-names-boot"),
            Page::ServerMonitor => t!("page-names-server-monitor"),
            Page::InteractiveTerminal => t!("page-names-interactive-terminal"),
            Page::Librarian => t!("page-names-librarian"),
            Page::RemoteBatch => t!("page-names-remote-batch"),
            Page::Gateway => t!("page-names-gateway"),
            Page::CommsMonitoring => t!("page-names-comms-monitoring"),
            Page::Adobe => t!("page-names-adobe"),
            Page::Manager => t!("page-names-manager"),
            Page::Network => t!("page-names-network"),
            Page::Configuration => t!("page-names-configuration"),
            Page::Executive => t!("page-names-executive"),
            Page::Log => t!("page-names-log"),
            Page::Security => t!("page-names-security"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Overview => Icon::Info,
            Page::Services => Icon::Power,
            Page::Clearinghouse => Icon::Search,
            Page::Files | Page::PcFiles => Icon::Folder,
            Page::Print => Icon::File,
            Page::Mail => Icon::Mail,
            Page::Web => Icon::Desktop,
            Page::Communication => Icon::Transfer,
            Page::Routing => Icon::Network,
            Page::Boot => Icon::Disk,
            Page::ServerMonitor => Icon::Clock,
            Page::InteractiveTerminal => Icon::Desktop,
            Page::Librarian => Icon::Grid,
            Page::RemoteBatch => Icon::Download,
            Page::Gateway => Icon::Mail,
            Page::CommsMonitoring => Icon::Search,
            Page::Adobe => Icon::Check,
            Page::Manager => Icon::Gear,
            Page::Network => Icon::Activity,
            Page::Configuration => Icon::Gear,
            Page::Executive => Icon::Desktop,
            Page::Log => Icon::List,
            Page::Security => Icon::Wrench,
        }
    }

    /// The service a page is about, by acronym, if any.
    pub fn service(self) -> Option<&'static str> {
        match self {
            Page::Clearinghouse => Some("CHS"),
            Page::Files => Some("FS"),
            Page::PcFiles => Some("PCFS"),
            Page::Print => Some("PS"),
            Page::Mail => Some("MS"),
            Page::Web => Some("WS"),
            Page::Communication => Some("ECS"),
            Page::Routing => Some("IRS"),
            Page::Boot => Some("BS"),
            Page::ServerMonitor => Some("SMS"),
            Page::InteractiveTerminal => Some("ITS"),
            Page::Librarian => Some("LS"),
            Page::RemoteBatch => Some("RBS"),
            Page::Gateway => Some("GWS"),
            Page::CommsMonitoring => Some("CMS"),
            Page::Adobe => Some("Adobe"),
            Page::Manager => Some(manager::SERVICE),
            Page::Overview | Page::Services | Page::Network | Page::Configuration | Page::Executive | Page::Log | Page::Security => None,
        }
    }

    /// The page about a service, by the server's own acronym.
    pub fn of_service(acronym: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.service() == Some(acronym))
    }

    /// Where a service is listed: at its page's place.  The two with no
    /// page, Time and Pup, follow Boot; one this manager doesn't know
    /// comes after them all.
    pub fn place(acronym: &str) -> (usize, u8) {
        let (page, after) = match acronym {
            "TS" => (Some(Page::Boot), 1),
            "PUP" => (Some(Page::Boot), 2),
            _ => (Page::of_service(acronym), 0),
        };
        (Page::ALL.into_iter().position(|p| Some(p) == page).unwrap_or(Page::ALL.len()), after)
    }

    /// Whether to leave a page out of the inventory: the server isn't
    /// online (only Overview shows then), or the page's service is
    /// disabled (not run and not on the active list).
    pub fn hidden(self, conn: &Connection) -> bool {
        if self != Page::Overview && conn.link() != Link::Online {
            return true;
        }
        let (Some(acronym), Some(snap)) = (self.service(), conn.snapshot()) else { return false };
        snap.service(acronym).is_some_and(|s| !s.active && s.state == crate::model::RunState::NotRun)
    }
}

/// Every server page's state, kept while the manager runs.
#[derive(Default)]
pub struct ServerPages {
    pub overview: overview::State,
    pub services: services::State,
    pub chs: chs::State,
    pub files: files::State,
    pub pcfs: pcfs::State,
    pub print: print::State,
    pub mail: mail::State,
    pub web_service: web_service::State,
    pub ecs: ecs::State,
    pub irs: irs::State,
    pub boot: boot::State,
    pub sms: sms::State,
    pub terminal: terminal::State,
    pub librarian: librarian::State,
    pub rbs: rbs::State,
    pub gws: gws::State,
    pub cms: cms::State,
    pub adobe: adobe::State,
    pub manager: manager::State,
    pub network: network::State,
    pub config: config::State,
    pub executive: executive::State,
    pub log: log::State,
    pub logon: logon::State,
    pub security: security::State,
    pub genesis: genesis::State,
}

/// The fleet-wide pages' state.
#[derive(Default)]
pub struct Global {
    pub dashboard: dashboard::State,
    pub alarms: alarms::State,
    pub activity: activity::State,
    pub console: console::State,
}

pub fn show(ui: &mut egui::Ui, page: Page, here: &mut Here, s: &mut ServerPages) {
    draw(ui, page, here, s);
}

fn draw(ui: &mut egui::Ui, page: Page, here: &mut Here, s: &mut ServerPages) {
    match page {
        Page::Overview => overview::show(ui, here, &mut s.overview),
        Page::Services => services::show(ui, here, &mut s.services),
        Page::Clearinghouse => chs::show(ui, here, &mut s.chs),
        Page::Files => files::show(ui, here, &mut s.files),
        Page::PcFiles => pcfs::show(ui, here, &mut s.pcfs),
        Page::Print => print::show(ui, here, &mut s.print),
        Page::Mail => mail::show(ui, here, &mut s.mail),
        Page::Web => web_service::show(ui, here, &mut s.web_service),
        Page::Communication => ecs::show(ui, here, &mut s.ecs),
        Page::Routing => irs::show(ui, here, &mut s.irs),
        Page::Boot => boot::show(ui, here, &mut s.boot),
        Page::ServerMonitor => sms::show(ui, here, &mut s.sms),
        Page::InteractiveTerminal => terminal::show(ui, here, &mut s.terminal),
        Page::Librarian => librarian::show(ui, here, &mut s.librarian),
        Page::RemoteBatch => rbs::show(ui, here, &mut s.rbs),
        Page::Gateway => gws::show(ui, here, &mut s.gws),
        Page::CommsMonitoring => cms::show(ui, here, &mut s.cms),
        Page::Adobe => adobe::show(ui, here, &mut s.adobe),
        Page::Manager => manager::show(ui, here, &mut s.manager),
        Page::Network => network::show(ui, here, &mut s.network),
        Page::Configuration => config::show(ui, here, &mut s.config),
        Page::Executive => executive::show(ui, here, &mut s.executive),
        Page::Log => log::show(ui, here, &mut s.log),
        Page::Security => security::show(ui, here, &mut s.security),
    }
}

/// A server page before the first poll has answered.
pub fn waiting(ui: &mut egui::Ui, conn: &Connection) {
    super::frame::title(ui, &conn.name().unwrap_or_else(|| conn.label.clone()), |_| {});
    super::frame::padded(ui, |ui| match conn.link() {
        Link::Connecting => {
            ui.horizontal(|ui| {
                ui.spinner();
                widgets::quiet(ui, t!("window-connecting"));
            });
        }
        Link::NotSetUp => drop(widgets::quiet(ui, t!("window-not-set-up"))),
        l @ (Link::Online | Link::LoggedOff(_) | Link::Unreachable(_)) => widgets::warning(ui, &l.text()),
    });
}

/// One place the search at the top can take you.
pub struct Entry {
    pub text: String,
    pub view: View,
}

pub fn search_entries(servers: &[Managed]) -> Vec<Entry> {
    let mut out: Vec<Entry> = [
        (t!("page-names-dashboard"), View::Dashboard),
        (t!("page-names-alarms"), View::Alarms),
        (t!("page-names-activity"), View::Activity),
        (t!("page-names-console"), View::Console),
        (t!("page-names-settings"), View::Settings),
    ]
    .into_iter()
    .map(|(text, view)| Entry { text, view })
    .collect();
    for (i, m) in servers.iter().enumerate() {
        let l = &m.name();
        for p in Page::ALL.into_iter().filter(|p| !p.hidden(&m.conn)) {
            out.push(Entry { text: t!("window-find-page", server = l, page = p.label()), view: View::Server(i, p) });
        }
        let Some(s) = m.conn.snapshot() else { continue };
        for p in s.printers.iter().flatten() {
            out.push(Entry { text: t!("window-find-printer", server = l, name = &p.name), view: View::Server(i, Page::Print) });
        }
        for v in s.volumes.iter().flatten() {
            out.push(Entry { text: t!("window-find-volume", server = l, name = &v.name), view: View::Server(i, Page::Files) });
        }
        for mb in s.mailboxes.iter().flatten() {
            out.push(Entry { text: t!("window-find-mailbox", server = l, name = &mb.name), view: View::Server(i, Page::Mail) });
        }
        for p in s.ports.iter().flatten() {
            out.push(Entry { text: t!("window-find-port", server = l, name = &p.name), view: View::Server(i, Page::Communication) });
        }
        for svc in &s.services {
            out.push(Entry { text: t!("window-find-service", server = l, name = &svc.name), view: View::Server(i, Page::Services) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use drongo::catalog::Service;

    #[test]
    fn the_sidebar_lists_the_servers_own_pages_then_the_services() {
        let labels = Page::ALL.map(Page::label);
        let expected = [
            "Overview",
            "Services",
            "Network & Sessions",
            "Configuration",
            "Executive",
            "Security",
            "Event Log",
            "Clearinghouse",
            "File Service",
            "Print Service",
            "Mail Service",
            "Boot Service",
            "External Communication",
            "Manager Service",
            "Web Service",
            "Interactive Terminal",
            "Internetwork Routing",
            "PC File Service",
            "Server Monitor",
            "Comms Monitoring",
            "Librarian",
            "Adobe",
            "Remote Batch",
            "850/860 Gateway",
        ];
        assert_eq!(labels, expected);
    }

    #[test]
    fn the_lists_of_services_have_every_one_in_the_sidebars_order() {
        let mut all: Vec<&str> = Service::ALL.into_iter().map(Service::acronym).collect();
        all.insert(0, "NEW");
        all.sort_by_key(|a| Page::place(a));
        let expected = [
            "CHS", "FS", "PS", "MS", "BS", "TS", "PUP", "ECS", "MGR", "WS", "ITS", "IRS", "PCFS", "SMS", "CMS", "LS", "Adobe", "RBS", "GWS", "NEW",
        ];
        assert_eq!(all, expected, "one the manager doesn't know is last, not missing");
    }
}
