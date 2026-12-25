//! The Communications Monitoring Service: logging started and stopped,
//! the two working logs as Show Log shows them, and the monitoring
//! profile (what to watch and how to log it).

use super::super::kit::{self, Fetch, Here};
use super::super::{frame, style, widgets};
use super::rbs::report;
use crate::fleet::Allowed;
use crate::model::{CmsLog, CmsPort, CmsProfile, CmsStatus, RunState};
use eframe::egui;
use serde_json::{json, Value};
use std::ops::RangeInclusive;
use std::time::Duration;

const PROTOCOLS: &[&str] = &["rs232c", "sna", "x25"];
const LEVELS: &[&str] = &["sdlc", "pathLuPu", "pathPu", "all"];
const FORMATS: &[&str] = &["hex", "octal", "ascii", "ebcdic"];

fn protocol_label(p: &str) -> String {
    match p {
        "rs232c" => t!("communications-monitoring-protocol-rs232c"),
        "sna" => t!("communications-monitoring-protocol-sna"),
        "x25" => t!("communications-monitoring-protocol-x25"),
        other => other.to_string(),
    }
}

fn level_label(l: &str) -> String {
    match l {
        "sdlc" => t!("communications-monitoring-level-sdlc"),
        "pathLuPu" => t!("communications-monitoring-level-path-lu-pu"),
        "pathPu" => t!("communications-monitoring-level-path-pu"),
        "all" => t!("communications-monitoring-level-all"),
        other => other.to_string(),
    }
}

fn format_label(f: &str) -> String {
    match f {
        "hex" => t!("communications-monitoring-format-hex"),
        "octal" => t!("communications-monitoring-format-octal"),
        "ascii" => t!("communications-monitoring-format-ascii"),
        "ebcdic" => t!("communications-monitoring-format-ebcdic"),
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
    ports.iter().find(|p| p.line == line).map_or_else(|| t!("communications-monitoring-line-number", line = line), |p| p.label.clone())
}

/// The profile as edited; numbers are as typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    protocol: String,
    level: String,
    bytes: String,
    entries: String,
    comment: String,
    statistics: bool,
    format: String,
    line: u32,
    log_name: String,
    auto: bool,
    dir: String,
    max_logs: String,
    every: String,
}

fn number(text: &str, range: RangeInclusive<u32>) -> Option<u32> {
    text.trim().parse().ok().filter(|n| range.contains(n))
}

impl Edit {
    fn of(p: &CmsProfile) -> Edit {
        let r = p.remote.as_ref();
        Edit {
            protocol: p.protocol.clone(),
            level: p.level.clone(),
            bytes: p.bytes.to_string(),
            entries: p.entries.to_string(),
            comment: p.comment.clone(),
            statistics: p.statistics,
            format: p.format.clone(),
            line: p.line,
            log_name: p.log_name.clone(),
            auto: p.remote.is_some(),
            dir: r.map(|r| r.dir.clone()).unwrap_or_default(),
            max_logs: r.map(|r| r.max_logs.to_string()).unwrap_or_default(),
            every: r.map(|r| r.every.to_string()).unwrap_or_default(),
        }
    }

    /// The profile to send, once everything in it is right.
    fn json(&self) -> Option<Value> {
        let name = self.log_name.trim();
        if name.is_empty() || name.len() > 100 || name.contains(['/', '\\', '!']) || name.starts_with('.') || self.comment.chars().count() > 100 {
            return None;
        }
        let remote = if self.auto {
            let dir = self.dir.trim();
            if !dir.starts_with('(') || !dir.contains(')') {
                return None;
            }
            json!({"dir": dir, "maxLogs": number(&self.max_logs, 1..=9999)?, "every": number(&self.every, 1..=9999)?})
        } else {
            Value::Null
        };
        let format = if self.protocol == "rs232c" { self.format.as_str() } else { "hex" };
        Some(json!({
            "protocol": self.protocol, "level": self.level, "statistics": self.statistics, "line": self.line,
            "bytes": number(&self.bytes, 40..=600)?, "entries": number(&self.entries, 100..=200)?,
            "format": format, "logName": name, "comment": self.comment, "remote": remote,
        }))
    }
}

#[derive(Default)]
pub struct State {
    status: Fetch<CmsStatus>,
    log: Fetch<CmsLog>,
    /// The working log shown (1 or 2) and its format, once chosen.
    shown: Option<(u32, String)>,
    asked: Option<(u32, String)>,
    edit: kit::Draft<Edit>,
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "CMS", &t!("communications-monitoring-title"), |_, _| {});
    let allowed = here.allowed("cms.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.status.expire();
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "cms.status", json!({}), Duration::from_secs(3));
    let Some(s) = st.status.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.status.show(ui);
        });
        return;
    };
    here.status.push(t!("communications-monitoring-status", port = port_label(&s.ports, s.profile.line), protocol = protocol_label(&s.profile.protocol)));
    let started = here.snap.service("CMS").is_some_and(|s| s.state == RunState::Started);
    frame::bar(ui, |ui| logging(ui, here, st, &s, started));
    frame::pane(ui, frame::At::Bottom, "cms-profile", 236., |ui| profile_pane(ui, here, st, &s, started));
    working_logs(ui, here, st, &s);
}

/// Start and stop logging, what it does now, and the logs stored.
fn logging(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &CmsStatus, started: bool) {
    if s.active.is_some_and(|a| a.logging) {
        if here.button_when(ui, started, "cms.logging.stop", &t!("communications-monitoring-stop-logging")) {
            here.change(t!("communications-monitoring-logging-stopped"), "cms.logging.stop", json!({}));
            st.stale = true;
        }
    } else if here.button_when(ui, started, "cms.logging.start", &t!("communications-monitoring-start-logging")) {
        here.change(t!("communications-monitoring-logging-started"), "cms.logging.start", json!({}));
        st.stale = true;
    }
    let v = ui.visuals();
    let (ok, busy) = (style::ok(v), style::amber(v));
    match s.active.filter(|a| a.logging) {
        Some(a) => {
            kit::lamp(ui, Some(ok));
            ui.label(widgets::strong(ui, t!("communications-monitoring-logging-into", log = a.log)));
        }
        None => kit::state(ui, None, &t!("communications-monitoring-not-logging")),
    }
    if s.filing {
        kit::state(ui, Some(busy), &t!("communications-monitoring-filing"));
    }
    if let Some(r) = &s.profile.remote {
        frame::right(ui, |ui| {
            let stored = t!("communications-monitoring-stored", filed = s.profile.filed, max = r.max_logs);
            if s.profile.threshold {
                ui.label(widgets::strong(ui, t!("communications-monitoring-stored-threshold")).color(style::warn(ui.visuals())));
            }
            ui.label(widgets::strong(ui, stored));
            widgets::quiet(ui, t!("communications-monitoring-row-stored"));
        });
    }
}

/// The two working logs.
fn working_logs(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &CmsStatus) {
    let (mut log, mut format) = st.shown.clone().unwrap_or_else(|| (s.active.map_or(1, |a| a.log), s.profile.format.clone()));
    let tabs: Vec<_> = [1, 2].into_iter().zip(&s.entries).map(|(n, entries)| frame::Tab::new(n, t!("communications-monitoring-log-tab", log = n)).count(usize::try_from(*entries).unwrap_or(usize::MAX))).collect();
    let mut picked = false;
    let changed = frame::tabs_over(ui, &tabs, &mut log, |ui| {
        if s.profile.protocol == "rs232c" {
            picked = frame::setting(ui, "cms-show-format", 120., &mut format, FORMATS, format_label);
        }
    });
    if changed || picked {
        st.shown = Some((log, format.clone()));
    }
    let allowed = here.allowed("cms.log");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    // Neither is used until logging first starts.
    if s.active.is_none() {
        return;
    }
    let params = json!({"log": log, "format": format});
    if st.asked.as_ref() != Some(&(log, format.clone())) {
        st.asked = Some((log, format));
        st.log = Fetch::default();
    }
    st.log.keep_fresh(here.conn, "cms.log", params, Duration::from_secs(3));
    if let Some(l) = st.log.show(ui) {
        report(ui, "cms-log", &l.text);
    }
}

fn profile_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &CmsStatus, started: bool) {
    st.edit.follow("cms", Edit::of(&s.profile));
    let may = started && !s.filing && here.may("cms.profile.set");
    let profile = st.edit.now.json();
    let save = frame::band(ui, &t!("communications-monitoring-profile-title"), |ui| frame::right(ui, |ui| st.edit.buttons(ui, may && profile.is_some())));
    if let Some(p) = profile.filter(|_| save) {
        here.change(t!("communications-monitoring-saved-profile"), "cms.profile.set", json!({"profile": p}));
        st.stale = true;
    }
    egui::ScrollArea::vertical().id_salt("cms-profile").auto_shrink([false, false]).show(ui, |ui| {
        frame::padded(ui, |ui| {
            ui.add_enabled_ui(may, |ui| profile_form(ui, &mut st.edit.now, s));
        });
    });
}

fn profile_form(ui: &mut egui::Ui, e: &mut Edit, s: &CmsStatus) {
    const WIDE: f32 = 220.;
    let text = |ui: &mut egui::Ui, label: String, value: &mut String, width: f32| {
        widgets::row(ui, &label, |ui| ui.add(widgets::text_edit(value).desired_width(width)));
    };
    let named_by_rule = e.log_name == default_log_name(&e.protocol, e.line);
    frame::row_of(ui, 2, |ui, n| match n {
        0 => widgets::form(ui, "cms-profile-a", |ui| {
            widgets::row(ui, &t!("communications-monitoring-row-protocol"), |ui| frame::setting(ui, "cms-protocol", WIDE, &mut e.protocol, PROTOCOLS, protocol_label));
            if e.protocol == "sna" {
                widgets::row(ui, &t!("communications-monitoring-row-level"), |ui| frame::setting(ui, "cms-level", WIDE, &mut e.level, LEVELS, level_label));
                widgets::row(ui, "", |ui| ui.checkbox(&mut e.statistics, t!("communications-monitoring-include-statistics")));
            }
            let ports: Vec<_> = s.ports.iter().map(|p| (p.line, p.label.clone())).collect();
            widgets::row(ui, &t!("communications-monitoring-row-port"), |ui| frame::choice(ui, "cms-port", WIDE, &mut e.line, &ports));
            if e.protocol == "rs232c" {
                widgets::row(ui, &t!("communications-monitoring-row-format"), |ui| frame::setting(ui, "cms-format", WIDE, &mut e.format, FORMATS, format_label));
            }
            text(ui, t!("communications-monitoring-row-entry-size"), &mut e.bytes, 90.);
            text(ui, t!("communications-monitoring-row-log-size"), &mut e.entries, 90.);
            text(ui, t!("communications-monitoring-row-log-name"), &mut e.log_name, WIDE);
        }),
        _ => widgets::form(ui, "cms-profile-b", |ui| {
            widgets::row(ui, &t!("communications-monitoring-row-auto"), |ui| ui.checkbox(&mut e.auto, t!("communications-monitoring-auto-logging")));
            if e.auto {
                widgets::row(ui, &t!("communications-monitoring-row-remote"), |ui| ui.add(widgets::text_edit(&mut e.dir).hint_text(t!("communications-monitoring-remote-placeholder")).desired_width(WIDE)));
                text(ui, t!("communications-monitoring-row-store-every"), &mut e.every, 90.);
                text(ui, t!("communications-monitoring-row-max-logs"), &mut e.max_logs, 90.);
            }
            text(ui, t!("communications-monitoring-row-comment"), &mut e.comment, WIDE);
            if !s.profile.set_by.is_empty() {
                widgets::row(ui, &t!("communications-monitoring-row-set-by"), |ui| ui.label(&s.profile.set_by));
            }
        }),
    });
    // The name a log has by rule follows the protocol and the port.
    if named_by_rule {
        e.log_name = default_log_name(&e.protocol, e.line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_is_sent_only_with_its_numbers_within_the_services_limits() {
        let p: CmsProfile = serde_json::from_value(json!({"protocol": "rs232c", "level": "all", "bytes": 120, "entries": 200, "format": "hex", "line": 2, "logName": "RS232CLog2"})).unwrap();
        let mut e = Edit::of(&p);
        assert_eq!(e.json().unwrap()["remote"], Value::Null);
        e.bytes = "39".into();
        assert_eq!(e.json(), None);
        e.bytes = "40".into();
        e.auto = true;
        assert_eq!(e.json(), None, "where to store the logs is not given yet");
        (e.dir, e.every, e.max_logs) = ("(Granite:PARC:Xerox)Logs".into(), "1".into(), "40".into());
        assert_eq!(e.json().unwrap()["remote"]["maxLogs"], 40);
    }
}
