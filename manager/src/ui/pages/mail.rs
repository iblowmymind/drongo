//! The Mail Service: the mailboxes, how much each holds, and the messages
//! in the one chosen; and the internet accounts linked to them.

mod internet;

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{Envelope, Mailbox};
use crate::saved::Tab;
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// Which mailboxes are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Which {
    #[default]
    All,
    New,
    Empty,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Mailboxes,
    Internet,
}

#[derive(Default)]
pub struct State {
    part: Part,
    internet: internet::State,
    filter: String,
    which: Which,
    sort: Sort,
    selected: Option<String>,
    adding: Option<String>,
    messages: Fetch<Vec<Envelope>>,
    asked: Option<String>,
}

/// A name's object, domain and organization.
fn parts(name: &str) -> [&str; 3] {
    let mut p = name.splitn(3, ':');
    [p.next().unwrap_or(name), p.next().unwrap_or(""), p.next().unwrap_or("")]
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "MS", &t!("page-names-mail"), |ui, here| {
        if here.button(ui, "mail.mailbox.add", &t!("mail-add-mailbox-button")) {
            st.adding = Some(String::new());
        }
    });
    let tabs = [frame::Tab::new(Part::Mailboxes, t!("mail-tab-mailboxes")), frame::Tab::new(Part::Internet, t!("mail-tab-internet"))];
    frame::tabs(ui, &tabs, &mut st.part);
    match st.part {
        Part::Mailboxes => mailboxes(ui, here, st),
        Part::Internet => internet::show(ui, here, &mut st.internet),
    }
    add_dialog(ui.ctx(), here, st);
}

fn mailboxes(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(boxes) = here.snap.mailboxes.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("mail.mailboxes")));
        return;
    };
    let new: u64 = boxes.iter().map(|b| b.new).sum();
    here.status.push(t!("mail-status-mailboxes", count = boxes.len(), shown = kit::count(boxes.len() as f64)));
    here.status.push(t!("mail-status-new", count = new, shown = kit::count(new as f64)));
    let mut rows: Vec<&Mailbox> = boxes
        .iter()
        .filter(|b| match st.which {
            Which::All => true,
            Which::New => b.new > 0,
            Which::Empty => b.messages == 0,
        })
        .filter(|b| kit::matches(&st.filter, &b.name))
        .collect();
    st.sort.apply(&mut rows, |b, c| match c {
        3 => kit::SortKey::Number(b.messages as f64),
        4 => kit::SortKey::Number(b.new as f64),
        c => kit::text_key(parts(&b.name).get(c).unwrap_or(&"")),
    });
    let selected = rows.iter().position(|b| Some(&b.name) == st.selected.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).map(|b| b.name.clone());
    frame::bar(ui, |ui| {
        kit::filter(ui, &mut st.filter, &t!("mail-filter-mailboxes"), 280.);
        frame::choice(ui, "which", 130., &mut st.which, &[(Which::All, t!("mail-all-mailboxes")), (Which::New, t!("mail-with-new")), (Which::Empty, t!("mail-empty"))]);
        frame::right(ui, |ui| {
            if ui.add_enabled(!rows.is_empty(), egui::Button::new(t!("mail-copy-csv"))).clicked() {
                let headers = [t!("mail-mailbox-header"), t!("mail-messages-header"), t!("mail-new-header")];
                let lines: Vec<Vec<String>> = rows.iter().map(|b| vec![b.name.clone(), b.messages.to_string(), b.new.to_string()]).collect();
                ui.ctx().copy_text(kit::csv(&headers.each_ref().map(String::as_str), &lines));
            }
            ui.add_enabled_ui(chosen.is_some(), |ui| {
                let pressed = here.button(ui, "mail.mailbox.delete", &t!("mail-delete-mailbox-button"));
                if let Some(name) = chosen.as_ref().filter(|_| pressed) {
                    here.confirm(&t!("mail-delete-mailbox-title"), t!("mail-delete-mailbox-text", name = name), &t!("mail-delete-button"), true, t!("mail-deleted-mailbox", name = name), vec![("mail.mailbox.delete", json!({"name": name}))]);
                }
            });
        });
    });
    if let Some(name) = &chosen {
        frame::pane(ui, frame::At::Bottom, "mailbox", 230., |ui| messages(ui, here, st, name));
    }
    let columns = [Col::rest(t!("mail-mailbox-header")), Col::new(t!("mail-domain-header"), 170.), Col::new(t!("mail-organization-header"), 170.), Col::new(t!("mail-messages-header"), 90.).right(), Col::new(t!("mail-new-header"), 80.).right()];
    let clicked = Grid::new("mailboxes", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(b) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, parts(&b.name)[0])).on_hover_text(&b.name)),
            3 => drop(ui.label(kit::count(b.messages as f64))),
            4 if b.new > 0 => drop(ui.label(widgets::strong(ui, kit::count(b.new as f64)))),
            4 => {}
            c => drop(ui.label(parts(&b.name).get(c).copied().unwrap_or(""))),
        }
    });
    if let Some(b) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(b.name.clone());
    }
}

/// The messages in a mailbox, the newest first.
fn messages(ui: &mut egui::Ui, here: &mut Here, st: &mut State, name: &str) {
    frame::band(ui, name, |_| {});
    match here.allowed("mail.messages") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return frame::padded(ui, |ui| kit::unavailable(ui, other)),
    }
    if st.asked.as_deref() != Some(name) {
        st.messages = Fetch::default();
        st.asked = Some(name.to_string());
    }
    st.messages.keep_fresh(here.conn, "mail.messages", json!({"mailbox": name}), Duration::from_secs(10));
    let Some(list) = st.messages.show(ui) else { return };
    let columns = [
        Col::new(t!("mail-number-header"), 56.).right(),
        Col::rest(t!("mail-from-header")),
        Col::new(t!("mail-posted-header"), 90.).right(),
        Col::new(t!("mail-size-header"), 90.).right(),
        Col::new(t!("mail-status-header"), 80.),
    ];
    Grid::new("messages", &columns).show(ui, list.len(), |r, c, ui| {
        let Some(m) = list.iter().rev().nth(r) else { return };
        let text = |ui: &egui::Ui, s: String| if m.known { egui::RichText::new(s) } else { widgets::strong(ui, s) };
        match c {
            0 => drop(ui.label(m.index.to_string())),
            1 => drop(ui.label(text(ui, m.originator.clone())).on_hover_text(&m.originator)),
            2 => drop(ui.label(kit::when(m.posted)).on_hover_text(kit::stamp(m.posted))),
            3 => drop(ui.label(kit::bytes(m.bytes as f64))),
            _ if m.known => drop(ui.label(egui::RichText::new(t!("mail-status-read")).color(style::secondary(ui.visuals())))),
            _ => drop(ui.label(widgets::strong(ui, t!("mail-is-new")))),
        }
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(name) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("mail-add-mailbox-title"), &mut open).show(ctx, |ui| {
        widgets::form(ui, "mbox", |ui| widgets::row(ui, &t!("mail-user-label"), |ui| entries::field(ui, here, name, 260., Takes::One(Tab::Users))));
        match widgets::dialog_buttons(ui, &t!("mail-add-button"), !name.trim().is_empty(), false) {
            Some(true) => {
                here.change(t!("mail-added-mailbox", name = name.trim()), "mail.mailbox.add", json!({"name": name.trim()}));
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.adding = None;
    }
}
