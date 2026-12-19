//! How the server is on the network: its attachment, the stations on a
//! hub it hosts, the Executives open on it and its client sessions.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::Session;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    sessions: Fetch<Vec<Session>>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let s = here.snap.clone();
    kit::header(ui, "Network & Sessions", &s.info.network, |_| {});
    widgets::page(ui, |ui| {
        widgets::card(ui, "Ethernet", |ui| {
            widgets::form(ui, "net", |ui| {
                widgets::row(ui, "Attachment", |ui| ui.label(&s.info.network));
                widgets::row(ui, "Network number", |ui| ui.label(format!("{} ({:o}B)", kit::xerox_number(s.info.network_number), s.info.network_number)));
                widgets::row(ui, "Processor number", |ui| ui.label(&s.info.processor));
            });
            widgets::hint(ui, "Change how the server is attached (host a NetHub, join one, or a host adapter) on the Configuration page, under Network.");
        });
        widgets::card(ui, "Stations on the hosted NetHub", |ui| match &s.stations {
            None => widgets::hint(ui, "The server does not host a NetHub, so it has no stations to list."),
            Some(list) if list.is_empty() => widgets::hint(ui, "No stations are connected."),
            Some(list) => {
                kit::table(ui, "stations", &["Station", "Connected from"], None, list.len(), None, 240., |r, c, ui| {
                    let Some(x) = list.get(r) else { return };
                    match c {
                        0 => drop(ui.label(x.id.to_string())),
                        _ => drop(ui.label(&x.peer)),
                    }
                });
            }
        });
        widgets::card(ui, "Executives", |ui| match &s.executives {
            None => kit::unavailable(ui, "Executives", here.allowed("server.executives")),
            Some(list) if list.is_empty() => widgets::hint(ui, "No Executive is open."),
            Some(list) => {
                let now = s.info.now;
                kit::table(ui, "execs", &["From", "Logged on", "Enabled", "Opened", "Last activity"], None, list.len(), None, 200., |r, c, ui| {
                    let Some(e) = list.get(r) else { return };
                    match c {
                        0 => drop(ui.label(&e.host)),
                        1 => drop(ui.label(e.user.as_deref().unwrap_or("—"))),
                        2 => drop(ui.label(if e.enabled { RichText::new("Yes").color(style::warn(ui.visuals())) } else { RichText::new("No") })),
                        3 => drop(ui.label(kit::ago(e.created, now))),
                        _ => drop(ui.label(kit::ago(e.last_activity, now))),
                    }
                });
            }
        });
        widgets::card(ui, "Client sessions", |ui| match here.allowed("server.sessions") {
            Allowed::Yes => {
                st.sessions.keep_fresh(here.conn, "server.sessions", json!({}), Duration::from_secs(5));
                let Some(list) = st.sessions.show(ui) else { return };
                if list.is_empty() {
                    widgets::hint(ui, "No client is connected.");
                    return;
                }
                let now = s.info.now;
                kit::table(ui, "sessions", &["Service", "Protocol", "User", "Peer", "Since", "Last activity"], None, list.len(), None, 300., |r, c, ui| {
                    let Some(x) = list.get(r) else { return };
                    let text = match c {
                        0 => x.service.clone(),
                        1 => x.protocol.clone(),
                        2 => x.user.clone().unwrap_or_default(),
                        3 => x.peer.clone().unwrap_or_default(),
                        4 => kit::ago(x.since, now),
                        _ => x.last_activity.map_or_else(String::new, |t| kit::ago(t, now)),
                    };
                    ui.label(text);
                });
            }
            other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => kit::unavailable(ui, "client sessions", other),
        });
    });
}
