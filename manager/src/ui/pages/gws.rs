//! The 850/860 Gateway Service: its configuration (the mail clerk who
//! receives what an 860 sends, and the port it answers calls on), the
//! line's state, and the statistics List Configuration shows.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use super::rbs::{choice, duplex_label, gated, level_cards, missing, speed_label};
use crate::model::{GatewayLine, GwsConfig, GwsStatus, RunState};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

const SPEEDS: &[&str] = &["300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps"];

/// A statistic's label, by the name the server gives it.
fn statistic_label(name: &str) -> String {
    match name {
        "sessions" => t!("gws-stat-sessions"),
        "blocksSent" => t!("gws-stat-blocks-sent"),
        "naksReceived" => t!("gws-stat-naks-received"),
        "ttdsSent" => t!("gws-stat-ttds-sent"),
        "blocksReceived" => t!("gws-stat-blocks-received"),
        "waksSent" => t!("gws-stat-waks-sent"),
        "enqsSent" => t!("gws-stat-enqs-sent"),
        "enqsReceived" => t!("gws-stat-enqs-received"),
        "checksumErrors" => t!("gws-stat-checksum-errors"),
        "garbled" => t!("gws-stat-garbled"),
        "audible" => t!("gws-stat-audible"),
        "invalidIds" => t!("gws-stat-invalid-ids"),
        "openFolderFailures" => t!("gws-stat-open-folder-failures"),
        "deleteFailures" => t!("gws-stat-delete-failures"),
        "deliverFailures" => t!("gws-stat-deliver-failures"),
        "translationFailures" => t!("gws-stat-translation-failures"),
        "format850" => t!("gws-stat-format-850"),
        "format860" => t!("gws-stat-format-860"),
        "getsAborted" => t!("gws-stat-gets-aborted"),
        "getTimeouts" => t!("gws-stat-get-timeouts"),
        "securityIds" => t!("gws-stat-security-ids"),
        "invalidPolls" => t!("gws-stat-invalid-polls"),
        "searchFailures" => t!("gws-stat-search-failures"),
        "clearinghouseDown" => t!("gws-stat-clearinghouse-down"),
        "putsAborted" => t!("gws-stat-puts-aborted"),
        "putTimeouts" => t!("gws-stat-put-timeouts"),
        "remoteDisconnects" => t!("gws-stat-remote-disconnects"),
        "controlTimeouts" => t!("gws-stat-control-timeouts"),
        "createFailures" => t!("gws-stat-create-failures"),
        "createTimeouts" => t!("gws-stat-create-timeouts"),
        "unexpectedControls" => t!("gws-stat-unexpected-controls"),
        "unexpectedBehavior" => t!("gws-stat-unexpected-behavior"),
        other => other.to_string(),
    }
}

/// The counts every line shows; the rest are errors.
const ALWAYS: &[&str] = &["sessions", "blocksSent", "blocksReceived"];

#[derive(Clone)]
struct Edit {
    adding: bool,
    clerk: String,
    duplex: String,
    speed: String,
    address: String,
}

impl Edit {
    fn of(c: Option<&GwsConfig>) -> Edit {
        match c {
            Some(c) => Edit { adding: false, clerk: c.clerk.clone(), duplex: c.duplex.clone(), speed: c.speed.clone(), address: c.address.clone() },
            None => Edit { adding: true, clerk: String::new(), duplex: "full".into(), speed: "9600 bps".into(), address: String::new() },
        }
    }
}

#[derive(Default)]
pub struct State {
    status: Fetch<GwsStatus>,
    edit: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let started = here.snap.service("GWS").is_some_and(|s| s.state == RunState::Started);
    if !here.may("gws.status") {
        super::services::header(ui, here, "GWS", &t!("gws-title"), "", |_, _| {});
        missing(ui, here, "gws.status");
        return;
    }
    st.status.keep_fresh(here.conn, "gws.status", json!({}), Duration::from_secs(5));
    let line = st.status.ok().map(|s| s.line);
    let note = match line {
        Some(GatewayLine::Active) => t!("gws-header-active"),
        Some(GatewayLine::Awaiting) => t!("gws-header-awaiting"),
        Some(GatewayLine::Idle) | None => String::new(),
    };
    super::services::header(ui, here, "GWS", &t!("gws-title"), &note, |_, _| {});
    widgets::page(ui, |ui| {
        let Some(s) = st.status.show(ui).cloned() else { return };
        let count = |n: &str| s.statistics.iter().find(|x| x.name == n).map_or(0, |x| x.value);
        let errors: u64 = s.statistics.iter().filter(|x| !ALWAYS.contains(&x.name.as_str())).map(|x| x.value).sum();
        let tiles = [
            (t!("gws-stat-sessions"), count("sessions")),
            (t!("gws-stat-blocks-sent"), count("blocksSent")),
            (t!("gws-stat-blocks-received"), count("blocksReceived")),
            (t!("gws-tile-problems"), errors),
        ];
        ui.columns(4, |c| {
            for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                kit::tile(ui, &l, &kit::count(n as f64), "", None);
            }
        });
        ui.add_space(8.);
        level_cards(ui, "gws-top", [&t!("gws-config-title"), &t!("gws-statistics-title")], |ui, side| match side {
            kit::Side::Left => {
                widgets::form(ui, "gws-config", |ui| {
                    widgets::row(ui, &t!("gws-row-line"), |ui| {
                        let (lamp, text) = match s.line {
                            GatewayLine::Active => (Some(style::ok(ui.visuals())), t!("gws-line-active")),
                            GatewayLine::Awaiting => (Some(style::amber(ui.visuals())), t!("gws-line-awaiting")),
                            GatewayLine::Idle => (None, t!("gws-line-idle")),
                        };
                        kit::state(ui, lamp, &text);
                    });
                    if let Some(c) = &s.config {
                        widgets::row(ui, &t!("gws-row-clerk"), |ui| ui.label(&c.clerk));
                        widgets::row(ui, &t!("gws-row-duplex"), |ui| ui.label(duplex_label(&c.duplex)));
                        widgets::row(ui, &t!("gws-row-speed"), |ui| ui.label(speed_label(&c.speed)));
                        widgets::row(ui, &t!("gws-row-address"), |ui| ui.label(&c.address));
                    }
                });
                if s.config.is_none() {
                    widgets::hint(ui, &t!("gws-no-config"));
                }
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let text = if s.config.is_some() { t!("gws-edit-config") } else { t!("gws-add-config") };
                    if gated(ui, here, "gws.config.put", &text, started) {
                        st.edit = Some(Edit::of(s.config.as_ref()));
                    }
                    if s.config.is_some() && gated(ui, here, "gws.config.delete", &t!("gws-delete-config"), started) {
                        here.confirm(&t!("gws-delete-config-title"), t!("gws-delete-config-text"), &t!("gws-delete-button"), true, t!("gws-deleted-config"), vec![("gws.config.delete", json!({}))]);
                    }
                });
            }
            kit::Side::Right => {
                let headers = [t!("gws-col-statistic"), t!("gws-col-count")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                kit::table(ui, "gws-statistics", &headers, None, s.statistics.len(), None, 260., |r, c, ui| {
                    let Some(x) = s.statistics.get(r) else { return };
                    match c {
                        0 => drop(ui.label(statistic_label(&x.name))),
                        _ => drop(ui.label(kit::count(x.value as f64))),
                    }
                });
            }
        });
    });
    editor(ui.ctx(), here, st);
}

fn editor(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.edit else { return };
    let mut open = true;
    let mut close = false;
    let mut saved = false;
    let title = if e.adding { t!("gws-add-config-title") } else { t!("gws-edit-config-title") };
    widgets::dialog(&title, &mut open).default_width(440.).show(ctx, |ui| {
        widgets::form(ui, "gws-edit", |ui| {
            widgets::row(ui, &t!("gws-row-clerk"), |ui| ui.add(widgets::text_edit(&mut e.clerk).desired_width(240.)));
            widgets::row(ui, &t!("gws-row-duplex"), |ui| choice(ui, "gws-duplex", &mut e.duplex, &["full", "half"], duplex_label));
            widgets::row(ui, &t!("gws-row-speed"), |ui| choice(ui, "gws-speed", &mut e.speed, SPEEDS, speed_label));
            widgets::row(ui, &t!("gws-row-address"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("gws-address-placeholder")).desired_width(240.)));
        });
        ui.add_space(8.);
        let ok = !e.clerk.trim().is_empty() && e.address.trim().rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok());
        match widgets::dialog_buttons(ui, &t!("gws-save-button"), ok, false) {
            Some(true) => {
                here.change(t!("gws-saved-config"), "gws.config.put", json!({"clerk": e.clerk.trim(), "duplex": e.duplex, "speed": e.speed, "address": e.address.trim()}));
                saved = true;
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if saved {
        st.status.request(here.conn, "gws.status", json!({}));
    }
    if close || !open {
        st.edit = None;
    }
}
