//! How the server is on the network and who is on it: the workstations on
//! an Ethernet it hosts, its client sessions and the Executives open on it.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::Session;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Workstations,
    Sessions,
    Executives,
}

#[derive(Default)]
pub struct State {
    sessions: Fetch<Vec<Session>>,
    tab: Tab,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let s = here.snap.clone();
    if here.allowed("server.sessions") == Allowed::Yes {
        st.sessions.keep_fresh(here.conn, "server.sessions", json!({}), Duration::from_secs(5));
    }
    kit::header(ui, &t!("network-title"), &s.info.network, |_| {});
    let (stations, sessions, executives) = (s.workstations().map(|w| w.len()), st.sessions.ok().map(Vec::len), s.executives.as_ref().map(Vec::len));
    let number = |n: Option<usize>| n.map_or_else(|| "—".to_string(), |n| n.to_string());
    let items = [
        kit::Figure::new(t!("network-xns"), kit::xerox_number(s.info.network_number)).note(t!("network-octal", octal = format!("{:o}", s.info.network_number))),
        kit::Figure::new(t!("network-pup"), s.info.pup_network.map_or_else(|| "—".into(), |n| format!("{n:o}#"))),
        kit::Figure::new(t!("network-workstations"), number(stations)).opens(),
        kit::Figure::new(t!("network-sessions"), number(sessions)).opens(),
    ];
    match kit::figures(ui, &items) {
        Some(2) => st.tab = Tab::Workstations,
        Some(_) => st.tab = Tab::Sessions,
        None => {}
    }
    let title = |name: String, n: Option<usize>| n.map_or(name.clone(), |n| t!("network-tab-count", name = name, count = n));
    let titles = [(Tab::Workstations, title(t!("network-workstations"), stations)), (Tab::Sessions, title(t!("network-sessions"), sessions)), (Tab::Executives, title(t!("network-executives"), executives))];
    kit::tabs(ui, &titles.each_ref().map(|(t, s)| (*t, s.as_str())), &mut st.tab);
    widgets::card(ui, "", |ui| match st.tab {
        Tab::Workstations => workstations(ui, here),
        Tab::Sessions => client_sessions(ui, here, st),
        Tab::Executives => open_executives(ui, here),
    });
}

fn room(ui: &egui::Ui) -> f32 {
    (ui.available_height() - 24.).max(120.)
}

fn workstations(ui: &mut egui::Ui, here: &Here) {
    match here.snap.workstations() {
        None => widgets::hint(ui, &t!("network-stations-elsewhere")),
        Some(list) if list.is_empty() => widgets::hint(ui, &t!("network-no-stations")),
        Some(list) => {
            kit::table(ui, "stations", &[&t!("network-station-header"), &t!("network-connected-from-header")], None, list.len(), None, room(ui), |r, c, ui| {
                let Some(x) = list.get(r) else { return };
                ui.label(if c == 0 { x.id.to_string() } else { x.peer.clone() });
            });
        }
    }
}

fn client_sessions(ui: &mut egui::Ui, here: &Here, st: &mut State) {
    match here.allowed("server.sessions") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, kit::Subject::Sessions, other),
    }
    let Some(list) = st.sessions.show(ui) else { return };
    if list.is_empty() {
        return widgets::hint(ui, &t!("network-no-sessions"));
    }
    let now = here.snap.info.now;
    kit::table(ui, "sessions", &[&t!("network-service-header"), &t!("network-protocol-header"), &t!("network-user-header"), &t!("network-peer-header"), &t!("network-since-header"), &t!("network-last-activity-header")], None, list.len(), None, room(ui), |r, c, ui| {
        let Some(x) = list.get(r) else { return };
        ui.label(match c {
            0 => x.service.clone(),
            1 => x.protocol.clone(),
            2 => x.user.clone().unwrap_or_default(),
            3 => x.peer.clone().unwrap_or_default(),
            4 => kit::ago(x.since, now),
            _ => x.last_activity.map_or_else(String::new, |t| kit::ago(t, now)),
        });
    });
}

fn open_executives(ui: &mut egui::Ui, here: &Here) {
    let Some(list) = &here.snap.executives else { return kit::unavailable(ui, kit::Subject::Executives, here.allowed("server.executives")) };
    if list.is_empty() {
        return widgets::hint(ui, &t!("network-no-executives"));
    }
    let now = here.snap.info.now;
    kit::table(ui, "execs", &[&t!("network-from-header"), &t!("network-logged-on-header"), &t!("network-enabled-header"), &t!("network-opened-header"), &t!("network-last-activity-header")], None, list.len(), None, room(ui), |r, c, ui| {
        let Some(e) = list.get(r) else { return };
        match c {
            0 => drop(ui.label(&e.host)),
            1 => drop(ui.label(e.user.as_deref().unwrap_or("—"))),
            2 => drop(ui.label(if e.enabled { RichText::new(t!("network-enabled-yes")).color(style::warn(ui.visuals())) } else { RichText::new(t!("network-enabled-no")) })),
            3 => drop(ui.label(kit::ago(e.created, now))),
            _ => drop(ui.label(kit::ago(e.last_activity, now))),
        }
    });
}
