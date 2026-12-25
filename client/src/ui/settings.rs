//! What a person sets for themself, kept by the server.

use super::document::{papers, sides};
use super::{narrow, paint, Here};
use crate::model::{Form, Light, Service, View};
use drongo_manager::ui::{frame, style, widgets};
use drongo_manager::{i18n, xerox_path};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2};

const COLUMN: f32 = 470.;
const LABEL: f32 = 104.;
const FIELD: f32 = 220.;

/// One panel of the page.
type Part = fn(&mut egui::Ui, &mut Here);

pub fn show(ui: &mut egui::Ui, here: &mut Here) {
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., here.look.desk);
    let phone = narrow(ui.ctx());
    here.status.push((here.me.full(), None));
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let two = room.width() >= 2. * COLUMN + 22. + 24.;
        let wide = if two { 2. * COLUMN + 22. } else { COLUMN.min(room.width() - 20.) };
        let top = if phone { 10. } else { 34. };
        let left = room.left() + (room.width() - wide) / 2.;
        let start = ui.cursor().top() + top;
        let each = if two { COLUMN } else { wide };
        let mut first: Vec<Part> = vec![appearance];
        first.extend(here.has(Service::Print).then_some(printing as Part));
        let mut second: Vec<Part> = Vec::new();
        second.extend(here.has(Service::File).then_some(file_manager as Part));
        second.push(downloads);
        let mut column = |ui: &mut egui::Ui, x: f32, y: f32, parts: &[Part]| {
            let rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(each, 0.));
            let r = ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(each);
                for (n, part) in parts.iter().enumerate() {
                    if n > 0 {
                        ui.add_space(if phone { 12. } else { 22. });
                    }
                    ui.push_id(n, |ui| part(ui, here));
                }
            });
            r.response.rect.bottom()
        };
        if two {
            column(ui, left, start, &first);
            column(ui, left + COLUMN + 22., start, &second);
        } else {
            column(ui, left, start, &[first, second].concat());
        }
        ui.add_space(top);
    });
}

fn panel(ui: &mut egui::Ui, title: &str, content: impl FnOnce(&mut egui::Ui)) {
    let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(31) };
    egui::Frame::new().fill(style::page_fill(ui.visuals())).corner_radius(10.).shadow(shadow).inner_margin(egui::Margin { left: 20, right: 20, top: 0, bottom: 20 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.), Sense::hover());
        paint::text(ui, egui::pos2(head.left(), head.top() + 23.), Align2::LEFT_CENTER, title, style::title_font(18.), ui.visuals().strong_text_color(), head.width());
        content(ui);
    });
}

/// A name and its control, on the lines the others of the panel have.
fn row(ui: &mut egui::Ui, label: &str, content: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        ui.set_min_height(style::CONTROL);
        ui.scope(|ui| {
            ui.set_min_width(LABEL + 12.);
            widgets::quiet(ui, label);
        });
        ui.spacing_mut().item_spacing.x = 18.;
        content(ui);
    });
}

/// How wide a field is: a phone has less room.
fn field(ui: &egui::Ui) -> f32 {
    FIELD.min(ui.available_width())
}

/// How a page looks, small.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mini {
    Light,
    Dark,
    /// One half of each.
    System,
    Pane,
    Panes,
    Icons,
}

const MINI: Vec2 = egui::vec2(132., 82.);

fn pictures<T: Copy + PartialEq>(ui: &mut egui::Ui, now: &mut T, all: &[(T, Mini, String)]) {
    ui.horizontal(|ui| {
        // Three stand in a phone's width too.
        let gap = 18.;
        let wide = MINI.x.min((ui.available_width() - 2. * gap) / 3.);
        ui.spacing_mut().item_spacing.x = gap;
        for (value, mini, name) in all {
            let size = MINI * (wide / MINI.x);
            let (slot, r) = ui.allocate_exact_size(size + egui::vec2(0., 26.), Sense::click());
            let on = *now == *value;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
            let rect = Rect::from_min_size(slot.min, size);
            miniature(ui, rect, *mini);
            let (edge, line) = if on { (style::accent(ui.visuals()), 3.) } else { (style::field_stroke(ui.visuals()).color, 1.) };
            ui.painter().rect_stroke(rect, 4., egui::Stroke::new(line, edge), egui::StrokeKind::Outside);
            paint::text(ui, egui::pos2(rect.center().x, rect.bottom() + 7.), Align2::CENTER_TOP, name, style::text_font(style::BODY, on), ui.visuals().text_color(), size.x + gap);
            if r.clicked() {
                *now = *value;
            }
        }
    });
}

fn miniature(ui: &egui::Ui, rect: Rect, mini: Mini) {
    let k = rect.width() / MINI.x;
    let part = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(rect.min + egui::vec2(x, y) * k, egui::vec2(w, h) * k);
    let page = |dark: bool, panes: usize, clip: Rect| {
        let p = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
        let v = if dark { ui.ctx().style_of(egui::Theme::Dark).visuals.clone() } else { ui.ctx().style_of(egui::Theme::Light).visuals.clone() };
        p.rect_filled(rect, 4., style::page_fill(&v));
        p.rect_filled(part(0., 0., 132., 9.), 0., style::chrome_fill(&v));
        let wide = 132. / panes as f32;
        for n in 0..panes {
            let x = wide * n as f32;
            p.rect_filled(part(x, 9., wide, 9.), 0., style::head_fill(&v));
            for (y, long) in [(25., 0.8), (33., 0.6), (41., 0.9), (49., 0.5), (57., 0.7), (65., 0.6)] {
                p.rect_filled(part(x + 7., y, (wide - 14.) * long, 3.), 1., style::secondary(&v));
            }
            if n > 0 {
                p.rect_filled(part(x, 9., 1., 73.), 0., style::line(&v).color);
            }
        }
    };
    let dark = ui.visuals().dark_mode;
    match mini {
        Mini::Light => page(false, 1, rect),
        Mini::Dark => page(true, 1, rect),
        Mini::System => {
            page(false, 1, rect.with_max_x(rect.center().x));
            page(true, 1, rect.with_min_x(rect.center().x));
        }
        Mini::Pane => page(dark, 1, rect),
        Mini::Panes => page(dark, 2, rect),
        Mini::Icons => {
            let ink = Color32::from_rgb(0x15, 0x18, 0x1C);
            ui.painter().rect_filled(rect, 4., Color32::from_rgb(0xDD, 0xE1, 0xE6));
            for (x, y) in [10., 46.].iter().flat_map(|y| [12., 42., 72., 102.].map(|x| (x, *y))) {
                let at = |dx: f32, dy: f32| rect.min + egui::vec2(x + dx, y + dy) * k;
                let shape = vec![at(0., 0.), at(13., 0.), at(19., 6.), at(19., 26.), at(0., 26.)];
                ui.painter().add(egui::Shape::convex_polygon(shape, Color32::WHITE, egui::Stroke::new(1.6 * k, ink)));
            }
        }
    }
}

fn appearance(ui: &mut egui::Ui, here: &mut Here) {
    panel(ui, &t!("settings-appearance"), |ui| {
        pictures(ui, &mut here.set.light, &[(Light::System, Mini::System, t!("settings-system")), (Light::Light, Mini::Light, t!("settings-light")), (Light::Dark, Mini::Dark, t!("settings-dark"))]);
        let Some(all) = i18n::choices(t!("settings-system")) else { return };
        ui.add_space(16.);
        row(ui, &t!("settings-language"), |ui| {
            if frame::choice(ui, "language", field(ui), &mut here.set.language, &all) {
                i18n::set_locale(here.set.language.as_deref());
            }
        });
    });
}

fn printing(ui: &mut egui::Ui, here: &mut Here) {
    panel(ui, &t!("settings-printing"), |ui| {
        ui.spacing_mut().item_spacing.y = 10.;
        let printers = here.feeds.printers.ok().cloned().unwrap_or_default();
        row(ui, &t!("print-printer"), |ui| {
            let all: Vec<(Option<String>, String)> = printers.iter().map(|p| (Some(p.name.clone()), xerox_path::short(&p.name).to_string())).collect();
            let mut now = here.set.printer.clone().filter(|p| printers.iter().any(|x| x.name == *p)).or_else(|| printers.first().map(|p| p.name.clone()));
            if frame::choice(ui, "printer", field(ui), &mut now, &all) {
                here.set.printer = now;
            }
        });
        row(ui, &t!("document-paper"), |ui| {
            let mut have: Vec<String> = Vec::new();
            for p in printers.iter().flat_map(|p| &p.papers) {
                if !have.contains(p) {
                    have.push(p.clone());
                }
            }
            let mut now = here.set.paper.clone().unwrap_or_default();
            if frame::choice(ui, "paper", field(ui), &mut now, &papers(&have)) {
                here.set.paper = Some(now).filter(|p| !p.is_empty());
            }
        });
        row(ui, &t!("document-sides"), |ui| {
            frame::choice(ui, "sides", field(ui), &mut here.set.sides, &sides());
        });
    });
}

fn file_manager(ui: &mut egui::Ui, here: &mut Here) {
    panel(ui, &t!("page-files"), |ui| {
        // A phone has room for one.
        if !narrow(ui.ctx()) {
            pictures(ui, &mut here.set.two_panes, &[(false, Mini::Pane, t!("settings-one-pane")), (true, Mini::Panes, t!("settings-two-panes"))]);
            ui.add_space(16.);
        }
        pictures(ui, &mut here.set.view, &[(View::List, Mini::Pane, t!("files-list")), (View::Icons, Mini::Icons, t!("files-icons"))]);
    });
}

fn downloads(ui: &mut egui::Ui, here: &mut Here) {
    panel(ui, &t!("settings-downloads"), |ui| {
        row(ui, &t!("settings-save-as"), |ui| {
            for (form, name) in [(Form::Pcfa, t!("form-pcfa")), (Form::Raw, t!("form-raw"))] {
                ui.radio_value(&mut here.set.form, form, name);
            }
        });
    });
}
