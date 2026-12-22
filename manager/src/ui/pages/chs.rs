//! The Clearinghouse: its organizations and domains, a search over all
//! or one of them, and what the chosen object is, reaches and belongs
//! to, with the changes the Executive's Clearinghouse commands make.

use super::super::grid::{Col, Grid, ROW};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::model::{ChObject, Domain, Found, Property, Reach, Rights, SearchPage, Workstation};
use crate::saved::Search;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The well-known property numbers, by their names' message ids.
pub const PROPERTIES: &[(u32, &str)] = &[
    (3, t_id!("chs-property-members")),
    (4, t_id!("chs-property-address-list")),
    (6, t_id!("chs-property-authentication-keys")),
    (8, t_id!("chs-property-authentication-level")),
    (31, t_id!("chs-property-mailboxes")),
    (10000, t_id!("chs-property-file-service")),
    (10001, t_id!("chs-property-print-service")),
    (10002, t_id!("chs-property-internetwork-routing-service")),
    (10003, t_id!("chs-property-user")),
    (10004, t_id!("chs-property-mail-service")),
    (10005, t_id!("chs-property-workstation")),
    (10006, t_id!("chs-property-external-communication-service")),
    (10007, t_id!("chs-property-rs232c-port")),
    (10008, t_id!("chs-property-interactive-terminal-service")),
    (10009, t_id!("chs-property-gateway-service")),
    (10010, t_id!("chs-property-ibm-3270-host")),
    (10011, t_id!("chs-property-mail-gateway")),
    (10016, t_id!("chs-property-authentication-service")),
    (10017, t_id!("chs-property-remote-batch-service")),
    (10018, t_id!("chs-property-network")),
    (10020, t_id!("chs-property-communications-interface-unit")),
    (10021, t_id!("chs-property-clearinghouse-service")),
    (10022, t_id!("chs-property-user-group")),
    (10025, t_id!("chs-property-boot-service")),
    (20000, t_id!("chs-property-user-data")),
    (20001, t_id!("chs-property-rs232c-data")),
    (20101, t_id!("chs-property-user-password")),
    (30005, t_id!("chs-property-associated-workstation")),
    (0x4452_0001, t_id!("chs-property-workarounds")),
];

pub fn property_name(n: u32) -> String {
    PROPERTIES.iter().find(|(p, _)| *p == n).map_or_else(|| t!("chs-property-unknown", number = n), |(_, id)| crate::i18n::text(id, None))
}

/// How many objects a page of the list has.
const PAGE: usize = 200;
/// The most tabs of kinds; the others are in a menu after them.
const TABS: usize = 6;
/// The kinds of the objects behind a user's home and a group's members,
/// as the server names them.
const FILE_SERVICE: &str = "File Service";
const GROUP: &str = "Group";
const USER: &str = "User";
const WORKSTATION: &str = "Workstation";

/// The objects of a kind, as a tab names them.
fn kind_title(kind: &str) -> String {
    match kind {
        "" => t!("chs-kinds-all"),
        USER => t!("chs-kinds-users"),
        GROUP => t!("chs-kinds-groups"),
        "Workstation" => t!("chs-kinds-workstations"),
        "Server" => t!("chs-kinds-servers"),
        "Clearinghouse Service" => t!("chs-kinds-clearinghouse-services"),
        FILE_SERVICE => t!("chs-kinds-file-services"),
        "Print Service" => t!("chs-kinds-print-services"),
        "Mail Service" => t!("chs-kinds-mail-services"),
        "RS-232-C Port" => t!("chs-kinds-ports"),
        "Other" => t!("chs-kinds-other"),
        other => other.to_string(),
    }
}

/// What Add Object adds, in the order the menu offers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    User,
    Group,
    Workstation,
    Alias,
    Member,
    Domain,
    Other,
}

impl Kind {
    const ALL: [Kind; 7] = [Kind::User, Kind::Group, Kind::Workstation, Kind::Alias, Kind::Member, Kind::Domain, Kind::Other];

    fn text(self) -> String {
        match self {
            Kind::User => t!("chs-kind-user"),
            Kind::Group => t!("chs-kind-group"),
            Kind::Workstation => t!("chs-kind-workstation"),
            Kind::Alias => t!("chs-kind-alias"),
            Kind::Member => t!("chs-kind-member"),
            Kind::Domain => t!("chs-kind-domain"),
            Kind::Other => t!("chs-kind-other"),
        }
    }

    fn method(self) -> &'static str {
        match self {
            Kind::User => "chs.user.add",
            Kind::Group => "chs.group.add",
            Kind::Workstation => "chs.workstation.add",
            Kind::Alias => "chs.alias.add",
            Kind::Member => "chs.member.add",
            Kind::Domain => "chs.domain.add",
            Kind::Other => "chs.create",
        }
    }
}

/// Every field Add Object may ask for; each kind uses the ones the
/// Executive's command for it asks.
#[derive(Default)]
struct AddForm {
    kind: Kind,
    first: String,
    last: String,
    name: String,
    password: String,
    again: String,
    description: String,
    home: String,
    aliases: String,
    target: String,
    organization: String,
    /// The domain names are in that are typed without one.
    domain: String,
    /// The organization shown: a domain's when its own is left blank.
    current_organization: String,
}

impl AddForm {
    /// The change to send, with what to say when it is done, or why it
    /// can't be sent yet. `qualify` completes a name in the domain shown.
    fn request(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), String> {
        let (done, params) = self.change(qualify)?;
        let named = |k: &str| params.get(k).and_then(Value::as_str).is_none_or(|n| n.contains(':'));
        if ["name", "alias", "member"].into_iter().all(named) { Ok((done, params)) } else { Err(t!("chs-error-no-domain")) }
    }

    fn change(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), String> {
        let given = |s: &str| !s.trim().is_empty();
        let name = || qualify(&self.name);
        let description = self.description.trim();
        match self.kind {
            Kind::User => {
                let full = [self.first.trim(), self.last.trim()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
                if full.is_empty() {
                    return Err(t!("chs-error-user-name"));
                }
                if full.len() > 40 {
                    return Err(t!("chs-error-name-too-long"));
                }
                if self.password.is_empty() {
                    return Err(t!("chs-error-password"));
                }
                if self.password != self.again {
                    return Err(t!("chs-error-passwords-differ"));
                }
                let full = qualify(&full);
                let mut p = serde_json::Map::new();
                p.insert("name".into(), json!(full));
                p.insert("password".into(), json!(self.password));
                p.insert("description".into(), json!(description));
                if given(&self.home) {
                    p.insert("fileService".into(), json!(qualify(&self.home)));
                }
                let aliases: Vec<String> = self.aliases.split(',').filter(|a| given(a)).map(qualify).collect();
                if !aliases.is_empty() {
                    p.insert("aliases".into(), json!(aliases));
                }
                Ok((t!("chs-added-user", name = full), Value::Object(p)))
            }
            Kind::Group | Kind::Workstation => {
                if !given(&self.name) {
                    return Err(t!("chs-error-name"));
                }
                let done = if self.kind == Kind::Group { t!("chs-added-group", name = name()) } else { t!("chs-added-workstation", name = name()) };
                Ok((done, json!({"name": name(), "description": description})))
            }
            Kind::Alias => {
                if !given(&self.target) || !given(&self.name) {
                    return Err(t!("chs-error-alias"));
                }
                let alias = name();
                Ok((t!("chs-added-alias", alias = alias), json!({"alias": alias, "name": qualify(&self.target)})))
            }
            Kind::Member => {
                if !given(&self.target) || !given(&self.name) {
                    return Err(t!("chs-error-member"));
                }
                let (group, member) = (qualify(&self.target), qualify(&self.name));
                Ok((t!("chs-added-member", member = member, group = group), json!({"name": group, "property": 3, "member": member})))
            }
            Kind::Domain => {
                // A blank organization is the one shown.
                let d = self.name.trim();
                let o = if self.organization.trim().is_empty() { self.current_organization.trim() } else { self.organization.trim() };
                if d.is_empty() || o.is_empty() || d.contains(':') || o.contains(':') {
                    return Err(t!("chs-error-domain"));
                }
                Ok((t!("chs-added-domain", domain = format!("{d}:{o}")), json!({"domain": format!("{d}:{o}")})))
            }
            Kind::Other => {
                if !given(&self.name) {
                    return Err(t!("chs-error-name"));
                }
                Ok((t!("chs-created", name = name()), json!({"name": name()})))
            }
        }
    }
}

/// What to say when a change is made, and the change.
type Change = (String, &'static str, Value);

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Add(Box<AddForm>),
    Password { password: String, again: String },
    Aliases { alias: String },
    /// Add these to a group.
    Join { names: Vec<String>, group: String },
    /// Give these users a home File Service.
    Home { names: Vec<String>, home: String },
    Item { property: u32, text: String },
    Member { property: u32, member: String },
    Save { name: String },
}

/// Where a search looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Scope {
    #[default]
    Everywhere,
    Organization(String),
    /// A domain and its organization.
    Domain(String, String),
}

impl Scope {
    fn text(&self) -> String {
        match self {
            Scope::Everywhere => t!("chs-all-domains"),
            Scope::Organization(o) => o.clone(),
            Scope::Domain(d, o) => format!("{d}:{o}"),
        }
    }

    /// The organization and the domain, empty for every one.
    fn parts(&self) -> (&str, &str) {
        match self {
            Scope::Everywhere => ("", ""),
            Scope::Organization(o) => (o, ""),
            Scope::Domain(d, o) => (o, d),
        }
    }
}

/// What the list shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Wanted {
    text: String,
    scope: Scope,
    kind: String,
    sort: Sort,
    offset: usize,
}

impl Wanted {
    fn params(&self) -> Value {
        let (organization, domain) = self.scope.parts();
        let order = match self.sort.column {
            DOMAIN => "domain",
            ORGANIZATION => "organization",
            _ => "name",
        };
        json!({"text": self.text.trim(), "organization": organization, "domain": domain, "kind": self.kind, "order": order, "descending": self.sort.descending, "offset": self.offset, "limit": PAGE})
    }
}

/// The columns of the list.
const TICK: usize = 0;
const NAME: usize = 1;
const DOMAIN: usize = 2;
const ORGANIZATION: usize = 3;
const DIRECT: usize = 4;

/// The names a field offers for what is typed in it.
#[derive(Default)]
struct Finder {
    /// The field they are for, while they are shown.
    field: Option<egui::Id>,
    asked: (String, &'static str),
    found: Fetch<SearchPage>,
}

/// What the form of an object holds until Save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    description: String,
    home: String,
    /// A workstation's: which machine it is, and its workarounds.
    processor: String,
    workarounds: BTreeSet<String>,
}

impl Edit {
    fn of(o: &ChObject, machine: Option<&Workstation>) -> Edit {
        Edit {
            description: o.description.clone().unwrap_or_default(),
            home: o.home.clone().unwrap_or_default(),
            processor: machine.and_then(|m| m.processor.clone()).unwrap_or_default(),
            workarounds: machine.iter().flat_map(|m| m.workarounds.iter().cloned()).collect(),
        }
    }

    /// Workarounds are for the machine with the processor number given.
    fn complete(&self) -> bool {
        self.workarounds.is_empty() || !self.processor.trim().is_empty()
    }

    /// What `chs.workstation.set` is sent, if anything of it changed.
    fn machine(&self, was: &Edit, name: &str) -> Option<Value> {
        let processor = self.processor.trim();
        (processor != was.processor || self.workarounds != was.workarounds).then(|| {
            let processor = if processor.is_empty() { Value::Null } else { json!(processor) };
            json!({"name": name, "processor": processor, "workarounds": self.workarounds})
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum About {
    #[default]
    Access,
    MemberOf,
    Members,
    Properties,
}

#[derive(Default)]
pub struct State {
    wanted: Wanted,
    asked: Option<Wanted>,
    found: Fetch<SearchPage>,
    domain_filter: String,
    /// Organizations closed in the tree.
    closed: BTreeSet<String>,
    ticked: BTreeSet<String>,
    selected: Option<String>,
    object: Fetch<ChObject>,
    reach: Fetch<Reach>,
    /// The object's machine, when it is a workstation.
    machine: Fetch<Workstation>,
    /// The workarounds there are.
    workarounds: Fetch<Vec<String>>,
    /// The object `object`, `reach` and `machine` are of.
    of: Option<String>,
    /// The form as the server had it, and as edited.
    was: Option<Edit>,
    edit: Edit,
    about: About,
    about_filter: String,
    member: Option<String>,
    finder: Finder,
    dialog: Dialog,
    /// Read again once the changes asked for are made.
    reread: bool,
}

/// The domain of a full name, as "PARC:Xerox".
fn domain_part(name: &str) -> &str {
    name.split_once(':').map_or("", |(_, d)| d)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "CHS", &t!("chs-title"), |ui, here| {
        if here.button(ui, "chs.domain.add", &t!("chs-add-domain-button")) {
            st.dialog = Dialog::Add(Box::new(AddForm { kind: Kind::Domain, ..AddForm::default() }));
        }
        if here.button(ui, "chs.create", &t!("chs-add-object-button")) {
            let domain = match &st.wanted.scope {
                Scope::Domain(d, o) => format!("{d}:{o}"),
                Scope::Everywhere | Scope::Organization(_) => String::new(),
            };
            st.dialog = Dialog::Add(Box::new(AddForm { domain, ..AddForm::default() }));
        }
    });
    let domains = here.snap.domains.clone().unwrap_or_default();
    here.status.push(t!("chs-status", count = kit::count(domains.iter().map(|d| d.objects as f64).sum())));
    if st.reread && here.settled() {
        st.reread = false;
        st.found.expire();
        st.object.expire();
        st.reach.expire();
        st.machine.expire();
    }
    let line = style::line(ui.visuals());
    let top = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), top - 0.5, line);
    frame::pane(ui, frame::At::Left, "chs-domains", 206., |ui| tree(ui, here, st, &domains));
    search_bar(ui, here, st);
    if st.asked.as_ref() != Some(&st.wanted) {
        st.asked = Some(st.wanted.clone());
        st.found.expire();
    }
    st.found.keep_fresh(here.conn, "chs.search", st.wanted.params(), Duration::from_secs(15));
    kind_tabs(ui, st);
    if st.selected.is_some() {
        frame::pane(ui, frame::At::Bottom, "chs-object", 270., |ui| object_pane(ui, here, st));
    }
    let rows = st.found.ok().map(|f| f.objects.clone()).unwrap_or_default();
    egui::Panel::bottom("chs-selection").exact_size(34.).frame(egui::Frame::new()).show(ui, |ui| selection_bar(ui, here, st, &rows));
    if st.found.ok().is_some() {
        list(ui, st, &rows);
    } else {
        st.found.show(ui);
    }
    dialogs(ui.ctx(), here, st);
}

fn tree(ui: &mut egui::Ui, here: &mut Here, st: &mut State, domains: &[Domain]) {
    frame::bar(ui, |ui| kit::filter(ui, &mut st.domain_filter, &t!("chs-filter-domains"), f32::INFINITY));
    if !here.searches.is_empty() {
        let height = 30. + ROW * here.searches.len().min(8) as f32;
        egui::Panel::bottom("chs-saved").exact_size(height).frame(egui::Frame::new()).show(ui, |ui| saved_searches(ui, here, st));
    }
    let mut organizations: BTreeMap<&str, Vec<&Domain>> = BTreeMap::new();
    for d in domains.iter().filter(|d| kit::matches(&st.domain_filter, &format!("{}:{}", d.domain, d.organization))) {
        organizations.entry(&d.organization).or_default().push(d);
    }
    let quiet = style::secondary(ui.visuals());
    let mut go = None;
    egui::ScrollArea::vertical().id_salt("domains").auto_shrink([false, false]).show(ui, |ui| {
        let size = |n: usize| kit::count(n as f64);
        let mut row = |ui: &mut egui::Ui, indent: f32, name: String, n: usize, scope: Scope| {
            let r = frame::name_row(ui, indent, RichText::new(name), st.wanted.scope == scope);
            frame::at_right(ui, r.rect, 10., &size(n), quiet);
            if r.clicked() {
                go = Some(scope);
            }
            r
        };
        row(ui, frame::EDGE, t!("chs-all-organizations"), domains.iter().map(|d| d.objects).sum(), Scope::Everywhere);
        for (organization, all) in &organizations {
            let open = !st.closed.contains(*organization) || !st.domain_filter.trim().is_empty();
            let r = row(ui, 24., (*organization).to_string(), all.iter().map(|d| d.objects).sum(), Scope::Organization((*organization).to_string()));
            let at = egui::pos2(r.rect.left() + 14., r.rect.center().y);
            frame::twist(ui, at, open);
            if r.clicked() && r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + 22.) && !st.closed.remove(*organization) {
                st.closed.insert((*organization).to_string());
            }
            if !open {
                continue;
            }
            for d in all {
                let r = row(ui, 38., d.domain.clone(), d.objects, Scope::Domain(d.domain.clone(), d.organization.clone()));
                r.context_menu(|ui| {
                    if here.button(ui, "chs.domain.delete", &t!("chs-delete-domain-button")) {
                        delete_domain(here, &format!("{}:{}", d.domain, d.organization));
                        st.reread = true;
                    }
                });
            }
        }
    });
    if let Some(scope) = go {
        st.wanted.scope = scope;
        st.wanted.offset = 0;
    }
}

fn delete_domain(here: &mut Here, full: &str) {
    here.confirm(
        &t!("chs-delete-domain-title"),
        t!("chs-delete-domain-text", domain = full),
        &t!("chs-delete-button"),
        true,
        t!("chs-deleted-domain", domain = full),
        vec![("chs.domain.delete", json!({"domain": full}))],
    );
}

fn saved_searches(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let top = ui.max_rect();
    ui.painter().hline(top.x_range(), top.top() + 0.5, style::line(ui.visuals()));
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.add_space(4.);
        widgets::caption(ui, &t!("chs-saved-searches"));
    });
    let mut remove = None;
    egui::ScrollArea::vertical().id_salt("saved").show(ui, |ui| {
        for (n, s) in here.searches.iter().enumerate() {
            let scope = scope_of(s);
            let on = (st.wanted.text.as_str(), &st.wanted.kind, &st.wanted.scope) == (s.text.as_str(), &s.kind, &scope);
            let r = frame::name_row(ui, frame::EDGE, RichText::new(&s.name), on);
            r.context_menu(|ui| {
                if ui.button(t!("chs-remove-button")).clicked() {
                    remove = Some(n);
                }
            });
            if r.clicked() {
                st.wanted = Wanted { text: s.text.clone(), scope, kind: s.kind.clone(), sort: st.wanted.sort, offset: 0 };
            }
        }
    });
    if let Some(n) = remove {
        here.searches.remove(n);
    }
}

fn scope_of(s: &Search) -> Scope {
    match (s.organization.is_empty(), s.domain.is_empty()) {
        (true, _) => Scope::Everywhere,
        (false, true) => Scope::Organization(s.organization.clone()),
        (false, false) => Scope::Domain(s.domain.clone(), s.organization.clone()),
    }
}

fn search_bar(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    frame::bar(ui, |ui| {
        let was = st.wanted.text.clone();
        kit::filter(ui, &mut st.wanted.text, &t!("chs-search-hint"), 300.);
        if was != st.wanted.text {
            st.wanted.offset = 0;
        }
        ui.label(t!("chs-search-in"));
        ui.label(widgets::strong(ui, st.wanted.scope.text()));
        frame::right(ui, |ui| {
            let kept = !st.wanted.text.trim().is_empty() || !st.wanted.kind.is_empty() || st.wanted.scope != Scope::Everywhere;
            if ui.add_enabled(kept, egui::Button::new(t!("chs-save-search"))).clicked() {
                st.dialog = Dialog::Save { name: String::new() };
            }
            if let Scope::Domain(d, o) = &st.wanted.scope {
                if here.button(ui, "chs.domain.delete", &t!("chs-delete-domain-button")) {
                    delete_domain(here, &format!("{d}:{o}"));
                    st.reread = true;
                }
            }
        });
    });
}

/// A tab for each kind there is, the commonest, with a menu of the rest.
fn kind_tabs(ui: &mut egui::Ui, st: &mut State) {
    let kinds = st.found.ok().map(|f| f.kinds.clone()).unwrap_or_default();
    let all: usize = kinds.iter().map(|k| k.count).sum();
    // The largest have tabs, in the server's order.
    let mut largest: Vec<_> = kinds.iter().collect();
    largest.sort_by_key(|k| std::cmp::Reverse(k.count));
    largest.truncate(TABS);
    let mut tabs = vec![frame::Tab::new(None, kind_title("")).count(all)];
    let named = |k: &str| kinds.iter().position(|x| x.kind == k);
    let mut rest = Vec::new();
    for k in &kinds {
        if largest.iter().any(|l| l.kind == k.kind) {
            tabs.push(frame::Tab::new(named(&k.kind), kind_title(&k.kind)).count(k.count));
        } else {
            rest.push(k);
        }
    }
    let mut kind = st.wanted.kind.clone();
    // A kind from the menu, or one there is none of, has its own tab.
    if !kind.is_empty() && !largest.iter().any(|l| l.kind == kind) {
        tabs.push(frame::Tab::new(named(&kind).or(Some(usize::MAX)), kind_title(&kind)).count(kinds.iter().find(|k| k.kind == kind).map_or(0, |k| k.count)));
    }
    let mut current = if kind.is_empty() { None } else { named(&kind).or(Some(usize::MAX)) };
    let mut other = None;
    let changed = frame::tabs_over(ui, &tabs, &mut current, |ui| {
        if !rest.is_empty() {
            ui.menu_button(t!("chs-kinds-more"), |ui| {
                for k in &rest {
                    if widgets::menu_item(ui, t!("chs-kinds-more-item", kind = kind_title(&k.kind), count = k.count), true).clicked() {
                        other = Some(k.kind.clone());
                    }
                }
            });
        }
    });
    if changed {
        kind = current.and_then(|n| kinds.get(n)).map(|k| k.kind.clone()).unwrap_or_default();
    }
    kind = other.unwrap_or(kind);
    if kind != st.wanted.kind {
        st.wanted.kind = kind;
        st.wanted.offset = 0;
    }
}

fn list(ui: &mut egui::Ui, st: &mut State, rows: &[Found]) {
    let columns = [
        Col::new("", 30.),
        Col::rest(t!("chs-column-name")),
        Col::new(t!("chs-column-domain"), 130.),
        Col::new(t!("chs-column-organization"), 130.),
        Col::new(t!("chs-column-access"), 100.).right(),
        Col::new(t!("chs-column-owner"), 80.).right(),
    ];
    let selected = rows.iter().position(|f| Some(&f.name) == st.selected.as_ref());
    let mut sort = Sort { column: st.wanted.sort.column.max(NAME), ..st.wanted.sort };
    let number = |n: usize| if n == 0 { String::new() } else { kit::count(n as f64) };
    let mut flip = None;
    let clicked = Grid::new("chs-objects", &columns).sort(&mut sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(f) = rows.get(r) else { return };
        match c {
            TICK => {
                let mut on = st.ticked.contains(&f.name);
                if ui.checkbox(&mut on, "").clicked() {
                    flip = Some(f.name.clone());
                }
            }
            NAME => {
                ui.label(widgets::strong(ui, short(&f.name)));
                if let Some(a) = &f.alias {
                    widgets::quiet(ui, short(a));
                }
            }
            DOMAIN | ORGANIZATION => drop(ui.label(f.name.split(':').nth(c - 1).unwrap_or(""))),
            DIRECT => drop(ui.label(number(f.access_entries))),
            _ => drop(ui.label(number(f.drawers_owned))),
        }
    });
    match clicked.heading {
        // The box over the boxes ticks every one shown, or none.
        Some(TICK) => {
            let all = rows.iter().all(|f| st.ticked.contains(&f.name));
            for f in rows {
                if all {
                    st.ticked.remove(&f.name);
                } else {
                    st.ticked.insert(f.name.clone());
                }
            }
        }
        Some(NAME..=ORGANIZATION) => {
            st.wanted.sort = sort;
            st.wanted.offset = 0;
        }
        Some(_) | None => {}
    }
    if let Some(f) = clicked.row.and_then(|r| rows.get(r)) {
        if clicked.column == TICK && clicked.clicked {
            flip = Some(f.name.clone());
        } else {
            st.selected = Some(f.name.clone());
        }
    }
    if let Some(name) = flip {
        if !st.ticked.remove(&name) {
            st.ticked.insert(name);
        }
    }
}

/// What can be done with the objects ticked, or else the one chosen.
fn selection_bar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, rows: &[Found]) {
    let top = ui.max_rect();
    ui.painter().rect_filled(top, 0., style::head_fill(ui.visuals()));
    ui.painter().hline(top.x_range(), top.top() + 0.5, style::line(ui.visuals()));
    let names: Vec<String> = if st.ticked.is_empty() { st.selected.iter().cloned().collect() } else { st.ticked.iter().cloned().collect() };
    let (total, shown) = st.found.ok().map_or((0, 0), |f| (f.total, f.objects.len()));
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.add_space(6.);
        ui.label(widgets::strong(ui, t!("chs-selected", count = names.len())));
        ui.add_space(4.);
        ui.add_enabled_ui(!names.is_empty(), |ui| {
            if here.button(ui, "chs.member.add", &t!("chs-add-to-group-button")) {
                st.dialog = Dialog::Join { names: names.clone(), group: String::new() };
            }
            if here.button(ui, "chs.home.set", &t!("chs-set-home-button")) {
                st.dialog = Dialog::Home { names: names.clone(), home: String::new() };
            }
            if here.button(ui, "chs.delete", &t!("chs-delete-button")) {
                let calls = names.iter().map(|n| ("chs.delete", json!({"name": n}))).collect();
                let (text, done) = match names.as_slice() {
                    [one] => (t!("chs-delete-object-text", name = one.as_str()), t!("chs-deleted-object", name = one.as_str())),
                    all => (t!("chs-delete-objects-text", count = all.len()), t!("chs-deleted-objects", count = all.len())),
                };
                here.confirm(&t!("chs-delete-object-title"), text, &t!("chs-delete-button"), true, done, calls);
                st.reread = true;
            }
        });
        if ui.add_enabled(!rows.is_empty(), egui::Button::new(t!("chs-copy-csv"))).clicked() {
            let chosen = rows.iter().filter(|f| st.ticked.is_empty() || st.ticked.contains(&f.name));
            let lines: Vec<Vec<String>> = chosen
                .map(|f| {
                    let mut line: Vec<String> = f.name.splitn(3, ':').map(str::to_string).collect();
                    line.extend([f.kind.clone(), f.description.clone().unwrap_or_default(), f.access_entries.to_string(), f.drawers_owned.to_string()]);
                    line
                })
                .collect();
            let headers = [t!("chs-column-name"), t!("chs-column-domain"), t!("chs-column-organization"), t!("chs-type-label"), t!("chs-description-label"), t!("chs-column-access"), t!("chs-column-owner")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            ui.ctx().copy_text(kit::csv(&headers, &lines));
        }
        frame::right(ui, |ui| {
            ui.add_space(6.);
            frame::pager(ui, &mut st.wanted.offset, shown, total, PAGE);
        });
    });
}

/// A field for a full name that offers those that match what is typed.
fn find_field(ui: &mut egui::Ui, here: &mut Here, finder: &mut Finder, text: &mut String, width: f32, kind: &'static str) {
    let r = ui.add(widgets::text_edit(text).desired_width(width));
    if r.changed() {
        finder.field = Some(r.id);
    }
    if finder.field != Some(r.id) || text.trim().is_empty() {
        return;
    }
    let asked = (text.trim().to_string(), kind);
    if finder.asked != asked {
        finder.asked = asked;
        finder.found.expire();
    }
    finder.found.keep_fresh(here.conn, "chs.search", json!({"text": text.trim(), "kind": kind, "limit": 8}), Duration::from_secs(60));
    let found: Vec<String> = finder.found.ok().map(|f| f.objects.iter().map(|o| o.name.clone()).collect()).unwrap_or_default();
    let mut chosen = None;
    let area = egui::Area::new(r.id.with("found")).order(egui::Order::Tooltip).fixed_pos(r.rect.left_bottom() + egui::vec2(0., 2.)).show(ui.ctx(), |ui| {
        if found.is_empty() {
            return;
        }
        egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(1)).show(ui, |ui| {
            ui.set_width(width.max(260.));
            ui.spacing_mut().item_spacing.y = 0.;
            for n in &found {
                if frame::name_row(ui, 8., RichText::new(n), n == text).clicked() {
                    chosen = Some(n.clone());
                }
            }
        });
    });
    let elsewhere = ui.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !r.contains_pointer();
    if let Some(n) = chosen {
        *text = n;
        finder.field = None;
    } else if elsewhere || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Tab)) {
        finder.field = None;
    }
}

fn object_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(name) = st.selected.clone() else { return };
    if st.of.as_ref() != Some(&name) {
        st.object = Fetch::default();
        st.reach = Fetch::default();
        st.machine = Fetch::default();
        st.was = None;
        st.member = None;
        st.of = Some(name.clone());
    }
    st.object.keep_fresh(here.conn, "chs.object", json!({"name": name}), Duration::from_secs(15));
    st.reach.keep_fresh(here.conn, "chs.reach", json!({"name": name}), Duration::from_secs(60));
    let object = st.object.ok().cloned();
    if object.as_ref().is_some_and(|o| o.kind.as_deref() == Some(WORKSTATION)) && here.may("chs.workstation") {
        st.machine.keep_fresh(here.conn, "chs.workstation", json!({"name": name}), Duration::from_secs(15));
        st.workarounds.keep_fresh(here.conn, "chs.workarounds", json!({}), Duration::from_secs(300));
    }
    if let Some(o) = &object {
        let now = Edit::of(o, st.machine.ok());
        if st.was.as_ref() != Some(&now) {
            st.edit = now.clone();
            st.was = Some(now);
        }
    }
    let changed = st.was.as_ref().is_some_and(|w| *w != st.edit);
    match frame::band(ui, &name, |ui| frame::revert_save(ui, changed, st.edit.complete())) {
        Some(frame::Edited::Revert) => st.edit = st.was.clone().unwrap_or_default(),
        Some(frame::Edited::Save) => save(here, st, &name),
        None => {}
    }
    let Some(o) = object else {
        st.object.show(ui);
        return;
    };
    let half = ui.available_width() * 0.45;
    frame::pane(ui, frame::At::Left, "chs-object-form", half, |ui| {
        egui::ScrollArea::vertical().id_salt("form").auto_shrink([false, false]).show(ui, |ui| frame::padded(ui, |ui| object_form(ui, here, st, &o)));
    });
    about(ui, here, st, &o);
}

fn save(here: &mut Here, st: &mut State, name: &str) {
    let was = st.was.clone().unwrap_or_default();
    let description = st.edit.description.trim();
    if description != was.description {
        here.change(t!("chs-changed-description", name = name), "chs.description.set", json!({"name": name, "description": description}));
    }
    // A File Service named without its domain is in the object's.
    let home = qualified(&st.edit.home, domain_part(name));
    if home != was.home {
        here.change(t!("chs-changed-home", name = name), "chs.home.set", json!({"name": name, "fileService": home}));
    }
    if let Some(params) = st.edit.machine(&was, name) {
        here.change(t!("chs-changed-workstation", name = name), "chs.workstation.set", params);
    }
    st.was = None;
    st.reread = true;
}

/// A name completed with `domain` ("PARC:Xerox") when it has none.
fn qualified(name: &str, domain: &str) -> String {
    let name = name.trim();
    if name.is_empty() || name.contains(':') || domain.is_empty() { name.to_string() } else { format!("{name}:{domain}") }
}

fn object_form(ui: &mut egui::Ui, here: &mut Here, st: &mut State, o: &ChObject) {
    let user = o.kind.as_deref() == Some(USER);
    let width = (ui.available_width() - 150.).clamp(160., 420.);
    widgets::form(ui, "ch-obj", |ui| {
        widgets::row(ui, &t!("chs-type-label"), |ui| ui.label(o.kind.clone().unwrap_or_else(|| t!("chs-kind-other"))));
        if o.kind.is_some() {
            widgets::row(ui, &t!("chs-description-label"), |ui| ui.add_enabled(here.may("chs.description.set"), widgets::text_edit(&mut st.edit.description).desired_width(width)));
        }
        if user {
            widgets::row(ui, &t!("chs-home-label"), |ui| {
                ui.add_enabled_ui(here.may("chs.home.set"), |ui| find_field(ui, here, &mut st.finder, &mut st.edit.home, width, FILE_SERVICE));
            });
        }
        if st.machine.ok().is_some() {
            let may = here.may("chs.workstation.set");
            widgets::row(ui, &t!("chs-processor-label"), |ui| ui.add_enabled(may, widgets::text_edit(&mut st.edit.processor).desired_width(width.min(200.))));
            // One to a row of the form, so what follows starts below the last.
            for (i, w) in st.workarounds.ok().into_iter().flatten().enumerate() {
                let label = if i == 0 { t!("chs-workarounds-label") } else { String::new() };
                widgets::row(ui, &label, |ui| {
                    let mut on = st.edit.workarounds.contains(w);
                    // One on can always be turned off.
                    let can = may && (on || !st.edit.processor.trim().is_empty());
                    let mut r = ui.add_enabled(can, egui::Checkbox::new(&mut on, w));
                    if let Some(what) = workaround_text(w) {
                        r = r.on_hover_text(&what).on_disabled_hover_text(what);
                    }
                    if r.changed() {
                        if on {
                            st.edit.workarounds.insert(w.clone());
                        } else {
                            st.edit.workarounds.remove(w);
                        }
                    }
                });
            }
        }
        if user || o.password {
            widgets::row(ui, &t!("chs-password-label"), |ui| {
                if here.button(ui, "chs.password.set", &if o.password { t!("chs-change-button") } else { t!("chs-set-button") }) {
                    st.dialog = Dialog::Password { password: String::new(), again: String::new() };
                }
            });
        }
        widgets::row(ui, &t!("chs-aliases-label"), |ui| {
            let names: Vec<&str> = o.aliases.iter().map(|a| if domain_part(a) == domain_part(&o.name) { short(a) } else { a }).collect();
            if !names.is_empty() {
                ui.add(egui::Label::new(names.join(&t!("model-list-separator"))).wrap());
            }
            if here.button(ui, "chs.alias.add", &t!("chs-edit-button")) {
                st.dialog = Dialog::Aliases { alias: String::new() };
            }
        });
    });
}

/// What a workaround does, for those the manager knows.
fn workaround_text(name: &str) -> Option<String> {
    match name {
        "Hide Clearinghouse" => Some(t!("chs-workaround-hide-clearinghouse")),
        "Fix Color Canvas" => Some(t!("chs-workaround-fix-color-canvas")),
        _ => None,
    }
}

/// The members of a group, if the object is one.
fn members(o: &ChObject) -> Option<&Vec<String>> {
    o.properties.iter().find_map(|p| match p {
        Property::Group { property: 3, members } => Some(members),
        Property::Item { .. } | Property::Group { .. } => None,
    })
}

/// What the object reaches, belongs to and holds.
fn about(ui: &mut egui::Ui, here: &mut Here, st: &mut State, o: &ChObject) {
    let reach = st.reach.ok().cloned();
    let group = members(o).cloned();
    if group.is_none() && st.about == About::Members {
        st.about = About::Access;
    }
    let mut tabs = Vec::new();
    if let Some(m) = &group {
        tabs.push(frame::Tab::new(About::Members, t!("chs-members-title")).count(m.len()));
    }
    let counted = |tab: frame::Tab<About>, n: Option<usize>| match n {
        Some(n) => tab.count(n),
        None => tab,
    };
    tabs.push(counted(frame::Tab::new(About::Access, t!("chs-access-title")), reach.as_ref().map(|r| r.drawers.len())));
    tabs.push(counted(frame::Tab::new(About::MemberOf, t!("chs-member-of-title")), reach.as_ref().map(|r| r.groups.len())));
    tabs.push(frame::Tab::new(About::Properties, t!("chs-properties-title")));
    let shown = st.about;
    let chosen = st.member.clone();
    if frame::tabs_over(ui, &tabs, &mut st.about, |ui| {
        if shown != About::Properties {
            kit::filter(ui, &mut st.about_filter, &t!("chs-filter"), 130.);
        }
        if shown == About::Members {
            ui.add_enabled_ui(chosen.is_some(), |ui| {
                if here.button(ui, "chs.member.delete", &t!("chs-remove-button")) {
                    if let Some(m) = &chosen {
                        leave(here, m, &o.name);
                        st.reread = true;
                    }
                }
            });
            if here.button(ui, "chs.member.add", &t!("chs-add-member-button")) {
                st.dialog = Dialog::Member { property: 3, member: String::new() };
            }
        }
        if shown == About::MemberOf {
            ui.add_enabled_ui(chosen.is_some(), |ui| {
                if here.button(ui, "chs.member.delete", &t!("chs-remove-button")) {
                    if let Some(g) = &chosen {
                        leave(here, &o.name, g);
                        st.reread = true;
                    }
                }
            });
        }
    }) {
        st.member = None;
    }
    let filter = st.about_filter.clone();
    match st.about {
        About::Members => {
            let rows: Vec<&String> = group.iter().flatten().filter(|m| kit::matches(&filter, m)).collect();
            names_grid(ui, "chs-members", t!("chs-column-name"), &rows, &mut st.member);
        }
        About::MemberOf => {
            let Some(r) = st.reach.show(ui) else { return };
            let rows: Vec<&String> = r.groups.iter().map(|m| &m.group).filter(|g| kit::matches(&filter, g)).collect();
            names_grid(ui, "chs-member-of", t!("chs-group-label"), &rows, &mut st.member);
        }
        About::Access => {
            let Some(r) = st.reach.show(ui) else { return };
            access(ui, r, &filter);
        }
        About::Properties => {
            egui::ScrollArea::vertical().id_salt("raw").auto_shrink([false, false]).show(ui, |ui| frame::padded(ui, |ui| raw_properties(ui, here, st, &o.name, o)));
        }
    }
}

fn leave(here: &mut Here, member: &str, group: &str) {
    here.change(t!("chs-removed-member", member = member, group = group), "chs.member.delete", json!({"name": group, "property": 3, "member": member}));
}

/// Full names in their three parts, one of them chosen.
fn names_grid(ui: &mut egui::Ui, id: &str, title: String, rows: &[&String], chosen: &mut Option<String>) {
    let columns = [Col::rest(title), Col::new(t!("chs-column-domain"), 110.), Col::new(t!("chs-column-organization"), 110.)];
    let selected = rows.iter().position(|m| Some(*m) == chosen.as_ref());
    let clicked = Grid::new(id, &columns).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(part) = rows.get(r).and_then(|m| m.split(':').nth(c)) else { return };
        ui.label(if c == 0 { widgets::strong(ui, part) } else { RichText::new(part) });
    });
    if let Some(m) = clicked.row.and_then(|r| rows.get(r)) {
        *chosen = Some((*m).clone());
    }
}

/// The drawers a name can use, with what gives it each.
fn access(ui: &mut egui::Ui, r: &Reach, filter: &str) {
    if r.administrator {
        frame::padded(ui, |ui| ui.label(widgets::strong(ui, t!("chs-access-administrator"))));
    }
    let rows: Vec<_> = r.drawers.iter().filter(|d| kit::matches(filter, &format!("{} {}", d.volume, d.drawer))).collect();
    let columns = [Col::rest(t!("chs-column-drawer")), Col::new(t!("chs-column-volume"), 100.), Col::new(t!("chs-column-rights"), 130.), Col::rest(t!("chs-column-through"))];
    Grid::new("chs-access", &columns).show(ui, rows.len(), |n, c, ui| {
        let Some(d) = rows.get(n) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &d.drawer))),
            1 => drop(ui.label(short(&d.volume))),
            2 => {
                let rights = if d.owner { Rights(d.rights.0 | 4) } else { d.rights };
                ui.label(rights.text());
            }
            _ => drop(ui.label(d.through.join(&t!("model-list-separator")))),
        }
    });
}

/// A name without its domain and organization.
fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// Every property as stored, for what the fields above don't cover.
fn raw_properties(ui: &mut egui::Ui, here: &mut Here, st: &mut State, name: &str, o: &ChObject) {
    for p in &o.properties {
        widgets::divider(ui, 4.);
        ui.horizontal(|ui| {
            ui.label(widgets::strong(ui, property_name(p.number())));
            widgets::quiet(ui, RichText::new(match p { Property::Item { .. } => t!("chs-property-item", number = p.number()), Property::Group { .. } => t!("chs-property-group", number = p.number()) }).small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if here.button(ui, "chs.property.delete", &t!("chs-delete-button")) {
                    here.confirm(
                        &t!("chs-delete-property-title"),
                        t!("chs-delete-property-text", property = property_name(p.number()), name = name),
                        &t!("chs-delete-button"),
                        true,
                        t!("chs-deleted-property", property = property_name(p.number()), name = name),
                        vec![("chs.property.delete", json!({"name": name, "property": p.number()}))],
                    );
                }
                match p {
                    Property::Item { property, text, .. } => {
                        if here.button(ui, "chs.item.set", &t!("chs-edit-button")) {
                            st.dialog = Dialog::Item { property: *property, text: text.clone() };
                        }
                    }
                    Property::Group { property, .. } => {
                        if here.button(ui, "chs.member.add", &t!("chs-add-member-button")) {
                            st.dialog = Dialog::Member { property: *property, member: String::new() };
                        }
                    }
                }
            });
        });
        match p {
            Property::Item { property, text, words } => {
                let shown = if *property == 6 || *property == 20101 {
                    t!("chs-hidden")
                } else if text.chars().all(|c| !c.is_control()) && !text.is_empty() {
                    text.clone()
                } else {
                    t!("chs-property-words", count = words.len(), words = words.iter().take(12).map(|w| format!("{w:04x}")).collect::<Vec<_>>().join(" "))
                };
                ui.add(egui::Label::new(RichText::new(shown).monospace()).wrap());
            }
            Property::Group { members, .. } => {
                for m in members {
                    ui.label(m);
                }
                if members.is_empty() {
                    widgets::quiet(ui, t!("chs-no-members"));
                }
            }
        }
    }
    ui.add_space(6.);
    if here.button(ui, "chs.item.set", &t!("chs-add-property-button")) {
        st.dialog = Dialog::Item { property: 10003, text: String::new() };
    }
}

fn property_picker(ui: &mut egui::Ui, property: &mut u32) {
    egui::ComboBox::from_id_salt("prop-pick").selected_text(property_name(*property)).width(240.).show_ui(ui, |ui| {
        for (p, id) in PROPERTIES {
            ui.selectable_value(property, *p, t!("chs-property-choice", name = crate::i18n::text(id, None), number = *p));
        }
    });
    ui.add(egui::DragValue::new(property).range(0..=u32::MAX));
}

/// Add Object: the kind first, then the fields the Executive asks for it.
fn add_form(ui: &mut egui::Ui, here: &mut Here, finder: &mut Finder, f: &mut AddForm, domains: &[(String, String)]) {
    widgets::form(ui, "add-obj", |ui| {
        widgets::row(ui, &t!("chs-kind-label"), |ui| {
            egui::ComboBox::from_id_salt("add-kind").selected_text(f.kind.text()).width(260.).height(400.).show_ui(ui, |ui| {
                for k in Kind::ALL {
                    ui.selectable_value(&mut f.kind, k, k.text());
                }
            });
        });
        let field = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
            widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).hint_text(hint).desired_width(260.)));
        };
        let secret = |ui: &mut egui::Ui, label: &str, text: &mut String| {
            widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).password(true).desired_width(260.)));
        };
        if !matches!(f.kind, Kind::Domain | Kind::Alias | Kind::Member) {
            widgets::row(ui, &t!("chs-domain-label"), |ui| frame::choice(ui, "add-domain", 260., &mut f.domain, domains));
        }
        match f.kind {
            Kind::User => {
                field(ui, &t!("chs-first-names-label"), &mut f.first, "");
                field(ui, &t!("chs-last-name-label"), &mut f.last, "");
                secret(ui, &t!("chs-password-label"), &mut f.password);
                secret(ui, &t!("chs-again-label"), &mut f.again);
                field(ui, &t!("chs-description-label"), &mut f.description, "");
                widgets::row(ui, &t!("chs-home-label"), |ui| find_field(ui, here, finder, &mut f.home, 260., FILE_SERVICE));
                field(ui, &t!("chs-aliases-label"), &mut f.aliases, &t!("chs-aliases-hint"));
            }
            Kind::Group | Kind::Workstation => {
                field(ui, &t!("chs-name-label"), &mut f.name, "");
                field(ui, &t!("chs-description-label"), &mut f.description, "");
            }
            Kind::Alias => {
                widgets::row(ui, &t!("chs-alias-for-label"), |ui| find_field(ui, here, finder, &mut f.target, 260., ""));
                field(ui, &t!("chs-new-alias-label"), &mut f.name, "");
            }
            Kind::Member => {
                widgets::row(ui, &t!("chs-group-label"), |ui| find_field(ui, here, finder, &mut f.target, 260., GROUP));
                widgets::row(ui, &t!("chs-member-label"), |ui| find_field(ui, here, finder, &mut f.name, 260., ""));
            }
            Kind::Domain => {
                field(ui, &t!("chs-domain-label"), &mut f.name, "");
                let current = f.current_organization.clone();
                field(ui, &t!("chs-organization-label"), &mut f.organization, &current);
            }
            Kind::Other => field(ui, &t!("chs-name-label"), &mut f.name, ""),
        }
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let name = st.selected.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let domain = domain_part(&name).to_string();
    let qualify = |n: &str| qualified(n, &domain);
    let object = st.object.ok().cloned();
    let finder = &mut st.finder;
    // A simple dialog: one form (`form` is its id), one button; `send`
    // gives the change when confirmed.
    let mut simple = |here: &mut Here, form: &str, title: &str, confirm: &str, ok: bool, fields: &mut dyn FnMut(&mut egui::Ui, &mut Here), send: &mut dyn FnMut() -> Vec<Change>| {
        widgets::dialog(title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::form(ui, form, |ui| fields(ui, here));
            ui.add_space(8.);
            match widgets::dialog_buttons(ui, confirm, ok, false) {
                Some(true) => {
                    for (done, method, params) in send() {
                        here.change(done, method, params);
                    }
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
        });
    };
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Add(f) => {
            f.current_organization = st.wanted.scope.parts().0.to_string();
            let domains: Vec<(String, String)> = here.snap.domains.iter().flatten().map(|d| format!("{}:{}", d.domain, d.organization)).map(|d| (d.clone(), d)).collect();
            let within = f.domain.clone();
            let request = f.request(&|n| qualified(n, &within));
            let method = f.kind.method();
            let mut send = None;
            widgets::dialog(&t!("chs-add-object-title"), &mut open).default_width(480.).show(ctx, |ui| {
                add_form(ui, here, finder, f, &domains);
                ui.add_space(4.);
                let typed = !(f.first.is_empty() && f.last.is_empty() && f.name.is_empty() && f.target.is_empty());
                match &request {
                    Err(why) if typed => widgets::quiet(ui, why.as_str()),
                    Ok((_, p)) if f.kind != Kind::Domain => widgets::quiet(ui, t!("chs-full-name-preview", name = p.get("alias").or(p.get("name")).and_then(Value::as_str).unwrap_or(""))),
                    _ => ui.label(""),
                };
                ui.add_space(8.);
                let allowed = here.may(method);
                match widgets::dialog_buttons(ui, &t!("chs-add-button"), request.is_ok() && allowed, false) {
                    Some(true) => send = request.clone().ok(),
                    Some(false) => close = true,
                    None => {}
                }
            });
            if let Some((done, params)) = send {
                // A new user gets a mailbox too, as GlobalView expects one,
                // when this server has a Mail Service.
                let mailbox = (f.kind == Kind::User && here.snap.service("MS").is_some() && here.may("mail.mailbox.add")).then(|| params.get("name").cloned()).flatten();
                here.change(done, method, params);
                if let Some(name) = mailbox {
                    let shown = name.as_str().unwrap_or("").to_string();
                    here.change(t!("chs-added-mailbox", name = shown), "mail.mailbox.add", json!({"name": name}));
                }
                close = true;
            }
        }
        Dialog::Password { password, again } => {
            let ok = !password.is_empty() && password == again;
            let p = password.clone();
            simple(
                here,
                "password",
                &t!("chs-set-password-title"),
                &t!("chs-set-confirm"),
                ok,
                &mut |ui, _| {
                    widgets::row(ui, &t!("chs-password-label"), |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, &t!("chs-again-label"), |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                },
                &mut || vec![(t!("chs-set-password-done", name = name), "chs.password.set", json!({"name": name, "password": p}))],
            );
        }
        Dialog::Aliases { alias } => {
            let aliases = object.map(|o| o.aliases).unwrap_or_default();
            widgets::dialog(&t!("chs-aliases-title"), &mut open).default_width(420.).show(ctx, |ui| {
                for a in &aliases {
                    ui.horizontal(|ui| {
                        ui.label(widgets::strong(ui, a));
                        frame::right(ui, |ui| {
                            if here.button(ui, "chs.alias.delete", &t!("chs-remove-button")) {
                                here.change(t!("chs-deleted-alias", alias = a), "chs.alias.delete", json!({"alias": a}));
                                st.reread = true;
                            }
                        });
                    });
                }
                ui.add_space(4.);
                let full = qualify(alias);
                ui.horizontal(|ui| {
                    ui.add(widgets::text_edit(alias).desired_width(280.));
                    ui.add_enabled_ui(!full.is_empty(), |ui| {
                        if here.button(ui, "chs.alias.add", &t!("chs-add-button")) {
                            here.change(t!("chs-added-alias", alias = full), "chs.alias.add", json!({"alias": full, "name": name}));
                            alias.clear();
                            st.reread = true;
                        }
                    });
                });
            });
        }
        Dialog::Join { names, group } => {
            let full = qualify(group);
            let send = names.clone();
            simple(here, "join", &t!("chs-add-to-group-title"), &t!("chs-add-button"), !full.is_empty(), &mut |ui, here| widgets::row(ui, &t!("chs-group-label"), |ui| find_field(ui, here, finder, group, 260., GROUP)), &mut || {
                send.iter().map(|n| (t!("chs-added-member", member = n, group = full), "chs.member.add", json!({"name": full, "property": 3, "member": n}))).collect()
            });
        }
        Dialog::Home { names, home } => {
            let full = qualify(home);
            let send = names.clone();
            simple(here, "home", &t!("chs-set-home-title"), &t!("chs-set-confirm"), !full.is_empty(), &mut |ui, here| widgets::row(ui, &t!("chs-home-label"), |ui| find_field(ui, here, finder, home, 260., FILE_SERVICE)), &mut || {
                send.iter().map(|n| (t!("chs-changed-home", name = n), "chs.home.set", json!({"name": n, "fileService": full}))).collect()
            });
        }
        Dialog::Item { property, text } => {
            let (p, t) = (*property, text.clone());
            simple(
                here,
                "property",
                &t!("chs-set-property-title"),
                &t!("chs-set-confirm"),
                true,
                &mut |ui, _| {
                    widgets::row(ui, &t!("chs-property-label"), |ui| property_picker(ui, property));
                    widgets::row(ui, &t!("chs-text-label"), |ui| ui.add(widgets::text_edit(text).desired_width(300.)));
                },
                &mut || vec![(t!("chs-set-property-done", property = property_name(p), name = name), "chs.item.set", json!({"name": name, "property": p, "text": t}))],
            );
        }
        Dialog::Member { property, member } => {
            let (p, full) = (*property, qualify(member));
            simple(
                here,
                "member",
                &t!("chs-add-member-title"),
                &t!("chs-add-button"),
                !full.is_empty(),
                &mut |ui, here| widgets::row(ui, &t!("chs-member-label"), |ui| find_field(ui, here, finder, member, 260., "")),
                &mut || vec![(t!("chs-added-member", member = full, group = name), "chs.member.add", json!({"name": name, "property": p, "member": full}))],
            );
        }
        Dialog::Save { name } => {
            let wanted = &st.wanted;
            let mut keep = false;
            widgets::dialog(&t!("chs-save-search-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "save-search", |ui| widgets::row(ui, &t!("chs-name-label"), |ui| ui.add(widgets::text_edit(name).desired_width(240.))));
                match widgets::dialog_buttons(ui, &t!("frame-save"), !name.trim().is_empty(), false) {
                    Some(true) => keep = true,
                    Some(false) => close = true,
                    None => {}
                }
            });
            if keep {
                let (organization, domain) = wanted.scope.parts();
                let search = Search { name: name.trim().to_string(), text: wanted.text.trim().to_string(), kind: wanted.kind.clone(), organization: organization.into(), domain: domain.into() };
                here.searches.retain(|s| s.name != search.name);
                here.searches.push(search);
                close = true;
            }
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
        st.finder = Finder::default();
        st.reread = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qualify(n: &str) -> String {
        if n.contains(':') { n.trim().to_string() } else { format!("{}:Home:Chaos", n.trim()) }
    }

    #[test]
    fn a_new_user_has_no_home_file_service_unless_one_is_typed() {
        let mut f = AddForm { kind: Kind::User, first: "Alice".into(), last: "Ames".into(), password: "pw".into(), again: "pw".into(), ..AddForm::default() };
        let (_, p) = f.request(&qualify).unwrap();
        assert_eq!(p["name"], "Alice Ames:Home:Chaos");
        assert!(p.get("fileService").is_none() && p.get("aliases").is_none(), "{p}");
        f.home = "Aqua".into();
        f.aliases = "Alice, AA ,".into();
        let (_, p) = f.request(&qualify).unwrap();
        assert_eq!((p["fileService"].as_str(), p["aliases"].clone()), (Some("Aqua:Home:Chaos"), json!(["Alice:Home:Chaos", "AA:Home:Chaos"])));
        f.again = "other".into();
        assert_eq!(f.request(&qualify), Err(t!("chs-error-passwords-differ")));
    }

    #[test]
    fn each_kind_of_object_is_added_by_its_own_change() {
        let f = |kind, name: &str, target: &str| AddForm { kind, name: name.into(), target: target.into(), organization: "Chaos".into(), ..AddForm::default() };
        let cases = [
            (Kind::Group, "Staff", "", json!({"name": "Staff:Home:Chaos", "description": ""})),
            (Kind::Workstation, "Lab", "", json!({"name": "Lab:Home:Chaos", "description": ""})),
            (Kind::Alias, "AA", "Alice Ames", json!({"alias": "AA:Home:Chaos", "name": "Alice Ames:Home:Chaos"})),
            (Kind::Member, "Alice Ames", "Staff", json!({"name": "Staff:Home:Chaos", "property": 3, "member": "Alice Ames:Home:Chaos"})),
            (Kind::Domain, "Sales", "", json!({"domain": "Sales:Chaos"})),
            (Kind::Other, "Thing", "", json!({"name": "Thing:Home:Chaos"})),
        ];
        for (kind, name, target, want) in cases {
            assert_eq!(f(kind, name, target).request(&qualify).map(|(_, p)| p), Ok(want), "{kind:?}");
        }
        assert!(f(Kind::Member, "Alice", "").request(&qualify).is_err());
    }

    #[test]
    fn a_workstations_machine_is_sent_only_when_changed_and_workarounds_only_with_a_processor_number() {
        let was = Edit { processor: "00-00-00-00-50-7D".into(), ..Edit::default() };
        let mut e = Edit { description: "Lab 1100".into(), ..was.clone() };
        assert_eq!(e.machine(&was, "Dolphin"), None);
        e.workarounds.insert("Hide Clearinghouse".into());
        assert_eq!(e.machine(&was, "Dolphin"), Some(json!({"name": "Dolphin", "processor": "00-00-00-00-50-7D", "workarounds": ["Hide Clearinghouse"]})));
        assert!(e.complete());
        e.processor.clear();
        assert!(!e.complete(), "nothing says which machine");
        e.workarounds.clear();
        assert_eq!(e.machine(&was, "Dolphin"), Some(json!({"name": "Dolphin", "processor": null, "workarounds": []})));
    }
}
