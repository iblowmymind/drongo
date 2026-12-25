//! The Remote Batch Service: its communication partners, and below them
//! the chosen one's terms, the RS-232-C port, how received data is taken
//! and the statistics.  Partners are added and changed in the Executive
//! (Add Partner asks some twenty-five questions).

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, widgets};
use crate::fleet::Allowed;
use crate::model::{Interpretation, RbsPartner, RbsPort, RbsStatistics, RbsStatus, RunState};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

const SPEEDS: &[&str] = &["1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps"];
const INTERPRETATIONS: &[&str] = &["dp", "wp", "xns", "uninterpreted"];

/// How often the page asks again.
const FRESH: Duration = Duration::from_secs(5);

/// Text the server wrote (a report or a log), filling its pane.
pub(super) fn report(ui: &mut egui::Ui, id: &str, text: &str) {
    egui::ScrollArea::both().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        frame::padded(ui, |ui| ui.add(egui::Label::new(RichText::new(text).monospace()).selectable(true).extend()));
    });
}

/// Whether an address is a `host:port`.
pub(super) fn is_address(text: &str) -> bool {
    text.trim().rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok())
}

/// A line speed's label ("9600 bps").
pub(super) fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("remote-batch-speed-bps", rate = rate))
}

/// `full` or `half` duplex.
pub(super) fn duplex_label(d: &str) -> String {
    match d {
        "half" => t!("remote-batch-duplex-half"),
        "full" => t!("remote-batch-duplex-full"),
        other => other.to_string(),
    }
}

fn interp_label(i: &str) -> String {
    match i {
        "dp" => t!("remote-batch-interp-dp"),
        "wp" => t!("remote-batch-interp-wp"),
        "xns" => t!("remote-batch-interp-xns"),
        "uninterpreted" => t!("remote-batch-interp-uninterpreted"),
        other => other.to_string(),
    }
}

fn usage_label(u: &str) -> String {
    match u {
        "dedicated" => t!("remote-batch-usage-dedicated"),
        "automatic dialing" => t!("remote-batch-usage-automatic-dialing"),
        "manual dialing" => t!("remote-batch-usage-manual-dialing"),
        "answer only" => t!("remote-batch-usage-answer-only"),
        other => other.to_string(),
    }
}

fn peer_label(p: &str) -> String {
    match p {
        "mainframe" => t!("remote-batch-peer-mainframe"),
        "word processor" => t!("remote-batch-peer-word-processor"),
        other => other.to_string(),
    }
}

fn station_label(s: &str) -> String {
    match s {
        "primary" => t!("remote-batch-station-primary"),
        "secondary" => t!("remote-batch-station-secondary"),
        other => other.to_string(),
    }
}

/// A file type: `text`, `unspecified` or a number given beside it.
fn file_type_label(t: &str) -> String {
    match t {
        "text" => t!("remote-batch-file-type-text"),
        "unspecified" => t!("remote-batch-file-type-unspecified"),
        _ => t!("remote-batch-file-type-number"),
    }
}

/// The port's settings as edited; empty until there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PortEdit {
    name: String,
    description: String,
    duplex: String,
    speed: String,
    autodialer: bool,
    autostart: bool,
    address: String,
}

impl PortEdit {
    fn of(p: Option<&RbsPort>) -> PortEdit {
        p.map(|p| PortEdit { name: p.name.clone(), description: p.description.clone(), duplex: p.duplex.clone(), speed: p.speed.clone(), autodialer: p.autodialer, autostart: p.autostart, address: p.address.clone() }).unwrap_or_default()
    }

    fn complete(&self) -> bool {
        !self.name.trim().is_empty() && !self.duplex.is_empty() && !self.speed.is_empty() && is_address(&self.address)
    }

    fn json(&self) -> Value {
        json!({"name": self.name.trim(), "description": self.description.trim(), "duplex": self.duplex, "speed": self.speed, "autodialer": self.autodialer, "autostart": self.autostart, "address": self.address.trim()})
    }
}

/// How received data is taken, as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct InterpEdit {
    default: String,
    /// `text`, `unspecified` or `number`.
    file_type: String,
    number: String,
    dcn: bool,
    print: String,
    punch: String,
    etx: bool,
}

impl InterpEdit {
    fn of(i: &Interpretation) -> InterpEdit {
        let (file_type, number) = match &i.file_type {
            Value::Number(n) => ("number", n.to_string()),
            Value::String(t) if t == "text" => ("text", String::new()),
            Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => ("unspecified", String::new()),
        };
        let (print, punch) = i.dcn.as_ref().map(|d| (d.print.clone(), d.punch.clone())).unwrap_or_default();
        InterpEdit { default: i.default.clone(), file_type: file_type.into(), number, dcn: i.dcn.is_some(), print, punch, etx: i.etx }
    }

    /// The file type to send; None when its number is none.
    fn file_type(&self) -> Option<Value> {
        match self.file_type.as_str() {
            "number" => self.number.trim().parse::<u32>().ok().filter(|n| *n <= 0x7FFF_FFFF).map(|n| json!(n)),
            other => Some(json!(other)),
        }
    }

    fn complete(&self) -> bool {
        self.file_type().is_some() && (!self.dcn || !self.print.is_empty() && !self.punch.is_empty())
    }

    fn json(&self) -> Value {
        let dcn = if self.dcn { json!({"print": self.print, "punch": self.punch}) } else { Value::Null };
        json!({"default": self.default, "fileType": self.file_type(), "dcn": dcn, "etx": self.etx})
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Partner,
    Port,
    Interpretation,
    Statistics,
}

#[derive(Default)]
pub struct State {
    status: Fetch<RbsStatus>,
    partners: Fetch<Vec<RbsPartner>>,
    stats: Fetch<RbsStatistics>,
    since_reset: bool,
    sort: Sort,
    selected: Option<String>,
    tab: Tab,
    port: kit::Draft<PortEdit>,
    interpretation: kit::Draft<InterpEdit>,
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "RBS", &t!("remote-batch-title"), |_, _| {});
    let allowed = here.allowed("rbs.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.status.expire();
        st.partners.expire();
        st.stats.expire();
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "rbs.status", json!({}), FRESH);
    st.partners.keep_fresh(here.conn, "rbs.partners", json!({}), FRESH);
    st.stats.keep_fresh(here.conn, "rbs.statistics", json!({"sinceReset": st.since_reset}), FRESH);
    let Some(status) = st.status.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.status.show(ui);
        });
        return;
    };
    let partners = st.partners.ok().cloned().unwrap_or_default();
    here.status.push(t!("remote-batch-status-partners", count = partners.len()));
    if let Some(s) = st.stats.ok() {
        here.status.push(t!("remote-batch-status-jobs", sent = s.count("jobsSent"), received = s.count("jobsReceived")));
        if s.count("aborted") > 0 {
            here.status.push(t!("remote-batch-status-aborted", count = s.count("aborted")));
        }
    }
    let mut facts = vec![(t!("remote-batch-running-with"), status.current.clone().unwrap_or_else(|| t!("remote-batch-no-partner")))];
    if let Some(p) = &status.port {
        facts.push((t!("remote-batch-port"), p.name.clone()));
        facts.push((t!("remote-batch-line"), t!("remote-batch-line-settings", address = &p.address, speed = speed_label(&p.speed), duplex = duplex_label(&p.duplex).to_lowercase())));
    }
    frame::facts(ui, &facts, |_| {});
    let mut rows: Vec<&RbsPartner> = partners.iter().collect();
    st.sort.apply(&mut rows, |p, c| match c {
        0 => kit::text_key(&p.name),
        1 => kit::SortKey::Number(f64::from(u8::from(!p.default))),
        2 => kit::text_key(&p.file_service),
        3 => kit::text_key(&p.submission),
        4 => kit::text_key(&p.device),
        5 => kit::text_key(&usage_label(&p.usage)),
        6 => kit::text_key(&p.phone),
        _ => kit::text_key(&hours(p)),
    });
    if st.selected.as_ref().is_none_or(|n| !partners.iter().any(|p| p.name == *n)) {
        let first = partners.iter().find(|p| Some(&p.name) == status.current.as_ref()).or(rows.first().copied());
        st.selected = first.map(|p| p.name.clone());
    }
    let selected = rows.iter().position(|p| Some(&p.name) == st.selected.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    let started = here.snap.service("RBS").is_some_and(|s| s.state == RunState::Started);
    let size = (ui.available_height() * 0.6).max(200.);
    frame::pane(ui, frame::At::Bottom, "rbs", size, |ui| lower_pane(ui, here, st, &status, chosen, started));
    let columns = [
        Col::new(t!("remote-batch-col-partner"), 140.),
        Col::new("", 64.),
        Col::new(t!("remote-batch-col-file-service"), 170.),
        Col::new(t!("remote-batch-col-drawer"), 110.),
        Col::rest(t!("remote-batch-col-device")),
        Col::new(t!("remote-batch-col-usage"), 120.),
        Col::new(t!("remote-batch-col-phone"), 120.),
        Col::new(t!("remote-batch-col-hours"), 110.),
    ];
    let clicked = Grid::new("rbs-partners", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(p) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &p.name)).on_hover_text(&p.name)),
            1 if p.default => drop(widgets::quiet(ui, t!("remote-batch-default-mark"))),
            1 => {}
            2 => drop(ui.label(&p.file_service).on_hover_text(&p.file_service)),
            3 => drop(ui.label(&p.submission).on_hover_text(&p.submission)),
            4 => drop(ui.label(device(p))),
            5 => drop(ui.label(usage_label(&p.usage))),
            6 => drop(ui.label(&p.phone).on_hover_text(&p.phone)),
            _ => drop(ui.label(hours(p))),
        }
    });
    if let Some(p) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(p.name.clone());
    }
}

fn device(p: &RbsPartner) -> String {
    t!("remote-batch-device-with", device = p.device, peer = peer_label(&p.peer))
}

fn hours(p: &RbsPartner) -> String {
    p.hours.as_ref().map_or_else(|| t!("remote-batch-all-hours"), |h| t!("remote-batch-hours", start = h.start, end = h.end))
}

/// The chosen partner, the port, the interpretation and the statistics.
fn lower_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, status: &RbsStatus, chosen: Option<&RbsPartner>, started: bool) {
    st.port.follow("port", PortEdit::of(status.port.as_ref()));
    // The partner the service runs with has the service's, which can be
    // changed until it stops; another's comes with that partner.
    let running = chosen.is_some_and(|p| Some(&p.name) == status.current.as_ref());
    let taken = if running { status.interpretation.as_ref() } else { None }.or(chosen.map(|p| &p.interpretation));
    if let (Some(p), Some(i)) = (chosen, taken) {
        st.interpretation.follow(&p.name, InterpEdit::of(i));
    }
    frame::band(ui, chosen.map_or(&t!("remote-batch-title"), |p| &p.name), |_| {});
    let mut tabs = Vec::new();
    if chosen.is_some() {
        tabs.extend([frame::Tab::new(Tab::Partner, t!("remote-batch-tab-partner"))]);
    }
    tabs.push(frame::Tab::new(Tab::Port, t!("remote-batch-port")));
    if chosen.is_some() {
        tabs.push(frame::Tab::new(Tab::Interpretation, t!("remote-batch-tab-interpretation")));
    }
    tabs.push(frame::Tab::new(Tab::Statistics, t!("remote-batch-tab-statistics")));
    // Without partners there is the port to add first.
    let tab = if chosen.is_none() && matches!(st.tab, Tab::Partner | Tab::Interpretation) { Tab::Port } else { st.tab };
    let mut to = tab;
    frame::tabs_over(ui, &tabs, &mut to, |ui| pane_buttons(ui, here, st, tab, status, chosen, started, running));
    let form = |ui: &mut egui::Ui, id: &str, content: &mut dyn FnMut(&mut egui::Ui)| {
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| frame::padded(ui, content));
    };
    match (tab, chosen) {
        (Tab::Partner, Some(p)) => form(ui, "rbs-partner", &mut |ui| partner_terms(ui, p)),
        (Tab::Port, _) => {
            let may = started && here.may("rbs.port.put");
            form(ui, "rbs-port", &mut |ui| {
                ui.add_enabled_ui(may, |ui| port_form(ui, &mut st.port.now));
            });
        }
        (Tab::Interpretation, Some(_)) => {
            let may = running && started && here.may("rbs.interpretation.set");
            form(ui, "rbs-interpretation", &mut |ui| {
                ui.add_enabled_ui(may, |ui| interpretation_form(ui, &mut st.interpretation.now));
            });
        }
        (Tab::Statistics, _) => {
            if let Some(s) = st.stats.show(ui) {
                report(ui, "rbs-report", &s.text);
            }
        }
        (Tab::Partner | Tab::Interpretation, None) => {}
    }
    if to != tab {
        st.tab = to;
    }
}

/// What can be done on the tab shown, right to left.
#[expect(clippy::too_many_arguments, reason = "all of them are what the pane already worked out")]
fn pane_buttons(ui: &mut egui::Ui, here: &mut Here, st: &mut State, tab: Tab, status: &RbsStatus, chosen: Option<&RbsPartner>, started: bool, running: bool) {
    match tab {
        Tab::Partner => {
            let pressed = here.button_when(ui, started, "rbs.partner.delete", &t!("remote-batch-delete-partner-ask"));
            if let Some(p) = chosen.filter(|_| pressed) {
                here.confirm(&t!("remote-batch-delete-partner-title"), t!("remote-batch-delete-partner-text", name = p.name), &t!("remote-batch-delete-button"), true, t!("remote-batch-deleted-partner", name = p.name), vec![("rbs.partner.delete", json!({"name": p.name}))]);
                st.stale = true;
            }
        }
        Tab::Port => {
            let can = started && here.may("rbs.port.put") && st.port.now.complete();
            if st.port.buttons(ui, can) {
                here.change(t!("remote-batch-saved-port", name = st.port.now.name.trim()), "rbs.port.put", json!({"port": st.port.now.json()}));
                st.stale = true;
            }
            if let Some(p) = &status.port {
                if here.button_when(ui, started, "rbs.port.delete", &t!("remote-batch-delete-port-ask")) {
                    here.confirm(&t!("remote-batch-delete-port-title"), t!("remote-batch-delete-port-text", name = p.name), &t!("remote-batch-delete-button"), true, t!("remote-batch-deleted-port", name = p.name), vec![("rbs.port.delete", json!({}))]);
                    st.stale = true;
                }
            }
        }
        Tab::Interpretation => {
            let can = running && started && here.may("rbs.interpretation.set") && st.interpretation.now.complete();
            if st.interpretation.buttons(ui, can) {
                here.change(t!("remote-batch-interpretation-set"), "rbs.interpretation.set", json!({"interpretation": st.interpretation.now.json()}));
                st.stale = true;
            }
        }
        Tab::Statistics => {
            if here.button_when(ui, started, "rbs.statistics.reset", &t!("remote-batch-reset-statistics")) {
                here.change(t!("remote-batch-statistics-reset"), "rbs.statistics.reset", json!({}));
                st.stale = true;
            }
            if frame::choice(ui, "rbs-since", 130., &mut st.since_reset, &[(false, t!("remote-batch-since-start")), (true, t!("remote-batch-since-reset"))]) {
                st.stats.expire();
            }
            if let Some(s) = st.stats.ok() {
                widgets::quiet(ui, t!("remote-batch-statistics-span", since = kit::stamp(s.since), span = kit::duration(s.now - s.since)));
            }
        }
    }
}

/// A partner's terms, in two columns.
fn partner_terms(ui: &mut egui::Ui, p: &RbsPartner) {
    let row = |ui: &mut egui::Ui, name: String, value: String| {
        ui.label(name);
        ui.add(egui::Label::new(value).selectable(true));
        ui.end_row();
    };
    frame::row_of(ui, 2, |ui, n| match n {
        0 => widgets::form(ui, "rbs-partner-a", |ui| {
            if !p.description.is_empty() {
                row(ui, t!("remote-batch-row-description"), p.description.clone());
            }
            row(ui, t!("remote-batch-row-file-service"), p.file_service.clone());
            row(ui, t!("remote-batch-row-submission"), p.submission.clone());
            row(ui, t!("remote-batch-row-check"), t!("remote-batch-minutes", minutes = p.check));
            row(ui, t!("remote-batch-row-output"), p.output.clone());
            row(ui, t!("remote-batch-row-device"), device(p));
            if let Some(s) = &p.spooler {
                row(ui, t!("remote-batch-row-spooler"), s.clone());
            }
            row(ui, t!("remote-batch-row-block"), t!("remote-batch-bytes", bytes = p.block));
            row(ui, t!("remote-batch-row-station"), station_label(&p.station));
            if let Some(b) = &p.bid {
                row(ui, t!("remote-batch-row-bid"), b.clone());
            }
        }),
        _ => widgets::form(ui, "rbs-partner-b", |ui| {
            row(ui, t!("remote-batch-row-usage"), usage_label(&p.usage));
            if !p.phone.is_empty() {
                row(ui, t!("remote-batch-row-phone"), p.phone.clone());
            }
            row(ui, t!("remote-batch-row-hours"), hours(p));
            if p.usage != "dedicated" {
                row(ui, t!("remote-batch-row-recreate"), t!("remote-batch-recreate", jobs = p.recreate.jobs, minutes = p.recreate.minutes));
            }
            if let Some(n) = p.inactivity {
                row(ui, t!("remote-batch-row-inactivity"), t!("remote-batch-seconds", seconds = n));
            }
            if let (Some(t), Some(u)) = (&p.terminal, &p.security) {
                row(ui, t!("remote-batch-row-terminal"), t.clone());
                row(ui, t!("remote-batch-row-security"), u.clone());
            }
            match &p.signon {
                Some(Value::String(on)) => row(ui, t!("remote-batch-row-signon"), on.clone()),
                Some(_) => row(ui, t!("remote-batch-row-signon"), t!("remote-batch-signon-hidden")),
                None => {}
            }
            if let Some(off) = &p.signoff {
                row(ui, t!("remote-batch-row-signoff"), off.clone());
            }
            if p.modified > 0 {
                row(ui, t!("remote-batch-row-modified"), kit::stamp(p.modified));
            }
        }),
    });
}

fn port_form(ui: &mut egui::Ui, e: &mut PortEdit) {
    frame::row_of(ui, 2, |ui, n| match n {
        0 => widgets::form(ui, "rbs-port-a", |ui| {
            widgets::row(ui, &t!("remote-batch-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(240.)));
            widgets::row(ui, &t!("remote-batch-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(240.)));
            widgets::row(ui, &t!("remote-batch-row-address"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("remote-batch-address-placeholder")).desired_width(240.)));
        }),
        _ => widgets::form(ui, "rbs-port-b", |ui| {
            widgets::row(ui, &t!("remote-batch-row-speed"), |ui| frame::setting(ui, "rbs-speed", 140., &mut e.speed, SPEEDS, speed_label));
            widgets::row(ui, &t!("remote-batch-row-duplex"), |ui| frame::setting(ui, "rbs-duplex", 140., &mut e.duplex, &["full", "half"], duplex_label));
            widgets::row(ui, &t!("remote-batch-row-options"), |ui| {
                ui.checkbox(&mut e.autodialer, t!("remote-batch-autodialer"));
                ui.checkbox(&mut e.autostart, t!("remote-batch-autostart"))
            });
        }),
    });
}

fn interpretation_form(ui: &mut egui::Ui, e: &mut InterpEdit) {
    widgets::form(ui, "rbs-interp", |ui| {
        widgets::row(ui, &t!("remote-batch-row-received"), |ui| frame::setting(ui, "rbs-default", 160., &mut e.default, INTERPRETATIONS, interp_label));
        if e.default == "uninterpreted" {
            widgets::row(ui, &t!("remote-batch-row-file-type"), |ui| {
                frame::setting(ui, "rbs-file-type", 160., &mut e.file_type, &["text", "unspecified", "number"], file_type_label);
                if e.file_type == "number" {
                    ui.add(widgets::text_edit(&mut e.number).desired_width(90.));
                }
            });
        }
        widgets::row(ui, &t!("remote-batch-row-options"), |ui| {
            ui.checkbox(&mut e.dcn, t!("remote-batch-dcn"));
            ui.checkbox(&mut e.etx, t!("remote-batch-etx"))
        });
        if e.dcn {
            widgets::row(ui, &t!("remote-batch-row-print"), |ui| frame::setting(ui, "rbs-print", 160., &mut e.print, INTERPRETATIONS, interp_label));
            widgets::row(ui, &t!("remote-batch-row-punch"), |ui| frame::setting(ui, "rbs-punch", 160., &mut e.punch, INTERPRETATIONS, interp_label));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interpretation_is_sent_back_as_it_was_read() {
        let read = |v: Value| InterpEdit::of(&serde_json::from_value::<Interpretation>(v).unwrap());
        for v in [
            json!({"default": "wp", "fileType": "unspecified", "dcn": null, "etx": true}),
            json!({"default": "uninterpreted", "fileType": 4098, "dcn": {"print": "dp", "punch": "xns"}, "etx": false}),
        ] {
            assert_eq!(read(v.clone()).json(), v);
        }
        let mut e = read(json!({"default": "dp"}));
        e.file_type = "number".into();
        assert!(!e.complete(), "the number is not given yet");
    }

    #[test]
    fn a_port_needs_a_name_a_line_and_its_settings() {
        let mut e = PortEdit::default();
        assert!(!e.complete());
        e = PortEdit { name: "Batch".into(), duplex: "half".into(), speed: "4800 bps".into(), address: "payroll:4300".into(), ..e };
        assert!(e.complete());
        e.address = "payroll".into();
        assert!(!e.complete());
    }
}
