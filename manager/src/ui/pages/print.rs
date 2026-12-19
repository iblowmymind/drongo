//! The Print Service: each printer's queuing and printing switches,
//! paper and font substitution, its queue and its history.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::model::{Job, Printer, Switch};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    Queue,
    History,
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Stop { printer: String, what: &'static str, reason: String },
}

#[derive(Default)]
pub struct State {
    printer: Option<String>,
    shown: Shown,
    jobs: Fetch<Vec<Job>>,
    asked: Option<(String, Shown)>,
    selected: Option<i64>,
    sort: Sort,
    filter: String,
    dialog: Dialog,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(printers) = here.snap.printers.clone() else {
        kit::header(ui, "Print Service", "", |_| {});
        kit::unavailable(ui, "printers", here.allowed("print.printers"));
        return;
    };
    if st.printer.as_ref().is_none_or(|p| !printers.iter().any(|x| &x.name == p)) {
        st.printer = printers.first().map(|p| p.name.clone());
    }
    let pending: u64 = printers.iter().map(|p| p.pending).sum();
    kit::header(ui, "Print Service", &format!("{} printer{} · {pending} waiting · Interpress to PDF", printers.len(), kit::plural(printers.len())), |_| {});
    widgets::page(ui, |ui| {
        let cols = printers.len().clamp(1, 3);
        for row in printers.chunks(cols) {
            ui.columns(cols, |c| {
                for (ui, p) in c.iter_mut().zip(row) {
                    printer_card(ui, here, st, p);
                }
            });
        }
        if let Some(name) = st.printer.clone() {
            queue(ui, here, st, &name);
        }
    });
    dialogs(ui.ctx(), here, st);
}

fn switch_text(ui: &mut egui::Ui, s: &Switch) {
    match s {
        Switch::Started => {
            ui.label(RichText::new("Started").color(style::ok(ui.visuals())));
        }
        Switch::Stopped { by, reason } => {
            let why = if reason.is_empty() { format!("Stopped by {by}") } else { format!("Stopped by {by}: {reason}") };
            ui.label(RichText::new(why).color(style::warn(ui.visuals())));
        }
    }
}

fn printer_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer) {
    let sel = st.printer.as_deref() == Some(p.name.as_str());
    let v = ui.visuals().clone();
    let mut frame = style::group_frame(&v);
    if sel {
        frame = frame.stroke(egui::Stroke::new(1.5, style::accent(&v)));
    }
    let r = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let lamp = match (&p.queuing, &p.printing) {
                (Switch::Started, Switch::Started) => Some(style::ok(&v)),
                (Switch::Stopped { .. }, Switch::Stopped { .. }) => None,
                (Switch::Started, Switch::Stopped { .. }) | (Switch::Stopped { .. }, Switch::Started) => Some(style::amber(&v)),
            };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
            widgets::lamp(ui.painter(), rect.center(), lamp, style::secondary(&v));
            widgets::title_label(ui, p.name.split(':').next().unwrap_or(&p.name));
        });
        widgets::form(ui, &format!("printer-{}", p.name), |ui| {
            widgets::row(ui, "Queuing", |ui| switch_text(ui, &p.queuing));
            widgets::row(ui, "Printing", |ui| switch_text(ui, &p.printing));
            widgets::row(ui, "Waiting", |ui| ui.label(format!("{} document{}", p.pending, kit::plural(usize::try_from(p.pending).unwrap_or(0)))));
            widgets::row(ui, "Paper", |ui| {
                let mut paper = p.paper.clone();
                egui::ComboBox::from_id_salt(("paper", &p.name)).selected_text(&paper).show_ui(ui, |ui| {
                    for x in ["Letter", "Legal", "A4"] {
                        ui.selectable_value(&mut paper, x.to_string(), x);
                    }
                });
                if paper != p.paper && here.may("print.printer.set") {
                    here.change(format!("Set {} to {paper} paper", p.name), "print.printer.set", json!({"name": p.name, "paper": paper}));
                }
            });
            widgets::row(ui, "Font substitution", |ui| {
                let mut f = p.substitution.clone();
                egui::ComboBox::from_id_salt(("subst", &p.name)).selected_text(&f).show_ui(ui, |ui| {
                    for x in ["Modern", "Classic"] {
                        ui.selectable_value(&mut f, x.to_string(), x);
                    }
                });
                if f != p.substitution && here.may("print.printer.set") {
                    here.change(format!("Set {} to {f} fonts", p.name), "print.printer.set", json!({"name": p.name, "substitution": f}));
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (what, key, s) in [("Printing", "printing", &p.printing), ("Queuing", "queuing", &p.queuing)] {
                if s.started() {
                    if here.button(ui, "print.printer.set", &format!("Stop {what}…")) {
                        st.dialog = Dialog::Stop { printer: p.name.clone(), what: key, reason: String::new() };
                    }
                } else if here.button(ui, "print.printer.set", &format!("Start {what}")) {
                    here.change(format!("Started {} on {}", what.to_lowercase(), p.name), "print.printer.set", json!({"name": p.name, key: "start"}));
                }
            }
        });
    });
    if r.response.interact(egui::Sense::click()).clicked() {
        st.printer = Some(p.name.clone());
    }
    ui.add_space(style::PAD - ui.spacing().item_spacing.y);
}

fn queue(ui: &mut egui::Ui, here: &mut Here, st: &mut State, printer: &str) {
    let key = (printer.to_string(), st.shown);
    if st.asked.as_ref() != Some(&key) {
        st.jobs = Fetch::default();
        st.asked = Some(key);
        st.selected = None;
    }
    st.jobs.keep_fresh(here.conn, "print.jobs", json!({"printer": printer, "done": st.shown == Shown::History}), Duration::from_secs(4));
    widgets::card(ui, &format!("Documents on {}", printer.split(':').next().unwrap_or(printer)), |ui| {
        ui.horizontal(|ui| {
            kit::tabs(ui, &[(Shown::Queue, "Queue"), (Shown::History, "History")], &mut st.shown);
            kit::filter(ui, &mut st.filter, "Filter by document or sender", 220.);
            if st.jobs.loading() {
                ui.spinner();
            }
        });
        let Some(jobs) = st.jobs.show(ui).cloned() else { return };
        let mut rows: Vec<&Job> = jobs.iter().filter(|j| kit::matches(&st.filter, &format!("{} {} {}", j.name, j.sender, j.id))).collect();
        st.sort.apply(&mut rows, |j, c| match c {
            0 => kit::SortKey::Number(j.id as f64),
            1 => kit::text_key(&j.name),
            2 => kit::text_key(&j.sender),
            3 => kit::text_key(j.status.text()),
            4 => kit::SortKey::Number(f64::from(j.pages)),
            _ => kit::SortKey::Number(j.submitted as f64),
        });
        if rows.is_empty() {
            widgets::hint(ui, if st.shown == Shown::Queue { "Nothing is waiting." } else { "No documents printed yet." });
            return;
        }
        let now = here.snap.info.now;
        let selected = rows.iter().position(|j| Some(j.id) == st.selected);
        let clicked = kit::table(ui, "jobs", &["#", "Document", "Sender", "Status", "Pages", "Copies", "Submitted"], Some(&mut st.sort), rows.len(), selected, 320., |r, c, ui| {
            let Some(j) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(j.id.to_string())),
                1 => drop(ui.label(&j.name)),
                2 => drop(ui.label(j.sender.split(':').next().unwrap_or(&j.sender)).on_hover_text(&j.sender)),
                3 => {
                    let color = if j.status.pending() { style::ok(ui.visuals()) } else { style::secondary(ui.visuals()) };
                    let r = ui.label(RichText::new(j.status.text()).color(color));
                    if !j.message.is_empty() {
                        r.on_hover_text(&j.message);
                    }
                }
                4 => drop(ui.label(j.pages.to_string())),
                5 => drop(ui.label(j.copies.to_string())),
                _ => drop(ui.label(kit::ago(j.submitted, now)).on_hover_text(kit::stamp(j.submitted))),
            }
        });
        if let Some(j) = clicked.and_then(|r| rows.get(r)) {
            st.selected = Some(j.id);
        }
        ui.horizontal(|ui| {
            let job = rows.iter().find(|j| Some(j.id) == st.selected).copied();
            if let Some(j) = job {
                if j.status.pending() && here.primary(ui, "print.cancel", "Cancel Document", true) {
                    here.confirm("Cancel Document", format!("Cancel document {} ({}) from {}?", j.id, j.name, j.sender), "Cancel Document", true, format!("Canceled document {}", j.id), vec![("print.cancel", json!({"id": j.id}))]);
                }
                if !j.message.is_empty() {
                    widgets::quiet(ui, &j.message);
                }
            }
            if ui.button("Copy as CSV").clicked() {
                let r: Vec<Vec<String>> = rows.iter().map(|j| vec![j.id.to_string(), j.name.clone(), j.sender.clone(), j.status.text().into(), j.pages.to_string(), j.copies.to_string(), kit::stamp(j.submitted)]).collect();
                ui.ctx().copy_text(kit::csv(&["Id", "Document", "Sender", "Status", "Pages", "Copies", "Submitted (UTC)"], &r));
            }
        });
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    if let Dialog::Stop { printer, what, reason } = &mut st.dialog {
        let title = if *what == "printing" { "Stop Printing" } else { "Stop Queuing" };
        widgets::dialog(title, &mut open).show(ctx, |ui| {
            widgets::hint(ui, if *what == "printing" { "Documents keep queuing but none print until printing starts again." } else { "New documents are refused until queuing starts again; those queued still print." });
            widgets::form(ui, "stop", |ui| widgets::row(ui, "Reason", |ui| ui.add(widgets::text_edit(reason).hint_text("shown to users and operators").desired_width(260.))));
            match widgets::dialog_buttons(ui, "Stop", true, true) {
                Some(true) => {
                    here.change(format!("Stopped {what} on {printer}"), "print.printer.set", json!({"name": printer, *what: "stop", "reason": reason.trim()}));
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
        });
    }
    if close || !open {
        st.dialog = Dialog::None;
    }
}
