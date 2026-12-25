//! The Print Manager: the printers, the person's documents that wait and
//! those that are done, and how they look on paper.

use super::{narrow, paint, Here};
use crate::art::{self, App, Sent, Shown};
use crate::link::{Ask, Problem};
use crate::model::{Job, JobStatus, Jobs};
use crate::transfers::What;
use crate::ui::files::question;
use drongo_manager::ui::frame::{self, Tab};
use drongo_manager::ui::grid::{Col, Grid};
use drongo_manager::ui::icons::Icon;
use drongo_manager::ui::kit::{self, text_key, Sort, SortKey};
use drongo_manager::ui::{style, widgets};
use drongo_manager::xerox_path::short;
use eframe::egui::{self, Align2, Key, Rect, Sense, Vec2};
use reader::Reading;
use serde_json::{json, Value};

mod reader;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum List {
    #[default]
    Queue,
    History,
}

enum Dialog {
    Release { id: i64, name: String, password: String },
    Cancel { id: i64, name: String },
}

#[derive(Default)]
pub struct State {
    /// None is every printer.
    printer: Option<String>,
    list: List,
    chosen: Option<i64>,
    page: usize,
    sort: Sort,
    filter: String,
    dialog: Option<Dialog>,
    reading: Option<Reading>,
    asked: Ask<Value>,
    /// The person chose, or the page chose for them already.
    begun: bool,
}

const CARDS: f32 = 134.;
const PREVIEW: f32 = 400.;

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let phone = narrow(ui.ctx());
    if st.asked.poll(here.link) {
        here.feeds.jobs.expire();
        match st.asked.value.take() {
            Some(Err(p)) => here.failed(p.words()),
            Some(Ok(_)) => st.dialog = None,
            None => {}
        }
    }
    let jobs = here.feeds.jobs.ok().cloned().unwrap_or_default();
    if !st.begun && here.feeds.jobs.ok().is_some() {
        st.begun = true;
        st.chosen = jobs.queue.first().map(|j| j.id).filter(|_| !phone);
    }
    let known = jobs.queue.iter().chain(&jobs.history);
    let mut chosen = known.clone().find(|j| Some(j.id) == st.chosen).cloned();
    // One that has printed since is in the history now.
    if let Some(j) = &chosen {
        if st.list == List::Queue && jobs.history.iter().any(|h| h.id == j.id) {
            st.list = List::History;
        }
    }
    if phone && chosen.is_some() {
        let mut back = false;
        frame::bar(ui, |ui| {
            back = widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked();
            if let Some(j) = &chosen {
                ui.add(egui::Label::new(widgets::strong(ui, &j.name)).truncate());
            }
        });
        frame::bar(ui, |ui| buttons(ui, here, st, chosen.as_ref()));
        let room = ui.available_rect_before_wrap();
        preview(ui, here, st, chosen.as_ref(), room);
        if back {
            st.chosen = None;
        }
    } else {
        if phone {
            phone_printers(ui, here, st);
        } else {
            printers(ui, here, st, &jobs);
        }
        let of = |l: &[Job]| l.iter().filter(|j| st.printer.as_ref().is_none_or(|p| *p == j.printer)).count();
        let tabs = [Tab::new(List::Queue, t!("print-queue")).count(of(&jobs.queue)), Tab::new(List::History, t!("print-history")).count(of(&jobs.history))];
        let mut list = st.list;
        if frame::tabs_over(ui, &tabs, &mut list, |ui| if !phone { buttons(ui, here, st, chosen.as_ref()) }) {
            st.list = list;
            // The queue in the order it came, the history the newest first.
            st.sort = Sort { column: 0, descending: list == List::History };
            st.chosen = None;
            chosen = None;
        }
        let room = ui.available_rect_before_wrap();
        let table = if phone { room } else { room.with_max_x(room.right() - PREVIEW) };
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("documents").max_rect(table));
        child.set_clip_rect(table.intersect(ui.clip_rect()));
        documents(&mut child, st, &jobs, phone, here.feeds.jobs.problem());
        if !phone {
            let side = room.with_min_x(table.right());
            preview(ui, here, st, chosen.as_ref(), side);
            ui.painter().vline(side.left() + 0.5, side.y_range(), style::line(ui.visuals()));
        }
    }
    here.status.push((
        match st.list {
            List::Queue => waiting(jobs.queue.len()),
            List::History => t!("home-documents", count = jobs.history.len()),
        },
        None,
    ));
    if let Some(page) = reader::show(ui.ctx(), here, &mut st.reading) {
        st.page = page + 1;
    }
    dialog(ui.ctx(), here, st);
}

fn waiting(n: usize) -> String {
    if n == 0 { t!("print-none-waiting") } else { t!("print-waiting", count = n) }
}

fn printers(ui: &mut egui::Ui, here: &mut Here, st: &mut State, jobs: &Jobs) {
    let (band, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CARDS), Sense::hover());
    ui.painter().rect_filled(band, 0., here.look.desk);
    ui.painter().hline(band.x_range(), band.bottom() - 0.5, style::line(ui.visuals()));
    let field = Rect::from_min_size(egui::pos2(band.right() - 212., band.center().y - 12.), egui::vec2(200., 24.));
    kit::filter(&mut ui.new_child(egui::UiBuilder::new().max_rect(field)), &mut st.filter, &t!("files-filter"), 200.);
    let names: Vec<String> = here.feeds.printers.ok().map(|l| l.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
    let room = Rect::from_min_max(band.min + egui::vec2(8., 8.), egui::pos2(field.left() - 12., band.bottom() - 8.));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("printers").max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Min)));
    egui::ScrollArea::horizontal().auto_shrink(false).show(&mut child, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            if card(ui, here, None, &t!("print-all-printers"), &waiting(jobs.queue.len()), st.printer.is_none()) {
                st.printer = None;
            }
            for name in names {
                let mine: Vec<&Job> = jobs.queue.iter().filter(|j| j.printer == name).collect();
                let now = mine.iter().find(|j| j.status == JobStatus::Formatting);
                let state = match (now, mine.len()) {
                    (Some(j), _) if j.pages > 0 => format!("{}, {}", j.status.words(), t!("home-pages", count = j.pages)),
                    (Some(j), _) => j.status.words(),
                    (None, 0) => t!("print-idle"),
                    (None, n) => waiting(n),
                };
                let on = st.printer.as_ref() == Some(&name);
                if card(ui, here, now.map(|j| j.id), short(&name), &state, on) {
                    st.printer = if on { None } else { Some(name) };
                }
            }
        });
    });
}

/// A printer: what it prints now, or its icon, its name and its state.
fn card(ui: &mut egui::Ui, here: &mut Here, now: Option<i64>, name: &str, state: &str, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(300., 118.), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on || r.hovered() {
        let fill = ui.visuals().selection.bg_fill;
        ui.painter().rect_filled(rect, 4., if on { fill } else { fill.gamma_multiply(0.35) });
    }
    let slot = Rect::from_center_size(egui::pos2(rect.left() + 51., rect.center().y), Vec2::splat(70.));
    match now {
        Some(id) => {
            let page = Rect::from_center_size(slot.center(), egui::vec2(70., (70. * paint::SHEET).round()));
            paint::shadow(ui, page, 0, 1, 5, 89);
            paint::sheet(ui, here.link, here.gallery, &Sent::Printed { id, page: 1, fine: false }, page);
        }
        None => art::app(ui, here.look, App::Print, slot),
    }
    let (x, y, color, most) = (slot.right() + 16., rect.center().y, ui.visuals().text_color(), rect.right() - slot.right() - 28.);
    paint::text(ui, egui::pos2(x, y - 12.), Align2::LEFT_CENTER, name, style::text_font(style::BODY, true), color, most);
    paint::text(ui, egui::pos2(x, y + 12.), Align2::LEFT_CENTER, state, style::text_font(style::BODY, false), color, most);
    r.clicked()
}

fn phone_printers(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let names = here.feeds.printers.ok().map(|l| l.iter().map(|p| (Some(p.name.clone()), short(&p.name).to_string())).collect::<Vec<_>>()).unwrap_or_default();
    let all: Vec<(Option<String>, String)> = std::iter::once((None, t!("print-all-printers"))).chain(names).collect();
    frame::bar(ui, |ui| {
        frame::choice(ui, "printer", 150., &mut st.printer, &all);
        frame::right(ui, |ui| kit::filter(ui, &mut st.filter, &t!("files-filter"), (ui.available_width() - 8.).max(60.)));
    });
}

/// What can be done with the document chosen; right to left, or in its
/// own row on a phone.
fn buttons(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&Job>) {
    match st.list {
        List::Queue => {
            if ui.add_enabled(chosen.is_some(), egui::Button::new(t!("print-cancel"))).clicked() {
                st.dialog = chosen.map(|j| Dialog::Cancel { id: j.id, name: j.name.clone() });
            }
            if ui.add_enabled(chosen.is_some_and(|j| j.status == JobStatus::Held), egui::Button::new(t!("print-release"))).clicked() {
                st.dialog = chosen.map(|j| Dialog::Release { id: j.id, name: j.name.clone(), password: String::new() });
            }
        }
        List::History => {
            let kept = chosen.is_some_and(|j| matches!(j.status, JobStatus::Completed | JobStatus::Warnings));
            if ui.add_enabled_ui(kept, |ui| widgets::icon_text_button(ui, Icon::Download, &t!("print-save-pdf"), true, false)).inner.clicked() {
                if let Some(j) = chosen {
                    let form = here.set.form;
                    here.transfers.save(&j.name, What::Printed(j.id), false, form);
                }
            }
        }
    }
}

fn documents(ui: &mut egui::Ui, st: &mut State, jobs: &Jobs, phone: bool, problem: Option<&Problem>) {
    let mut rows: Vec<&Job> = match st.list {
        List::Queue => &jobs.queue,
        List::History => &jobs.history,
    }
    .iter()
    .filter(|j| st.printer.as_ref().is_none_or(|p| *p == j.printer) && kit::matches(&st.filter, &j.name))
    .collect();
    let when = |j: &Job| if j.finished > 0 { j.finished } else { j.submitted };
    let columns = if phone {
        vec![Col::rest(t!("print-document")), Col::new(t!("print-status"), 130.)]
    } else {
        let last = if st.list == List::Queue { t!("print-submitted") } else { t!("print-finished") };
        vec![Col::new("#", 50.).right(), Col::rest(t!("print-document")), Col::new(t!("print-printer"), 104.), Col::new(t!("print-status"), 160.), Col::new(t!("print-pages"), 60.).right(), Col::new(t!("print-copies"), 62.).right(), Col::new(last, 84.).right()]
    };
    let shift = usize::from(phone);
    // A phone keeps the server's order: it has no column for it.
    if !phone {
        st.sort.apply(&mut rows, |j, c| match c {
            0 => SortKey::Number(j.id as f64),
            2 => text_key(&j.printer),
            3 => text_key(&j.status.words()),
            4 => SortKey::Number(f64::from(j.pages)),
            5 => SortKey::Number(f64::from(j.copies.unwrap_or(1))),
            6 => SortKey::Number(when(j) as f64),
            _ => text_key(&j.name),
        });
    }
    let selected = rows.iter().position(|j| Some(j.id) == st.chosen);
    let grid = Grid::new(if phone { "client-print-phone" } else { "client-print" }, &columns).selected(selected);
    let grid = if phone { grid.row_height(40.) } else { grid.sort(&mut st.sort) };
    let hit = grid.show(ui, rows.len(), |r, c, ui| {
        let Some(j) = rows.get(r) else { return };
        let (text, second) = (ui.visuals().text_color(), style::secondary(ui.visuals()));
        let words = match (c + shift) + if phone && c == 1 { 1 } else { 0 } {
            0 => j.id.to_string(),
            1 => j.name.clone(),
            2 => short(&j.printer).to_string(),
            3 => j.status.words(),
            4 if j.pages > 0 => j.pages.to_string(),
            5 => j.copies.map_or("1".into(), |n| n.to_string()),
            6 => kit::when(when(j)),
            _ => return,
        };
        let color = if c + shift <= 1 || selected == Some(r) { text } else { second };
        ui.add(egui::Label::new(egui::RichText::new(words).color(color)).selectable(false));
    });
    if let Some(j) = hit.row.and_then(|r| rows.get(r)) {
        if st.chosen != Some(j.id) {
            st.chosen = Some(j.id);
            st.page = 1;
        }
    }
    if rows.is_empty() {
        let at = ui.max_rect().left_top() + egui::vec2(12., 24. + 20.);
        let words = problem.map_or_else(|| if st.filter.is_empty() { t!("files-empty") } else { t!("files-none-match") }, Problem::words);
        paint::text(ui, at, Align2::LEFT_CENTER, &words, style::text_font(style::BODY, false), style::secondary(ui.visuals()), ui.max_rect().width());
    }
}

fn preview(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&Job>, room: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("preview").max_rect(room));
    child.set_clip_rect(room.intersect(ui.clip_rect()));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = 0.;
    st.page = st.page.max(1);
    let shown = chosen.map(|j| here.gallery.get(here.link, &Sent::Printed { id: j.id, page: st.page, fine: false }));
    let pages = match (&shown, chosen) {
        (Some(Shown::Here { pages, .. }), _) => *pages,
        (Some(Shown::Waiting), Some(j)) => j.pages as usize,
        _ => 0,
    };
    frame::band(ui, &t!("print-preview"), |ui| {
        if pages == 0 {
            return;
        }
        frame::right(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let turn = |ui: &mut egui::Ui, text: &str, name: String, may: bool| {
                let r = ui.add_enabled(may, egui::Button::new(text).min_size(Vec2::splat(style::CONTROL)));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, may, &name));
                r.clicked()
            };
            if turn(ui, "›", t!("viewer-next"), st.page < pages) {
                st.page += 1;
            }
            if turn(ui, "‹", t!("viewer-before"), st.page > 1) {
                st.page -= 1;
            }
            ui.label(t!("viewer-page", page = st.page, count = pages));
        });
    });
    let body = ui.available_rect_before_wrap();
    ui.painter().rect_filled(body, 0., here.look.desk);
    match (shown, chosen) {
        (None, _) | (_, None) => {
            paint::nothing(ui, here.look, paint::Mark::App(App::Print), &t!("files-no-selection"), body);
        }
        (Some(Shown::None(p)), Some(j)) => {
            let words = if p.is("held") { t!("job-held") } else if j.message.is_empty() { p.words() } else { j.message.clone() };
            paint::nothing(ui, here.look, paint::Mark::App(App::Print), &words, body);
        }
        (Some(Shown::Waiting), Some(_)) => {
            ui.put(Rect::from_center_size(body.center(), Vec2::splat(32.)), egui::Spinner::new().size(32.));
        }
        (Some(Shown::Here { texture, .. }), Some(j)) => {
            let free = body.shrink(22.);
            let size = texture.size_vec2();
            let k = (free.width() / size.x).min(free.height() / size.y);
            let page = Rect::from_center_size(body.center(), size * k);
            paint::shadow(ui, page, 0, 2, 10, 89);
            paint::image(ui, &texture, page);
            let r = ui.interact(page, ui.scope_id().with("page"), Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomIn);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &j.name));
            if r.hovered() {
                ui.painter().rect_stroke(page, 0., egui::Stroke::new(2.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Outside);
            }
            if r.clicked() && st.reading.is_none() {
                st.reading = Some(Reading::new(here.link, j.id, &j.name, st.page - 1));
            }
            if st.reading.as_ref().is_some_and(Reading::opening) {
                ui.put(Rect::from_center_size(page.center(), Vec2::splat(32.)), egui::Spinner::new().size(32.));
            }
        }
    }
}

fn dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut close = false;
    match &mut st.dialog {
        None => return,
        Some(Dialog::Cancel { id, name }) => match question(ctx, &t!("print-cancel-title"), &t!("print-cancel-one", name = name.as_str()), &t!("print-cancel-title"), true) {
            Some(true) if !st.asked.waiting() => st.asked.method(here.link, "print.cancel", json!({"id": id})),
            Some(true) | None => {}
            Some(false) => close = true,
        },
        Some(Dialog::Release { id, name, password }) => {
            let mut open = true;
            let mut said = None;
            let ready = !password.is_empty() && !st.asked.waiting();
            widgets::dialog(&t!("print-release-title", name = name.as_str()), &mut open).show(ctx, |ui| {
                ui.set_width(292.);
                ui.horizontal(|ui| {
                    ui.scope(|ui| {
                        ui.set_min_width(64.);
                        widgets::quiet(ui, t!("logon-password"));
                    });
                    let r = ui.add(widgets::text_edit(password).password(true).desired_width(f32::INFINITY));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("logon-password")));
                    if ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                });
                ui.add_space(12.);
                said = widgets::dialog_buttons(ui, &t!("print-release-button"), ready, false);
            });
            let key = |k| ctx.input(|i| i.key_pressed(k));
            match said.or_else(|| (!open || key(Key::Escape)).then_some(false)).or_else(|| (ready && key(Key::Enter)).then_some(true)) {
                Some(true) => st.asked.method(here.link, "print.release", json!({"id": id, "password": password})),
                Some(false) => close = true,
                None => {}
            }
        }
    }
    if close {
        st.dialog = None;
    }
}
