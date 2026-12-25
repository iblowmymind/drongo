//! The home page: the apps down the side, what is new beside them.

use super::document::Subject;
use super::{narrow, paint, Here, Page};
use crate::art::{self, Sent, Shown};
use crate::model::{Job, JobStatus, Recent, Service};
use crate::theme::Brand;
use crate::transfers::What;
use drongo_manager::ui::{kit, style};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2};

const DOCK: f32 = 128.;
const CARD_HEAD: f32 = 50.;

pub fn show(ui: &mut egui::Ui, here: &mut Here, brand: &Brand) {
    let room = ui.max_rect();
    paint::wallpaper(ui, here.link, here.gallery, here.look, brand, room);
    if narrow(ui.ctx()) {
        phone(ui, here);
        return;
    }
    let dock = room.with_max_x(room.left() + DOCK);
    ui.painter().rect_filled(dock, 0., Color32::from_black_alpha(51));
    let step = 64. + 9. + 17. + 30.;
    for (n, (page, icon, _)) in here.apps().enumerate() {
        app(ui, here, page, *icon, &page.name(), egui::pos2(dock.center().x, dock.top() + 32. + n as f32 * step), 64.);
    }
    app(ui, here, &Page::Settings, art::App::Settings, &Page::Settings.name(), egui::pos2(dock.center().x, dock.bottom() - 28. - 90.), 64.);
    let body = Rect::from_min_max(egui::pos2(dock.right() + 40., room.top() + 30.), room.max - egui::vec2(40., 32.));
    let mut top = body.top();
    if shows_recent(here) {
        const WIDE: f32 = 184.;
        let count = (((body.width() + 16.) / (WIDE + 16.)) as usize).max(1);
        let gap = if count > 1 { ((body.width() - count as f32 * WIDE) / (count as f32 - 1.)).min(40.) } else { 0. };
        heading(ui, here, body.min);
        for (n, r) in here.set.recent.clone().iter().take(count).enumerate() {
            recent(ui, here, r, egui::pos2(body.left() + n as f32 * (WIDE + gap), top + 40.), WIDE);
        }
        top += 40. + WIDE * paint::SHEET + 48. + 30.;
    }
    let cards = Rect::from_min_max(egui::pos2(body.left(), top), egui::pos2(body.right(), body.bottom().max(top + 220.).min(top + 420.)));
    // One alone has the whole width.
    let left = if here.has(Service::Mail) && here.has(Service::Print) { (cards.width() - 28.) * 1.15 / 2.15 } else { cards.width() };
    if here.has(Service::Mail) {
        mail(ui, here, cards.with_max_x(cards.left() + left), 58., 20.);
    }
    if here.has(Service::Print) {
        printing(ui, here, if here.has(Service::Mail) { cards.with_min_x(cards.left() + left + 28.) } else { cards }, 194., 20.);
    }
}

/// The documents read last are files.
fn shows_recent(here: &Here) -> bool {
    here.has(Service::File) && !here.set.recent.is_empty()
}

fn phone(ui: &mut egui::Ui, here: &mut Here) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let wide = ui.available_width();
        let (dock, _) = ui.allocate_exact_size(egui::vec2(wide, 24. + 86. + 26.), Sense::hover());
        let each = (wide - 36.) / 5.;
        let apps = here.apps().map(|(p, i, _)| (p, *i)).chain([(&Page::Settings, art::App::Settings)]);
        for (n, (page, icon)) in apps.enumerate() {
            app(ui, here, page, icon, &page.short(), egui::pos2(dock.left() + 18. + each * (n as f32 + 0.5), dock.top() + 24.), 60.);
        }
        if shows_recent(here) {
            const WIDE: f32 = 140.;
            let (row, _) = ui.allocate_exact_size(egui::vec2(wide, 38.), Sense::hover());
            heading(ui, here, row.min + egui::vec2(18., 0.));
            egui::ScrollArea::horizontal().id_salt("recent").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                let list = here.set.recent.clone();
                let (row, _) = ui.allocate_exact_size(egui::vec2(20. + list.len() as f32 * (WIDE + 16.), WIDE * paint::SHEET + 48. + 26.), Sense::hover());
                for (n, r) in list.iter().enumerate() {
                    recent(ui, here, r, egui::pos2(row.left() + 18. + n as f32 * (WIDE + 16.), row.top()), WIDE);
                }
            });
        }
        if here.has(Service::Mail) {
            let letters = here.feeds.inbox.ok().map_or(0, |l| l.len().min(3));
            let high = CARD_HEAD + if letters == 0 { 110. } else { letters as f32 * 62. };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, high + 26.), Sense::hover());
            mail(ui, here, Rect::from_min_size(rect.min + egui::vec2(14., 0.), egui::vec2(wide - 28., high)), 62., 18.);
        }
        if !here.has(Service::Print) {
            return;
        }
        let high = CARD_HEAD + if here.feeds.jobs.ok().is_none_or(|j| j.queue.is_empty()) { 110. } else { 112. * paint::SHEET + 60. };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, high + 34.), Sense::hover());
        printing(ui, here, Rect::from_min_size(rect.min + egui::vec2(14., 0.), egui::vec2(wide - 28., high)), 112., 18.);
    });
}

/// What is read on the ground.
fn on_ground(here: &Here) -> Color32 {
    here.look.on_ground
}

fn heading(ui: &egui::Ui, here: &Here, at: egui::Pos2) {
    paint::text(ui, at, Align2::LEFT_TOP, &t!("home-recent"), style::title_font(18.), on_ground(here), f32::INFINITY);
}

/// An app's icon with its name below, `at` the middle of its top.
fn app(ui: &mut egui::Ui, here: &mut Here, page: &Page, icon: art::App, name: &str, at: egui::Pos2, size: f32) {
    let tile = Rect::from_min_size(at - egui::vec2(size / 2., 0.), Vec2::splat(size));
    let r = ui.interact(tile.expand2(egui::vec2(4., 0.)).with_max_y(tile.bottom() + 27.), ui.scope_id().with(("app", name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    paint::shadow(ui, tile.shrink(3.), 14, 3, 6, 72);
    art::app(ui, here.look, icon, tile);
    if r.is_pointer_button_down_on() {
        ui.painter().rect_filled(tile, size * 0.23, Color32::from_black_alpha(40));
    } else if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(tile, size * 0.23, Color32::from_white_alpha(22));
    }
    paint::text(ui, egui::pos2(at.x, tile.bottom() + 9.), Align2::CENTER_TOP, name, style::text_font(style::BODY, true), Color32::WHITE, f32::INFINITY);
    let new = if *page == Page::Mail { here.feeds.new_mail() } else { 0 };
    if new > 0 {
        let n = ui.painter().layout_no_wrap(new.to_string(), style::title_font(style::BODY), Color32::WHITE);
        let wide = (n.size().x + 12.).max(24.);
        let badge = Rect::from_min_size(egui::pos2(tile.right() + 9. - wide, tile.top() - 7.), egui::vec2(wide, 24.));
        ui.painter().rect_filled(badge, 12., style::DESTRUCTIVE);
        ui.painter().galley(badge.center() - n.size() / 2., n, Color32::WHITE);
    }
    if r.clicked() {
        here.go = Some(page.clone());
    }
}

fn recent(ui: &mut egui::Ui, here: &mut Here, r: &Recent, at: egui::Pos2, wide: f32) {
    let page = Rect::from_min_size(at, egui::vec2(wide, (wide * paint::SHEET).round()));
    let which = Sent::Page { place: r.place.clone(), version: 0, page: 1, small: true };
    paint::shadow(ui, page, 2, 8, 20, 87);
    if let Shown::None(_) = paint::sheet(ui, here.link, here.gallery, &which, page) {
        art::xerox(ui, here.look, art::FileIcon::of(r.file_type, false), "", Rect::from_center_size(page.center(), Vec2::splat(64.)), art::State::Resting);
    }
    let on = on_ground(here);
    paint::text(ui, egui::pos2(at.x, page.bottom() + 12.), Align2::LEFT_TOP, &r.name, style::text_font(style::BODY, true), on, wide);
    paint::text(ui, egui::pos2(at.x, page.bottom() + 30.), Align2::LEFT_TOP, &kit::when(r.opened), style::text_font(style::BODY, false), on.gamma_multiply(0.78), wide);
    let hit = ui.interact(page.with_max_y(page.bottom() + 48.), ui.scope_id().with(("recent", &r.place)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &r.name));
    if hit.clicked() {
        here.go = Some(Page::Document(Subject { what: What::File(r.place.clone()), name: r.name.clone(), file_type: r.file_type, version: 0 }));
    }
}

/// A card with its title and what stands at its right; the room below.
fn card(ui: &mut egui::Ui, here: &mut Here, rect: Rect, pad: f32, page: Page, title: &str, right: &str) -> Rect {
    paint::card(ui, rect, 10);
    let y = rect.top() + CARD_HEAD / 2.;
    paint::text(ui, egui::pos2(rect.left() + pad, y), Align2::LEFT_CENTER, title, style::title_font(18.), ui.visuals().strong_text_color(), rect.width());
    paint::text(ui, egui::pos2(rect.right() - pad, y), Align2::RIGHT_CENTER, right, style::text_font(style::BODY, false), style::secondary(ui.visuals()), rect.width() / 2.);
    let hit = ui.interact(rect.with_max_y(rect.top() + CARD_HEAD), ui.scope_id().with(("card", title)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if hit.clicked() {
        here.go = Some(page);
    }
    rect.with_min_y(rect.top() + CARD_HEAD)
}

/// Nothing to show: the app's icon and a word.
fn calm(ui: &egui::Ui, here: &Here, room: Rect, icon: art::App, words: &str) {
    let g = ui.painter().layout_no_wrap(words.to_string(), style::text_font(15., false), style::secondary(ui.visuals()));
    let wide = 72. + 18. + g.size().x;
    let at = room.center() - egui::vec2(wide / 2., 13.);
    art::app(ui, here.look, icon, Rect::from_min_size(at - egui::vec2(0., 36.), Vec2::splat(72.)));
    ui.painter().galley(at + egui::vec2(90., -g.size().y / 2.), g, Color32::WHITE);
}

fn mail(ui: &mut egui::Ui, here: &mut Here, rect: Rect, least: f32, pad: f32) {
    let new = here.feeds.new_mail();
    let right = if new > 0 { t!("home-new", count = new) } else { String::new() };
    let room = card(ui, here, rect, pad, Page::Mail, &t!("home-mail"), &right);
    if let Some(p) = here.feeds.inbox.problem().filter(|p| here.feeds.inbox.ok().is_none() && !p.is("noMailbox")) {
        calm(ui, here, room, art::App::Mail, &p.words());
        return;
    }
    let Some(list) = here.feeds.inbox.ok().or(None).cloned().or_else(|| here.feeds.inbox.problem().map(|_| Vec::new())) else { return };
    if list.is_empty() {
        calm(ui, here, room, art::App::Mail, &t!("home-no-mail"));
        return;
    }
    let count = ((room.height() / least) as usize).clamp(1, 4);
    let high = room.height() / count as f32;
    let (body, second) = (ui.visuals().text_color(), style::secondary(ui.visuals()));
    for (n, s) in list.iter().take(count).enumerate() {
        let row = Rect::from_min_size(room.min + egui::vec2(0., n as f32 * high), egui::vec2(room.width(), high));
        let hit = ui.interact(row, ui.scope_id().with(("letter", s.index)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &s.subject));
        ui.painter().hline(row.left() + pad..=row.right(), row.top(), style::hairline(ui.visuals()));
        let y = row.center().y;
        if s.new {
            ui.painter().circle_filled(egui::pos2(row.left() + pad + 4.5, y), 4.5, style::accent(ui.visuals()));
        }
        let time = paint::text(ui, egui::pos2(row.right() - pad, y), Align2::RIGHT_CENTER, &kit::when(s.posted), style::text_font(style::BODY, false), second, 90.);
        let (x, most) = (row.left() + pad + 21., time.left() - row.left() - pad - 33.);
        let font = if s.new { style::title_font(15.) } else { style::text_font(15., false) };
        paint::text(ui, egui::pos2(x, y - 10.), Align2::LEFT_CENTER, &person(&s.from), font, body, most);
        paint::text(ui, egui::pos2(x, y + 10.), Align2::LEFT_CENTER, &s.subject, style::text_font(style::BODY, false), if s.new { body } else { second }, most);
        if hit.clicked() {
            here.go = Some(Page::Mail);
        }
    }
}

/// A Clearinghouse name without its domain.
pub fn person(name: &str) -> String {
    name.split(':').next().unwrap_or(name).to_string()
}

fn printing(ui: &mut egui::Ui, here: &mut Here, rect: Rect, wide: f32, pad: f32) {
    let queue: Vec<Job> = here.feeds.jobs.ok().map(|j| j.queue.clone()).unwrap_or_default();
    let right = if queue.is_empty() { String::new() } else { t!("home-documents", count = queue.len()) };
    let room = card(ui, here, rect, pad, Page::Print, &t!("home-printing"), &right);
    let Some(first) = queue.iter().find(|j| j.status == JobStatus::Formatting).or(queue.first()) else {
        if here.feeds.jobs.value.is_some() {
            let words = here.feeds.jobs.problem().map_or_else(|| t!("home-nothing-printing"), |p| p.words());
            calm(ui, here, room, art::App::Print, &words);
        }
        return;
    };
    // The whole page, whatever the card's height leaves it.
    let high = (wide * paint::SHEET).min(room.height() - 22.);
    let page = Rect::from_min_size(room.min + egui::vec2(pad, 2.), egui::vec2(high / paint::SHEET, high));
    paint::shadow(ui, page, 0, 4, 10, 36);
    ui.painter().rect_stroke(page, 0., style::line(ui.visuals()), egui::StrokeKind::Outside);
    paint::sheet(ui, here.link, here.gallery, &Sent::Printed { id: first.id, page: 1, fine: false }, page);
    let (body, second) = (ui.visuals().text_color(), style::secondary(ui.visuals()));
    let x = page.right() + 20.;
    let most = room.right() - pad - x;
    let plain = style::text_font(style::BODY, false);
    paint::text(ui, egui::pos2(x, page.top()), Align2::LEFT_TOP, &first.name, style::title_font(15.), body, most);
    paint::text(ui, egui::pos2(x, page.top() + 22.), Align2::LEFT_TOP, &person(&first.printer), plain.clone(), second, most);
    let pages = if first.pages > 0 { format!("{}, {}", first.status.words(), t!("home-pages", count = first.pages)) } else { first.status.words() };
    paint::text(ui, egui::pos2(x, page.top() + 48.), Align2::LEFT_TOP, &pages, plain.clone(), body, most);
    let fits = ((page.height() - 74.) / 38.) as usize;
    let others: Vec<&Job> = queue.iter().filter(|j| j.id != first.id).take(fits.min(4)).collect();
    for (n, j) in others.iter().rev().enumerate() {
        let y = page.bottom() - 38. * (n as f32 + 0.5);
        ui.painter().hline(x..=x + most, y - 19., style::hairline(ui.visuals()));
        let status = paint::text(ui, egui::pos2(x + most, y), Align2::RIGHT_CENTER, &j.status.words(), plain.clone(), second, most / 2.);
        paint::text(ui, egui::pos2(x, y), Align2::LEFT_CENTER, &j.name, plain.clone(), body, status.left() - x - 10.);
    }
}
