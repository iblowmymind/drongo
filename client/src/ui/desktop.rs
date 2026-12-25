//! The person's desktop as the workstation stored it: its icons where it
//! left them, and folders that open in a window.

use super::files::Item;
use super::{narrow, paint, Here, Page};
use crate::art::{self, App};
use crate::link::Ask;
use crate::model::{Details, Entry, EntryKind, Place};
use drongo_manager::ui::grid::{Col, Grid};
use drongo_manager::ui::icons::Icon;
use drongo_manager::ui::kit::{self, text_key, Sort, SortKey};
use drongo_manager::ui::{frame, style, widgets};
use eframe::egui::{self, Key, Rect, Sense, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct State {
    place: Ask<Option<Place>>,
    details: Ask<Details>,
    icons: Ask<Vec<Entry>>,
    windows: Vec<Window>,
    /// Windows made so far, which tells them apart.
    made: u64,
    chosen: Option<(Place, Entry)>,
    filter: String,
}

/// A folder opened.
struct Window {
    id: u64,
    place: Place,
    name: String,
    list: Ask<Vec<Entry>>,
    sort: Sort,
}

enum Do {
    Choose(Place, Entry),
    Open(Place, Entry),
}

/// An icon, and how far it is to the next.
const ICON: f32 = 118.;
const CELL: Vec2 = egui::vec2(126., 130.);
const EDGE: Vec2 = egui::vec2(16., 18.);

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let phone = narrow(ui.ctx());
    st.place.fresh(here.link, 60., "files.desktop", || Value::Null);
    let place = st.place.ok().cloned().flatten();
    if let Some(p) = &place {
        st.icons.fresh(here.link, 60., "files.list", || json!({"place": p}));
        st.details.fresh(here.link, 60., "files.details", || json!({"place": p}));
    }
    let mut asked = tools(ui, here, st, phone);
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., here.look.desk);
    let problem = st.place.problem().or(st.icons.problem());
    match (&place, problem) {
        (_, Some(p)) => {
            paint::nothing(ui, here.look, paint::Mark::App(App::Desktop), &p.words(), room);
            return;
        }
        (None, None) => {
            if st.place.value.is_some() {
                paint::nothing(ui, here.look, paint::Mark::App(App::Desktop), &t!("desktop-none"), room);
            }
            return;
        }
        (Some(_), None) => {}
    }
    let (Some(place), Some(all)) = (place, st.icons.ok().cloned()) else { return };
    // A phone shows the folder alone.
    let count = st.windows.last().filter(|_| phone).map_or(all.len(), |w| w.list.ok().map_or(0, Vec::len));
    here.status.push((if st.chosen.is_some() { t!("files-items-selected", some = 1, count = count) } else { t!("files-items", count = count) }, None));
    if let Some(d) = st.details.ok() {
        here.status.push((t!("desktop-stored", when = kit::day_and_time(d.entry.modified)), None));
    }
    let shown: Vec<Entry> = all.into_iter().filter(|e| kit::matches(&st.filter, &e.name)).collect();
    if phone && !st.windows.is_empty() {
        asked = asked.or(phone_folder(ui, here, st));
    } else {
        asked = asked.or(icons(ui, here, st, &place, &shown, phone));
        if !phone {
            asked = windows(ui, here, st, room).or(asked);
        }
    }
    if let (None, true) = (&asked, ui.ctx().memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(Key::Enter))) {
        asked = st.chosen.clone().map(|(p, e)| Do::Open(p, e));
    }
    match asked {
        Some(Do::Choose(p, e)) => st.chosen = Some((p, e)),
        Some(Do::Open(p, e)) => open(here, st, p, &e),
        None => {}
    }
}

fn open(here: &mut Here, st: &mut State, place: Place, e: &Entry) {
    if !Item::from(e.clone()).is_folder() {
        here.open(place, e);
        return;
    }
    // These stand for a service and hold nothing.
    let icon = Item::from(e.clone()).icon();
    for (service, page) in [(art::Xerox::FileServer, Page::Files), (art::Xerox::Printer, Page::Print)] {
        if icon == service {
            here.go = Some(page);
            return;
        }
    }
    st.chosen = None;
    // One that is open comes to the front.
    if let Some(n) = st.windows.iter().position(|w| w.place == place) {
        let w = st.windows.remove(n);
        st.windows.push(w);
        return;
    }
    st.made += 1;
    st.windows.push(Window { id: st.made, place, name: here.me.familiar(&e.name).to_string(), list: Ask::default(), sort: Sort::default() });
}

fn tools(ui: &mut egui::Ui, here: &mut Here, st: &mut State, phone: bool) -> Option<Do> {
    let chosen = st.chosen.clone();
    let mut asked = None;
    frame::bar(ui, |ui| {
        let folder = chosen.as_ref().is_some_and(|(_, e)| Item::from(e.clone()).is_folder());
        if phone && !st.windows.is_empty() && widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked() {
            st.windows.pop();
            st.chosen = None;
        }
        if ui.add_enabled(chosen.is_some(), egui::Button::new(t!("files-open"))).clicked() {
            asked = chosen.clone().map(|(p, e)| Do::Open(p, e));
        }
        if !phone && ui.add_enabled(chosen.is_some() && !folder, egui::Button::new(t!("files-print"))).clicked() {
            here.print = true;
            asked = chosen.clone().map(|(p, e)| Do::Open(p, e));
        }
        if ui.add_enabled(chosen.is_some(), egui::Button::new(t!("files-download"))).clicked() {
            if let Some((p, e)) = &chosen {
                let form = here.set.form;
                here.transfers.save(&e.name, crate::transfers::What::File(p.clone()), e.kind != EntryKind::File, form);
            }
        }
        frame::right(ui, |ui| kit::filter(ui, &mut st.filter, &t!("files-filter"), if phone { (ui.available_width() - 8.).max(60.) } else { 200. }));
    });
    asked
}

/// Where each icon stands, in columns and rows from the left and the top;
/// they come counted from the right and the bottom.  Those the workstation
/// gave no place, and those whose place is taken, follow in what is free.
/// A column or a row nobody stands in is left out when there are more than
/// `columns` that fit.
fn places(all: &[Option<(u16, u16)>], columns: usize) -> Vec<(usize, usize)> {
    let mut taken = BTreeSet::new();
    let mut at: Vec<Option<(usize, usize)>> = all.iter().map(|p| p.map(|(c, r)| (usize::from(c), usize::from(r))).filter(|p| taken.insert(*p))).collect();
    let left = at.iter().flatten().map(|p| p.0).max().unwrap_or(0);
    let top = at.iter().flatten().map(|p| p.1).max().unwrap_or(0);
    at.iter_mut().flatten().for_each(|p| *p = (left - p.0, top - p.1));
    let mut wide = at.iter().flatten().map(|p| p.0 + 1).max().unwrap_or(0);
    while wide > columns.max(1) {
        let used: BTreeSet<usize> = at.iter().flatten().map(|p| p.0).collect();
        // From the right: what stands together at the left stays so.
        let Some(free) = (0..wide).rev().find(|c| !used.contains(c)) else { break };
        at.iter_mut().flatten().filter(|p| p.0 > free).for_each(|p| p.0 -= 1);
        wide -= 1;
    }
    let mut taken: BTreeSet<(usize, usize)> = at.iter().flatten().copied().collect();
    let across = wide.max(columns).max(1);
    let mut next = 0;
    at.into_iter()
        .map(|p| {
            p.unwrap_or_else(|| {
                while !taken.insert((next % across, next / across)) {
                    next += 1;
                }
                (next % across, next / across)
            })
        })
        .collect()
}

fn icons(ui: &mut egui::Ui, here: &mut Here, st: &mut State, place: &Place, shown: &[Entry], phone: bool) -> Option<Do> {
    let room = ui.available_rect_before_wrap();
    let mut asked = None;
    let (cell, size, edge) = if phone { (egui::vec2((room.width() - 24. - 116.) / 2., 128.), 116., egui::vec2(12., 18.)) } else { (CELL, ICON, EDGE) };
    let at = if phone { (0..shown.len()).map(|n| (n % 3, n / 3)).collect() } else { places(&shown.iter().map(|e| e.at).collect::<Vec<_>>(), ((room.width() - edge.x) / cell.x) as usize) };
    let across = at.iter().map(|p| p.0 + 1).max().unwrap_or(0) as f32;
    let down = at.iter().map(|p| p.1 + 1).max().unwrap_or(0) as f32;
    egui::ScrollArea::both().id_salt("desktop").auto_shrink(false).show(ui, |ui| {
        let full = if phone { egui::vec2(room.width(), edge.y + down * cell.y) } else { edge + egui::vec2(across * cell.x, down * cell.y) };
        let (field, ground) = ui.allocate_exact_size(full.max(ui.available_size()), Sense::click());
        if ground.clicked() {
            st.chosen = None;
        }
        for (e, (c, r)) in shown.iter().zip(at) {
            let rect = Rect::from_min_size(field.min + edge + egui::vec2(c as f32 * cell.x, r as f32 * cell.y), Vec2::splat(size));
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let mine = place.child(&e.key);
            let on = st.chosen.as_ref().is_some_and(|(p, _)| *p == mine);
            let hit = ui.interact(rect, ui.scope_id().with(&e.key), Sense::click());
            hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &e.name));
            art::xerox(ui, here.look, Item::from(e.clone()).icon(), &e.name, rect, if on { art::State::Chosen } else { art::State::Resting });
            if hit.double_clicked() || phone && hit.clicked() && on {
                asked = Some(Do::Open(mine, e.clone()));
            } else if hit.clicked() {
                asked = Some(Do::Choose(mine, e.clone()));
            }
        }
    });
    asked
}

impl Window {
    /// What is in it, as a list.
    fn contents(&mut self, ui: &mut egui::Ui, here: &mut Here, chosen: Option<&Place>, phone: bool) -> Option<Do> {
        let place = self.place.clone();
        self.list.fresh(here.link, 60., "files.list", || json!({"place": place}));
        let mut list = match &self.list.value {
            Some(Ok(l)) => l.clone(),
            Some(Err(p)) => {
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    ui.add_space(12.);
                    widgets::quiet(ui, p.words());
                });
                return None;
            }
            None => return None,
        };
        let columns = if phone { vec![Col::rest(t!("files-name")), Col::new(t!("files-size"), 76.)] } else { vec![Col::rest(t!("files-name")), Col::new(t!("files-size"), 72.), Col::new(t!("files-type"), 108.), Col::new(t!("files-version"), 40.), Col::new(t!("files-modified"), 76.)] };
        self.sort.apply(&mut list, |e, c| match c {
            1 => SortKey::Number(e.size as f64),
            2 => text_key(&Item::from(e.clone()).type_name()),
            3 => SortKey::Number(f64::from(e.version)),
            4 => SortKey::Number(e.modified as f64),
            _ => text_key(&e.name),
        });
        list.sort_by_key(|e| e.kind == EntryKind::File);
        let selected = list.iter().position(|e| chosen == Some(&self.place.child(&e.key)));
        let grid = Grid::new(if phone { "client-desktop-phone" } else { "client-desktop" }, &columns).sort(&mut self.sort).selected(selected);
        let grid = if phone { grid.row_height(40.) } else { grid };
        let hit = grid.show(ui, list.len(), |r, c, ui| {
            let Some(e) = list.get(r) else { return };
            let (text, second) = (ui.visuals().text_color(), style::secondary(ui.visuals()));
            if c == 0 {
                let (at, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
                art::small(ui, Item::from(e.clone()).icon(), at.center(), 18., text, here.look.paper);
            }
            let words = match c {
                0 => e.name.clone(),
                1 if e.kind != EntryKind::File => "—".into(),
                1 => kit::bytes(e.size as f64),
                2 => Item::from(e.clone()).type_name(),
                3 => e.version.to_string(),
                _ => kit::when(e.modified),
            };
            ui.add(egui::Label::new(egui::RichText::new(words).color(if c == 0 || selected == Some(r) { text } else { second })).selectable(false));
        });
        let e = list.get(hit.row?)?;
        let at = self.place.child(&e.key);
        Some(if hit.double || phone && hit.clicked { Do::Open(at, e.clone()) } else { Do::Choose(at, e.clone()) })
    }
}

fn windows(ui: &mut egui::Ui, here: &mut Here, st: &mut State, room: Rect) -> Option<Do> {
    let mut asked = None;
    let mut closed = None;
    let chosen = st.chosen.as_ref().map(|(p, _)| p.clone());
    let v = ui.visuals().clone();
    let shape = egui::Frame::new().fill(style::page_fill(&v)).stroke(style::line(&v)).corner_radius(8.).shadow(egui::epaint::Shadow { offset: [0, 14], blur: 36, spread: 0, color: egui::Color32::from_black_alpha(71) });
    for (n, w) in st.windows.iter_mut().enumerate() {
        let size = egui::vec2(590_f32.min(room.width() - 40.), 290_f32.min(room.height() - 40.));
        let step = 28. * (n % 6) as f32;
        let at = (room.max - size - egui::vec2(30., 112.) + egui::vec2(-step, step.min(80.))).max(room.min + Vec2::splat(20.));
        egui::Window::new(&w.name).id(egui::Id::unique(("desktop folder", w.id))).title_bar(false).frame(shape).default_pos(at).default_size(size).min_size([300., 160.]).constrain_to(room).show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.), Sense::hover());
            let round = egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
            ui.painter().rect_filled(head, round, style::head_fill(ui.visuals()));
            ui.painter().hline(head.x_range(), head.bottom() - 0.5, style::line(ui.visuals()));
            art::small(ui, art::Xerox::Folder, egui::pos2(head.left() + 21., head.center().y), 16., ui.visuals().text_color(), here.look.paper);
            paint::text(ui, egui::pos2(head.left() + 36., head.center().y), egui::Align2::LEFT_CENTER, &w.name, style::title_font(style::BODY), ui.visuals().strong_text_color(), head.width() - 80.);
            let cross = Rect::from_center_size(egui::pos2(head.right() - 20., head.center().y), Vec2::splat(28.));
            if widgets::icon_button(&mut ui.new_child(egui::UiBuilder::new().max_rect(cross)), Icon::Cross, false, &t!("desktop-close")).clicked() {
                closed = Some(w.id);
            }
            asked = w.contents(ui, here, chosen.as_ref(), false).or(asked.take());
        });
    }
    if let Some(id) = closed {
        st.windows.retain(|w| w.id != id);
        st.chosen = None;
    }
    asked
}

fn phone_folder(ui: &mut egui::Ui, here: &mut Here, st: &mut State) -> Option<Do> {
    let chosen = st.chosen.as_ref().map(|(p, _)| p.clone());
    let w = st.windows.last_mut()?;
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., style::page_fill(ui.visuals()));
    frame::band(ui, &w.name, |_| {});
    w.contents(ui, here, chosen.as_ref(), true)
}

#[cfg(test)]
mod tests {
    use super::places;

    #[test]
    fn icons_stand_where_the_workstation_left_them() {
        let at = [Some((3, 2)), Some((5, 2)), None, Some((3, 4)), Some((3, 2))];
        assert_eq!(places(&at, 10), [(2, 2), (0, 2), (0, 0), (2, 0), (1, 0)]);
    }

    #[test]
    fn empty_columns_go_when_the_window_is_too_narrow_and_no_icon_ever_does() {
        let at = [Some((9, 1)), Some((8, 1)), Some((1, 1)), Some((0, 0))];
        assert_eq!(places(&at, 10), [(0, 0), (1, 0), (8, 0), (9, 1)]);
        assert_eq!(places(&at, 5), [(0, 0), (1, 0), (3, 0), (4, 1)]);
        assert_eq!(places(&at, 2), [(0, 0), (1, 0), (2, 0), (3, 1)], "then it scrolls");
    }
}
