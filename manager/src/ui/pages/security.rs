//! Security: who is logged on to the management API, and as what.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::model::{LoggedOn, Scope};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    people: Fetch<Vec<LoggedOn>>,
    sort: Sort,
    filter: String,
    scope: Option<Scope>,
    selected: Option<u64>,
    /// Read the list again once the change asked for is made.
    reread: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let who = here.snap.whoami.clone();
    frame::title(ui, &t!("security-title"), |_| {});
    let mut facts: Vec<(String, String)> = who.iter().map(|w| (t!("security-logged-on-as"), t!("security-logged-on-as-value", name = &w.name, scope = w.scope.name()))).collect();
    facts.push((t!("security-address-label"), here.conn.endpoint.address.clone()));
    frame::facts(ui, &facts, |ui| {
        if !here.conn.endpoint.is_private() {
            let amber = style::warn(ui.visuals());
            ui.label(widgets::strong(ui, t!("security-unencrypted")).color(amber)).on_hover_text(t!("security-unencrypted-hint"));
            kit::lamp(ui, Some(style::amber(ui.visuals())));
        }
    });
    if !here.may("sessions.list") {
        return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::LogOns, here.allowed("sessions.list")));
    }
    if st.reread && here.settled() {
        st.reread = false;
        st.people.expire();
    }
    st.people.keep_fresh(here.conn, "sessions.list", json!({}), Duration::from_secs(15));
    let chosen = st.selected.and_then(|id| st.people.ok()?.iter().find(|p| p.id == id && !p.current).cloned());
    frame::bar(ui, |ui| {
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            let pressed = here.button(ui, "sessions.end", &t!("security-end-button"));
            if let Some(p) = chosen.as_ref().filter(|_| pressed) {
                here.confirm(&t!("security-end-title"), t!("security-end-text", name = p.name), &t!("security-end-confirm"), true, t!("security-ended", name = p.name), vec![("sessions.end", json!({"id": p.id}))]);
                st.reread = true;
            }
        });
        frame::right(ui, |ui| {
            let mut scopes = vec![(None, t!("security-all-roles"))];
            scopes.extend(Scope::ALL.map(|s| (Some(s), s.name())));
            frame::choice(ui, "scope", 100., &mut st.scope, &scopes);
            kit::filter(ui, &mut st.filter, &t!("security-name-label"), 200.);
        });
    });
    let Some(list) = st.people.show(ui) else { return };
    here.status.push(t!("security-status", count = list.len()));
    let mut rows: Vec<&LoggedOn> = list.iter().filter(|p| st.scope.is_none_or(|s| s == p.scope) && kit::matches(&st.filter, &p.name)).collect();
    st.sort.apply(&mut rows, |p, c| match c {
        0 => kit::text_key(&p.name),
        1 => kit::SortKey::Number(f64::from(p.scope as u8)),
        2 => kit::text_key(&p.from),
        3 => kit::SortKey::Number(p.since as f64),
        _ => kit::SortKey::Number(p.last_used as f64),
    });
    let columns = [
        Col::rest(t!("security-name-label")),
        Col::new(t!("security-role-label"), 100.),
        Col::new(t!("security-from-header"), 140.),
        Col::new(t!("security-since-header"), 140.).right(),
        Col::new(t!("security-last-used-header"), 140.).right(),
        Col::new("", 150.),
    ];
    let selected = rows.iter().position(|p| Some(p.id) == st.selected);
    let clicked = Grid::new("logged-on", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(p) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &p.name))),
            1 if p.scope == Scope::Admin => drop(ui.label(widgets::strong(ui, p.scope.name()))),
            1 => drop(ui.label(p.scope.name())),
            2 => drop(ui.label(&p.from)),
            3 => drop(ui.label(kit::moment(p.since))),
            4 => drop(ui.label(kit::moment(p.last_used))),
            _ if p.current => drop(widgets::quiet(ui, t!("security-this-connection"))),
            _ => {}
        }
    });
    if let Some(p) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(p.id);
    }
}
