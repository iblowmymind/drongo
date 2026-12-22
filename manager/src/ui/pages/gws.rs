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
            Kind::Traffic => t!("gws-traffic"),
            Kind::Line => t!("gws-line-errors"),
            Kind::Mail => t!("gws-mail-failures"),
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
    super::services::title(ui, here, "GWS", &t!("gws-title"), |_, _| {});
    let allowed = here.allowed("gws.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Gateway, allowed));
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
    here.status.push(t!("gws-status", count = sessions));
    frame::bar(ui, |ui| {
        widgets::quiet(ui, t!("gws-row-line"));
        let v = ui.visuals();
        let (lamp, text) = match s.line {
            GatewayLine::Active => (Some(style::ok(v)), t!("gws-line-active")),
            GatewayLine::Awaiting => (Some(style::ok(v)), t!("gws-line-awaiting")),
            GatewayLine::Idle => (None, t!("gws-line-idle")),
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
        let columns = [Col::rest(t!("gws-col-statistic")), Col::new(t!("gws-col-count"), 80.).right()];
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
    let (save, delete) = frame::band(ui, &t!("gws-config-title"), |ui| {
        frame::right(ui, |ui| {
            let complete = st.edit.now.complete();
            let save = st.edit.buttons(ui, may && complete);
            (save, here.button_when(ui, started && s.config.is_some(), "gws.config.delete", &t!("gws-delete-ask")))
        })
    });
    if save {
        here.change(t!("gws-saved-config"), "gws.config.put", st.edit.now.json());
        st.stale = true;
    }
    if delete {
        here.confirm(&t!("gws-delete-config-title"), t!("gws-delete-config-text"), &t!("gws-delete-button"), true, t!("gws-deleted-config"), vec![("gws.config.delete", json!({}))]);
        st.stale = true;
    }
    let e = &mut st.edit.now;
    frame::padded(ui, |ui| {
        ui.add_enabled_ui(may, |ui| {
            frame::row_of(ui, 2, |ui, n| match n {
                0 => widgets::form(ui, "gws-config-a", |ui| {
                    widgets::row(ui, &t!("gws-row-clerk"), |ui| entries::field(ui, here, &mut e.clerk, 260., Takes::One(Tab::Users)));
                    widgets::row(ui, &t!("gws-row-address"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("gws-address-placeholder")).desired_width(260.)));
                }),
                _ => widgets::form(ui, "gws-config-b", |ui| {
                    widgets::row(ui, &t!("gws-row-speed"), |ui| frame::setting(ui, "gws-speed", 140., &mut e.speed, SPEEDS, speed_label));
                    widgets::row(ui, &t!("gws-row-duplex"), |ui| frame::setting(ui, "gws-duplex", 140., &mut e.duplex, &["full", "half"], duplex_label));
                }),
            });
        });
    });
}
