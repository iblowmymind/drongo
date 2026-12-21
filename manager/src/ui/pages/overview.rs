//! One server at a glance: its alarms, how its services are, what it is
//! and its traffic.

use super::super::grid::{Col, Grid, HEAD, ROW};
use super::super::kit::{self, Go, Here, Sort};
use super::super::{frame, style, widgets};
use super::dashboard::{page_of, severity};
use super::services::{condition, Health};
use super::Page;
use crate::fleet::now_unix;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct State {
    /// The server's own order until a heading is clicked.
    sort: Option<Sort>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let s = here.snap.clone();
    let name = if s.info.name.is_empty() { here.conn.label.clone() } else { s.info.name.clone() };
    frame::title(ui, name.split(':').next().unwrap_or(&name), |ui| {
        frame::right(ui, |ui| {
            if here.button(ui, "server.stop", &t!("overview-stop-server")) {
                here.confirm(&t!("overview-stop-server-title"), t!("overview-stop-server-text", server = name), &t!("overview-stop-server-button"), true, t!("overview-stopped-server"), vec![("server.stop", serde_json::Value::Null)]);
            }
        });
    });
    frame::panels(ui, |ui| {
        if !here.alarms.is_empty() {
            alarms(ui, here);
        }
        frame::row_shares(ui, &[2., 1.], |ui, n| match n {
            0 => services(ui, here, st),
            _ => frame::panel(ui, &t!("overview-server"), |_| {}, |ui| details(ui, here)),
        });
        super::trends::show(ui, &[&*here.conn], now_unix() - 3600);
        if !s.problems.is_empty() {
            frame::panel(ui, &t!("overview-couldnt-read"), |_| {}, |ui| {
                let columns = [Col::new(t!("overview-column-read"), 200.), Col::rest(t!("overview-column-problem"))];
                Grid::new("overview-problems", &columns).fit(f32::INFINITY).show(ui, s.problems.len(), |r, c, ui| {
                    let Some((method, why)) = s.problems.get(r) else { return };
                    ui.label(if c == 0 { method.to_string() } else { why.to_string() });
                });
            });
        }
    });
    let people = [
        s.workstations().map(|w| t!("overview-status-workstations", count = w.len())),
        s.users().map(|u| t!("overview-status-sessions", count = u.filing)),
        s.executives.as_ref().map(|e| t!("overview-status-executives", count = e.len())),
    ];
    here.status.push(people.into_iter().flatten().collect::<Vec<_>>().join(", "));
}

fn alarms(ui: &mut egui::Ui, here: &mut Here) {
    let mut all = false;
    frame::panel(ui, &t!("overview-alarms"), |ui| all = ui.link(t!("overview-all-alarms")).clicked(), |ui| {
        let columns = [Col::new(t!("dashboard-column-severity"), 96.), Col::new(t!("dashboard-column-source"), 260.), Col::rest(t!("dashboard-column-condition")), Col::new(t!("dashboard-column-since"), 80.).right()];
        let clicked = Grid::new("overview-alarms", &columns).fit(6. * ROW).show(ui, here.alarms.len(), |r, c, ui| {
            let Some(a) = here.alarms.get(r) else { return };
            match c {
                0 => severity(ui, a),
                1 => drop(ui.label(&a.condition.source).on_hover_text(&a.condition.source)),
                2 => drop(ui.label(widgets::strong(ui, &a.condition.text)).on_hover_text(&a.condition.text)),
                _ => drop(ui.label(kit::when(a.since)).on_hover_text(kit::stamp(a.since))),
            }
        });
        let to = clicked.row.and_then(|r| here.alarms.get(r)).map(page_of).filter(|p| *p != Page::Overview);
        if let Some(p) = to {
            here.go = Some(Go::Page(p));
        }
    });
    if all {
        here.go = Some(Go::Alarms);
    }
}

/// The services that are enabled, each with how it is; a click opens its
/// page.
fn services(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let alarm = |here: &Here, a: &str| here.alarms.iter().any(|x| x.condition.service() == Some(a));
    let mut rows: Vec<_> = here.snap.services.iter().map(|s| (Health::of(s, alarm(here, &s.acronym)), s.clone())).filter(|(h, _)| *h != Health::Disabled).collect();
    let disabled = here.snap.services.len() - rows.len();
    if let Some(sort) = st.sort {
        sort.apply(&mut rows, |(h, s), c| match c {
            0 => kit::SortKey::Number(f64::from(*h as u8)),
            1 => kit::text_key(&s.name),
            _ => kit::text_key(&condition(here, s)),
        });
    }
    let mut manage = false;
    frame::panel(ui, &t!("overview-services"), |ui| manage = ui.link(t!("overview-services-disabled", count = disabled)).clicked(), |ui| {
        let columns = [Col::new(t!("services-column-state"), 100.), Col::new(t!("services-column-service"), 230.), Col::rest(t!("services-column-condition"))];
        let mut marked = st.sort.unwrap_or(Sort { column: usize::MAX, descending: false });
        let clicked = Grid::new("overview-services", &columns).sort(&mut marked).fit((HEAD + 20. * ROW).max(ROW)).show(ui, rows.len(), |r, c, ui| {
            let Some((h, s)) = rows.get(r) else { return };
            match c {
                0 => h.show(ui),
                1 => drop(ui.label(widgets::strong(ui, &s.name))),
                _ => {
                    let text = condition(here, s);
                    ui.label(RichText::new(&text).color(style::warn(ui.visuals()))).on_hover_text(text);
                }
            }
        });
        if clicked.heading.is_some() {
            st.sort = Some(marked);
        }
        if let Some((_, s)) = clicked.row.and_then(|r| rows.get(r)) {
            here.go = Some(Go::Page(Page::of_service(&s.acronym).unwrap_or(Page::Services)));
        }
    });
    if manage {
        here.go = Some(Go::Page(Page::Services));
    }
}

fn details(ui: &mut egui::Ui, here: &Here) {
    let s = &here.snap;
    let info = &s.info;
    let rows = [
        (t!("overview-name"), Some(info.name.clone())),
        (t!("overview-description"), Some(info.description.clone()).filter(|d| !d.is_empty())),
        (t!("overview-up-since"), Some(t!("overview-up-since-value", time = kit::when(info.started), span = kit::duration(info.uptime())))),
        (t!("overview-xns-network"), Some(kit::xerox_number(info.network_number))),
        (t!("overview-pup-network"), info.pup_network.map(|n| format!("{n:o}#"))),
        (t!("overview-attachment"), Some(info.network.clone())),
        (t!("overview-address"), Some(here.conn.endpoint.address.clone())),
        (t!("overview-drongo"), Some(s.version.as_ref().map_or_else(|| info.version.clone(), |v| v.drongo.clone()))),
        (t!("overview-signed-in-as"), s.whoami.as_ref().map(|w| t!("overview-signed-in-as-value", name = &w.name, scope = w.scope.name()))),
    ];
    frame::padded(ui, |ui| {
        widgets::form(ui, "ov-server", |ui| {
            for (n, (name, value)) in rows.into_iter().enumerate() {
                let Some(value) = value else { continue };
                let text = if n == 0 { widgets::strong(ui, &value) } else { RichText::new(&value) };
                widgets::row(ui, &name, |ui| ui.add(egui::Label::new(text).selectable(true).truncate()).on_hover_text(&value));
            }
        });
    });
}
