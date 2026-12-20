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
    kit::header(ui, &t!("network-title"), "", |_| {});
    widgets::page(ui, |ui| {
        widgets::card(ui, &t!("network-ethernet-title"), |ui| {
            widgets::form(ui, "net", |ui| {
                widgets::row(ui, &t!("network-connection-label"), |ui| ui.label(&s.info.network));
                widgets::row(ui, &t!("network-number-label"), |ui| ui.label(t!("network-number", number = kit::xerox_number(s.info.network_number), octal = format!("{:o}", s.info.network_number))));
            });
        });
        widgets::card(ui, &t!("network-stations-title"), |ui| match &s.stations {
            None => widgets::hint(ui, &t!("network-stations-elsewhere")),
            Some(list) if list.is_empty() => widgets::hint(ui, &t!("network-no-stations")),
            Some(list) => {
                kit::table(ui, "stations", &[&t!("network-station-header"), &t!("network-connected-from-header")], None, list.len(), None, 240., |r, c, ui| {
                    let Some(x) = list.get(r) else { return };
                    match c {
                        0 => drop(ui.label(x.id.to_string())),
                        _ => drop(ui.label(&x.peer)),
                    }
                });
            }
        });
        widgets::card(ui, &t!("network-executives-title"), |ui| match &s.executives {
            None => kit::unavailable(ui, &t!("network-unavailable-executives"), here.allowed("server.executives")),
            Some(list) if list.is_empty() => widgets::hint(ui, &t!("network-no-executives")),
            Some(list) => {
                let now = s.info.now;
                kit::table(ui, "execs", &[&t!("network-from-header"), &t!("network-logged-on-header"), &t!("network-enabled-header"), &t!("network-opened-header"), &t!("network-last-activity-header")], None, list.len(), None, 200., |r, c, ui| {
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
        });
        widgets::card(ui, &t!("network-sessions-title"), |ui| match here.allowed("server.sessions") {
            Allowed::Yes => {
                st.sessions.keep_fresh(here.conn, "server.sessions", json!({}), Duration::from_secs(5));
                let Some(list) = st.sessions.show(ui) else { return };
                if list.is_empty() {
                    widgets::hint(ui, &t!("network-no-sessions"));
                    return;
                }
                let now = s.info.now;
                kit::table(ui, "sessions", &[&t!("network-service-header"), &t!("network-protocol-header"), &t!("network-user-header"), &t!("network-peer-header"), &t!("network-since-header"), &t!("network-last-activity-header")], None, list.len(), None, 300., |r, c, ui| {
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
            other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => kit::unavailable(ui, &t!("network-unavailable-sessions"), other),
        });
    });
}
