//! The 850/860 Gateway Service: the line's state, its statistics as List
//! Configuration counts them, and its configuration (the mail clerk who
//! receives what an 860 sends, and the port it answers calls on).

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here};
use super::super::{frame, style, widgets};
use super::rbs::{duplex_label, is_address, speed_label};
use crate::fleet::Allowed;
use crate::model::{GatewayLine, GwsConfig, GwsStatus, RunState, Statistic};
use crate::saved::Tab;
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

const SPEEDS: &[&str] = &["300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps"];

/// A statistic's label, by the name the server gives it.
fn statistic_label(name: &str) -> String {
    match name {
        "sessions" => t!("gateway-stat-sessions"),
        "blocksSent" => t!("gateway-stat-blocks-sent"),
        "naksReceived" => t!("gateway-stat-naks-received"),
        "ttdsSent" => t!("gateway-stat-ttds-sent"),
        "blocksReceived" => t!("gateway-stat-blocks-received"),
        "waksSent" => t!("gateway-stat-waks-sent"),
        "enqsSent" => t!("gateway-stat-enqs-sent"),
        "enqsReceived" => t!("gateway-stat-enqs-received"),
        "checksumErrors" => t!("gateway-stat-checksum-errors"),
        "garbled" => t!("gateway-stat-garbled"),
        "audible" => t!("gateway-stat-audible"),
        "invalidIds" => t!("gateway-stat-invalid-ids"),
        "openFolderFailures" => t!("gateway-stat-open-folder-failures"),
        "deleteFailures" => t!("gateway-stat-delete-failures"),
        "deliverFailures" => t!("gateway-stat-deliver-failures"),
        "translationFailures" => t!("gateway-stat-translation-failures"),
        "format850" => t!("gateway-stat-format-850"),
        "format860" => t!("gateway-stat-format-860"),
        "getsAborted" => t!("gateway-stat-gets-aborted"),
        "getTimeouts" => t!("gateway-stat-get-timeouts"),
        "securityIds" => t!("gateway-stat-security-ids"),
        "invalidPolls" => t!("gateway-stat-invalid-polls"),
        "searchFailures" => t!("gateway-stat-search-failures"),
        "clearinghouseDown" => t!("gateway-stat-clearinghouse-down"),
        "putsAborted" => t!("gateway-stat-puts-aborted"),
        "putTimeouts" => t!("gateway-stat-put-timeouts"),
        "remoteDisconnects" => t!("gateway-stat-remote-disconnects"),
        "controlTimeouts" => t!("gateway-stat-control-timeouts"),
        "createFailures" => t!("gateway-stat-create-failures"),
        "createTimeouts" => t!("gateway-stat-create-timeouts"),
        "unexpectedControls" => t!("gateway-stat-unexpected-controls"),
        "unexpectedBehavior" => t!("gateway-stat-unexpected-behavior"),
        other => other.to_string(),
    }
}

/// What the statistics count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Traffic,
    Line,
    Mail,
}

impl Kind {
    fn of(name: &str) -> Kind {
        match name {
            "sessions" | "blocksSent" | "blocksReceived" | "enqsSent" | "enqsReceived" | "waksSent" | "ttdsSent" | "securityIds" => Kind::Traffic,
            "checksumErrors" | "naksReceived" | "garbled" | "audible" | "remoteDisconnects" | "getTimeouts" | "putTimeouts" | "controlTimeouts" | "createTimeouts" | "unexpectedControls" | "unexpectedBehavior" => Kind::Line,
            _ => Kind::Mail,
        }
    }

    fn title(self) -> String {
        match self {
            Kind::Traffic => t!("gateway-traffic"),
            Kind::Line => t!("gateway-line-errors"),
            Kind::Mail => t!("gateway-mail-failures"),
        }
    }
}

/// The configuration as edited; empty until there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    clerk: String,
    duplex: String,
    speed: String,
    address: String,
}

impl Edit {
    fn of(c: Option<&GwsConfig>) -> Edit {
        c.map(|c| Edit { clerk: c.clerk.clone(), duplex: c.duplex.clone(), speed: c.speed.clone(), address: c.address.clone() }).unwrap_or_default()
    }

    fn complete(&self) -> bool {
        !self.clerk.trim().is_empty() && !self.duplex.is_empty() && !self.speed.is_empty() && is_address(&self.address)
    }

    fn json(&self) -> Value {
        json!({"clerk": self.clerk.trim(), "duplex": self.duplex, "speed": self.speed, "address": self.address.trim()})
    }
}

#[derive(Default)]
pub struct State {
    status: Fetch<GwsStatus>,
    edit: kit::Draft<Edit>,
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "GWS", &t!("gateway-title"), |_, _| {});
    let allowed = here.allowed("gws.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.status.expire();
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "gws.status", json!({}), Duration::from_secs(5));
    let Some(s) = st.status.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.status.show(ui);
        });
        return;
    };
    let sessions = s.statistics.iter().find(|x| x.name == "sessions").map_or(0, |x| x.value);
    here.status.push(t!("gateway-status", count = sessions));
    frame::bar(ui, |ui| {
        widgets::quiet(ui, t!("gateway-row-line"));
        let v = ui.visuals();
        let (lamp, text) = match s.line {
            GatewayLine::Active => (Some(style::ok(v)), t!("gateway-line-active")),
            GatewayLine::Awaiting => (Some(style::ok(v)), t!("gateway-line-awaiting")),
            GatewayLine::Idle => (None, t!("gateway-line-idle")),
        };
        kit::lamp(ui, lamp);
        ui.label(widgets::strong(ui, text));
    });
    let started = here.snap.service("GWS").is_some_and(|s| s.state == RunState::Started);
    frame::pane(ui, frame::At::Bottom, "gws-config", 130., |ui| config_pane(ui, here, st, &s, started));
    ui.add_space(10.);
    frame::panels(ui, |ui| {
        let kinds = [Kind::Traffic, Kind::Line, Kind::Mail];
        frame::row_of(ui, kinds.len(), |ui, n| {
            if let Some(kind) = kinds.get(n) {
                counts(ui, *kind, &s.statistics);
            }
        });
    });
}

/// One panel of counts: traffic as the line has it, failures the most
/// frequent first with their sum.
fn counts(ui: &mut egui::Ui, kind: Kind, all: &[Statistic]) {
    let mut rows: Vec<&Statistic> = all.iter().filter(|x| Kind::of(&x.name) == kind).collect();
    let bad = kind != Kind::Traffic;
    if bad {
        rows.sort_by_key(|x| std::cmp::Reverse(x.value));
    }
    let sum: u64 = rows.iter().map(|x| x.value).sum();
    let total = |ui: &mut egui::Ui| {
        if bad {
            widgets::quiet(ui, kit::count(sum as f64));
        }
    };
    frame::panel(ui, &kind.title(), total, |ui| {
        let columns = [Col::rest(t!("gateway-col-statistic")), Col::new(t!("gateway-col-count"), 80.).right()];
        Grid::new(&format!("gws-{kind:?}"), &columns).fit(f32::INFINITY).show(ui, rows.len(), |r, c, ui| {
            let Some(x) = rows.get(r) else { return };
            let failed = bad && x.value > 0;
            let (name, value) = (statistic_label(&x.name), kit::count(x.value as f64));
            match c {
                0 if failed => drop(ui.label(widgets::strong(ui, name))),
                0 => drop(ui.label(name)),
                _ if failed => drop(ui.label(widgets::strong(ui, value).color(style::error(ui.visuals())))),
                _ if x.value == 0 => drop(widgets::quiet(ui, value)),
                _ => drop(ui.label(widgets::strong(ui, value))),
            }
        });
    });
}

fn config_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &GwsStatus, started: bool) {
    st.edit.follow("gws", Edit::of(s.config.as_ref()));
    let may = started && here.may("gws.config.put");
    let (save, delete) = frame::band(ui, &t!("gateway-config-title"), |ui| {
        frame::right(ui, |ui| {
            let complete = st.edit.now.complete();
            let save = st.edit.buttons(ui, may && complete);
            (save, here.button_when(ui, started && s.config.is_some(), "gws.config.delete", &t!("gateway-delete-ask")))
        })
    });
    if save {
        here.change(t!("gateway-saved-config"), "gws.config.put", st.edit.now.json());
        st.stale = true;
    }
    if delete {
        here.confirm(&t!("gateway-delete-config-title"), t!("gateway-delete-config-text"), &t!("gateway-delete-button"), true, t!("gateway-deleted-config"), vec![("gws.config.delete", json!({}))]);
        st.stale = true;
    }
    let e = &mut st.edit.now;
    frame::padded(ui, |ui| {
        ui.add_enabled_ui(may, |ui| {
            frame::row_of(ui, 2, |ui, n| match n {
                0 => widgets::form(ui, "gws-config-a", |ui| {
                    widgets::row(ui, &t!("gateway-row-clerk"), |ui| entries::field(ui, here, &mut e.clerk, 260., Takes::One(Tab::Users)));
                    widgets::row(ui, &t!("gateway-row-address"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("gateway-address-placeholder")).desired_width(260.)));
                }),
                _ => widgets::form(ui, "gws-config-b", |ui| {
                    widgets::row(ui, &t!("gateway-row-speed"), |ui| frame::setting(ui, "gws-speed", 140., &mut e.speed, SPEEDS, speed_label));
                    widgets::row(ui, &t!("gateway-row-duplex"), |ui| frame::setting(ui, "gws-duplex", 140., &mut e.duplex, &["full", "half"], duplex_label));
                }),
            });
        });
    });
}
