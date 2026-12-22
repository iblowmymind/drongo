//! The Print Service: the printers with what starts and stops each, and
//! below them the chosen one's queue, history, files, settings and
//! statistics.

use super::super::entries::{self, Takes};
use super::super::autoprint;
use super::super::grid::{self, Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use files::Files;
use preview::{Preview, Subject};
use crate::fleet::Allowed;
use crate::model::{Job, JobStatus, Pdf, Power, PrintFile, PrintStatistics, Printer, PrinterSettings, Priority, TargetAnswer, RunState, Switch};
use crate::saved::Tab as Entries;
use eframe::egui::{self, RichText};
use serde_json::json;
use settings::{model_label, paper_label};
use std::time::Duration;

mod files;
mod preview;
mod settings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Queue,
    History,
    Files,
    Settings,
    Statistics,
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    /// `now`: the document in hand goes back in the queue.
    Stop { printer: String, what: Work, reason: String, now: bool },
    AddPrinter { name: String },
    Rename { printer: String, name: String },
    /// A sheet the printer holds, in millimeters.
    PaperSize { width: String, length: String },
    Directory { printer: String, path: String, user: String, password: String },
    Target { printer: String, target: String },
    Release { id: i64, name: String, password: String },
    TestPattern { printer: String, name: String, copies: String },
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
    /// The documents waiting, and every one, of `jobs_of`.
    queue: Fetch<Vec<Job>>,
    history: Fetch<Vec<Job>>,
    jobs_of: Option<String>,
    selected: Option<i64>,
    /// The order documents came in, the newest first in the History,
    /// until a heading is clicked.
    sort: Option<Sort>,
    dialog: Dialog,
    files: Files,
    /// The files of the printer's break page folder.
    designs: Fetch<Vec<PrintFile>>,
    preview: Preview,
    settings: kit::Draft<PrinterSettings>,
    statistics: Fetch<PrintStatistics>,
    /// Whether the Print Service just made a printer's target answered.
    target: Fetch<TargetAnswer>,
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
        5 => kit::text_key(&model_label(&p.settings.model)),
        6 => kit::text_key(&paper_label(&p.settings.paper)),
        7 => kit::text_key(&condition(p)),
        _ => kit::text_key(&p.name),
    });
    if st.printer.as_ref().is_none_or(|p| !printers.iter().any(|x| &x.name == p)) {
        st.printer = rows.first().map(|p| p.name.clone());
    }
    let selected = rows.iter().position(|p| Some(&p.name) == st.printer.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    frame::bar(ui, |ui| toolbar(ui, here, st, chosen));
    match chosen {
        Some(p) => {
            // The printers and their headings; the rest is the one chosen's.
            let list = grid::HEAD + 4. * grid::ROW;
            frame::pane(ui, frame::At::Top, "printers", list, |ui| list_printers(ui, st, &rows, selected));
            printer_pane(ui, here, st, p);
        }
        None => list_printers(ui, st, &rows, selected),
    }
    dialogs(ui.ctx(), here, st);
}

fn list_printers(ui: &mut egui::Ui, st: &mut State, rows: &[&Printer], selected: Option<usize>) {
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
            5 => drop(ui.label(model_label(&p.settings.model))),
            6 => drop(ui.label(paper_label(&p.settings.paper))),
            _ => drop(ui.label(widgets::strong(ui, condition(p)).color(style::warn(ui.visuals()))).on_hover_text(condition(p))),
        }
    });
    if let Some(p) = clicked.row.and_then(|r| rows.get(r)) {
        st.printer = Some(p.name.clone());
    }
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
    let power = (p.power == Power::Low).then(|| t!("print-low-power"));
    printing.into_iter().chain(queuing).chain(power).collect::<Vec<_>>().join("; ")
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
                st.dialog = Dialog::Stop { printer: p.name.clone(), what: work, reason: String::new(), now: false };
            } else {
                let done = match work {
                    Work::Printing => t!("print-started-printing", name = p.name),
                    Work::Queuing => t!("print-started-queuing", name = p.name),
                };
                here.change(done, "print.printer.set", json!({"name": p.name, work.api(): "start"}));
            }
        }
        frame::separator(ui);
        let low = chosen.is_some_and(|p| p.power == Power::Low);
        let pressed = here.button(ui, "print.printer.set", &if low { t!("print-wake-up") } else { t!("print-shut-down") });
        if let Some(p) = chosen.filter(|_| pressed) {
            let (done, power) = if low { (t!("print-woken-up", name = p.name), "full") } else { (t!("print-shut-down-done", name = p.name), "low") };
            here.change(done, "print.printer.set", json!({"name": p.name, "power": power}));
        }
        let pressed = here.button(ui, "print.printer.diagnostic", &t!("print-diagnostic"));
        if let Some(p) = chosen.filter(|_| pressed) {
            here.change(t!("print-diagnostic-passed", name = p.name), "print.printer.diagnostic", json!({"name": p.name}));
        }
        frame::separator(ui);
        // A printer is renamed only while the Print Service is stopped.
        let stopped = here.snap.service("PS").is_some_and(|s| s.state != RunState::Started);
        let pressed = here.button_when(ui, stopped, "print.printer.rename", &t!("print-rename-ask"));
        if let Some(p) = chosen.filter(|_| pressed) {
            st.dialog = Dialog::Rename { printer: p.name.clone(), name: short(&p.name).to_string() };
        }
        let pressed = here.button(ui, "print.printer.delete", &t!("print-delete-printer"));
        if let Some(p) = chosen.filter(|_| pressed) {
            let name = &p.name;
            here.confirm(&t!("print-delete-printer-title"), t!("print-delete-printer-text", name = name), &t!("print-delete-printer-button"), true, t!("print-deleted-printer", name = name), vec![("print.printer.delete", json!({"name": name}))]);
        }
    });
}

/// The chosen printer: its documents, files, settings and statistics.
fn printer_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer) {
    if st.jobs_of.as_ref() != Some(&p.name) {
        st.queue = Fetch::default();
        st.history = Fetch::default();
        st.files.forget();
        st.designs = Fetch::default();
        st.statistics = Fetch::default();
        st.jobs_of = Some(p.name.clone());
        st.selected = None;
    }
    let every = Duration::from_secs(5);
    if here.allowed("print.jobs") == Allowed::Yes {
        st.queue.keep_fresh(here.conn, "print.jobs", json!({"printer": p.name, "done": false}), every);
        st.history.keep_fresh(here.conn, "print.jobs", json!({"printer": p.name, "done": true}), every);
    }
    st.settings.follow(&p.name, p.settings.clone());
    match st.tab {
        Tab::Settings if here.may("print.files") => st.designs.keep_fresh(here.conn, "print.files", json!({"printer": p.name, "folder": "BP"}), Duration::from_secs(15)),
        Tab::Statistics if here.may("print.statistics") => st.statistics.keep_fresh(here.conn, "print.statistics", json!({"printer": p.name}), every),
        Tab::Queue | Tab::History | Tab::Files | Tab::Settings | Tab::Statistics => {}
    }
    if st.target.poll(here.conn) {
        match st.target.value.take() {
            Some(Ok(r)) => here.notes.push(if r.reached { Ok(t!("print-set-target")) } else { Err(t!("print-target-unreached")) }),
            Some(Err(e)) => here.notes.push(Err(e)),
            None => {}
        }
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
        tab(Tab::History, t!("print-tab-history"), st.history.ok().map(|l| l.iter().filter(|j| !j.status.pending()).count())),
        tab(Tab::Files, t!("print-tab-files"), None),
        tab(Tab::Settings, t!("print-tab-settings"), None),
        tab(Tab::Statistics, t!("print-tab-statistics"), None),
    ];
    let mut to = st.tab;
    let changed = frame::tabs_over(ui, &tabs, &mut to, |ui| match st.tab {
        Tab::Queue | Tab::History => job_buttons(ui, here, st, p),
        Tab::Files => st.files.buttons(ui, here, p, &mut st.dialog),
        Tab::Settings => {
            let may = here.may("print.printer.set");
            if st.settings.buttons(ui, may) {
                let mut params = st.settings.now.changes(&p.settings);
                params.insert("name".into(), p.name.clone().into());
                here.change(t!("print-saved-settings", name = p.name), "print.printer.set", params.into());
            }
        }
        Tab::Statistics => {
            if here.button(ui, "print.statistics.reset", &t!("print-reset-statistics")) {
                here.change(t!("print-statistics-reset", name = p.name), "print.statistics.reset", json!({"printer": p.name}));
                st.statistics.expire();
            }
        }
    });
    if changed {
        st.tab = to;
        st.selected = None;
        st.sort = None;
        st.saved = None;
    }
    pdf_result(ui, here, st);
    match st.tab {
        Tab::Queue | Tab::History => {
            let list = if st.tab == Tab::Queue { &st.queue } else { &st.history };
            let there = list.ok().into_iter().flatten().any(|j| Some(j.id) == st.selected);
            let subject = st.selected.filter(|_| there).map(Subject::Document);
            st.preview.show(ui, here, subject);
            jobs(ui, st);
        }
        Tab::Files => {
            let subject = st.files.chosen().map(|(folder, name)| Subject::File { printer: p.name.clone(), folder: folder.into(), name: name.into() });
            st.preview.show(ui, here, subject);
            if st.files.show(ui, here, p) {
                // One of them may have taken the place of the one shown.
                st.preview.forget();
            }
        }
        Tab::Settings => {
            let designs: Vec<String> = st.designs.ok().map(|d| d.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
            egui::ScrollArea::vertical().id_salt("printer-settings").auto_shrink([false, false]).show(ui, |ui| {
                frame::padded(ui, |ui| settings::show(ui, here, p, &mut st.settings.now, &designs, &mut st.dialog));
            });
        }
        Tab::Statistics => statistics(ui, st),
    }
}

/// A printer's counts, as the PS Executive's Show Statistics gives them.
fn statistics(ui: &mut egui::Ui, st: &State) {
    let Some(s) = st.statistics.show(ui) else { return };
    let reset = s.reset.map_or_else(|| t!("print-never-reset"), kit::stamp);
    frame::facts(ui, &[(t!("print-last-reset"), reset)], |_| {});
    let columns = [
        Col::rest(t!("print-col-count")),
        Col::new(t!("print-col-since-reset"), 110.).right(),
        Col::new(t!("print-col-since-start"), 110.).right(),
        Col::new(t!("print-col-total"), 110.).right(),
    ];
    Grid::new("print-statistics", &columns).show(ui, s.counts.len(), |r, c, ui| {
        let Some(n) = s.counts.get(r) else { return };
        let number = |n: u64| kit::count(n as f64);
        ui.label(match c {
            0 => n.name.clone(),
            1 => number(n.since_reset),
            2 => number(n.since_start),
            _ => number(n.total),
        });
    });
}

/// What can be done with the document chosen, right to left.
fn job_buttons(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Printer) {
    let list = if st.tab == Tab::Queue { &st.queue } else { &st.history };
    let waiting = st.tab == Tab::Queue;
    let shown = || list.ok().into_iter().flatten().filter(|j| j.status.pending() == waiting);
    let any = shown().next().is_some();
    let job = shown().find(|j| Some(j.id) == st.selected).cloned();
    if st.pdf.loading() {
        ui.spinner();
    }
    // Every document waiting, or every one done.
    let printer = json!({"printer": p.name});
    if st.tab == Tab::Queue {
        if here.button_when(ui, any, "print.cancel", &t!("print-cancel-all-ask")) {
            here.confirm(&t!("print-cancel-all"), t!("print-cancel-all-text", name = p.name), &t!("print-cancel-all"), true, t!("print-canceled-all", name = p.name), vec![("print.cancel", printer)]);
            st.queue.expire();
        }
    } else if here.button_when(ui, any, "print.job.delete", &t!("print-delete-all-ask")) {
        here.confirm(&t!("print-delete-all"), t!("print-delete-all-text", name = p.name), &t!("print-delete-all"), true, t!("print-deleted-all", name = p.name), vec![("print.job.delete", printer)]);
        st.history.expire();
    }
    ui.add_enabled_ui(job.is_some(), |ui| {
        if st.tab == Tab::Queue {
            let pressed = here.button(ui, "print.cancel", &t!("print-cancel-ask"));
            if let Some(j) = job.as_ref().filter(|_| pressed) {
                here.confirm(&t!("print-cancel-document"), t!("print-cancel-document-text", id = j.id, name = j.name, sender = j.sender), &t!("print-cancel-document"), true, t!("print-canceled-document", id = j.id), vec![("print.cancel", json!({"id": j.id}))]);
                st.queue.expire();
            }
            ui.add_enabled_ui(here.may("print.job.priority"), |ui| {
                let r = frame::menu_button(ui, true, &t!("print-priority"));
                egui::Popup::menu(&r).show(|ui| {
                    let Some(j) = &job else { return };
                    for to in Priority::ALL.into_iter().filter(|x| *x != j.priority) {
                        if widgets::menu_item(ui, to.text(), true).clicked() {
                            here.change(t!("print-set-priority", id = j.id, priority = to.text()), "print.job.priority", json!({"id": j.id, "priority": to}));
                            st.queue.expire();
                        }
                    }
                });
            });
            let held = job.as_ref().filter(|j| j.status == JobStatus::Held);
            let pressed = here.button_when(ui, held.is_some(), "print.job.release", &t!("print-release-ask"));
            if let Some(j) = held.filter(|_| pressed) {
                st.dialog = Dialog::Release { id: j.id, name: j.name.clone(), password: String::new() };
            }
            return;
        }
        let pressed = here.button(ui, "print.job.delete", &t!("print-delete-document-ask"));
        if let Some(j) = job.as_ref().filter(|_| pressed) {
            here.confirm(&t!("print-delete-document"), t!("print-delete-document-text", id = j.id, name = j.name), &t!("print-delete-document"), true, t!("print-deleted-document", id = j.id), vec![("print.job.delete", json!({"id": j.id}))]);
            st.history.expire();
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
    let waiting = st.tab == Tab::Queue;
    let mut rows: Vec<&Job> = jobs.iter().filter(|j| j.status.pending() == waiting).collect();
    let mut sort = st.sort.unwrap_or(Sort { column: 0, descending: st.tab == Tab::History });
    sort.apply(&mut rows, |j, c| match c {
        0 => kit::SortKey::Number(j.id as f64),
        1 => kit::text_key(&j.name),
        2 => kit::text_key(&j.sender),
        3 => kit::text_key(&j.status.text()),
        4 => kit::SortKey::Number(f64::from(j.pages)),
        5 => kit::SortKey::Number(f64::from(j.copies)),
        6 => kit::SortKey::Number(f64::from(j.priority as u8)),
        _ => kit::SortKey::Number(j.submitted as f64),
    });
    let selected = rows.iter().position(|j| Some(j.id) == st.selected);
    let columns = [
        Col::new(t!("print-col-number"), 44.).right(),
        Col::rest(t!("print-col-document")),
        Col::new(t!("print-col-sender"), 140.),
        Col::new(t!("print-col-status"), 130.),
        Col::new(t!("print-col-pages"), 52.).right(),
        Col::new(t!("print-col-copies"), 56.).right(),
        Col::new(t!("print-col-priority"), 68.),
        Col::new(t!("print-col-submitted"), 78.).right(),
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
            6 => drop(ui.label(j.priority.text())),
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

/// A dialog of a few rows and its two buttons: true once confirmed, false
/// once given up.
fn ask(ctx: &egui::Context, title: &str, button: &str, ready: bool, destructive: bool, rows: impl FnOnce(&mut egui::Ui)) -> Option<bool> {
    let mut open = true;
    let answer = widgets::dialog(title, &mut open).show(ctx, |ui| {
        widgets::form(ui, title, rows);
        widgets::dialog_buttons(ui, button, ready, destructive)
    });
    let answer = answer.and_then(|r| r.inner).flatten();
    if open { answer } else { Some(false) }
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let field = |ui: &mut egui::Ui, label: &str, text: &mut String| widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).desired_width(260.)));
    let secret = |ui: &mut egui::Ui, label: &str, text: &mut String| widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).password(true).desired_width(260.)));
    let filled = |s: &str| !s.trim().is_empty();
    let answer = match &mut st.dialog {
        Dialog::None => return,
        Dialog::AddPrinter { name } => {
            let ready = filled(name);
            let a = ask(ctx, &t!("print-add-printer-title"), &t!("print-add-printer-button"), ready, false, |ui| drop(field(ui, &t!("print-add-printer-name"), name)));
            if a == Some(true) {
                here.change(t!("print-added-printer", name = name.trim()), "print.printer.add", json!({"name": name.trim()}));
            }
            a
        }
        Dialog::Rename { printer, name } => {
            let ready = filled(name);
            let a = ask(ctx, &t!("print-rename-title"), &t!("print-rename-button"), ready, false, |ui| drop(field(ui, &t!("print-add-printer-name"), name)));
            if a == Some(true) {
                here.change(t!("print-renamed", name = printer.as_str(), to = name.trim()), "print.printer.rename", json!({"name": printer, "newName": name.trim()}));
            }
            a
        }
        Dialog::Stop { printer, what, reason, now } => {
            let printing = *what == Work::Printing;
            let title = if printing { t!("print-stop-printing-title") } else { t!("print-stop-queuing-title") };
            let a = ask(ctx, &title, &t!("print-stop-button"), true, true, |ui| {
                field(ui, &t!("print-stop-reason"), reason);
                if printing {
                    let when = [(false, t!("print-stop-after")), (true, t!("print-stop-now"))];
                    widgets::row(ui, &t!("print-stop-when"), |ui| frame::choice(ui, "stop-when", 260., now, &when));
                }
            });
            if a == Some(true) {
                let done = if printing { t!("print-stopped-printing", name = printer.as_str()) } else { t!("print-stopped-queuing", name = printer.as_str()) };
                here.change(done, "print.printer.set", json!({"name": printer, what.api(): if *now { "stopNow" } else { "stop" }, "reason": reason.trim()}));
            }
            a
        }
        Dialog::PaperSize { width, length } => {
            let size = settings::paper_size(width, length);
            let a = ask(ctx, &t!("print-paper-size-title"), &t!("print-add-printer-button"), size.is_some(), false, |ui| {
                field(ui, &t!("print-paper-width"), width);
                field(ui, &t!("print-paper-length"), length);
            });
            if let (Some(true), Some(size)) = (a, size) {
                let papers = &mut st.settings.now.papers;
                if !papers.contains(&size) {
                    papers.push(size);
                }
            }
            a
        }
        Dialog::Directory { printer, path, user, password } => {
            let a = ask(ctx, &t!("print-row-directory"), &t!("print-set-button"), true, false, |ui| {
                field(ui, &t!("print-directory-path"), path);
                widgets::row(ui, &t!("print-directory-user"), |ui| entries::field(ui, here, user, 260., Takes::One(Entries::Users)));
                secret(ui, &t!("print-password"), password);
            });
            if a == Some(true) {
                here.change(t!("print-set-directory", name = printer.as_str()), "print.printer.directory", json!({"name": printer, "path": path.trim(), "user": user.trim(), "password": password}));
            }
            a
        }
        Dialog::Target { printer, target } => {
            let a = ask(ctx, &t!("print-row-target"), &t!("print-set-button"), true, false, |ui| widgets::row(ui, &t!("print-target-name"), |ui| entries::field(ui, here, target, 260., Takes::One(Entries::Printers))));
            if a == Some(true) {
                st.target.change(here.conn, t!("print-set-target"), "print.printer.target", json!({"name": printer, "target": target.trim()}));
            }
            a
        }
        Dialog::Release { id, name, password } => {
            let a = ask(ctx, &t!("print-release-title", name = name.as_str()), &t!("print-release-button"), !password.is_empty(), false, |ui| drop(secret(ui, &t!("print-password"), password)));
            if a == Some(true) {
                here.change(t!("print-released", id = *id), "print.job.release", json!({"id": id, "password": password}));
                st.queue.expire();
            }
            a
        }
        Dialog::TestPattern { printer, name, copies } => {
            let n = copies.trim().parse::<u32>().ok().filter(|n| (1..=100).contains(n));
            let a = ask(ctx, &t!("print-test-pattern-title", name = name.as_str()), &t!("print-print"), n.is_some(), false, |ui| drop(field(ui, &t!("print-col-copies"), copies)));
            if let (Some(true), Some(n)) = (a, n) {
                here.change(t!("print-printed-pattern", name = name.as_str()), "print.testPattern", json!({"printer": printer, "name": name, "copies": n}));
            }
            a
        }
    };
    if answer.is_some() {
        st.dialog = Dialog::None;
    }
}
