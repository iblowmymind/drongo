//! Every change made through the manager, on every server, newest first.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Sort};
use super::super::{frame, style, widgets, Managed};
use super::dashboard::{domain_choice, domain_of};
use super::log::Since;
use crate::fleet::Activity;
use eframe::egui::{self, RichText};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Outcome {
    #[default]
    All,
    Done,
    Failed,
}

pub struct State {
    filter: String,
    domain: String,
    outcome: Outcome,
    since: Since,
    sort: Sort,
}

impl Default for State {
    /// Newest first.
    fn default() -> State {
        State { filter: String::new(), domain: String::new(), outcome: Outcome::All, since: Since::default(), sort: Sort { column: 0, descending: true } }
    }
}

/// The page; what it says in the status bar.
pub fn show(ui: &mut egui::Ui, servers: &[Managed], g: &mut super::Global) -> Vec<String> {
    let s = &mut g.activity;
    let from = s.since.start();
    let mut rows: Vec<(String, Activity)> = servers
        .iter()
        .filter(|m| s.domain.is_empty() || domain_of(m) == s.domain)
        .flat_map(|m| m.conn.activity().into_iter().map(|a| (m.name(), a)))
        .filter(|(_, a)| a.time >= from)
        .filter(|(_, a)| match s.outcome {
            Outcome::All => true,
            Outcome::Done => a.outcome.is_ok(),
            Outcome::Failed => a.outcome.is_err(),
        })
        .filter(|(server, a)| kit::matches(&s.filter, &format!("{server} {}", a.change)))
        .collect();
    let result = |a: &Activity| a.outcome.clone().err().unwrap_or_else(|| t!("activity-done"));
    s.sort.apply(&mut rows, |(server, a), c| match c {
        0 => kit::SortKey::Number(a.time as f64),
        1 => kit::text_key(server),
        2 => kit::text_key(&a.change),
        _ => kit::text_key(&result(a)),
    });
    let columns = [Col::new(t!("activity-column-time"), 130.), Col::new(t!("activity-column-server"), 210.), Col::rest(t!("activity-column-change")), Col::new(t!("activity-column-result"), 260.)];
    frame::title(ui, &t!("page-names-activity"), |ui| {
        frame::right(ui, |ui| {
            if ui.add_enabled(!rows.is_empty(), egui::Button::new(t!("activity-copy-csv"))).clicked() {
                let r: Vec<Vec<String>> = rows.iter().map(|(server, a)| vec![kit::stamp(a.time), server.clone(), a.change.clone(), result(a)]).collect();
                let headers = [t!("activity-column-time"), t!("activity-column-server"), t!("activity-column-change"), t!("activity-column-result")];
                ui.ctx().copy_text(kit::csv(&headers.each_ref().map(String::as_str), &r));
            }
        });
    });
    frame::bar(ui, |ui| {
        kit::filter(ui, &mut s.filter, &t!("activity-filter"), 260.);
        domain_choice(ui, servers, &mut s.domain);
        frame::choice(ui, "outcome", 110., &mut s.outcome, &[(Outcome::All, t!("activity-all-results")), (Outcome::Done, t!("activity-done")), (Outcome::Failed, t!("activity-failed"))]);
        s.since.choice(ui);
    });
    Grid::new("activity", &columns).sort(&mut s.sort).show(ui, rows.len(), |r, c, ui| {
        let Some((server, a)) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::moment(a.time)).on_hover_text(kit::stamp(a.time))),
            1 => drop(ui.label(server)),
            2 => drop(ui.label(widgets::strong(ui, &a.change)).on_hover_text(&a.change)),
            _ => match &a.outcome {
                Ok(()) => drop(ui.label(result(a))),
                Err(e) => drop(ui.label(RichText::new(e).color(style::error(ui.visuals()))).on_hover_text(e)),
            },
        }
    });
    let failed = rows.iter().filter(|(_, a)| a.outcome.is_err()).count();
    vec![t!("activity-status", count = rows.len(), failed = failed)]
}
