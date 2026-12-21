//! The Print Service: the printers with what starts and stops each, and
//! below them the chosen one's queue, history, fonts and settings.

use super::super::autoprint;
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{Font, Job, JobStatus, Pdf, Printer, Switch};
use crate::saved::PrinterAction;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Queue,
    History,
    Fonts,
    Settings,
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Stop { printer: String, what: Work, reason: String },
    AddPrinter { name: String },
}

/// What a printer does that can be stopped on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Printing,
    Queuing,
}

impl Work {
    /// Its name in `print.printer.set`.
    fn api(self) -> &'static str {
        match self {
            Work::Printing => "printing",
            Work::Queuing => "queuing",
        }
    }

    fn of(self, p: &Printer) -> &Switch {
        match self {
            Work::Printing => &p.printing,
            Work::Queuing => &p.queuing,
        }
    }
}

#[derive(Default)]
pub struct State {
    printer: Option<String>,
    printer_sort: Sort,
    tab: Tab,
    font_filter: String,
    /// The documents waiting and those done, of `jobs_of`.
    queue: Fetch<Vec<Job>>,
    history: Fetch<Vec<Job>>,
    jobs_of: Option<String>,
    selected: Option<i64>,
    /// The order documents came in, the newest first in the History,
    /// until a heading is clicked.
    sort: Option<Sort>,
    dialog: Dialog,
    fonts: Fetch<Vec<Font>>,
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
    super::services::title(ui, here, "PS", &t!("print-title"), |ui, here| {
        if here.button(ui, "print.printer.add", &t!("print-add-printer")) {
            st.dialog = Dialog::AddPrinter { name: String::new() };
        }
    });
    let Some(printers) = here.snap.printers.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Printers, here.allowed("print.printers")));
        return;
    };
    let stopped = printers.iter().filter(|p| !p.printing.started() || !p.queuing.started()).count();
    here.status.push(t!("print-status-printers", count = printers.len(), stopped = stopped));
    here.status.push(t!("print-status-waiting", count = printers.iter().map(|p| p.pending).sum::<u64>()));
    let mut rows: Vec<&Printer> = printers.iter().collect();
    st.printer_sort.apply(&mut rows, |p, c| match c {
        1 => kit::SortKey::Number(f64::from(u8::from(p.printing.started()))),
        2 => kit::SortKey::Number(f64::from(u8::from(p.queuing.started()))),
        3 => kit::SortKey::Number(p.pending as f64),
        4 => kit::SortKey::Number(p.oldest.map_or(f64::MAX, |t| t as f64)),
        5 => kit::text_key(&model_label(&p.model)),
        6 => kit::text_key(&paper_label(&p.paper)),
        7 => kit::text_key(&condition(p)),
        _ => kit::text_key(&p.name),
    });
    if st.printer.as_ref().is_none_or(|p| !printers.iter().any(|x| &x.name == p)) {
        st.printer = rows.first().map(|p| p.name.clone());
    }
    let selected = rows.iter().position(|p| Some(&p.name) == st.printer.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    frame::bar(ui, |ui| toolbar(ui, here, st, chosen));
    if let Some(p) = chosen {
        let size = (ui.available_height() * 0.6).max(200.);
        frame::pane(ui, frame::At::Bottom, "printer", size, |ui| printer_pane(ui, here, st, p));
    }
    let columns = [
        Col::new(t!("print-col-printer"), 190.),
        Col::new(t!("print-col-printing"), 90.),
        Col::new(t!("print-col-queuing"), 90.),
        Col::new(t!("print-col-waiting"), 68.).right(),
        Col::new(t!("print-col-oldest"), 72.).right(),
        Col::new(t!("print-col-type"), 200.),
        Col::new(t!("print-col-paper"), 70.),
        Col::rest(t!("print-col-condition")),
    ];
    let clicked = Grid::new("printers", &columns).sort(&mut st.printer_sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(p) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, short(&p.name))).on_hover_text(&p.name)),
            1 => switch_cell(ui, &p.printing),
            2 => switch_cell(ui, &p.queuing),
            3 if p.pending > 0 => drop(ui.label(widgets::strong(ui, kit::count(p.pending as f64)))),
            3 => drop(ui.label("0")),
            4 => drop(ui.label(p.oldest.map(kit::when).unwrap_or_default())),
            5 => drop(ui.label(model_label(&p.model))),
            6 => drop(ui.label(paper_label(&p.paper))),
            _ => drop(ui.label(widgets::strong(ui, condition(p)).color(style::warn(ui.visuals()))).on_hover_text(condition(p))),
        }
    });
    if let Some(p) = clicked.row.and_then(|r| rows.get(r)) {
        st.printer = Some(p.name.clone());
    }
    dialogs(ui.ctx(), here, st);
}

fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

fn switch_cell(ui: &mut egui::Ui, s: &Switch) {
    if s.started() { super::services::Health::Started.show(ui) } else { super::services::Health::Stopped.show(ui) }
}

/// Who stopped a printer's printing or queuing, and why.
fn condition(p: &Printer) -> String {
    let said = |s: &Switch, plain: &dyn Fn(&str) -> String, because: &dyn Fn(&str, &str) -> String| match s {
        Switch::Started => None,
        Switch::Stopped { by, reason } if reason.is_empty() => Some(plain(by)),
        Switch::Stopped { by, reason } => Some(because(by, reason)),
    };
    let printing = said(&p.printing, &|by| t!("print-printing-stopped", by = by), &|by, reason| t!("print-printing-stopped-because", by = by, reason = reason));
    let queuing = said(&p.queuing, &|by| t!("print-queuing-stopped", by = by), &|by, reason| t!("print-queuing-stopped-because", by = by, reason = reason));
    printing.into_iter().chain(queuing).collect::<Vec<_>>().join("; ")
}

/// What can be done with the printer chosen; stopping asks why.
fn toolbar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&Printer>) {
    ui.add_enabled_ui(chosen.is_some(), |ui| {
        for work in [Work::Printing, Work::Queuing] {
            let started = chosen.is_none_or(|p| work.of(p).started());
            let text = match (work, started) {
                (Work::Printing, true) => t!("print-stop-printing-ask"),
                (Work::Printing, false) => t!("print-start-printing"),
                (Work::Queuing, true) => t!("print-stop-queuing-ask"),
                (Work::Queuing, false) => t!("print-start-queuing"),
            };
            let pressed = here.button(ui, "print.printer.set", &text);
            let Some(p) = chosen.filter(|_| pressed) else { continue };
            if started {
                st.dialog = Dialog::Stop { printer: p.name.clone(), what: work, reason: String::new() };
            } else {
                let done = match work {
                    Work::Printing => t!("print-started-printing", name = p.name),
                    Work::Queuing => t!("print-started-queuing", name = p.name),
                };
                here.change(done, "print.printer.set", json!({"name": p.name, work.api(): "start"}));
            }
        }
        frame::separator(ui);
        let pressed = here.button(ui, "print.printer.delete", &t!("print-delete-printer"));
        if let Some(p) = chosen.filter(|_| pressed) {
            let name = &p.name;
            here.confirm(&t!("print-delete-printer-title"), t!("print-delete-printer-text", name = name), &t!("print-delete-printer-button"), true, t!("print-deleted-printer", name = name), vec![("print.printer.delete", json!({"name": name}))]);
        }
    });
}

/// The chosen printer: its documents, fonts and settings.
fn printer_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer) {
    if st.jobs_of.as_ref() != Some(&p.name) {
        st.queue = Fetch::default();
        st.history = Fetch::default();
        st.fonts = Fetch::default();
        st.jobs_of = Some(p.name.clone());
        st.selected = None;
    }
    let every = Duration::from_secs(5);
    if here.allowed("print.jobs") == Allowed::Yes {
        st.queue.keep_fresh(here.conn, "print.jobs", json!({"printer": p.name, "done": false}), every);
        st.history.keep_fresh(here.conn, "print.jobs", json!({"printer": p.name, "done": true}), every);
    }
    if here.allowed("print.fonts") == Allowed::Yes {
        st.fonts.keep_fresh(here.conn, "print.fonts", json!({"printer": p.name}), Duration::from_secs(15));
    }
    frame::band(ui, &p.name, |ui| {
        frame::right(ui, |ui| ui.label(widgets::strong(ui, condition(p)).color(style::warn(ui.visuals()))));
    });
    let tab = |is: Tab, name: String, n: Option<usize>| match n {
        Some(n) => frame::Tab::new(is, name).count(n),
        None => frame::Tab::new(is, name),
    };
    let tabs = [
        tab(Tab::Queue, t!("print-tab-queue"), st.queue.ok().map(Vec::len)),
        tab(Tab::History, t!("print-tab-history"), st.history.ok().map(Vec::len)),
        tab(Tab::Fonts, t!("print-fonts"), st.fonts.ok().map(Vec::len)),
        tab(Tab::Settings, t!("print-tab-settings"), None),
    ];
    let mut to = st.tab;
    let changed = frame::tabs_over(ui, &tabs, &mut to, |ui| match st.tab {
        Tab::Queue | Tab::History => job_buttons(ui, here, st),
        Tab::Fonts => font_buttons(ui, here, st, &p.name),
        Tab::Settings => {}
    });
    if changed {
        st.tab = to;
        st.selected = None;
        st.sort = None;
        st.saved = None;
    }
    pdf_result(ui, here, st);
    match st.tab {
        Tab::Queue | Tab::History => jobs(ui, st),
        Tab::Fonts => fonts(ui, here, st, &p.name),
        Tab::Settings => {
            egui::ScrollArea::vertical().id_salt("printer-settings").auto_shrink([false, false]).show(ui, |ui| frame::padded(ui, |ui| settings(ui, here, p)));
        }
    }
}

/// A printer model's name.
fn model_label(code: &str) -> String {
    crate::model::PRINTER_MODELS.iter().find(|(c, _)| *c == code).map_or_else(|| code.to_string(), |(_, t)| crate::i18n::text(t, None))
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
fn settings(ui: &mut egui::Ui, here: &mut Here, p: &Printer) {
    let codes = |list: &[&str]| list.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    let can = here.may("print.printer.set");
    widgets::form(ui, "printer", |ui| {
        // One setting: what it is, its choices and what to say it became.
        let mut set = |ui: &mut egui::Ui, label: String, key: &str, current: &String, all: Vec<String>, name: &dyn Fn(&str) -> String, done: &dyn Fn(String) -> String| {
            widgets::row(ui, &label, |ui| {
                ui.add_enabled_ui(can, |ui| {
                    if let Some(x) = choice(ui, key, current, all, |x| name(x)) {
                        here.change(done(name(&x)), "print.printer.set", json!({"name": p.name, key: x}));
                    }
                });
            });
        };
        let models = crate::model::PRINTER_MODELS.iter().map(|(c, _)| (*c).to_string()).collect();
        set(ui, t!("print-col-type"), "model", &p.model, models, &model_label, &|x| t!("print-set-model", name = p.name, model = x));
        set(ui, t!("print-col-paper"), "paper", &p.paper, codes(&["Letter", "Legal", "A4"]), &paper_label, &|x| t!("print-set-paper", name = p.name, paper = x));
        set(ui, t!("print-row-substitution"), "substitution", &p.substitution, codes(&["Modern", "Classic"]), &substitution_label, &|x| t!("print-set-substitution", name = p.name, fonts = x));
        // The PS Executive's Set Banner: before every copy, before every
        // set of copies, or none.
        if let Some(banner) = &p.banner {
            set(ui, t!("print-row-banner"), "banner", banner, codes(&["copy", "set", "none"]), &banner_label, &|x| t!("print-set-banner", name = p.name, banner = x));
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
}

/// What can be done with the document chosen, right to left.
fn job_buttons(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let list = if st.tab == Tab::Queue { &st.queue } else { &st.history };
    let job = list.ok().and_then(|l| l.iter().find(|j| Some(j.id) == st.selected)).cloned();
    if st.pdf.loading() {
        ui.spinner();
    }
    ui.add_enabled_ui(job.is_some(), |ui| {
        if st.tab == Tab::Queue {
            let pressed = here.button(ui, "print.cancel", &t!("print-cancel-ask"));
            if let Some(j) = job.as_ref().filter(|_| pressed) {
                here.confirm(&t!("print-cancel-document"), t!("print-cancel-document-text", id = j.id, name = j.name, sender = j.sender), &t!("print-cancel-document"), true, t!("print-canceled-document", id = j.id), vec![("print.cancel", json!({"id": j.id}))]);
                st.queue.expire();
            }
            return;
        }
        for (with, text) in [(PdfUse::Save, t!("print-save-pdf")), (PdfUse::Dialog, t!("print-print-dialog")), (PdfUse::Print, t!("print-print"))] {
            let pressed = here.button(ui, "print.document.pdf", &text);
            if let Some(j) = job.as_ref().filter(|_| pressed) {
                st.pdf.request(here.conn, "print.document.pdf", json!({"id": j.id}));
                st.pdf_use = with;
                st.saved = None;
            }
        }
    });
}

/// Take the PDF fetched to where it goes, and say what became of it.
fn pdf_result(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if st.pdf.poll(here.conn) {
        st.saved = st.pdf.value.take().map(|r| {
            r.and_then(|p| match st.pdf_use {
                PdfUse::Save => kit::save_pdf(&p.name, &p.pdf).map(|path| path.map(|path| t!("print-saved-pdf", path = path.display().to_string())).unwrap_or_default()),
                PdfUse::Print => autoprint::print_pdf(&p, false),
                PdfUse::Dialog => autoprint::print_pdf(&p, true),
            })
        });
    }
    match &st.saved {
        // A cancelled Save As dialog leaves nothing to say.
        Some(Ok(done)) if done.is_empty() => {}
        Some(Ok(done)) => frame::padded(ui, |ui| drop(ui.label(done))),
        Some(Err(e)) => frame::padded(ui, |ui| widgets::warning(ui, e)),
        None => {}
    }
}

fn jobs(ui: &mut egui::Ui, st: &mut State) {
    let list = if st.tab == Tab::Queue { &st.queue } else { &st.history };
    let Some(jobs) = list.show(ui) else { return };
    let mut rows: Vec<&Job> = jobs.iter().collect();
    let mut sort = st.sort.unwrap_or(Sort { column: 0, descending: st.tab == Tab::History });
    sort.apply(&mut rows, |j, c| match c {
        0 => kit::SortKey::Number(j.id as f64),
        1 => kit::text_key(&j.name),
        2 => kit::text_key(&j.sender),
        3 => kit::text_key(&j.status.text()),
        4 => kit::SortKey::Number(f64::from(j.pages)),
        5 => kit::SortKey::Number(f64::from(j.copies)),
        _ => kit::SortKey::Number(j.submitted as f64),
    });
    let selected = rows.iter().position(|j| Some(j.id) == st.selected);
    let columns = [
        Col::new(t!("print-col-number"), 56.).right(),
        Col::rest(t!("print-col-document")),
        Col::new(t!("print-col-sender"), 200.),
        Col::new(t!("print-col-status"), 190.),
        Col::new(t!("print-col-pages"), 60.).right(),
        Col::new(t!("print-col-copies"), 64.).right(),
        Col::new(t!("print-col-submitted"), 84.).right(),
    ];
    let clicked = Grid::new("print-jobs", &columns).sort(&mut sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(j) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(j.id.to_string())),
            1 => drop(ui.label(widgets::strong(ui, &j.name)).on_hover_text(&j.name)),
            2 => drop(ui.label(&j.sender).on_hover_text(&j.sender)),
            3 => {
                let text = if j.message.is_empty() { j.status.text() } else { t!("print-status-because", status = j.status.text(), message = &j.message) };
                let color = if failed(j.status) { style::error(ui.visuals()) } else { ui.visuals().text_color() };
                ui.label(RichText::new(&text).color(color)).on_hover_text(&text);
            }
            4 => drop(ui.label(j.pages.to_string())),
            5 => drop(ui.label(j.copies.to_string())),
            _ => drop(ui.label(kit::when(j.submitted)).on_hover_text(kit::stamp(j.submitted))),
        }
    });
    if clicked.heading.is_some() {
        st.sort = Some(sort);
    }
    if let Some(j) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(j.id);
    }
}

fn failed(s: JobStatus) -> bool {
    match s {
        JobStatus::Rejected | JobStatus::Aborted => true,
        JobStatus::Queued | JobStatus::Formatting | JobStatus::Completed | JobStatus::CompletedWithWarnings | JobStatus::Unknown | JobStatus::Canceled | JobStatus::Held => false,
    }
}

/// Install fonts from files or from a folder, right to left.
fn font_buttons(ui: &mut egui::Ui, here: &mut Here, st: &mut State, printer: &str) {
    let folder = here.button(ui, "print.font.install", &t!("print-install-font-folder"));
    let files = here.button(ui, "print.font.install", &t!("print-install-fonts"));
    kit::filter(ui, &mut st.font_filter, &t!("print-font-filter"), 180.);
    let files = match (files, folder) {
        (true, _) => kit::pick_files(&t!("print-install-fonts-title")),
        (false, true) => kit::pick_folder_files(&t!("print-install-font-folder-title")),
        (false, false) => return,
    };
    if files.is_empty() {
        return;
    }
    // The server names each font from the name inside an NSInterop file,
    // or else from the file's name.
    let jobs = files
        .into_iter()
        .map(|f| {
            let name = kit::file_name(&f);
            kit::Job { label: name.clone(), method: "print.font.install", params: json!({"printer": printer, "name": name}), file: Some(f) }
        })
        .collect();
    st.installing = kit::Batch::new(&t!("print-installing-fonts"), jobs);
}

/// The Interpress fonts installed on a printer.
fn fonts(ui: &mut egui::Ui, here: &mut Here, st: &mut State, printer: &str) {
    match here.allowed("print.fonts") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Fonts, other)),
    }
    if st.installing.pump(here.conn) {
        st.fonts.request(here.conn, "print.fonts", json!({"printer": printer}));
    }
    let n = st.installing.succeeded();
    if n > 0 || st.installing.running() || st.installing.finished() {
        let dismissed = frame::padded(ui, |ui| st.installing.show(ui, &t!("print-installed-fonts", count = n)));
        if dismissed {
            st.installing = kit::Batch::default();
        }
    }
    let Some(all) = st.fonts.show(ui) else { return };
    let list: Vec<&Font> = all.iter().filter(|f| kit::matches(&st.font_filter, &f.name)).collect();
    let columns = [Col::rest(t!("print-col-font")), Col::new(t!("print-col-size"), 100.).right()];
    Grid::new("fonts", &columns).show(ui, list.len(), |r, c, ui| {
        let Some(f) = list.get(r) else { return };
        match c {
            0 => drop(ui.label(&f.name)),
            _ => drop(ui.label(kit::bytes(f.bytes as f64))),
        }
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    if let Dialog::AddPrinter { name } = &mut st.dialog {
        let title = t!("print-add-printer-title");
        widgets::dialog(&title, &mut open).show(ctx, |ui| {
            widgets::form(ui, "add-printer", |ui| widgets::row(ui, &t!("print-add-printer-name"), |ui| ui.add(widgets::text_edit(name).desired_width(260.))));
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
        let printing = *what == Work::Printing;
        let title = if printing { t!("print-stop-printing-title") } else { t!("print-stop-queuing-title") };
        widgets::dialog(&title, &mut open).show(ctx, |ui| {
            widgets::form(ui, "stop", |ui| widgets::row(ui, &t!("print-stop-reason"), |ui| ui.add(widgets::text_edit(reason).desired_width(260.))));
            match widgets::dialog_buttons(ui, &t!("print-stop-button"), true, true) {
                Some(true) => {
                    let done = if printing { t!("print-stopped-printing", name = printer.as_str()) } else { t!("print-stopped-queuing", name = printer.as_str()) };
                    here.change(done, "print.printer.set", json!({"name": printer, what.api(): "stop", "reason": reason.trim()}));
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
