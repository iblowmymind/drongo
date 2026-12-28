//! The Clearinghouse's objects as one browser: its domains, a search, a
//! tab for each kind of object and the list. The Clearinghouse page is
//! built on it, and so is the card that every field taking a name from the
//! Clearinghouse opens with its magnifier (`field`).

use super::grid::{Col, Grid};
use super::icons::Icon;
use super::kit::{self, Fetch, Here, Sort};
use super::{frame, style, widgets};
use crate::fleet::Connection;
use crate::model::{Domain, FileEntry, Found, SearchPage};
use crate::saved::{Search, Tab};
use crate::xerox_path;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// How many objects a page of the list has.
pub const PAGE: usize = 200;

impl Tab {
    pub const ALL: [Tab; 9] = [Tab::All, Tab::Users, Tab::Groups, Tab::Workstations, Tab::Servers, Tab::Volumes, Tab::Printers, Tab::Services, Tab::Connections];

    pub fn title(self) -> String {
        match self {
            Tab::All => t!("clearinghouse-list-all"),
            Tab::Users => t!("clearinghouse-list-users"),
            Tab::Groups => t!("clearinghouse-list-groups"),
            Tab::Workstations => t!("clearinghouse-list-workstations"),
            Tab::Servers => t!("clearinghouse-list-servers"),
            Tab::Volumes => t!("clearinghouse-list-volumes"),
            Tab::Printers => t!("clearinghouse-list-printers"),
            Tab::Services => t!("clearinghouse-list-services"),
            Tab::Connections => t!("clearinghouse-list-connections"),
        }
    }

    /// The kinds of object on it, as the server names them; none is every
    /// kind.
    pub fn kinds(self) -> &'static [&'static str] {
        match self {
            Tab::All => &[],
            Tab::Users => &["User"],
            Tab::Groups => &["Group"],
            Tab::Workstations => &["Workstation"],
            Tab::Servers => &["Server"],
            Tab::Volumes => &["File Service"],
            Tab::Printers => &["Print Service"],
            Tab::Services => &[
                "Clearinghouse Service",
                "Authentication Service",
                "Mail Service",
                "Mail Gateway",
                "External Communication Service",
                "Interactive Terminal Service",
                "Internetwork Routing Service",
                "Remote Batch Service",
                "Boot Service",
                "Gateway Service",
                "Communications Monitoring Service",
                "Data Base Service",
                "Output Service",
                "PassThru Print Service",
                "Teletex Gateway Service",
                "Librarian Service",
                "Adobe Service",
            ],
            Tab::Connections => &[
                "RS232C Port",
                "TCP-IP Service",
                "IBM 3270 Host",
                "Siemens 9750 Host",
                "Fujitsu 6650 Host",
                "Hitachi 560 Host",
                "Nec 6300 Host",
                "Univac 50 Host",
                "Communication Interface Unit",
            ],
        }
    }

    fn count(self, found: &SearchPage) -> usize {
        let kinds = self.kinds();
        found.kinds.iter().filter(|k| kinds.is_empty() || kinds.contains(&k.kind.as_str())).map(|k| k.count).sum()
    }
}

/// Where a search looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Everywhere,
    Organization(String),
    /// A domain and its organization.
    Domain(String, String),
}

impl Scope {
    fn text(&self) -> String {
        match self {
            Scope::Everywhere => t!("clearinghouse-list-all-domains"),
            Scope::Organization(o) => o.clone(),
            Scope::Domain(d, o) => format!("{d}:{o}"),
        }
    }

    /// The organization and the domain, empty for every one.
    pub fn parts(&self) -> (&str, &str) {
        match self {
            Scope::Everywhere => ("", ""),
            Scope::Organization(o) => (o, ""),
            Scope::Domain(d, o) => (o, d),
        }
    }

    pub fn of(s: &Search) -> Scope {
        match (s.organization.is_empty(), s.domain.is_empty()) {
            (true, _) => Scope::Everywhere,
            (false, true) => Scope::Organization(s.organization.clone()),
            (false, false) => Scope::Domain(s.domain.clone(), s.organization.clone()),
        }
    }
}

/// What the list shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub text: String,
    pub scope: Scope,
    pub tab: Tab,
    pub sort: Sort,
    pub offset: usize,
}

impl Wanted {
    fn params(&self) -> Value {
        let (organization, domain) = self.scope.parts();
        let order = match self.sort.column {
            DOMAIN => "domain",
            ORGANIZATION => "organization",
            _ => "name",
        };
        json!({"text": self.text.trim(), "organization": organization, "domain": domain, "kinds": self.tab.kinds(), "order": order, "descending": self.sort.descending, "offset": self.offset, "limit": PAGE})
    }
}

/// The columns of the list; a list nothing is ticked in starts at `NAME`.
const TICK: usize = 0;
const NAME: usize = 1;
const DOMAIN: usize = 2;
const ORGANIZATION: usize = 3;
const DIRECT: usize = 4;

#[derive(Default)]
pub struct Browser {
    pub wanted: Wanted,
    asked: Option<Wanted>,
    pub found: Fetch<SearchPage>,
    domain_filter: String,
    /// Organizations closed in the tree.
    closed: BTreeSet<String>,
}

impl Browser {
    /// Ask for what is wanted, again once in a while.
    pub fn keep_fresh(&mut self, conn: &mut Connection) {
        if self.asked.as_ref() != Some(&self.wanted) {
            self.asked = Some(self.wanted.clone());
            self.found.expire();
        }
        self.found.keep_fresh(conn, "chs.search", self.wanted.params(), Duration::from_secs(15));
    }

    pub fn rows(&self) -> Vec<Found> {
        self.found.ok().map(|f| f.objects.clone()).unwrap_or_default()
    }

    /// The organizations and their domains; `menu` is what a domain's
    /// context menu offers. True when another was chosen.
    pub fn tree(&mut self, ui: &mut egui::Ui, domains: &[Domain], mut menu: impl FnMut(&mut egui::Ui, &Domain)) -> bool {
        frame::bar(ui, |ui| kit::filter(ui, &mut self.domain_filter, &t!("clearinghouse-list-filter-domains"), f32::INFINITY));
        let mut organizations: BTreeMap<&str, Vec<&Domain>> = BTreeMap::new();
        for d in domains.iter().filter(|d| kit::matches(&self.domain_filter, &format!("{}:{}", d.domain, d.organization))) {
            organizations.entry(&d.organization).or_default().push(d);
        }
        let quiet = style::secondary(ui.visuals());
        let mut go = None;
        egui::ScrollArea::vertical().id_salt("domains").auto_shrink([false, false]).show(ui, |ui| {
            let mut row = |ui: &mut egui::Ui, indent: f32, name: String, n: usize, scope: Scope| {
                let r = frame::name_row(ui, indent, RichText::new(name), self.wanted.scope == scope);
                frame::at_right(ui, r.rect, 10., &kit::count(n as f64), quiet);
                if r.clicked() {
                    go = Some(scope);
                }
                r
            };
            row(ui, frame::EDGE, t!("clearinghouse-list-all-organizations"), domains.iter().map(|d| d.objects).sum(), Scope::Everywhere);
            for (organization, all) in &organizations {
                let open = !self.closed.contains(*organization) || !self.domain_filter.trim().is_empty();
                let r = row(ui, 24., (*organization).to_string(), all.iter().map(|d| d.objects).sum(), Scope::Organization((*organization).to_string()));
                let at = egui::pos2(r.rect.left() + 14., r.rect.center().y);
                frame::twist(ui, at, open);
                if r.clicked() && r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + 22.) && !self.closed.remove(*organization) {
                    self.closed.insert((*organization).to_string());
                }
                if !open {
                    continue;
                }
                for d in all {
                    let r = row(ui, 38., d.domain.clone(), d.objects, Scope::Domain(d.domain.clone(), d.organization.clone()));
                    r.context_menu(|ui| menu(ui, d));
                }
            }
        });
        let Some(scope) = go.filter(|s| *s != self.wanted.scope) else { return false };
        self.wanted.scope = scope;
        self.wanted.offset = 0;
        true
    }

    /// The search field and where it looks; `right` adds what is at the
    /// right of them.
    pub fn search_bar(&mut self, ui: &mut egui::Ui, right: impl FnOnce(&mut egui::Ui, &Wanted)) -> egui::Response {
        frame::bar(ui, |ui| {
            let r = kit::filter(ui, &mut self.wanted.text, &t!("clearinghouse-list-search-hint"), 300.);
            if r.changed() {
                self.wanted.offset = 0;
            }
            ui.label(t!("clearinghouse-list-search-in"));
            ui.label(widgets::strong(ui, self.wanted.scope.text()));
            frame::right(ui, |ui| right(ui, &self.wanted));
            r
        })
    }

    /// A tab for each kind of object, with how many there are. True when
    /// another was chosen.
    pub fn tabs(&mut self, ui: &mut egui::Ui) -> bool {
        let found = self.found.ok();
        let tabs = Tab::ALL.map(|t| {
            let tab = frame::Tab::new(t, t.title());
            match found {
                Some(f) => tab.count(t.count(f)),
                None => tab,
            }
        });
        let changed = frame::tabs_over(ui, &tabs, &mut self.wanted.tab, |_| {});
        if changed {
            self.wanted.offset = 0;
        }
        changed
    }

    /// The objects found, with boxes to tick when `ticked` is given;
    /// returns the one clicked.
    pub fn list(&mut self, ui: &mut egui::Ui, id: &str, selected: Option<&str>, mut ticked: Option<&mut BTreeSet<String>>) -> Option<String> {
        let rows = self.rows();
        if self.found.ok().is_none() {
            self.found.show(ui);
            return None;
        }
        let first = if ticked.is_some() { TICK } else { NAME };
        let all = [
            Col::new("", 30.),
            Col::rest(t!("clearinghouse-list-column-name")),
            Col::new(t!("clearinghouse-list-column-domain"), 130.),
            Col::new(t!("clearinghouse-list-column-organization"), 130.),
            Col::new(t!("clearinghouse-list-column-access"), 100.).right(),
            Col::new(t!("clearinghouse-list-column-owner"), 80.).right(),
        ];
        // What an object reaches is for the page about it.
        let columns: Vec<Col> = all.into_iter().take(if ticked.is_some() { DIRECT + 2 } else { DIRECT }).skip(first).collect();
        let at = rows.iter().position(|f| Some(f.name.as_str()) == selected);
        let mut sort = Sort { column: self.wanted.sort.column.max(NAME) - first, ..self.wanted.sort };
        let number = |n: usize| if n == 0 { String::new() } else { kit::count(n as f64) };
        let mut flip = None;
        let boxes = ticked.as_ref().map(|t| kit::Ticked::of(rows.iter().map(|f| t.contains(&f.name))));
        let clicked = Grid::new(id, &columns).sort(&mut sort).selected(at).ticks(boxes).show(ui, rows.len(), |r, c, ui| {
            let Some(f) = rows.get(r) else { return };
            match c + first {
                TICK => {
                    let mut on = ticked.as_ref().is_some_and(|t| t.contains(&f.name));
                    if ui.add(egui::Checkbox::without_text(&mut on)).clicked() {
                        flip = Some(f.name.clone());
                    }
                }
                NAME => {
                    ui.label(widgets::strong(ui, short(&f.name)));
                    if let Some(a) = &f.alias {
                        widgets::quiet(ui, short(a));
                    }
                }
                c @ (DOMAIN | ORGANIZATION) => drop(ui.label(f.name.split(':').nth(c - 1).unwrap_or(""))),
                DIRECT => drop(ui.label(number(f.access_entries))),
                _ => drop(ui.label(number(f.drawers_owned))),
            }
        });
        match (clicked.heading.map(|h| h + first), ticked.as_deref_mut()) {
            // The box over the boxes ticks every one shown, or none.
            (Some(TICK), Some(ticked)) => {
                for f in &rows {
                    if boxes == Some(kit::Ticked::All) {
                        ticked.remove(&f.name);
                    } else {
                        ticked.insert(f.name.clone());
                    }
                }
            }
            (Some(NAME..=ORGANIZATION), _) => {
                self.wanted.sort = Sort { column: sort.column + first, ..sort };
                self.wanted.offset = 0;
            }
            (Some(_) | None, _) => {}
        }
        let mut chosen = None;
        if let Some(f) = clicked.row.and_then(|r| rows.get(r)) {
            if clicked.column + first == TICK && clicked.clicked {
                flip = Some(f.name.clone());
            } else {
                chosen = Some(f.name.clone());
            }
        }
        if let (Some(name), Some(ticked)) = (flip, ticked) {
            if !ticked.remove(&name) {
                ticked.insert(name);
            }
        }
        chosen
    }

    /// Which of the objects found are shown, and the pages before and after.
    pub fn pager(&mut self, ui: &mut egui::Ui) {
        let (total, shown) = self.found.ok().map_or((0, 0), |f| (f.total, f.objects.len()));
        frame::pager(ui, &mut self.wanted.offset, shown, total, PAGE);
    }
}

pub use xerox_path::short;

/// What a field takes from the Clearinghouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// An object of the tab's kinds.
    One(Tab),
    /// A user, or anything else a group or an access list can hold.
    Member,
    /// A folder of a volume, `[Volume]<Drawer>Folder>`: a volume from the
    /// Clearinghouse, then a drawer and folders on it.
    Folder,
}

impl Takes {
    /// The tab its card opens on.
    fn tab(self) -> Tab {
        match self {
            Takes::One(tab) => tab,
            Takes::Member => Tab::Users,
            Takes::Folder => Tab::Volumes,
        }
    }

    /// The kinds offered while a name is typed.
    fn kinds(self) -> &'static [&'static str] {
        match self {
            Takes::One(tab) => tab.kinds(),
            Takes::Member => &[],
            Takes::Folder => Tab::Volumes.kinds(),
        }
    }
}

/// The card a field's magnifier opened.
struct Card {
    field: egui::Id,
    browser: Browser,
    takes: Takes,
    /// The folder looked in, once its volume is chosen.
    folder: Option<Folder>,
}

/// What to do after a look into a folder.
enum Step {
    /// Back to the volumes.
    Volumes,
    Choose,
}

/// A folder of a volume being looked in.
#[derive(Default)]
struct Folder {
    /// The volume's Clearinghouse name.
    volume: String,
    /// The drawer, then the folders in it.
    path: Vec<String>,
    list: Fetch<Vec<FileEntry>>,
    asked: Option<Vec<String>>,
}

impl Folder {
    /// The folder `text` names, if its volume is one of `volumes`.
    fn of<'a>(text: &str, mut volumes: impl Iterator<Item = &'a str>) -> Option<Folder> {
        let (volume, path) = xerox_path::read(text);
        let volume = volumes.find(|v| volume.is_some_and(|named| short(v).eq_ignore_ascii_case(short(named))))?.to_string();
        Some(Folder { volume, path, ..Folder::default() })
    }

    /// As the field takes it.
    fn text(&self) -> String {
        xerox_path::folder(short(&self.volume), &self.path)
    }

    /// The folder's own folders and files; clicking a folder goes into it.
    fn show(&mut self, ui: &mut egui::Ui, here: &mut Here) -> Option<Step> {
        let mut step = None;
        if self.asked.as_ref() != Some(&self.path) {
            self.list = Fetch::default();
            self.asked = Some(self.path.clone());
        }
        self.list.keep_fresh(here.conn, "fs.browse", json!({"volume": self.volume, "path": self.path.join("/")}), Duration::from_secs(30));
        frame::bar(ui, |ui| {
            if widgets::icon_edge_button(ui, Icon::Up, &t!("clearinghouse-list-up")).clicked() && self.path.pop().is_none() {
                step = Some(Step::Volumes);
            }
            ui.label(widgets::strong(ui, self.text()));
        });
        frame::foot(ui, "entries-folder-foot", |ui| {
            frame::right(ui, |ui| {
                let there = self.list.ok().is_some();
                if ui.add_enabled(there, widgets::primary_button(ui, &t!("clearinghouse-list-choose-folder"), false)).clicked() {
                    step = Some(Step::Choose);
                }
            });
        });
        if self.list.ok().is_none() {
            frame::padded(ui, |ui| self.list.show(ui));
            return step;
        }
        let rows = self.list.ok().map(|l| kit::newest(l)).unwrap_or_default();
        let columns = [Col::rest(t!("clearinghouse-list-column-name")), Col::new(t!("clearinghouse-list-column-size"), 100.).right()];
        let clicked = Grid::new("entries-folder", &columns).show(ui, rows.len(), |r, c, ui| {
            let Some(e) = rows.get(r) else { return };
            match (c, e.is_directory) {
                (0, folder) => {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(14., 14.), egui::Sense::hover());
                    let (icon, name) = if folder { (Icon::Folder, widgets::strong(ui, &e.name)) } else { (Icon::File, RichText::new(&e.name).color(style::secondary(ui.visuals()))) };
                    super::icons::paint(ui.painter(), icon, rect.center(), 14., ui.visuals().text_color());
                    ui.label(name);
                }
                (_, true) => {}
                (_, false) => drop(widgets::quiet(ui, e.size.map_or_else(String::new, |s| kit::bytes(s as f64)))),
            }
        });
        if let Some(e) = clicked.row.and_then(|r| rows.get(r)).filter(|e| e.is_directory) {
            self.path.push(e.name.clone());
        }
        step
    }
}

/// The names offered to the field typed in, and the card that is open.
/// One serves every field of a server's pages.
#[derive(Default)]
pub struct Finder {
    /// The field names are offered for, while they are shown.
    typing: Option<egui::Id>,
    asked: Option<(String, Takes)>,
    found: Fetch<SearchPage>,
    card: Option<Card>,
}

/// A field for a name from the Clearinghouse. It offers those that match
/// what is typed, and its magnifier opens a card to choose one in.
pub fn field(ui: &mut egui::Ui, here: &mut Here, text: &mut String, width: f32, takes: Takes) {
    field_with(ui, here, text, width, takes, "")
}

/// The same, with a hint of what else the field takes.
pub fn field_with(ui: &mut egui::Ui, here: &mut Here, text: &mut String, width: f32, takes: Takes, hint: &str) {
    let mut finder = std::mem::take(here.finder);
    finder.field(ui, here, text, width, takes, hint);
    *here.finder = finder;
}

impl Finder {
    fn field(&mut self, ui: &mut egui::Ui, here: &mut Here, text: &mut String, width: f32, takes: Takes, hint: &str) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let r = ui.add(widgets::text_edit(text).hint_text(hint).desired_width(width));
            let open = ui.add_enabled_ui(here.may("chs.search"), |ui| widgets::icon_edge_button(ui, Icon::Search, &t!("clearinghouse-list-choose"))).inner;
            if open.clicked() {
                self.typing = None;
                let wanted = Wanted { tab: takes.tab(), ..Wanted::default() };
                let folder = (takes == Takes::Folder).then(|| Folder::of(text, here.snap.volumes.iter().flatten().map(|v| v.name.as_str()))).flatten();
                self.card = Some(Card { field: r.id, browser: Browser { wanted, ..Browser::default() }, takes, folder });
            }
            if takes != Takes::Folder {
                self.offer(ui, here, &r, text, takes);
            }
            if self.card.as_ref().is_some_and(|c| c.field == r.id) {
                self.show_card(ui.ctx(), here, text);
            }
        });
    }

    /// The names that match what is typed, under the field.
    fn offer(&mut self, ui: &egui::Ui, here: &mut Here, r: &egui::Response, text: &mut String, takes: Takes) {
        if r.changed() {
            self.typing = Some(r.id);
        }
        if self.typing != Some(r.id) || text.trim().is_empty() {
            return;
        }
        let asked = Some((text.trim().to_string(), takes));
        if self.asked != asked {
            self.asked = asked;
            self.found.expire();
        }
        self.found.keep_fresh(here.conn, "chs.search", json!({"text": text.trim(), "kinds": takes.kinds(), "limit": 8}), Duration::from_secs(60));
        let found: Vec<String> = self.found.ok().map(|f| f.objects.iter().map(|o| o.name.clone()).collect()).unwrap_or_default();
        let mut chosen = None;
        let area = egui::Area::new(r.id.with("found")).order(egui::Order::Tooltip).fixed_pos(r.rect.left_bottom() + egui::vec2(0., 2.)).show(ui.ctx(), |ui| {
            if found.is_empty() {
                return;
            }
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(1)).show(ui, |ui| {
                ui.set_width(r.rect.width().max(260.));
                ui.spacing_mut().item_spacing.y = 0.;
                for n in &found {
                    if frame::name_row(ui, 8., RichText::new(n), n == text).clicked() {
                        chosen = Some(n.clone());
                    }
                }
            });
        });
        let elsewhere = ui.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !r.contains_pointer();
        let key = |k| ui.input(|i| i.key_pressed(k));
        if let Some(n) = chosen {
            *text = n;
            self.typing = None;
        } else if elsewhere || key(egui::Key::Escape) || key(egui::Key::Enter) || key(egui::Key::Tab) {
            self.typing = None;
        }
    }

    /// The Clearinghouse over the dimmed window; the object clicked fills
    /// the field in.
    fn show_card(&mut self, ctx: &egui::Context, here: &mut Here, text: &mut String) {
        let Some(card) = &mut self.card else { return };
        let mut close = false;
        let mut chosen = None;
        let screen = ctx.content_rect();
        let size = egui::vec2((screen.width() - 80.).clamp(360., 960.), (screen.height() - 80.).clamp(240., 560.));
        let style = ctx.global_style();
        let fill = egui::Frame::popup(&style).fill(style::page_fill(&style.visuals)).inner_margin(egui::Margin::same(1)).corner_radius(style::CARD_RADIUS);
        let modal = egui::Modal::new(egui::Id::unique("drongo-manager-entries")).frame(fill).backdrop_color(egui::Color32::from_black_alpha(110)).show(ctx, |ui| {
            ui.set_min_size(size);
            ui.set_max_size(size);
            ui.spacing_mut().item_spacing.y = 0.;
            let title = frame::title(ui, &t!("clearinghouse-list-choose"), |ui| frame::right(ui, |ui| widgets::icon_button(ui, Icon::Cross, false, &t!("clearinghouse-list-close"))));
            close = title.clicked();
            let top = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), top - 0.5, style::line(ui.visuals()));
            if let Some(folder) = &mut card.folder {
                match folder.show(ui, here) {
                    Some(Step::Volumes) => card.folder = None,
                    Some(Step::Choose) => chosen = Some(folder.text()),
                    None => {}
                }
                return;
            }
            let domains = here.snap.domains.clone().unwrap_or_default();
            let b = &mut card.browser;
            frame::pane(ui, frame::At::Left, "entries-domains", 190., |ui| b.tree(ui, &domains, |_, _| {}));
            let search = b.search_bar(ui, |_, _| {});
            // Typing searches at once.
            if ui.memory(|m| m.focused().is_none()) {
                search.request_focus();
            }
            b.keep_fresh(here.conn);
            b.tabs(ui);
            frame::foot(ui, "entries-foot", |ui| frame::right(ui, |ui| b.pager(ui)));
            chosen = b.list(ui, "entries-list", None, None);
            if card.takes == Takes::Folder {
                if let Some(volume) = chosen.take() {
                    let folder = Folder { volume, ..Folder::default() };
                    if here.may("fs.browse") {
                        card.folder = Some(folder);
                    } else {
                        chosen = Some(folder.text());
                    }
                }
            }
        });
        if let Some(n) = &chosen {
            text.clone_from(n);
        }
        if close || chosen.is_some() || modal.should_close() {
            self.card = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::KindCount;

    #[test]
    fn a_tab_counts_every_kind_on_it_and_all_counts_those_without_a_tab() {
        let kinds = [("User", 40), ("File Service", 3), ("Authentication Service", 2), ("Mail Service", 1), ("IBM 3270 Host", 5), ("Other", 7)];
        let found = SearchPage { kinds: kinds.map(|(kind, count)| KindCount { kind: kind.into(), count }).to_vec(), ..SearchPage::default() };
        let counts = Tab::ALL.map(|t| t.count(&found));
        assert_eq!(counts, [58, 40, 0, 0, 0, 3, 0, 3, 5]);
    }

    #[test]
    fn a_folder_typed_is_the_one_its_card_opens_in_and_is_written_back_the_same() {
        let volumes = ["Archive:Home:Xerox", "Cyan:Home:Xerox"];
        for text in ["[Cyan]", "[Cyan]<Boot Files>", "[Cyan]<Boot Files>New>Alto>"] {
            let f = Folder::of(text, volumes.into_iter()).unwrap();
            assert_eq!((f.volume.as_str(), f.text().as_str()), ("Cyan:Home:Xerox", text));
        }
        assert!(Folder::of("[Nowhere]<Boot>", volumes.into_iter()).is_none() && Folder::of("Cyan", volumes.into_iter()).is_none());
    }

    #[test]
    fn a_tab_asks_the_server_for_its_own_kinds() {
        let w = Wanted { tab: Tab::Volumes, ..Wanted::default() };
        assert_eq!(w.params()["kinds"], json!(["File Service"]));
        assert_eq!(Wanted::default().params()["kinds"], json!([]), "every kind");
        assert_eq!(Takes::Member.kinds(), Tab::All.kinds(), "a group can be a member too");
    }
}
