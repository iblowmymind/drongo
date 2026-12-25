//! The Mail Manager: the letters in the person's mailbox, and the one
//! chosen.  Nothing here changes a letter: it stays new until the
//! workstation has taken it.

use super::document::{self, Subject};
use super::home::person;
use super::{narrow, paint, Here, Page};
use crate::art::{self, App, Sent, Xerox};
use crate::link::Ask;
use crate::model::{Attachment, Letter, Summary};
use crate::transfers::What;
use drongo_manager::ui::icons::{self, Icon};
use drongo_manager::ui::{frame, kit, style, widgets};
use eframe::egui::{self, Align2, Key, Rect, Sense, Vec2};
use serde_json::json;

#[derive(Default)]
pub struct State {
    chosen: Option<u32>,
    letter: Ask<Letter>,
    filter: String,
}

impl State {
    pub fn choose(&mut self, index: u32) {
        self.chosen = Some(index);
        self.letter = Ask::default();
    }
}

const LIST: f32 = 420.;
const ROW: f32 = 52.;
const SHEET: f32 = 680.;
/// What a page of Xerox's is, in bytes.
const PAGE: u64 = 512;

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let phone = narrow(ui.ctx());
    st.letter.poll(here.link);
    if let (Some(index), true) = (st.chosen, st.letter.value.is_none() && !st.letter.waiting()) {
        st.letter.method(here.link, "mail.letter", json!({"index": index}));
    }
    let reading = phone && st.chosen.is_some();
    frame::bar(ui, |ui| {
        if reading {
            if widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked() {
                st.chosen = None;
            }
            return;
        }
        if widgets::icon_text_button(ui, Icon::Refresh, &t!("files-refresh"), true, false).clicked() {
            here.feeds.inbox.expire();
        }
        frame::right(ui, |ui| kit::filter(ui, &mut st.filter, &t!("files-filter"), 200.));
    });
    let room = ui.available_rect_before_wrap();
    let list: Vec<Summary> = match (&here.feeds.inbox.value, here.feeds.inbox.waiting()) {
        (Some(Ok(l)), _) => l.clone(),
        (Some(Err(p)), _) => {
            ui.painter().rect_filled(room, 0., here.look.desk);
            paint::nothing(ui, here.look, paint::Mark::App(App::Mail), &p.words(), room);
            return;
        }
        (None, _) => return,
    };
    if list.is_empty() {
        ui.painter().rect_filled(room, 0., here.look.desk);
        paint::nothing(ui, here.look, paint::Mark::App(App::Mail), &t!("home-no-mail"), room);
        here.status.push((t!("mail-messages", count = 0), None));
        return;
    }
    let new = list.iter().filter(|s| s.new).count();
    here.status.push((if new > 0 { t!("mail-messages-new", count = list.len(), new = new) } else { t!("mail-messages", count = list.len()) }, None));
    if st.chosen.is_none() && !phone {
        if let Some(first) = list.first() {
            st.choose(first.index);
        }
    }
    let side = if phone { room } else { room.with_max_x(room.left() + LIST) };
    if !reading {
        letters(ui, st, &list, side);
    }
    if !phone || reading {
        let part = if phone { room } else { room.with_min_x(side.right()) };
        ui.painter().rect_filled(part, 0., here.look.desk);
        if !phone {
            ui.painter().vline(part.left() + 0.5, part.y_range(), style::line(ui.visuals()));
        }
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("letter").max_rect(part.with_min_x(part.left() + if phone { 0. } else { 1. })));
        child.set_clip_rect(part.intersect(ui.clip_rect()));
        letter(&mut child, here, st, phone);
    }
}

fn letters(ui: &mut egui::Ui, st: &mut State, list: &[Summary], room: Rect) {
    let shown: Vec<&Summary> = list.iter().filter(|s| kit::matches(&st.filter, &format!("{} {}", s.from, s.subject))).collect();
    let mut to = None;
    let free = ui.ctx().memory(|m| m.focused().is_none());
    let at = shown.iter().position(|s| Some(s.index) == st.chosen);
    let pressed = |k| free && ui.input(|i| i.key_pressed(k));
    let moved = match (pressed(Key::ArrowUp), pressed(Key::ArrowDown), at) {
        (true, false, Some(n)) => n.checked_sub(1),
        (false, true, Some(n)) => Some(n + 1).filter(|n| *n < shown.len()),
        _ => None,
    };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("letters").max_rect(room));
    child.set_clip_rect(room.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(&mut child, ROW, shown.len(), |ui, range| {
        for n in range {
            let Some(s) = shown.get(n) else { continue };
            let (row, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click());
            let on = Some(s.index) == st.chosen;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{}, {}", person(&s.from), s.subject)));
            let v = ui.visuals();
            if on || r.hovered() {
                ui.painter().rect_filled(row, 0., if on { v.selection.bg_fill } else { v.selection.bg_fill.gamma_multiply(0.35) });
            }
            ui.painter().hline(row.x_range(), row.bottom() - 0.5, style::hairline(v));
            let (body, second) = (v.text_color(), style::secondary(v));
            let font = style::text_font(style::BODY, s.new);
            let (left, right) = (row.left() + 12., row.right() - 14.);
            let when = paint::text(ui, egui::pos2(right, row.top() + 17.), Align2::RIGHT_CENTER, &kit::when(s.posted), style::text_font(style::BODY, false), second, 90.);
            paint::text(ui, egui::pos2(left, row.top() + 17.), Align2::LEFT_CENTER, &person(&s.from), font.clone(), body, when.left() - left - 8.);
            let y = row.top() + 36.;
            let mut x = right;
            if s.new {
                ui.painter().circle_filled(egui::pos2(x - 4., y), 4., style::accent(ui.visuals()));
                x -= 16.;
            }
            if s.attached {
                icons::paint(ui.painter(), Icon::File, egui::pos2(x - 6.5, y), 13., second);
                x -= 21.;
            }
            paint::text(ui, egui::pos2(left, y), Align2::LEFT_CENTER, &s.subject, font, if s.new { body } else { second }, x - left);
            if r.clicked() || moved == Some(n) {
                to = Some(s.index);
            }
        }
    });
    if shown.is_empty() {
        paint::text(ui, egui::pos2(room.left() + 12., room.top() + 20.), Align2::LEFT_CENTER, &t!("files-none-match"), style::text_font(style::BODY, false), style::secondary(ui.visuals()), room.width());
    }
    if let Some(index) = to {
        st.choose(index);
    }
}

fn letter(ui: &mut egui::Ui, here: &mut Here, st: &State, phone: bool) {
    let room = ui.max_rect();
    let l = match &st.letter.value {
        Some(Ok(l)) => l.clone(),
        Some(Err(p)) => {
            paint::nothing(ui, here.look, paint::Mark::App(App::Mail), &p.words(), room);
            return;
        }
        None => return,
    };
    ui.spacing_mut().item_spacing.y = 0.;
    if !phone {
        frame::band(ui, &l.summary.subject, |_| {});
    }
    egui::ScrollArea::vertical().id_salt(("letter", l.summary.index)).auto_shrink(false).show(ui, |ui| {
        let (edge, pad) = if phone { (10., 18.) } else { (26., 38.) };
        let wide = SHEET.min(ui.available_width() - 2. * if phone { edge } else { 20. });
        ui.add_space(edge);
        ui.vertical_centered(|ui| {
            let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: egui::Color32::from_black_alpha(76) };
            let sheet = egui::Frame::new().fill(style::page_fill(ui.visuals())).shadow(shadow);
            sheet.inner_margin(egui::Margin { left: pad as i8, right: pad as i8, top: pad as i8 - 8, bottom: pad as i8 - 4 }).show(ui, |ui| {
                ui.set_width(wide - 2. * pad);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| written(ui, &l));
            });
            for a in &l.attachments {
                ui.add_space(24.);
                ui.allocate_ui_with_layout(egui::vec2(wide, 0.), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(wide);
                    attachment(ui, here, &l, a, phone);
                });
            }
        });
        ui.add_space(26.);
    });
}

fn written(ui: &mut egui::Ui, l: &Letter) {
    ui.add(egui::Label::new(egui::RichText::new(&l.summary.subject).font(style::title_font(18.)).color(ui.visuals().strong_text_color())).wrap().selectable(true));
    ui.add_space(14.);
    let mut rows = vec![(t!("mail-from"), l.summary.from.clone()), (t!("mail-to"), l.to.join(", "))];
    if !l.copies.is_empty() {
        rows.push((t!("mail-copies"), l.copies.join(", ")));
    }
    rows.extend([(t!("mail-date"), kit::stamp(l.summary.posted)), (t!("files-size"), t!("files-pages", count = l.size.div_ceil(PAGE)))]);
    let width = ui.available_width();
    ui.spacing_mut().item_spacing = egui::vec2(8., 5.);
    for (name, value) in rows {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(egui::vec2(56., 19.), |ui| {
                ui.set_min_width(56.);
                widgets::quiet(ui, name);
            });
            ui.allocate_ui(egui::vec2(width - 64., 19.), |ui| ui.add(egui::Label::new(value).wrap().selectable(true)));
        });
    }
    if l.note.trim().is_empty() {
        return;
    }
    ui.add_space(13.);
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, style::line(ui.visuals()));
    ui.add_space(13.);
    let wide = ui.available_width().min(560.);
    // A paragraph stands a little apart from the next, as in the letter.
    ui.spacing_mut().item_spacing.y = 0.;
    for (n, paragraph) in l.note.trim_end().split('\n').enumerate() {
        if paragraph.trim().is_empty() {
            ui.add_space(12.);
            continue;
        }
        let words = egui::RichText::new(paragraph).font(style::text_font(15., false)).line_height(Some(23.));
        ui.push_id(n, |ui| ui.allocate_ui(egui::vec2(wide, 0.), |ui| ui.add(egui::Label::new(words).wrap().selectable(true))));
    }
}

fn attachment(ui: &mut egui::Ui, here: &mut Here, l: &Letter, a: &Attachment, phone: bool) {
    let index = l.summary.index;
    let icon = Xerox::of(a.file_type, a.folder);
    let opens = a.name.is_some() && !a.folder;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        let wide = if phone { 128. } else { 170. };
        let high = (wide * paint::SHEET).round();
        let mut pictures = if opens { 1 } else { 0 };
        for page in 1..=2 {
            if page > pictures {
                break;
            }
            let which = Sent::Attached { letter: index, part: a.part, page, small: true };
            let shown = here.gallery.get(here.link, &which);
            if let art::Shown::None(_) = shown {
                pictures = 0;
                break;
            }
            let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, high), Sense::hover());
            paint::shadow(ui, rect, 0, 1, 5, 89);
            if let art::Shown::Here { pages, .. } = paint::sheet(ui, here.link, here.gallery, &which, rect) {
                pictures = if phone { 1 } else { pages.min(2) };
            }
        }
        if pictures == 0 {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(118.), Sense::hover());
            art::xerox(ui, here.look, icon, "", rect, art::State::Resting);
        }
        ui.add_space(16.);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            let name = a.name.clone().unwrap_or_else(|| t!("mail-damaged"));
            ui.add(egui::Label::new(egui::RichText::new(&name).font(style::title_font(15.)).color(ui.visuals().strong_text_color())).wrap());
            if a.name.is_none() {
                return;
            }
            ui.label(document::kind(a.file_type, a.size));
            let full = egui::vec2(ui.available_width(), style::CONTROL);
            if opens && ui.add_sized(full, egui::Button::new(t!("files-open"))).clicked() {
                let subject = Subject { what: What::Attached { letter: index, part: a.part }, name: name.clone(), file_type: a.file_type, version: 1 };
                here.go = Some(Page::Document(subject));
            }
            if paint::wide_button(ui, Icon::Download, &t!("files-download"), full).clicked() {
                let form = here.set.form;
                here.transfers.save(&name, What::Attached { letter: index, part: a.part }, a.folder, form);
            }
        });
    });
}
