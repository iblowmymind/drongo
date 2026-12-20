//! The Print Service: each printer's queuing and printing switches,
//! paper and font substitution, its queue and its history.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use super::super::autoprint;
use crate::model::{Font, Job, Pdf, Printer, Switch};
use crate::saved::PrinterAction;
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
    AddPrinter { name: String },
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
    fonts: Fetch<Vec<Font>>,
    fonts_of: Option<String>,
    installing: kit::Batch,
    pdf: Fetch<Pdf>,
    /// What the PDF being fetched is for.
    pdf_use: PdfUse,
    /// What became of the last PDF fetched, or why it failed.
    saved: Option<Result<String, String>>,
}

/// What a document's PDF is fetched for: saved in Downloads, printed on
/// this computer's default printer, or printed through the print dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PdfUse {
    #[default]
    Save,
    Print,
    Dialog,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(printers) = here.snap.printers.clone() else {
        super::services::header(ui, here, "PS", &t!("print-title"), "", |_, _| {});
        kit::unavailable(ui, kit::Subject::Printers, here.allowed("print.printers"));
        return;
    };
    if st.printer.as_ref().is_none_or(|p| !printers.iter().any(|x| &x.name == p)) {
        st.printer = printers.first().map(|p| p.name.clone());
    }
    let pending: u64 = printers.iter().map(|p| p.pending).sum();
    super::services::header(ui, here, "PS", &t!("print-title"), &if pending > 0 { t!("print-header-waiting", count = pending) } else { String::new() }, |ui, here| {
        if here.button(ui, "print.printer.add", &t!("print-add-printer")) {
            st.dialog = Dialog::AddPrinter { name: String::new() };
        }
    });
    widgets::page(ui, |ui| {
        if printers.is_empty() {
            widgets::card(ui, &t!("print-no-printers"), |ui| {
                widgets::hint(ui, &t!("print-no-printers-hint"));
            });
            return;
        }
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
            fonts(ui, here, st, &name);
        }
    });
    dialogs(ui.ctx(), here, st);
}

fn switch_text(ui: &mut egui::Ui, s: &Switch) {
    match s {
        Switch::Started => {
            ui.label(RichText::new(t!("print-switch-started")).color(style::ok(ui.visuals())));
        }
        Switch::Stopped { by, reason } => {
            let why = if reason.is_empty() { t!("print-switch-stopped-by", by = by) } else { t!("print-switch-stopped-by-because", by = by, reason = reason) };
            ui.label(RichText::new(why).color(style::warn(ui.visuals())));
        }
    }
}

/// A paper size's label; the name sent to the server stays English.
fn paper_label(paper: &str) -> String {
    match paper {
        "Letter" => t!("print-paper-letter"),
        "Legal" => t!("print-paper-legal"),
        "A4" => t!("print-paper-a4"),
        other => other.to_string(),
    }
}

/// A default printer action's label.
fn action_label(a: PrinterAction) -> String {
    match a {
        PrinterAction::Print => t!("print-action-print"),
        PrinterAction::Dialog => t!("print-action-dialog"),
        PrinterAction::None => t!("print-action-none"),
    }
}

/// A font substitution's label; the name sent to the server stays English.
fn substitution_label(substitution: &str) -> String {
    match substitution {
        "Modern" => t!("print-substitution-modern"),
        "Classic" => t!("print-substitution-classic"),
        other => other.to_string(),
    }
}

/// A banner setting's label; the code sent to the server stays as it is.
fn banner_label(code: &str) -> String {
    match code {
        "copy" => t!("print-banner-copy"),
        "none" => t!("print-banner-none"),
        _ => t!("print-banner-set"),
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let allowed = here.allowed("print.printer.delete");
                let r = ui.add_enabled(allowed == Allowed::Yes, egui::Button::new("−").min_size(egui::vec2(style::CONTROL, style::CONTROL)));
                let r = if allowed == Allowed::Yes { r.on_hover_text(t!("print-delete-printer-tip")) } else { r.on_disabled_hover_text(t!("print-delete-printer-not-allowed")) };
                if r.clicked() {
                    let name = &p.name;
                    here.confirm(&t!("print-delete-printer-title"), t!("print-delete-printer-text", name = name), &t!("print-delete-printer-button"), true, t!("print-deleted-printer", name = name), vec![("print.printer.delete", json!({"name": name}))]);
                }
            });
        });
        widgets::form(ui, &format!("printer-{}", p.name), |ui| {
            widgets::row(ui, &t!("print-row-queuing"), |ui| switch_text(ui, &p.queuing));
            widgets::row(ui, &t!("print-row-printing"), |ui| switch_text(ui, &p.printing));
            widgets::row(ui, &t!("print-row-waiting"), |ui| ui.label(t!("print-documents-waiting", count = p.pending)));
            widgets::row(ui, &t!("print-row-paper"), |ui| {
                let mut paper = p.paper.clone();
                // The paper's name is sent as it is; only its label is shown.
                egui::ComboBox::from_id_salt(("paper", &p.name)).selected_text(paper_label(&paper)).show_ui(ui, |ui| {
                    for x in ["Letter", "Legal", "A4"] {
                        ui.selectable_value(&mut paper, x.to_string(), paper_label(x));
                    }
                });
                if paper != p.paper && here.may("print.printer.set") {
                    here.change(t!("print-set-paper", name = p.name, paper = paper_label(&paper)), "print.printer.set", json!({"name": p.name, "paper": paper}));
                }
            });
            widgets::row(ui, &t!("print-row-printer"), |ui| {
                let mut m = p.model.clone();
                let label = |code: &str| crate::model::PRINTER_MODELS.iter().find(|(c, _)| *c == code).map_or(code.to_string(), |(_, t)| crate::i18n::text(t, None));
                egui::ComboBox::from_id_salt(("model", &p.name)).selected_text(label(&m)).show_ui(ui, |ui| {
                    for (code, text) in crate::model::PRINTER_MODELS {
                        ui.selectable_value(&mut m, code.to_string(), crate::i18n::text(text, None));
                    }
                });
                if m != p.model && here.may("print.printer.set") {
                    here.change(t!("print-set-model", name = p.name, model = label(&m)), "print.printer.set", json!({"name": p.name, "model": m}));
                }
            });
            widgets::row(ui, &t!("print-row-substitution"), |ui| {
                let mut f = p.substitution.clone();
                // The substitution's name is sent as it is; only its label is shown.
                egui::ComboBox::from_id_salt(("subst", &p.name)).selected_text(substitution_label(&f)).show_ui(ui, |ui| {
                    for x in ["Modern", "Classic"] {
                        ui.selectable_value(&mut f, x.to_string(), substitution_label(x));
                    }
                });
                if f != p.substitution && here.may("print.printer.set") {
                    here.change(t!("print-set-substitution", name = p.name, fonts = substitution_label(&f)), "print.printer.set", json!({"name": p.name, "substitution": f}));
                }
            });
            // The PS Executive's Set Banner: before every copy, before every
            // set of copies, or none.  A server too old to say shows none.
            if let Some(banner) = &p.banner {
                widgets::row(ui, &t!("print-row-banner"), |ui| {
                    let mut b = banner.clone();
                    egui::ComboBox::from_id_salt(("banner", &p.name)).selected_text(banner_label(&b)).show_ui(ui, |ui| {
                        for x in ["copy", "set", "none"] {
                            ui.selectable_value(&mut b, x.to_string(), banner_label(x));
                        }
                    });
                    if &b != banner && here.may("print.printer.set") {
                        here.change(t!("print-set-banner", name = p.name, banner = banner_label(&b)), "print.printer.set", json!({"name": p.name, "banner": b}));
                    }
                });
            }
            // Kept by the manager, not the server: what this computer does
            // with each document the printer finishes.
            widgets::row(ui, &t!("print-row-default-action"), |ui| {
                let mut a = here.printer_actions.get(&p.name).copied().unwrap_or_default();
                egui::ComboBox::from_id_salt(("action", &p.name)).selected_text(action_label(a)).show_ui(ui, |ui| {
                    for x in PrinterAction::ALL {
                        ui.selectable_value(&mut a, x, action_label(x));
                    }
                })
                .response
                .on_hover_text(t!("print-default-action-hint"));
                if a == PrinterAction::None {
                    here.printer_actions.remove(&p.name);
                } else {
                    here.printer_actions.insert(p.name.clone(), a);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (key, s) in [("printing", &p.printing), ("queuing", &p.queuing)] {
                let printing = key == "printing";
                if s.started() {
                    let stop = if printing { t!("print-stop-printing-button") } else { t!("print-stop-queuing-button") };
                    if here.button(ui, "print.printer.set", &stop) {
                        st.dialog = Dialog::Stop { printer: p.name.clone(), what: key, reason: String::new() };
                    }
                } else if here.button(ui, "print.printer.set", &if printing { t!("print-start-printing") } else { t!("print-start-queuing") }) {
                    let done = if printing { t!("print-started-printing", name = p.name) } else { t!("print-started-queuing", name = p.name) };
                    here.change(done, "print.printer.set", json!({"name": p.name, key: "start"}));
                }
            }
        });
    });
    if kit::clicked_in(ui, &r.response) {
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
    widgets::card(ui, &t!("print-documents-on", printer = printer.split(':').next().unwrap_or(printer)), |ui| {
        ui.horizontal(|ui| {
            let (queue, history) = (t!("print-tab-queue"), t!("print-tab-history"));
            kit::tabs(ui, &[(Shown::Queue, queue.as_str()), (Shown::History, history.as_str())], &mut st.shown);
            kit::filter(ui, &mut st.filter, &t!("print-filter-hint"), 220.);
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
            3 => kit::text_key(&j.status.text()),
            4 => kit::SortKey::Number(f64::from(j.pages)),
            _ => kit::SortKey::Number(j.submitted as f64),
        });
        if rows.is_empty() {
            widgets::hint(ui, &if st.shown == Shown::Queue { t!("print-queue-empty") } else { t!("print-history-empty") });
            return;
        }
        let now = here.snap.info.now;
        let selected = rows.iter().position(|j| Some(j.id) == st.selected);
        let headers = [t!("print-col-number"), t!("print-col-document"), t!("print-col-sender"), t!("print-col-status"), t!("print-col-pages"), t!("print-col-copies"), t!("print-col-submitted")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "jobs", &headers, Some(&mut st.sort), rows.len(), selected, 320., |r, c, ui| {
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
                if j.status.pending() && here.primary(ui, "print.cancel", &t!("print-cancel-document"), true) {
                    here.confirm(&t!("print-cancel-document"), t!("print-cancel-document-text", id = j.id, name = j.name, sender = j.sender), &t!("print-cancel-document"), true, t!("print-canceled-document", id = j.id), vec![("print.cancel", json!({"id": j.id}))]);
                }
                if !j.status.pending() {
                    for (with, text) in [(PdfUse::Save, t!("print-save-pdf")), (PdfUse::Print, t!("print-print")), (PdfUse::Dialog, t!("print-print-dialog"))] {
                        if here.button(ui, "print.document.pdf", &text) {
                            st.pdf.request(here.conn, "print.document.pdf", json!({"id": j.id}));
                            st.pdf_use = with;
                            st.saved = None;
                        }
                    }
                }
                if !j.message.is_empty() {
                    widgets::quiet(ui, &j.message);
                }
            }
        });
        if st.pdf.poll(here.conn) {
            st.saved = st.pdf.value.take().map(|r| {
                r.and_then(|p| match st.pdf_use {
                    PdfUse::Save => kit::save_pdf(&p.name, &p.pdf).map(|path| path.map(|path| t!("print-saved-pdf", path = path.display().to_string())).unwrap_or_default()),
                    PdfUse::Print => autoprint::print_pdf(&p, false),
                    PdfUse::Dialog => autoprint::print_pdf(&p, true),
                })
            });
            // A cancelled Save As dialog leaves nothing to say.
            if matches!(&st.saved, Some(Ok(done)) if done.is_empty()) {
                st.saved = None;
            }
        }
        if st.pdf.loading() {
            ui.horizontal(|ui| {
                ui.spinner();
                widgets::quiet(ui, t!("print-fetching-pdf"));
            });
        }
        match &st.saved {
            Some(Ok(done)) => drop(widgets::quiet(ui, done.as_str())),
            Some(Err(e)) => widgets::warning(ui, e),
            None => {}
        }
    });
}

/// The Interpress fonts installed on a printer.
fn fonts(ui: &mut egui::Ui, here: &mut Here, st: &mut State, printer: &str) {
    widgets::card(ui, &t!("print-fonts-title"), |ui| {
        match here.allowed("print.fonts") {
            crate::fleet::Allowed::Yes => {}
            other @ (crate::fleet::Allowed::Scope(_) | crate::fleet::Allowed::Missing | crate::fleet::Allowed::Unknown) => return kit::unavailable(ui, kit::Subject::Fonts, other),
        }
        if st.fonts_of.as_deref() != Some(printer) {
            st.fonts = Fetch::default();
            st.fonts_of = Some(printer.to_string());
        }
        st.fonts.keep_fresh(here.conn, "print.fonts", json!({"printer": printer}), Duration::from_secs(15));
        ui.horizontal(|ui| {
            let files = if here.button(ui, "print.font.install", &t!("print-install-fonts")) {
                kit::pick_files(&t!("print-install-fonts-title"))
            } else if here.button(ui, "print.font.install", &t!("print-install-font-folder")) {
                kit::pick_folder_files(&t!("print-install-font-folder-title"))
            } else {
                Vec::new()
            };
            if !files.is_empty() {
                // The server names each font from the name inside an
                // NSInterop file, or else from the file's name.
                let jobs = files
                    .into_iter()
                    .map(|f| {
                        let name = kit::file_name(&f);
                        kit::Job { label: name.clone(), method: "print.font.install", params: json!({"printer": printer, "name": name}), file: Some(f) }
                    })
                    .collect();
                st.installing = kit::Batch::new(&t!("print-installing-fonts"), jobs);
            }
        });
        if st.installing.pump(here.conn) {
            st.fonts.request(here.conn, "print.fonts", json!({"printer": printer}));
        }
        let n = st.installing.succeeded();
        if st.installing.show(ui, &t!("print-installed-fonts", count = n)) {
            st.installing = kit::Batch::default();
        }
        let Some(list) = st.fonts.show(ui) else { return };
        if list.is_empty() {
            widgets::hint(ui, &t!("print-no-fonts"));
            return;
        }
        let (font, size) = (t!("print-col-font"), t!("print-col-size"));
        kit::table(ui, "fonts", &[font.as_str(), size.as_str()], None, list.len(), None, 200., |r, c, ui| {
            let Some(f) = list.get(r) else { return };
            match c {
                0 => drop(ui.label(&f.name)),
                _ => drop(ui.label(kit::bytes(f.bytes as f64))),
            }
        });
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    if let Dialog::AddPrinter { name } = &mut st.dialog {
        let title = t!("print-add-printer-title");
        widgets::dialog(&title, &mut open).show(ctx, |ui| {
            widgets::form(ui, "add-printer", |ui| widgets::row(ui, &t!("print-add-printer-name"), |ui| ui.add(widgets::text_edit(name).hint_text(t!("print-add-printer-name-hint")).desired_width(260.))));
            match widgets::dialog_buttons(ui, &t!("print-add-printer-button"), !name.trim().is_empty(), false) {
                Some(true) => {
                    here.change(t!("print-added-printer", name = name.trim()), "print.printer.add", json!({"name": name.trim()}));
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
        });
    }

    if let Dialog::Stop { printer, what, reason } = &mut st.dialog {
        let printing = *what == "printing";
        let title = if printing { t!("print-stop-printing-title") } else { t!("print-stop-queuing-title") };
        widgets::dialog(&title, &mut open).show(ctx, |ui| {
            widgets::hint(ui, &if printing { t!("print-stop-printing-hint") } else { t!("print-stop-queuing-hint") });
            widgets::form(ui, "stop", |ui| widgets::row(ui, &t!("print-stop-reason"), |ui| ui.add(widgets::text_edit(reason).hint_text(t!("print-stop-reason-hint")).desired_width(260.))));
            match widgets::dialog_buttons(ui, &t!("print-stop-button"), true, true) {
                Some(true) => {
                    let done = if printing { t!("print-stopped-printing", name = printer.as_str()) } else { t!("print-stopped-queuing", name = printer.as_str()) };
                    here.change(done, "print.printer.set", json!({"name": printer, *what: "stop", "reason": reason.trim()}));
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
