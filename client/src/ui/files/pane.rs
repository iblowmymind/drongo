//! One pane: where it is, what is there, and what is selected.

use super::{calm, Do, Item};
use crate::art::{self, State as Stand};
use crate::link::{Ask, Problem};
use crate::model::{Drawer, Entry, EntryKind, Place, Rights, View};
use crate::ui::{narrow, Here};
use drongo_manager::ui::grid::{Col, Grid};
use drongo_manager::ui::icons::{self, Icon};
use drongo_manager::ui::kit::{self, text_key, Sort, SortKey};
use drongo_manager::ui::{frame, style, widgets};
use drongo_manager::xerox_path;
use eframe::egui::{self, Align, Key, Layout, Rect, Sense, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub struct Pane {
    /// None until the volumes are known.
    pub place: Option<Place>,
    volumes: Ask<Vec<String>>,
    drawers: Ask<Vec<Drawer>>,
    entries: Ask<Vec<Entry>>,
    /// What `drawers` or `entries` is the list of.
    listed: Option<Place>,
    /// The person's access to the drawer the pane is in.
    rights: Option<(Place, Ask<crate::model::Details>)>,
    selected: BTreeSet<String>,
    /// The one selected last, from which Shift and the arrow keys go on.
    anchor: Option<String>,
    sort: Sort,
    /// The path as it is typed, while it is.
    typed: Option<String>,
    walk: Option<Walk>,
    /// A name to select once it is listed.
    due: Option<String>,
    menu: Option<egui::Pos2>,
    pub rect: Rect,
    /// Below the path.
    pub body: Rect,
}

impl Default for Pane {
    fn default() -> Pane {
        Pane { place: None, volumes: Ask::default(), drawers: Ask::default(), entries: Ask::default(), listed: None, rights: None, selected: BTreeSet::new(), anchor: None, sort: Sort::default(), typed: None, walk: None, due: None, menu: None, rect: Rect::NOTHING, body: Rect::NOTHING }
    }
}

/// A typed path on its way to a place: a name at a time, since a place
/// is made of the keys the server lists.
struct Walk {
    at: Place,
    rest: Vec<String>,
    drawers: Ask<Vec<Drawer>>,
    entries: Ask<Vec<Entry>>,
}

/// What a pane is told of what is round it.
pub struct Around<'a> {
    pub n: usize,
    pub two: bool,
    /// The other pane takes copies.
    pub across: bool,
    pub clip: bool,
    /// The server prints.
    pub prints: bool,
    pub filter: &'a str,
    pub cut: &'a [Place],
}

/// How often a list is asked for again, in seconds.
const FRESH: f64 = 15.;

impl Pane {
    pub fn go(&mut self, to: Place) {
        self.place = Some(to);
        self.selected.clear();
        self.anchor = None;
        self.due = None;
        self.typed = None;
        self.walk = None;
    }

    /// To the folder this one is in, which is selected there.
    pub fn up(&mut self) {
        let Some(mut p) = self.place.clone() else { return };
        if let Some(left) = p.path.pop() {
            self.go(p);
            self.selected.insert(left.clone());
            self.anchor = Some(left);
        }
    }

    pub fn expire(&mut self) {
        self.drawers.expire();
        self.entries.expire();
        self.rights = None;
    }

    pub fn select_when_listed(&mut self, name: String) {
        self.due = Some(name);
    }

    pub fn any_selected(&self) -> bool {
        !self.selected.is_empty()
    }

    /// Whether new files may be put here, as far as is known.
    pub fn may_add(&self) -> bool {
        self.may(Rights::ADD)
    }

    fn may(&self, what: u8) -> bool {
        self.place.as_ref().is_some_and(|p| !p.path.is_empty()) && self.rights.as_ref().and_then(|(_, r)| r.ok()).is_none_or(|d| d.rights.may(what))
    }

    fn items(&self) -> Vec<Item> {
        match &self.place {
            Some(p) if self.listed.as_ref() != Some(p) => Vec::new(),
            Some(p) if p.path.is_empty() => self.drawers.ok().map(|l| l.iter().cloned().map(Item::from).collect()).unwrap_or_default(),
            Some(_) => self.entries.ok().map(|l| l.iter().cloned().map(Item::from).collect()).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// In the order shown.
    fn shown(&self, filter: &str) -> Vec<Item> {
        let mut items = self.items();
        items.retain(|i| kit::matches(filter, &i.entry.name));
        items.sort_by_key(|i| i.entry.version);
        items.sort_by_cached_key(|i| i.entry.name.to_lowercase());
        let drawers = self.place.as_ref().is_some_and(|p| p.path.is_empty());
        self.sort.apply(&mut items, |i, c| match (&i.drawer, c) {
            (Some((_, pages, _)), 1) if drawers => SortKey::Number(*pages as f64),
            (Some((owner, _, _)), 2) if drawers => text_key(owner),
            (Some((_, _, rights)), 3) if drawers => SortKey::Number(f64::from(rights.0)),
            (_, 1) => SortKey::Number(i.entry.size as f64),
            (_, 2) => text_key(&i.type_name()),
            (_, 3) => SortKey::Number(f64::from(i.entry.version)),
            (_, 4) => SortKey::Number(i.entry.modified as f64),
            _ => text_key(&i.entry.name),
        });
        // Folders first, whatever it is sorted by.
        items.sort_by_key(|i| i.entry.kind == EntryKind::File);
        items
    }

    pub fn chosen(&self) -> Vec<Item> {
        self.items().into_iter().filter(|i| self.selected.contains(&i.entry.key)).collect()
    }

    pub fn select_all(&mut self, filter: &str) {
        self.selected = self.shown(filter).into_iter().filter(Item::open).map(|i| i.entry.key).collect();
    }

    /// "1 of 16 items selected".
    pub fn count(&self, filter: &str) -> Option<String> {
        let place = self.place.as_ref().filter(|p| self.listed.as_ref() == Some(p))?;
        let (n, some) = (self.shown(filter).len(), self.selected.len());
        Some(match (place.path.is_empty(), some) {
            (true, 0) => t!("files-drawers", count = n),
            (true, _) => t!("files-drawers-selected", some = some, count = n),
            (false, 0) => t!("files-items", count = n),
            (false, _) => t!("files-items-selected", some = some, count = n),
        })
    }

    fn follow(&mut self, here: &mut Here) {
        self.volumes.fresh(here.link, 60., "files.volumes", || Value::Null);
        if self.place.is_none() {
            if let Some(v) = self.volumes.ok().and_then(|v| v.first()) {
                self.place = Some(Place { volume: v.clone(), path: Vec::new() });
            }
        }
        self.walk(here);
        let Some(place) = self.place.clone() else { return };
        if self.listed.as_ref() != Some(&place) {
            self.drawers = Ask::default();
            self.entries = Ask::default();
            self.listed = Some(place.clone());
        }
        let came = if place.path.is_empty() {
            self.drawers.fresh(here.link, FRESH, "files.drawers", || json!({"volume": place.volume}))
        } else {
            self.entries.fresh(here.link, FRESH, "files.list", || json!({"place": place}))
        };
        let asked = self.rights.as_ref().is_some_and(|(p, _)| *p == place);
        if !place.path.is_empty() && !asked {
            let mut a = Ask::default();
            a.method(here.link, "files.details", json!({"place": place}));
            self.rights = Some((place, a));
        }
        if let Some((_, a)) = &mut self.rights {
            a.poll(here.link);
        }
        if came {
            let items = self.items();
            if let Some(name) = self.due.take() {
                if let Some(i) = items.iter().filter(|i| i.entry.name == name).max_by_key(|i| i.entry.version) {
                    self.selected = BTreeSet::from([i.entry.key.clone()]);
                    self.anchor = Some(i.entry.key.clone());
                }
            }
            self.selected.retain(|k| items.iter().any(|i| i.entry.key == *k));
        }
    }

    /// The next step to a typed path.
    fn walk(&mut self, here: &mut Here) {
        let Some(w) = &mut self.walk else { return };
        let listed: Option<Result<Vec<Entry>, Problem>> = if w.at.path.is_empty() {
            w.drawers.poll(here.link).then(|| w.drawers.value.take()).flatten().map(|r| r.map(|l| l.into_iter().map(|d| d.entry).collect()))
        } else {
            w.entries.poll(here.link).then(|| w.entries.value.take()).flatten()
        };
        let Some(listed) = listed else { return };
        let next = w.rest.first().cloned().unwrap_or_default();
        let found = listed.and_then(|l| l.into_iter().filter(|e| e.name.eq_ignore_ascii_case(&next) && e.kind != EntryKind::File).max_by_key(|e| e.version).ok_or_else(|| Problem::Refused("notFound".into())));
        match found {
            Ok(e) => {
                w.at = w.at.child(&e.key);
                w.rest.remove(0);
                if w.rest.is_empty() {
                    let to = w.at.clone();
                    self.go(to);
                } else {
                    w.entries.method(here.link, "files.list", json!({"place": w.at}));
                }
            }
            Err(p) => {
                self.walk = None;
                here.failed(format!("{next}: {}", p.words()));
            }
        }
    }

    fn go_typed(&mut self, here: &mut Here, text: &str) {
        let (volume, rest) = xerox_path::read(text);
        let known = self.volumes.ok().cloned().unwrap_or_default();
        let same = |v: &&String| volume.is_some_and(|t| v.eq_ignore_ascii_case(t) || xerox_path::short(v).eq_ignore_ascii_case(t));
        let at = match volume {
            Some(_) => known.iter().find(same).cloned(),
            None => self.place.as_ref().map(|p| p.volume.clone()),
        };
        let Some(volume) = at else {
            here.failed(format!("{text}: {}", Problem::Refused("notFound".into()).words()));
            return;
        };
        let at = Place { volume, path: Vec::new() };
        if rest.is_empty() {
            return self.go(at);
        }
        let mut w = Walk { at: at.clone(), rest, drawers: Ask::default(), entries: Ask::default() };
        w.drawers.method(here.link, "files.drawers", json!({"volume": at.volume}));
        self.walk = Some(w);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here, around: &Around) -> Option<Do> {
        self.follow(here);
        self.rect = ui.max_rect();
        let mut asked = self.head(ui, here, around);
        let body = ui.available_rect_before_wrap();
        self.body = body;
        ui.painter().rect_filled(body, 0., if here.set.view == View::Icons { here.look.desk } else { style::page_fill(ui.visuals()) });
        let items = self.shown(around.filter);
        let drawers = self.place.as_ref().is_some_and(|p| p.path.is_empty());
        let problem = if drawers { self.drawers.problem() } else { self.entries.problem() };
        let loading = self.place.is_none() || if drawers { self.drawers.value.is_none() } else { self.entries.value.is_none() };
        if let Some(p) = problem.or(self.volumes.problem()) {
            let words = if p.is("notAllowed") { t!("files-no-access") } else { p.words() };
            calm(ui, &words);
            return asked;
        }
        if loading {
            calm(ui, &t!("files-opening"));
            return asked;
        }
        if items.is_empty() {
            calm(ui, &if around.filter.is_empty() { t!("files-empty") } else { t!("files-none-match") });
        }
        let clicked = match here.set.view {
            View::List => self.list(ui, here, around, &items, drawers),
            View::Icons => self.icons(ui, here, around, &items),
        };
        if let Some((n, how)) = clicked {
            asked = self.clicked(ui, &items, n, how).or(asked);
        } else if ui.rect_contains_pointer(body) && !egui::Popup::is_any_open(ui.ctx()) {
            // On nothing.
            let (one, menu) = ui.input(|i| (i.pointer.primary_clicked(), i.pointer.secondary_clicked()));
            if one || menu {
                self.selected.clear();
                self.anchor = None;
            }
            if menu {
                self.menu = ui.input(|i| i.pointer.interact_pos());
            }
        }
        self.menu(ui, around).or(asked)
    }

    /// The buttons and the path.
    fn head(&mut self, ui: &mut egui::Ui, here: &mut Here, around: &Around) -> Option<Do> {
        let mut asked = None;
        let phone = narrow(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 67.), Sense::hover());
        ui.painter().rect_filled(rect, 0., style::head_fill(ui.visuals()));
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, style::line(ui.visuals()));
        let line = |top: f32| Rect::from_min_size(rect.min + egui::vec2(8., top), egui::vec2(rect.width() - 16., style::CONTROL));
        let mut row = ui.new_child(egui::UiBuilder::new().id_salt("buttons").max_rect(line(6.)).layout(Layout::left_to_right(Align::Center)));
        row.spacing_mut().item_spacing.x = 2.;
        let volumes = self.volumes.ok().cloned().unwrap_or_default();
        let r = widgets::icon_text_button(&mut row, Icon::Disk, &t!("files-volumes"), false, false);
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(180.);
            for v in &volumes {
                let here_now = self.place.as_ref().is_some_and(|p| p.volume == *v);
                if ui.add(egui::Button::selectable(here_now, xerox_path::short(v))).clicked() {
                    self.go(Place { volume: v.clone(), path: Vec::new() });
                }
            }
        });
        if !around.two && !phone {
            frame::separator(&mut row);
            for (icon, name, may, what) in [(Icon::Upload, t!("files-upload"), self.may_add(), Do::Upload), (Icon::Download, t!("files-download"), self.any_selected(), Do::Download)] {
                if row.add_enabled_ui(may, |ui| widgets::icon_text_button(ui, icon, &name, false, false)).inner.clicked() {
                    asked = Some(what);
                }
            }
        }
        frame::right(&mut row, |ui| {
            if widgets::icon_button(ui, Icon::Refresh, false, &t!("files-refresh")).clicked() {
                self.expire();
            }
            for (icon, name, view) in [(Icon::Grid, t!("files-icons"), View::Icons), (Icon::List, t!("files-list"), View::List)] {
                if widgets::icon_button(ui, icon, here.set.view == view, &name).clicked() {
                    here.set.view = view;
                }
            }
            if around.two {
                ui.add_space(4.);
                let arrow = if around.n == 0 { Icon::ArrowRight } else { Icon::ArrowLeft };
                let may = around.across && self.any_selected() && self.place.as_ref().is_some_and(|p| !p.path.is_empty());
                if ui.add_enabled_ui(may, |ui| widgets::icon_text_button(ui, arrow, &t!("files-copy"), true, false)).inner.clicked() {
                    asked = Some(Do::Across);
                }
            }
        });
        let mut row = ui.new_child(egui::UiBuilder::new().id_salt("path").max_rect(line(36.)).layout(Layout::left_to_right(Align::Center)));
        row.spacing_mut().item_spacing.x = 4.;
        let deep = self.place.as_ref().is_some_and(|p| !p.path.is_empty());
        if row.add_enabled_ui(deep, |ui| widgets::icon_button(ui, Icon::Up, false, &t!("files-up"))).inner.clicked() {
            self.up();
        }
        self.path(&mut row, here);
        asked
    }

    fn path(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        let is = self.place.as_ref().map(|p| xerox_path::folder(xerox_path::short(&p.volume), &p.path)).unwrap_or_default();
        let mut text = self.typed.clone().unwrap_or_else(|| is.clone());
        let edit = egui::TextEdit::singleline(&mut text)
            .margin(egui::Margin { left: 28, right: 6, top: 3, bottom: 3 })
            .min_size(egui::vec2(0., style::CONTROL))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(ui.available_width());
        let r = ui.add(edit);
        r.widget_info(|| egui::WidgetInfo::text_edit(true, &is, &is, t!("files-path")));
        icons::paint(ui.painter(), Icon::Disk, egui::pos2(r.rect.left() + 14., r.rect.center().y), 14., style::secondary(ui.visuals()));
        if r.changed() {
            self.typed = Some(text.clone());
        }
        if r.lost_focus() {
            self.typed = None;
            if ui.input(|i| i.key_pressed(Key::Enter)) && text != is {
                self.go_typed(here, &text);
            }
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, here: &Here, around: &Around, items: &[Item], drawers: bool) -> Option<(usize, Click)> {
        let phone = narrow(ui.ctx());
        let columns: Vec<Col> = match (drawers, phone, around.two) {
            (true, false, _) => vec![Col::rest(t!("files-name")), Col::new(t!("files-size"), if around.two { 86. } else { 110. }), Col::new(t!("files-owner"), if around.two { 120. } else { 280. }), Col::new(t!("files-access"), if around.two { 100. } else { 170. })],
            (_, true, _) => vec![Col::rest(t!("files-name")), Col::new(t!("files-size"), if drawers { 96. } else { 76. })],
            (false, false, _) => vec![Col::rest(t!("files-name")), Col::new(t!("files-size"), 72.), Col::new(t!("files-type"), if around.two { 108. } else { 150. }), Col::new(t!("files-version"), if around.two { 40. } else { 44. }), Col::new(t!("files-modified"), if around.two { 76. } else { 84. })],
        };
        let id = format!("client-{}-{}-{}", if drawers { "drawers" } else { "files" }, around.n, columns.len());
        let selected: Vec<bool> = items.iter().map(|i| self.selected.contains(&i.entry.key)).collect();
        let marked = |r: usize| selected.get(r).copied().unwrap_or(false);
        let anchor = self.anchor.as_ref().and_then(|k| items.iter().position(|i| i.entry.key == *k)).filter(|n| marked(*n));
        let place = self.place.clone().unwrap_or_default();
        let mut sort = self.sort;
        let grid = Grid::new(&id, &columns).sort(&mut sort).marked(&marked).selected(anchor).menus();
        let grid = if phone { grid.row_height(40.) } else { grid };
        let hit = grid.show(ui, items.len(), |r, c, ui| {
            let Some(i) = items.get(r) else { return };
            let gone = !i.open() || around.cut.contains(&place.child(&i.entry.key));
            let (text, second) = (ui.visuals().text_color(), style::secondary(ui.visuals()));
            let color = if marked(r) { text } else { second };
            if c == 0 {
                let color = if gone { style::field_stroke(ui.visuals()).color } else { text };
                let (at, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
                art::small(ui, i.picture(), at.center(), 18., color, here.look.paper);
                ui.add(egui::Label::new(egui::RichText::new(&i.entry.name).color(if gone { second } else { text })).selectable(false));
                return;
            }
            let words = match (&i.drawer, c) {
                (Some((_, pages, _)), 1) => super::pages(*pages),
                (Some((owner, _, _)), 2) => here.me.familiar(owner).to_string(),
                (Some((_, _, rights)), 3) => access(*rights),
                (None, 1) if i.entry.kind == EntryKind::Folder => "—".into(),
                (None, 1) => kit::bytes(i.entry.size as f64),
                (None, 2) => i.type_name(),
                (None, 3) => i.entry.version.to_string(),
                (None, 4) => kit::when(i.entry.modified),
                _ => return,
            };
            ui.add(egui::Label::new(egui::RichText::new(words).color(color)).selectable(false));
        });
        self.sort = sort;
        let n = hit.row?;
        Some((n, Click { menu: hit.menu, double: hit.double, key: !hit.clicked }))
    }

    fn icons(&mut self, ui: &mut egui::Ui, here: &Here, around: &Around, items: &[Item]) -> Option<(usize, Click)> {
        let phone = narrow(ui.ctx());
        let size = crate::icons::side(ui.ctx(), phone);
        let (gap, edge) = if phone { (egui::vec2(16., 14.), egui::vec2(16., 14.)) } else { (egui::vec2(24., 18.), egui::vec2(20., 18.)) };
        let place = self.place.clone().unwrap_or_default();
        let mut hit = None;
        egui::ScrollArea::vertical().id_salt(("icons", around.n)).auto_shrink(false).show_viewport(ui, |ui, view| {
            let wide = ui.max_rect().width();
            let columns = (((wide - 2. * edge.x + gap.x) / (size + gap.x)) as usize).max(1);
            let step = egui::vec2(size, size) + gap;
            let rows = items.len().div_ceil(columns);
            ui.set_height(edge.y * 2. + rows as f32 * step.y - gap.y);
            ui.set_width(wide);
            let from = ui.max_rect().min + edge;
            for (n, i) in items.iter().enumerate() {
                let (r, c) = (n / columns, n % columns);
                let y = r as f32 * step.y;
                if y + edge.y + size < view.top() || y > view.bottom() {
                    continue;
                }
                let rect = Rect::from_min_size(from + egui::vec2(c as f32 * step.x, y), Vec2::splat(size));
                let on = self.selected.contains(&i.entry.key);
                let state = if on { Stand::Chosen } else if !i.open() || around.cut.contains(&place.child(&i.entry.key)) { Stand::Faint } else { Stand::Resting };
                art::xerox(ui, here.look, i.picture(), &i.entry.name, rect, state);
                let resp = ui.interact(rect, ui.scope_id().with(("icon", &i.entry.key)), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, on, &i.entry.name));
                if resp.clicked() || resp.secondary_clicked() {
                    hit = Some((n, Click { menu: resp.secondary_clicked(), double: resp.double_clicked(), key: false }));
                }
            }
            if hit.is_none() {
                hit = self.arrows(ui, items, columns).map(|n| (n, Click { menu: false, double: false, key: true }));
                if let Some((n, _)) = hit {
                    ui.scroll_to_rect(Rect::from_min_size(from + egui::vec2(0., (n / columns) as f32 * step.y), egui::vec2(size, size)).expand(gap.y), None);
                }
            }
        });
        hit
    }

    /// Where an arrow key goes among the icons.
    fn arrows(&self, ui: &egui::Ui, items: &[Item], columns: usize) -> Option<usize> {
        if ui.ctx().memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.clip_rect()) {
            return None;
        }
        let at = self.anchor.as_ref().and_then(|k| items.iter().position(|i| i.entry.key == *k))?;
        let pressed = |k| ui.input(|i| i.key_pressed(k));
        let to = if pressed(Key::ArrowLeft) {
            at.checked_sub(1)
        } else if pressed(Key::ArrowRight) {
            Some(at + 1)
        } else if pressed(Key::ArrowUp) {
            at.checked_sub(columns)
        } else if pressed(Key::ArrowDown) {
            Some(at + columns)
        } else {
            None
        };
        to.filter(|n| *n < items.len())
    }

    /// A click on the item in row `n`, or a key that went there.
    fn clicked(&mut self, ui: &egui::Ui, items: &[Item], n: usize, how: Click) -> Option<Do> {
        let i = items.get(n)?;
        let key = i.entry.key.clone();
        if !i.open() {
            self.selected.clear();
            return None;
        }
        let m = ui.input(|i| i.modifiers);
        if how.menu {
            if !self.selected.contains(&key) {
                self.selected = BTreeSet::from([key.clone()]);
                self.anchor = Some(key);
            }
            self.menu = ui.input(|i| i.pointer.interact_pos());
            return None;
        }
        let anchor = self.anchor.as_ref().and_then(|k| items.iter().position(|i| i.entry.key == *k));
        match anchor {
            Some(a) if m.shift => {
                self.selected = items.iter().take(a.max(n) + 1).skip(a.min(n)).filter(|i| i.open()).map(|i| i.entry.key.clone()).collect();
                if how.key {
                    self.anchor = Some(key);
                }
                return None;
            }
            _ if m.command && !how.key => {
                if !self.selected.remove(&key) {
                    self.selected.insert(key.clone());
                }
            }
            _ => self.selected = BTreeSet::from([key.clone()]),
        }
        self.anchor = Some(key);
        // A finger opens with one touch; the menu is a long one.
        let open = how.double || narrow(ui.ctx()) && !how.key && m.is_none();
        open.then_some(Do::Open)
    }

    fn menu(&mut self, ui: &egui::Ui, around: &Around) -> Option<Do> {
        let at = self.menu?;
        let mut asked = None;
        let mut open = true;
        let some = self.selected.len();
        let in_drawer = self.place.as_ref().is_some_and(|p| !p.path.is_empty());
        let (add, change, remove) = (self.may_add(), in_drawer && self.may(Rights::WRITE), in_drawer && self.may(Rights::REMOVE));
        let folder = self.chosen().iter().any(Item::is_folder);
        egui::Popup::new(ui.scope_id().with("menu"), ui.ctx().clone(), at, ui.layer_id()).open_bool(&mut open).kind(egui::PopupKind::Menu).layout(Layout::top_down_justified(Align::Min)).show(|ui| {
            ui.set_min_width(180.);
            let mut item = |ui: &mut egui::Ui, words: String, may: bool, what: Do| {
                if widgets::menu_item(ui, words, may).clicked() {
                    asked = Some(what);
                }
            };
            if some == 0 {
                item(ui, t!("files-paste"), around.clip && add, Do::Paste);
                ui.separator();
                item(ui, t!("files-upload-menu"), add, Do::Upload);
                item(ui, t!("files-new-folder"), add, Do::NewFolder);
                return;
            }
            item(ui, t!("files-open"), some == 1, Do::Open);
            if around.prints {
                item(ui, t!("files-print"), some == 1 && !folder, Do::Print);
            }
            ui.separator();
            item(ui, t!("files-download"), true, Do::Download);
            ui.separator();
            item(ui, t!("files-cut"), remove, Do::Cut);
            item(ui, t!("files-copy"), in_drawer, Do::Copy);
            item(ui, t!("files-paste"), around.clip && add, Do::Paste);
            ui.separator();
            item(ui, t!("files-rename-menu"), some == 1 && change, Do::Rename);
            item(ui, t!("files-delete-menu"), remove, Do::Delete);
        });
        if !open || asked.is_some() {
            self.menu = None;
        }
        asked
    }
}

/// How an item was chosen.
#[derive(Clone, Copy)]
struct Click {
    menu: bool,
    double: bool,
    /// By an arrow key.
    key: bool,
}

/// What an access list gives, in words.
pub fn access(r: Rights) -> String {
    if r.may(Rights::OWNER) {
        return t!("files-access-owner");
    }
    let parts: Vec<String> = [(Rights::READ, t!("files-access-read")), (Rights::WRITE, t!("files-access-write")), (Rights::ADD, t!("files-access-add")), (Rights::REMOVE, t!("files-access-remove"))].into_iter().filter(|(b, _)| r.may(*b)).map(|(_, w)| w).collect();
    match parts.split_first() {
        None => t!("files-access-none"),
        Some((first, rest)) => {
            let mut letters = first.chars();
            let first: String = letters.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default() + letters.as_str();
            [first].into_iter().chain(rest.iter().cloned()).collect::<Vec<_>>().join(", ")
        }
    }
}
