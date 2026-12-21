//! The Print Service: the printers, with the chosen one's switches and
//! settings beside its queue and history, and the fonts installed on it.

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Queue,
    Fonts,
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
    tab: Tab,
    font_filter: String,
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
    super::services::header(ui, here, "PS", &t!("print-title"), "", |ui, here| {
        if here.button(ui, "print.printer.add", &t!("print-add-printer")) {
            st.dialog = Dialog::AddPrinter { name: String::new() };
        }
    });
    let chosen = printers.iter().find(|p| Some(&p.name) == st.printer.as_ref()).cloned();
    let Some(p) = chosen else {
        widgets::card(ui, &t!("print-no-printers"), |ui| widgets::hint(ui, &t!("print-no-printers-hint")));
        dialogs(ui.ctx(), here, st);
        return;
    };
    if st.fonts_of.as_ref() != Some(&p.name) {
        st.fonts = Fetch::default();
        st.fonts_of = Some(p.name.clone());
    }
    if here.allowed("print.fonts") == Allowed::Yes {
        st.fonts.keep_fresh(here.conn, "print.fonts", json!({"printer": p.name}), Duration::from_secs(15));
    }
    let fonts = st.fonts.ok().map(Vec::len);
    figures(ui, here, st, &printers, fonts);
    let (queue_tab, fonts_tab) = (t!("print-tab-printers"), fonts.map_or_else(|| t!("print-fonts"), |n| t!("print-tab-fonts", count = n)));
    kit::tabs(ui, &[(Tab::Queue, queue_tab.as_str()), (Tab::Fonts, fonts_tab.as_str())], &mut st.tab);
    match st.tab {
        Tab::Queue => kit::split(ui, 0.3, |ui, side| match side {
            kit::Side::Left => {
                egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                    printer_list(ui, st, &printers);
                    settings(ui, here, st, &p);
                });
            }
            kit::Side::Right => queue(ui, here, st, &p.name),
        }),
        Tab::Fonts => fonts_card(ui, here, st, &printers, &p.name),
    }
    dialogs(ui.ctx(), here, st);
}

fn figures(ui: &mut egui::Ui, here: &Here, st: &mut State, printers: &[Printer], fonts: Option<usize>) {
    let stopped = printers.iter().filter(|p| !p.printing.started() || !p.queuing.started()).count();
    let pending: u64 = printers.iter().map(|p| p.pending).sum();
    let printed: Vec<f64> = here.snap.metrics.iter().filter(|(k, _)| k.starts_with("print.") && k.ends_with(".Documents Printed.sinceStart")).map(|(_, v)| *v).collect();
    let items = [
        kit::Figure::new(t!("print-printers"), printers.len().to_string())
            .note(if stopped > 0 { t!("print-printers-stopped", count = stopped) } else { String::new() })
            .color((stopped > 0).then(|| style::amber(ui.visuals()))),
        kit::Figure::new(t!("print-queued"), kit::count(pending as f64)),
        kit::Figure::new(t!("print-printed"), if printed.is_empty() { "—".into() } else { kit::count(printed.iter().sum()) }),
        kit::Figure::new(t!("print-fonts"), fonts.map_or_else(|| "—".into(), |n| kit::count(n as f64))).opens(),
    ];
    if kit::figures(ui, &items).is_some() {
        st.tab = Tab::Fonts;
    }
}

/// A printer's lamp: green when it queues and prints, amber when one of
/// them is stopped, hollow when both are.
fn printer_lamp(v: &egui::Visuals, p: &Printer) -> Option<egui::Color32> {
    match (&p.queuing, &p.printing) {
        (Switch::Started, Switch::Started) => Some(style::ok(v)),
        (Switch::Stopped { .. }, Switch::Stopped { .. }) => None,
        (Switch::Started, Switch::Stopped { .. }) | (Switch::Stopped { .. }, Switch::Started) => Some(style::amber(v)),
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

fn printer_list(ui: &mut egui::Ui, st: &mut State, printers: &[Printer]) {
    widgets::card(ui, &t!("print-printers"), |ui| {
        for p in printers {
            let sel = Some(&p.name) == st.printer.as_ref();
            let lamp = printer_lamp(ui.visuals(), p);
            let name = p.name.split(':').next().unwrap_or(&p.name);
            if kit::two_line_row(ui, sel, lamp, name, &t!("print-documents-waiting", count = p.pending)).clicked() {
                st.printer = Some(p.name.clone());
            }
        }
    });
}

/// One of a printer's two switches; stopping asks why.
fn switch_row(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer, printing: bool) {
    let (key, label, s) = if printing { ("printing", t!("print-row-printing"), &p.printing) } else { ("queuing", t!("print-row-queuing"), &p.queuing) };
    widgets::row(ui, &label, |ui| {
        if kit::switch(ui, s.started(), here.may("print.printer.set")).clicked() {
            if s.started() {
                st.dialog = Dialog::Stop { printer: p.name.clone(), what: key, reason: String::new() };
            } else {
                let done = if printing { t!("print-started-printing", name = p.name) } else { t!("print-started-queuing", name = p.name) };
                here.change(done, "print.printer.set", json!({"name": p.name, key: "start"}));
            }
        }
        if let Switch::Stopped { by, reason } = s {
            let why = if reason.is_empty() { t!("print-switch-stopped-by", by = by) } else { t!("print-switch-stopped-by-because", by = by, reason = reason) };
            ui.add(egui::Label::new(RichText::new(&why).color(style::warn(ui.visuals()))).truncate()).on_hover_text(why);
        }
    });
}

/// A choice of one of `items`, each a code with its label; the one picked,
/// if it is another.
fn choice<T: Clone + PartialEq>(ui: &mut egui::Ui, id: &str, current: &T, items: Vec<T>, label: impl Fn(&T) -> String) -> Option<T> {
    let mut picked = current.clone();
    let width = ui.available_width().min(200.);
    egui::ComboBox::from_id_salt(id).selected_text(label(current)).width(width).truncate().show_ui(ui, |ui| {
        for x in items {
            let text = label(&x);
            ui.selectable_value(&mut picked, x, text);
        }
    });
    (picked != *current).then_some(picked)
}

/// The chosen printer's settings; the codes and names sent to the server
/// stay as they are, only their labels are translated.
fn settings(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer) {
    let codes = |list: &[&str]| list.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    widgets::card(ui, p.name.split(':').next().unwrap_or(&p.name), |ui| {
        widgets::form(ui, "printer", |ui| {
            switch_row(ui, here, st, p, false);
            switch_row(ui, here, st, p, true);
            let can = here.may("print.printer.set");
            widgets::row(ui, &t!("print-row-paper"), |ui| {
                ui.add_enabled_ui(can, |ui| {
                    if let Some(x) = choice(ui, "paper", &p.paper, codes(&["Letter", "Legal", "A4"]), |x| paper_label(x)) {
                        here.change(t!("print-set-paper", name = p.name, paper = paper_label(&x)), "print.printer.set", json!({"name": p.name, "paper": x}));
                    }
                });
            });
            widgets::row(ui, &t!("print-row-printer"), |ui| {
                let label = |code: &String| crate::model::PRINTER_MODELS.iter().find(|(c, _)| c == code).map_or(code.clone(), |(_, t)| crate::i18n::text(t, None));
                ui.add_enabled_ui(can, |ui| {
                    if let Some(x) = choice(ui, "model", &p.model, crate::model::PRINTER_MODELS.iter().map(|(c, _)| (*c).to_string()).collect(), label) {
                        here.change(t!("print-set-model", name = p.name, model = label(&x)), "print.printer.set", json!({"name": p.name, "model": x}));
                    }
                });
            });
            widgets::row(ui, &t!("print-row-substitution"), |ui| {
                ui.add_enabled_ui(can, |ui| {
                    if let Some(x) = choice(ui, "substitution", &p.substitution, codes(&["Modern", "Classic"]), |x| substitution_label(x)) {
                        here.change(t!("print-set-substitution", name = p.name, fonts = substitution_label(&x)), "print.printer.set", json!({"name": p.name, "substitution": x}));
                    }
                });
            });
            // The PS Executive's Set Banner: before every copy, before every
            // set of copies, or none.  A server too old to say shows none.
            if let Some(banner) = &p.banner {
                widgets::row(ui, &t!("print-row-banner"), |ui| {
                    ui.add_enabled_ui(can, |ui| {
                        if let Some(x) = choice(ui, "banner", banner, codes(&["copy", "set", "none"]), |x| banner_label(x)) {
                            here.change(t!("print-set-banner", name = p.name, banner = banner_label(&x)), "print.printer.set", json!({"name": p.name, "banner": x}));
                        }
                    });
                });
            }
            // Kept by the manager, not the server: what this computer does
            // with each document the printer finishes.
            widgets::row(ui, &t!("print-row-default-action"), |ui| {
                let a = here.printer_actions.get(&p.name).copied().unwrap_or_default();
                let picked = ui.scope(|ui| choice(ui, "action", &a, PrinterAction::ALL.to_vec(), |a| action_label(*a)));
                picked.response.on_hover_text(t!("print-default-action-hint"));
                match picked.inner {
                    Some(PrinterAction::None) => drop(here.printer_actions.remove(&p.name)),
                    Some(a) => drop(here.printer_actions.insert(p.name.clone(), a)),
                    None => {}
                }
            });
        });
        ui.add_space(4.);
        if here.button(ui, "print.printer.delete", &t!("print-delete-printer")) {
            let name = &p.name;
            here.confirm(&t!("print-delete-printer-title"), t!("print-delete-printer-text", name = name), &t!("print-delete-printer-button"), true, t!("print-deleted-printer", name = name), vec![("print.printer.delete", json!({"name": name}))]);
        }
    });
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
        let clicked = kit::table(ui, "jobs", &headers, Some(&mut st.sort), rows.len(), selected, (ui.available_height() - 60.).max(160.), |r, c, ui| {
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
fn fonts_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, printers: &[Printer], printer: &str) {
    widgets::card(ui, "", |ui| {
        match here.allowed("print.fonts") {
            Allowed::Yes => {}
            other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, kit::Subject::Fonts, other),
        }
        ui.horizontal(|ui| {
            if printers.len() > 1 {
                let short = |n: &String| n.split(':').next().unwrap_or(n).to_string();
                if let Some(other) = choice(ui, "fonts-of", &printer.to_string(), printers.iter().map(|p| p.name.clone()).collect(), short) {
                    st.printer = Some(other);
                }
            }
            kit::filter(ui, &mut st.font_filter, &t!("print-font-filter"), 220.);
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
        ui.add_space(4.);
        let Some(all) = st.fonts.show(ui) else { return };
        let list: Vec<&Font> = all.iter().filter(|f| kit::matches(&st.font_filter, &f.name)).collect();
        if list.is_empty() {
            widgets::hint(ui, &if all.is_empty() { t!("print-no-fonts") } else { t!("print-no-font-matches") });
            return;
        }
        let (font, size) = (t!("print-col-font"), t!("print-col-size"));
        kit::table(ui, "fonts", &[font.as_str(), size.as_str()], None, list.len(), None, (ui.available_height() - 24.).max(160.), |r, c, ui| {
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
