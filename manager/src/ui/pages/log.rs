//! The event log: what each service and the Executive recorded, newest
//! first; older events are fetched on request.  Its table is also what
//! other pages show an alarm's or a service's events in.

use super::super::grid::{Clicked, Col, Grid};
use super::super::kit::{self, Fetch, Here};
use super::super::{frame, style};
use crate::fleet::now_unix;
use crate::model::LogLine;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeMap;

/// How far back a list of events reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Since {
    #[default]
    Always,
    Hour,
    Today,
    Week,
}

impl Since {
    /// The first Unix second it shows.
    pub fn start(self) -> i64 {
        let now = now_unix();
        match self {
            Since::Always => i64::MIN,
            Since::Hour => now - 3600,
            Since::Today => kit::stamp(now).split(' ').next().and_then(kit::parse_stamp).unwrap_or(now - 86400),
            Since::Week => now - 7 * 86400,
        }
    }

    pub fn choice(&mut self, ui: &mut egui::Ui) -> bool {
        let all = [(Since::Always, t!("event-log-any-time")), (Since::Hour, t!("event-log-last-hour")), (Since::Today, t!("event-log-today")), (Since::Week, t!("event-log-last-week"))];
        frame::choice(ui, "since", 110., self, &all)
    }
}

/// An event, or the same one logged several times on end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// The newest line's.
    pub id: i64,
    pub time: i64,
    pub source: String,
    pub message: String,
    pub failed: bool,
    pub count: usize,
}

/// Log lines, newest first, those that repeat the one before them counted
/// in it.
pub fn events<'a>(newest_first: impl IntoIterator<Item = &'a LogLine>) -> Vec<Event> {
    let mut out: Vec<Event> = Vec::new();
    for l in newest_first {
        match out.last_mut() {
            Some(e) if e.source == l.source && e.message == l.message => e.count += 1,
            Some(_) | None => out.push(Event { id: l.id, time: l.time, source: l.source.clone(), message: l.message.clone(), failed: l.failed, count: 1 }),
        }
    }
    out
}

/// A table of events; `id` is its own among tables.
pub fn table(ui: &mut egui::Ui, id: &str, events: &[Event], selected: Option<usize>) -> Clicked {
    let columns = [Col::new(t!("event-log-column-time"), 130.), Col::new(t!("event-log-column-source"), 200.), Col::rest(t!("event-log-column-message")), Col::new(t!("event-log-column-count"), 64.).right()];
    Grid::new(id, &columns).selected(selected).show(ui, events.len(), |r, c, ui| {
        let Some(e) = events.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::moment(e.time)).on_hover_text(kit::stamp(e.time))),
            1 => drop(ui.label(&e.source)),
            2 => {
                let text = RichText::new(&e.message);
                let text = if e.failed { text.color(style::error(ui.visuals())) } else { text };
                ui.label(text).on_hover_text(&e.message);
            }
            _ if e.count > 1 => drop(ui.label(kit::count(e.count as f64))),
            _ => {}
        }
    })
}

/// Which events are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    All,
    Failures,
}

#[derive(Default)]
pub struct State {
    filter: String,
    source: Option<String>,
    kind: Kind,
    since: Since,
    /// The newest line shown while not following.
    held: Option<i64>,
    selected: Option<i64>,
    older: Fetch<Vec<LogLine>>,
    /// Lines fetched from before what polling brought.
    earlier: BTreeMap<i64, LogLine>,
}

impl State {
    /// Show one source's events.
    pub fn only(source: String) -> State {
        State { source: Some(source), ..State::default() }
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if st.older.poll(here.conn) {
        if let Some(Ok(lines)) = st.older.value.take() {
            st.earlier.extend(lines.into_iter().map(|l| (l.id, l)));
        }
    }
    let mut lines = st.earlier.clone();
    lines.extend(here.conn.log().into_iter().map(|l| (l.id, l)));
    let mut sources: Vec<String> = lines.values().map(|l| l.source.clone()).chain(st.source.clone()).collect();
    sources.sort();
    sources.dedup();
    let from = st.since.start();
    let shown: Vec<&LogLine> = lines
        .values()
        .rev()
        .filter(|l| st.held.is_none_or(|h| l.id <= h) && l.time >= from)
        .filter(|l| st.source.as_ref().is_none_or(|s| *s == l.source))
        .filter(|l| st.kind == Kind::All || l.failed)
        .filter(|l| kit::matches(&st.filter, &format!("{} {}", l.source, l.message)))
        .collect();
    frame::title(ui, &t!("page-names-log"), |ui| {
        frame::right(ui, |ui| {
            if ui.add_enabled(!shown.is_empty(), egui::Button::new(t!("event-log-copy-csv"))).clicked() {
                let rows: Vec<Vec<String>> = shown.iter().map(|l| vec![kit::stamp(l.time), l.source.clone(), l.message.clone()]).collect();
                let headers = [t!("event-log-column-time"), t!("event-log-column-source"), t!("event-log-column-message")];
                ui.ctx().copy_text(kit::csv(&headers.each_ref().map(String::as_str), &rows));
            }
            let first = lines.keys().next().copied().filter(|f| *f > 1);
            if ui.add_enabled(!st.older.loading() && first.is_some(), egui::Button::new(t!("event-log-load-older"))).clicked() {
                if let Some(f) = first {
                    st.older.request(here.conn, "server.log", json!({"before": f, "limit": 500}));
                }
            }
        });
    });
    frame::bar(ui, |ui| {
        kit::filter(ui, &mut st.filter, &t!("event-log-filter"), 260.);
        let mut all = vec![(None, t!("event-log-every-source"))];
        all.extend(sources.iter().map(|s| (Some(s.clone()), s.clone())));
        frame::choice(ui, "source", 210., &mut st.source, &all);
        frame::choice(ui, "kind", 100., &mut st.kind, &[(Kind::All, t!("event-log-all-events")), (Kind::Failures, t!("event-log-failures"))]);
        st.since.choice(ui);
        frame::right(ui, |ui| {
            let mut follow = st.held.is_none();
            if ui.checkbox(&mut follow, t!("event-log-follow")).changed() {
                st.held = if follow { None } else { lines.keys().next_back().copied() };
            }
        });
    });
    let events = events(shown.iter().copied());
    let selected = events.iter().position(|e| Some(e.id) == st.selected);
    if let Some(e) = table(ui, "log", &events, selected).row.and_then(|r| events.get(r)) {
        st.selected = Some(e.id);
    }
    let failures = shown.iter().filter(|l| l.failed).count();
    here.status.push(t!("event-log-status", count = shown.len(), shown = kit::count(shown.len() as f64), failures = failures));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_logged_again_and_again_is_one_row_with_its_count() {
        let line = |id: i64, message: &str| LogLine { id, time: 100 + id, source: "Pup Service".into(), message: message.into(), failed: false };
        let lines = [line(1, "a"), line(2, "b"), line(3, "b"), line(4, "b"), line(5, "a")];
        let seen: Vec<(i64, String, usize)> = events(lines.iter().rev()).into_iter().map(|e| (e.time, e.message, e.count)).collect();
        assert_eq!(seen, [(105, "a".into(), 1), (104, "b".into(), 3), (101, "a".into(), 1)], "the newest time, and only those on end");
    }
}
