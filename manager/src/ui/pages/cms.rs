//! The Communications Monitoring Service: the monitoring profile (what to
//! watch and how to log it), logging started and stopped, and the two
//! working logs, shown as Show Log shows them.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use super::rbs::{choice, gated, level_cards, missing, report};
use crate::model::{CmsLog, CmsPort, CmsProfile, CmsStatus, RunState};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

const PROTOCOLS: &[&str] = &["rs232c", "sna", "x25"];
const LEVELS: &[&str] = &["sdlc", "pathLuPu", "pathPu", "all"];
const FORMATS: &[&str] = &["hex", "octal", "ascii", "ebcdic"];

fn protocol_label(p: &str) -> String {
    match p {
        "rs232c" => t!("cms-protocol-rs232c"),
        "sna" => t!("cms-protocol-sna"),
        "x25" => t!("cms-protocol-x25"),
        other => other.to_string(),
    }
}

fn level_label(l: &str) -> String {
    match l {
        "sdlc" => t!("cms-level-sdlc"),
        "pathLuPu" => t!("cms-level-path-lu-pu"),
        "pathPu" => t!("cms-level-path-pu"),
        "all" => t!("cms-level-all"),
        other => other.to_string(),
    }
}

fn format_label(f: &str) -> String {
    match f {
        "hex" => t!("cms-format-hex"),
        "octal" => t!("cms-format-octal"),
        "ascii" => t!("cms-format-ascii"),
        "ebcdic" => t!("cms-format-ebcdic"),
        other => other.to_string(),
    }
}

/// The log name a profile has until one is set (the server's rule).
fn default_log_name(protocol: &str, line: u32) -> String {
    let word = match protocol {
        "sna" => "SNA",
        "x25" => "X25",
        _ => "RS232C",
    };
    format!("{word}Log{line}")
}

fn port_label(ports: &[CmsPort], line: u32) -> String {
    ports.iter().find(|p| p.line == line).map_or_else(|| t!("cms-line-number", line = line), |p| p.label.clone())
}

#[derive(Clone)]
struct Edit {
    protocol: String,
    level: String,
    bytes: u32,
    entries: u32,
    comment: String,
    statistics: bool,
    format: String,
    line: u32,
    log_name: String,
    auto: bool,
    dir: String,
    max_logs: u32,
    every: u32,
}

impl Edit {
    fn of(p: &CmsProfile) -> Edit {
        let r = p.remote.clone().unwrap_or_default();
        Edit {
            protocol: p.protocol.clone(),
            level: p.level.clone(),
            bytes: p.bytes,
            entries: p.entries,
            comment: p.comment.clone(),
            statistics: p.statistics,
            format: p.format.clone(),
            line: p.line,
            log_name: p.log_name.clone(),
            auto: p.remote.is_some(),
            dir: r.dir,
            max_logs: if r.max_logs == 0 { 10 } else { r.max_logs },
            every: r.every.max(1),
        }
    }

    fn ok(&self) -> bool {
        let n = self.log_name.trim();
        let name_ok = !n.is_empty() && n.len() <= 100 && !n.contains(['/', '\\', '!']) && !n.starts_with('.');
        let dir_ok = !self.auto || (self.dir.trim().starts_with('(') && self.dir.contains(')'));
        name_ok && dir_ok && self.comment.chars().count() <= 100
    }
}

#[derive(Default)]
pub struct State {
    status: Fetch<CmsStatus>,
    log: Fetch<CmsLog>,
    /// The working log shown (1 or 2) and its format, once chosen.
    shown: Option<(u32, String)>,
    edit: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let started = here.snap.service("CMS").is_some_and(|s| s.state == RunState::Started);
    if !here.may("cms.status") {
        super::services::header(ui, here, "CMS", &t!("cms-title"), "", |_, _| {});
        missing(ui, here, "cms.status");
        return;
    }
    st.status.keep_fresh(here.conn, "cms.status", json!({}), Duration::from_secs(3));
    let status = st.status.ok().cloned();
    let logging = status.as_ref().and_then(|s| s.active).filter(|a| a.logging);
    let note = logging.map_or_else(String::new, |a| t!("cms-header-logging", log = a.log));
    let mut reload = false;
    super::services::header(ui, here, "CMS", &t!("cms-title"), &note, |ui, here| {
        if logging.is_some() {
            if gated(ui, here, "cms.logging.stop", &t!("cms-stop-logging"), started) {
                here.change(t!("cms-logging-stopped"), "cms.logging.stop", json!({}));
                reload = true;
            }
        } else if gated(ui, here, "cms.logging.start", &t!("cms-start-logging"), started) {
            here.change(t!("cms-logging-started"), "cms.logging.start", json!({}));
            reload = true;
        }
    });
    if reload {
        st.status.request(here.conn, "cms.status", json!({}));
    }
    widgets::page(ui, |ui| {
        let Some(s) = status.or_else(|| st.status.show(ui).cloned()) else { return };
        level_cards(ui, "cms-top", [&t!("cms-profile-title"), &t!("cms-logging-title")], |ui, side| match side {
            kit::Side::Left => profile_card(ui, here, st, &s, started),
            kit::Side::Right => {
                widgets::form(ui, "cms-logging", |ui| {
                    widgets::row(ui, &t!("cms-row-logging"), |ui| match s.active {
                        Some(a) if a.logging => kit::state(ui, Some(style::ok(ui.visuals())), &t!("cms-logging-into", log = a.log)),
                        Some(a) => kit::state(ui, None, &t!("cms-log-not-active", log = a.log)),
                        None => kit::state(ui, None, &t!("cms-no-log-used")),
                    });
                    for (i, n) in s.entries.iter().enumerate() {
                        widgets::row(ui, &t!("cms-row-working-log", log = i + 1), |ui| ui.label(t!("cms-entries", count = *n, max = s.profile.entries)));
                    }
                    if s.filing {
                        widgets::row(ui, &t!("cms-row-filing"), |ui| kit::state(ui, Some(style::amber(ui.visuals())), &t!("cms-filing")));
                    }
                    if let Some(r) = &s.profile.remote {
                        widgets::row(ui, &t!("cms-row-stored"), |ui| ui.label(if s.profile.threshold { t!("cms-stored-threshold", filed = s.profile.filed, max = r.max_logs) } else { t!("cms-stored", filed = s.profile.filed, max = r.max_logs) }));
                    }
                });
            }
        });
        log_card(ui, here, st, &s);
    });
    editor(ui.ctx(), here, st);
}

fn profile_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &CmsStatus, started: bool) {
    let p = &s.profile;
    widgets::form(ui, "cms-profile", |ui| {
        widgets::row(ui, &t!("cms-row-protocol"), |ui| ui.label(protocol_label(&p.protocol)));
        if p.protocol == "sna" {
            widgets::row(ui, &t!("cms-row-level"), |ui| ui.label(level_label(&p.level)));
            widgets::row(ui, &t!("cms-row-statistics"), |ui| ui.label(if p.statistics { t!("cms-yes") } else { t!("cms-no") }));
        }
        widgets::row(ui, &t!("cms-row-port"), |ui| ui.label(port_label(&s.ports, p.line)));
        widgets::row(ui, &t!("cms-row-entry-size"), |ui| ui.label(t!("cms-bytes", bytes = p.bytes)));
        widgets::row(ui, &t!("cms-row-log-size"), |ui| ui.label(t!("cms-entry-count", count = p.entries)));
        widgets::row(ui, &t!("cms-row-format"), |ui| ui.label(format_label(&p.format)));
        widgets::row(ui, &t!("cms-row-log-name"), |ui| ui.label(&p.log_name));
        if !p.comment.is_empty() {
            widgets::row(ui, &t!("cms-row-comment"), |ui| ui.label(&p.comment));
        }
        match &p.remote {
            Some(r) => {
                widgets::row(ui, &t!("cms-row-remote"), |ui| ui.label(&r.dir));
                widgets::row(ui, &t!("cms-row-every"), |ui| ui.label(t!("cms-every-nth", every = r.every, max = r.max_logs)));
            }
            None => drop(widgets::row(ui, &t!("cms-row-remote"), |ui| ui.label(t!("cms-no-auto-logging")))),
        }
        if !p.set_by.is_empty() {
            widgets::row(ui, &t!("cms-row-set-by"), |ui| ui.label(&p.set_by));
        }
    });
    ui.add_space(4.);
    let edit = ui.add_enabled_ui(!s.filing, |ui| gated(ui, here, "cms.profile.set", &t!("cms-edit-profile"), started)).inner;
    if edit {
        st.edit = Some(Edit::of(p));
    }
}

fn log_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &CmsStatus) {
    widgets::card(ui, &t!("cms-logs-title"), |ui| {
        if missing(ui, here, "cms.log") {
            return;
        }
        if s.active.is_none() {
            widgets::hint(ui, &t!("cms-no-log-used"));
            return;
        }
        let (mut log, mut format) = st.shown.clone().unwrap_or_else(|| (s.active.map_or(1, |a| a.log), s.profile.format.clone()));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut log, 1, t!("cms-log-tab", log = 1));
            ui.selectable_value(&mut log, 2, t!("cms-log-tab", log = 2));
            ui.add_space(12.);
            if s.profile.protocol == "rs232c" {
                choice(ui, "cms-show-format", &mut format, FORMATS, format_label);
            }
        });
        let params = json!({"log": log, "format": format});
        if st.shown.as_ref() != Some(&(log, format.clone())) {
            st.shown = Some((log, format));
            st.log.request(here.conn, "cms.log", params.clone());
        }
        st.log.keep_fresh(here.conn, "cms.log", params, Duration::from_secs(3));
        let Some(l) = st.log.show(ui).cloned() else { return };
        report(ui, "cms-log", &l.text, 360.);
    });
}

fn editor(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.edit else { return };
    let ports = st.status.ok().map(|s| s.ports.clone()).unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let mut saved = false;
    let was_default = default_log_name(&e.protocol, e.line);
    widgets::dialog(&t!("cms-edit-profile-title"), &mut open).default_width(480.).show(ctx, |ui| {
        widgets::form(ui, "cms-edit", |ui| {
            widgets::row(ui, &t!("cms-row-protocol"), |ui| choice(ui, "cms-protocol", &mut e.protocol, PROTOCOLS, protocol_label));
            if e.protocol == "sna" {
                widgets::row(ui, &t!("cms-row-level"), |ui| choice(ui, "cms-level", &mut e.level, LEVELS, level_label));
                widgets::row(ui, "", |ui| ui.checkbox(&mut e.statistics, t!("cms-include-statistics")));
            }
            widgets::row(ui, &t!("cms-row-port"), |ui| {
                egui::ComboBox::from_id_salt("cms-port").selected_text(port_label(&ports, e.line)).width(220.).show_ui(ui, |ui| {
                    for p in &ports {
                        ui.selectable_value(&mut e.line, p.line, &p.label);
                    }
                })
            });
            widgets::row(ui, &t!("cms-row-entry-size"), |ui| ui.add(egui::DragValue::new(&mut e.bytes).range(40..=600)));
            widgets::row(ui, &t!("cms-row-log-size"), |ui| ui.add(egui::DragValue::new(&mut e.entries).range(100..=200)));
            if e.protocol == "rs232c" {
                widgets::row(ui, &t!("cms-row-format"), |ui| choice(ui, "cms-format", &mut e.format, FORMATS, format_label));
            }
            widgets::row(ui, &t!("cms-row-log-name"), |ui| ui.add(widgets::text_edit(&mut e.log_name).desired_width(240.)));
            widgets::row(ui, &t!("cms-row-comment"), |ui| ui.add(widgets::text_edit(&mut e.comment).char_limit(100).desired_width(240.)));
            widgets::row(ui, "", |ui| ui.checkbox(&mut e.auto, t!("cms-auto-logging")));
            if e.auto {
                widgets::row(ui, &t!("cms-row-remote"), |ui| ui.add(widgets::text_edit(&mut e.dir).hint_text(t!("cms-remote-placeholder")).desired_width(240.)));
                widgets::row(ui, &t!("cms-row-max-logs"), |ui| ui.add(egui::DragValue::new(&mut e.max_logs).range(1..=9999)));
                widgets::row(ui, &t!("cms-row-store-every"), |ui| ui.add(egui::DragValue::new(&mut e.every).range(1..=9999)));
            }
        });
        // A default log name follows the protocol and the port.
        if e.log_name == was_default {
            e.log_name = default_log_name(&e.protocol, e.line);
        }
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("cms-save-button"), e.ok(), false) {
            Some(true) => {
                let remote = if e.auto { json!({"dir": e.dir.trim(), "maxLogs": e.max_logs, "every": e.every}) } else { Value::Null };
                let format = if e.protocol == "rs232c" { e.format.clone() } else { "hex".to_string() };
                let profile = json!({"protocol": e.protocol, "level": e.level, "statistics": e.statistics, "line": e.line, "bytes": e.bytes, "entries": e.entries, "format": format, "logName": e.log_name.trim(), "comment": e.comment, "remote": remote});
                here.change(t!("cms-saved-profile"), "cms.profile.set", json!({"profile": profile}));
                saved = true;
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if saved {
        st.status.request(here.conn, "cms.status", json!({}));
    }
    if close || !open {
        st.edit = None;
    }
}
