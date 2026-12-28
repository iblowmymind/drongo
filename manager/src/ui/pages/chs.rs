//! The Clearinghouse: its organizations and domains, a search over all
//! or one of them, and what the chosen object is, reaches and belongs
//! to, with the changes the Executive's Clearinghouse commands make.

use super::super::entries::{field, short, Browser, Scope, Takes, Wanted};
use super::super::grid::{Col, Grid, ROW};
use super::super::kit::{self, Fetch, Here};
use super::super::{frame, style, widgets};
use crate::model::{ChObject, Domain, Found, Keeper, Property, Reach, Rights, Workstation};
use crate::saved::{Search, Tab};
use drongo::time::ClockOffset;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::Duration;

/// The well-known property numbers, by their names' message ids.
pub const PROPERTIES: &[(u32, &str)] = &[
    (3, t_id!("clearinghouse-property-members")),
    (4, t_id!("clearinghouse-property-address-list")),
    (6, t_id!("clearinghouse-property-authentication-keys")),
    (8, t_id!("clearinghouse-property-authentication-level")),
    (31, t_id!("clearinghouse-property-mailboxes")),
    (10000, t_id!("clearinghouse-property-file-service")),
    (10001, t_id!("clearinghouse-property-print-service")),
    (10002, t_id!("clearinghouse-property-internetwork-routing-service")),
    (10003, t_id!("clearinghouse-property-user")),
    (10004, t_id!("clearinghouse-property-mail-service")),
    (10005, t_id!("clearinghouse-property-workstation")),
    (10006, t_id!("clearinghouse-property-external-communication-service")),
    (10007, t_id!("clearinghouse-property-rs232c-port")),
    (10008, t_id!("clearinghouse-property-interactive-terminal-service")),
    (10009, t_id!("clearinghouse-property-gateway-service")),
    (10010, t_id!("clearinghouse-property-ibm-3270-host")),
    (10011, t_id!("clearinghouse-property-mail-gateway")),
    (10012, t_id!("clearinghouse-property-siemens-9750-host")),
    (10016, t_id!("clearinghouse-property-authentication-service")),
    (10017, t_id!("clearinghouse-property-remote-batch-service")),
    (10018, t_id!("clearinghouse-property-network")),
    (10020, t_id!("clearinghouse-property-communications-interface-unit")),
    (10021, t_id!("clearinghouse-property-clearinghouse-service")),
    (10022, t_id!("clearinghouse-property-user-group")),
    (10026, t_id!("clearinghouse-property-boot-service")),
    (10029, t_id!("clearinghouse-property-fujitsu-6650-host")),
    (10030, t_id!("clearinghouse-property-hitachi-560-host")),
    (10031, t_id!("clearinghouse-property-nec-6300-host")),
    (10032, t_id!("clearinghouse-property-univac-50-host")),
    (10041, t_id!("clearinghouse-property-tcp-ip-service")),
    (60, t_id!("clearinghouse-property-emulated-host-data")),
    (20000, t_id!("clearinghouse-property-user-data")),
    (20001, t_id!("clearinghouse-property-rs232c-data")),
    (20002, t_id!("clearinghouse-property-ibm-3270-host-data")),
    (20003, t_id!("clearinghouse-property-siemens-9750-host-data")),
    (20101, t_id!("clearinghouse-property-user-password")),
    (20103, t_id!("clearinghouse-property-ibm-3270-host-port")),
    (30005, t_id!("clearinghouse-property-associated-workstation")),
    (0x4452_0001, t_id!("clearinghouse-property-workarounds")),
    (0x4452_0002, t_id!("clearinghouse-property-clock-offset")),
];

pub fn property_name(n: u32) -> String {
    PROPERTIES.iter().find(|(p, _)| *p == n).map_or_else(|| t!("clearinghouse-property-unknown", number = n), |(_, id)| crate::i18n::text(id, None))
}

/// The kinds of object with a form of their own, as the server names them.
const USER: &str = "User";
const WORKSTATION: &str = "Workstation";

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
            Kind::User => t!("clearinghouse-kind-user"),
            Kind::Group => t!("clearinghouse-kind-group"),
            Kind::Workstation => t!("clearinghouse-kind-workstation"),
            Kind::Alias => t!("clearinghouse-kind-alias"),
            Kind::Member => t!("clearinghouse-kind-member"),
            Kind::Domain => t!("clearinghouse-kind-domain"),
            Kind::Other => t!("clearinghouse-kind-other"),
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
    /// A workstation's: which machine it is, if it is known.
    processor: String,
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
    /// can't be sent, None while a field is left to fill in. `qualify` completes a name in the domain shown.
    fn request(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), Option<String>> {
        let (done, params) = self.change(qualify)?;
        let named = |k: &str| params.get(k).and_then(Value::as_str).is_none_or(|n| n.contains(':'));
        if ["name", "alias", "member"].into_iter().all(named) { Ok((done, params)) } else { Err(None) }
    }

    fn change(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), Option<String>> {
        let given = |s: &str| !s.trim().is_empty();
        let name = || qualify(&self.name);
        let description = self.description.trim();
        match self.kind {
            Kind::User => {
                let full = [self.first.trim(), self.last.trim()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
                if full.is_empty() {
                    return Err(None);
                }
                if full.len() > 40 {
                    return Err(Some(t!("clearinghouse-error-name-too-long")));
                }
                if self.password.is_empty() {
                    return Err(None);
                }
                if self.password != self.again {
                    return Err((!self.again.is_empty()).then(|| t!("clearinghouse-error-passwords-differ")));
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
                Ok((t!("clearinghouse-added-user", name = full), Value::Object(p)))
            }
            Kind::Group => {
                if !given(&self.name) {
                    return Err(None);
                }
                Ok((t!("clearinghouse-added-group", name = name()), json!({"name": name(), "description": description})))
            }
            Kind::Workstation => {
                if !given(&self.name) {
                    return Err(None);
                }
                let processor = self.processor.trim();
                if !processor_or_blank(processor) {
                    return Err(Some(t!("clearinghouse-error-processor")));
                }
                Ok((t!("clearinghouse-added-workstation", name = name()), json!({"name": name(), "description": description, "processor": processor})))
            }
            Kind::Alias => {
                if !given(&self.target) || !given(&self.name) {
                    return Err(None);
                }
                let alias = name();
                Ok((t!("clearinghouse-added-alias", alias = alias), json!({"alias": alias, "name": qualify(&self.target)})))
            }
            Kind::Member => {
                if !given(&self.target) || !given(&self.name) {
                    return Err(None);
                }
                let (group, member) = (qualify(&self.target), qualify(&self.name));
                Ok((t!("clearinghouse-added-member", member = member, group = group), json!({"name": group, "property": 3, "member": member})))
            }
            Kind::Domain => {
                // A blank organization is the one shown.
                let d = self.name.trim();
                let o = if self.organization.trim().is_empty() { self.current_organization.trim() } else { self.organization.trim() };
                if d.is_empty() || o.is_empty() || d.contains(':') || o.contains(':') {
                    return Err(None);
                }
                Ok((t!("clearinghouse-added-domain", domain = format!("{d}:{o}")), json!({"domain": format!("{d}:{o}")})))
            }
            Kind::Other => {
                if !given(&self.name) {
                    return Err(None);
                }
                Ok((t!("clearinghouse-created", name = name()), json!({"name": name()})))
            }
        }
    }
}

/// Whether a Processor Number field holds one, or nothing.
fn processor_or_blank(text: &str) -> bool {
    text.trim().is_empty() || kit::is_processor_number(text)
}

/// What to say when a change is made, and the change.
type Change = (String, &'static str, Value);

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Add(Box<AddForm>),
    Password { password: String, again: String },
    /// Join the other servers of the network, as an administrator there.
    Network { name: String, password: String },
    Aliases { alias: String },
    /// Add these to a group.
    Join { names: Vec<String>, group: String },
    /// Give these users a home File Service.
    Home { names: Vec<String>, home: String },
    Item { property: u32, text: String },
    Member { property: u32, member: String },
    Save { name: String },
}

/// What the form of an object holds until Save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    description: String,
    home: String,
    /// A workstation's: which machine it is, and its workarounds.
    processor: String,
    workarounds: BTreeSet<String>,
    /// How far its clock is from the server's, while `CLOCK_OFFSET` is on.
    clock: ClockOffset,
}

/// The workaround with a value of its own.
const CLOCK_OFFSET: &str = "Clock Offset";

impl Edit {
    fn of(o: &ChObject, machine: Option<&Workstation>) -> Edit {
        Edit {
            description: o.description.clone().unwrap_or_default(),
            home: o.home.clone().unwrap_or_default(),
            processor: machine.and_then(|m| m.processor.clone()).unwrap_or_default(),
            workarounds: machine.iter().flat_map(|m| m.workarounds.iter().cloned()).collect(),
            clock: machine.and_then(|m| ClockOffset::parse(m.clock_offset.as_deref()?)).unwrap_or(ClockOffset::Y2K),
        }
    }

    /// The processor number is one, and workarounds are for the machine it
    /// says.
    fn complete(&self) -> bool {
        processor_or_blank(&self.processor) && (self.workarounds.is_empty() || !self.processor.trim().is_empty())
    }

    /// Its clock offset, if it has one.
    fn offset(&self) -> Option<ClockOffset> {
        self.workarounds.contains(CLOCK_OFFSET).then_some(self.clock)
    }

    /// What `chs.workstation.set` is sent, if anything of it changed.
    fn machine(&self, was: &Edit, name: &str) -> Option<Value> {
        let processor = self.processor.trim();
        (processor != was.processor || self.workarounds != was.workarounds || self.offset() != was.offset()).then(|| {
            let processor = if processor.is_empty() { Value::Null } else { json!(processor) };
            let mut set = json!({"name": name, "processor": processor, "workarounds": self.workarounds});
            if let (Some(offset), Some(set)) = (self.offset(), set.as_object_mut()) {
                set.insert("clockOffset".into(), json!(offset.to_string()));
            }
            set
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
    browser: Browser,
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
    dialog: Dialog,
    /// Read again once the changes asked for are made.
    reread: bool,
}

impl State {
    /// Open Add Object on a workstation with this processor number, in
    /// `domain` ("PARC:Xerox").
    pub fn add_workstation(&mut self, processor: String, domain: String) {
        self.dialog = Dialog::Add(Box::new(AddForm { kind: Kind::Workstation, processor, domain, ..AddForm::default() }));
    }
}

/// The domain of a full name, as "PARC:Xerox".
pub fn domain_part(name: &str) -> &str {
    name.split_once(':').map_or("", |(_, d)| d)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "CHS", &t!("page-names-clearinghouse"), |ui, here| {
        if here.button(ui, "chs.create", &t!("clearinghouse-add-object-button")) {
            let domain = match &st.browser.wanted.scope {
                Scope::Domain(d, o) => format!("{d}:{o}"),
                Scope::Everywhere | Scope::Organization(_) => String::new(),
            };
            st.dialog = Dialog::Add(Box::new(AddForm { domain, ..AddForm::default() }));
        }
        if here.button(ui, "chs.join", &t!("clearinghouse-join-network-button")) {
            st.dialog = Dialog::Network { name: String::new(), password: String::new() };
        }
    });
    let domains = here.snap.domains.clone().unwrap_or_default();
    here.status.push(t!("clearinghouse-status", count = kit::count(domains.iter().map(|d| d.objects as f64).sum())));
    if st.reread && here.settled() {
        st.reread = false;
        st.browser.found.expire();
        st.object.expire();
        st.reach.expire();
        st.machine.expire();
    }
    let line = style::line(ui.visuals());
    let top = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), top - 0.5, line);
    let was = (st.browser.wanted.tab, st.browser.wanted.scope.clone());
    frame::pane(ui, frame::At::Left, "chs-domains", 206., |ui| tree(ui, here, st, &domains));
    search_bar(ui, here, st);
    st.browser.keep_fresh(here.conn);
    st.browser.tabs(ui);
    // What was chosen in one list is not chosen in another.
    if was != (st.browser.wanted.tab, st.browser.wanted.scope.clone()) {
        st.ticked.clear();
        st.selected = None;
    }
    if st.selected.is_some() {
        frame::pane(ui, frame::At::Bottom, "chs-object", 270., |ui| object_pane(ui, here, st));
    }
    let rows = st.browser.rows();
    frame::foot(ui, "chs-selection", |ui| selection_bar(ui, here, st, &rows));
    if let Some(name) = st.browser.list(ui, "chs-objects", st.selected.as_deref(), Some(&mut st.ticked)) {
        st.selected = Some(name);
    }
    dialogs(ui.ctx(), here, st);
}

fn tree(ui: &mut egui::Ui, here: &mut Here, st: &mut State, domains: &[Domain]) {
    if !here.kept.searches.is_empty() {
        let height = 30. + ROW * here.kept.searches.len().min(8) as f32;
        egui::Panel::bottom("chs-saved").exact_size(height).frame(egui::Frame::new()).show(ui, |ui| saved_searches(ui, here, st));
    }
    let mut deleted = false;
    st.browser.tree(ui, domains, |ui, d| {
        if here.button(ui, "chs.domain.delete", &t!("clearinghouse-delete-domain-button")) {
            delete_domain(here, d);
            deleted = true;
        }
    });
    st.reread |= deleted;
}

/// The servers that keep a domain, as one line.
fn served_by(d: &Domain) -> String {
    let one = |k: &Keeper| if k.up { short(&k.name).to_string() } else { t!("clearinghouse-server-down", server = short(&k.name)) };
    t!("clearinghouse-served-by", servers = d.servers.iter().map(one).collect::<Vec<_>>().join(", "))
}

/// Take a domain off this server; its objects go only with the last copy.
fn delete_domain(here: &mut Here, d: &Domain) {
    let full = &format!("{}:{}", d.domain, d.organization);
    let text = if d.servers.len() > 1 { t!("clearinghouse-delete-copy-text", domain = full) } else { t!("clearinghouse-delete-domain-text", domain = full) };
    here.confirm(
        &t!("clearinghouse-delete-domain-title"),
        text,
        &t!("clearinghouse-delete-button"),
        true,
        t!("clearinghouse-deleted-domain", domain = full),
        vec![("chs.domain.delete", json!({"domain": full}))],
    );
}

fn saved_searches(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let top = ui.max_rect();
    ui.painter().hline(top.x_range(), top.top() + 0.5, style::line(ui.visuals()));
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.add_space(4.);
        widgets::caption(ui, &t!("clearinghouse-saved-searches"));
    });
    let mut remove = None;
    egui::ScrollArea::vertical().id_salt("saved").show(ui, |ui| {
        for (n, s) in here.kept.searches.iter().enumerate() {
            let scope = Scope::of(s);
            let wanted = &mut st.browser.wanted;
            let on = (wanted.text.as_str(), wanted.tab, &wanted.scope) == (s.text.as_str(), s.tab, &scope);
            let r = frame::name_row(ui, frame::EDGE, RichText::new(&s.name), on);
            r.context_menu(|ui| {
                if ui.button(t!("clearinghouse-remove-button")).clicked() {
                    remove = Some(n);
                }
            });
            if r.clicked() {
                *wanted = Wanted { text: s.text.clone(), scope, tab: s.tab, sort: wanted.sort, offset: 0 };
            }
        }
    });
    if let Some(n) = remove {
        here.kept.searches.remove(n);
    }
}

fn search_bar(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let mut save = false;
    let mut delete = None;
    let domains = here.snap.domains.clone().unwrap_or_default();
    st.browser.search_bar(ui, |ui, wanted| {
        let kept = !wanted.text.trim().is_empty() || wanted.tab != Tab::All || wanted.scope != Scope::Everywhere;
        save = ui.add_enabled(kept, egui::Button::new(t!("clearinghouse-save-search"))).clicked();
        if let Some(d) = domains.iter().find(|d| wanted.scope == Scope::Domain(d.domain.clone(), d.organization.clone())) {
            if here.button(ui, "chs.domain.delete", &t!("clearinghouse-delete-domain-button")) {
                delete = Some(d);
            }
            widgets::quiet(ui, served_by(d));
        }
    });
    if save {
        st.dialog = Dialog::Save { name: String::new() };
    }
    if let Some(domain) = delete {
        delete_domain(here, domain);
        st.reread = true;
    }
}

/// What can be done with the objects ticked, or else the one chosen.
fn selection_bar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, rows: &[Found]) {
    let names: Vec<String> = if st.ticked.is_empty() { st.selected.iter().cloned().collect() } else { st.ticked.iter().cloned().collect() };
    {
        ui.label(widgets::strong(ui, t!("clearinghouse-selected", count = names.len())));
        ui.add_space(4.);
        ui.add_enabled_ui(!names.is_empty(), |ui| {
            if here.button(ui, "chs.member.add", &t!("clearinghouse-add-to-group-button")) {
                st.dialog = Dialog::Join { names: names.clone(), group: String::new() };
            }
            if here.button(ui, "chs.home.set", &t!("clearinghouse-set-home-button")) {
                st.dialog = Dialog::Home { names: names.clone(), home: String::new() };
            }
            if here.button(ui, "chs.delete", &t!("clearinghouse-delete-button")) {
                let calls = names.iter().map(|n| ("chs.delete", json!({"name": n}))).collect();
                let (text, done) = match names.as_slice() {
                    [one] => (t!("clearinghouse-delete-object-text", name = one.as_str()), t!("clearinghouse-deleted-object", name = one.as_str())),
                    all => (t!("clearinghouse-delete-objects-text", count = all.len()), t!("clearinghouse-deleted-objects", count = all.len())),
                };
                here.confirm(&t!("clearinghouse-delete-object-title"), text, &t!("clearinghouse-delete-button"), true, done, calls);
                st.reread = true;
            }
        });
        if ui.add_enabled(!rows.is_empty(), egui::Button::new(t!("clearinghouse-copy-csv"))).clicked() {
            let chosen = rows.iter().filter(|f| st.ticked.is_empty() || st.ticked.contains(&f.name));
            let lines: Vec<Vec<String>> = chosen
                .map(|f| {
                    let mut line: Vec<String> = f.name.splitn(3, ':').map(str::to_string).collect();
                    line.extend([f.kind.clone(), f.description.clone().unwrap_or_default(), f.access_entries.to_string(), f.drawers_owned.to_string()]);
                    line
                })
                .collect();
            let headers = [t!("clearinghouse-list-column-name"), t!("clearinghouse-list-column-domain"), t!("clearinghouse-list-column-organization"), t!("clearinghouse-type-label"), t!("clearinghouse-description-label"), t!("clearinghouse-list-column-access"), t!("clearinghouse-list-column-owner")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            ui.ctx().copy_text(kit::csv(&headers, &lines));
        }
        frame::right(ui, |ui| st.browser.pager(ui));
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
        here.change(t!("clearinghouse-changed-description", name = name), "chs.description.set", json!({"name": name, "description": description}));
    }
    // A File Service named without its domain is in the object's.
    let home = qualified(&st.edit.home, domain_part(name));
    if home != was.home {
        here.change(t!("clearinghouse-changed-home", name = name), "chs.home.set", json!({"name": name, "fileService": home}));
    }
    if let Some(params) = st.edit.machine(&was, name) {
        here.change(t!("clearinghouse-changed-workstation", name = name), "chs.workstation.set", params);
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
        widgets::row(ui, &t!("clearinghouse-type-label"), |ui| ui.label(o.kind.clone().unwrap_or_else(|| t!("clearinghouse-kind-other"))));
        if o.kind.is_some() {
            widgets::row(ui, &t!("clearinghouse-description-label"), |ui| ui.add_enabled(here.may("chs.description.set"), widgets::text_edit(&mut st.edit.description).desired_width(width)));
        }
        if user {
            widgets::row(ui, &t!("clearinghouse-home-label"), |ui| {
                ui.add_enabled_ui(here.may("chs.home.set"), |ui| field(ui, here, &mut st.edit.home, width - 30., Takes::One(Tab::Volumes)));
            });
        }
        if st.machine.ok().is_some() {
            let may = here.may("chs.workstation.set");
            widgets::row(ui, &t!("clearinghouse-processor-label"), |ui| ui.add_enabled(may, widgets::text_edit(&mut st.edit.processor).desired_width(width.min(200.))));
            // One to a row of the form, so what follows starts below the last.
            for (i, w) in st.workarounds.ok().into_iter().flatten().enumerate() {
                let label = if i == 0 { t!("clearinghouse-workarounds-label") } else { String::new() };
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
                if w == CLOCK_OFFSET && st.edit.offset().is_some() {
                    clock_offset(ui, &mut st.edit.clock, may);
                }
            }
        }
        if user || o.password {
            widgets::row(ui, &t!("clearinghouse-password-label"), |ui| {
                if here.button(ui, "chs.password.set", &if o.password { t!("clearinghouse-change-button") } else { t!("clearinghouse-set-button") }) {
                    st.dialog = Dialog::Password { password: String::new(), again: String::new() };
                }
            });
        }
        widgets::row(ui, &t!("clearinghouse-aliases-label"), |ui| {
            let names: Vec<&str> = o.aliases.iter().map(|a| if domain_part(a) == domain_part(&o.name) { short(a) } else { a }).collect();
            if !names.is_empty() {
                ui.add(egui::Label::new(names.join(&t!("shared-list-separator"))).wrap());
            }
            if here.button(ui, "chs.alias.add", &t!("clearinghouse-edit-button")) {
                st.dialog = Dialog::Aliases { alias: String::new() };
            }
        });
    });
}

/// The six parts of a clock offset, each with its sign: two rows of the
/// form, the labels of one as wide as those over them.
fn clock_offset(ui: &mut egui::Ui, o: &mut ClockOffset, enabled: bool) {
    let date = [t!("clearinghouse-clock-years"), t!("clearinghouse-clock-months"), t!("clearinghouse-clock-days")];
    let time = [t!("clearinghouse-clock-hours"), t!("clearinghouse-clock-minutes"), t!("clearinghouse-clock-seconds")];
    let wide = |label: &str| egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x.ceil();
    let widths: Vec<f32> = date.iter().zip(&time).map(|(a, b)| wide(a).max(wide(b))).collect();
    for (labels, parts) in [(date, [&mut o.years, &mut o.months, &mut o.days]), (time, [&mut o.hours, &mut o.minutes, &mut o.seconds])] {
        widgets::row(ui, "", |ui| {
            for ((label, n), &width) in labels.into_iter().zip(parts).zip(&widths) {
                let left = egui::Layout::left_to_right(egui::Align::Center);
                let label = ui.allocate_ui_with_layout(egui::vec2(width, style::CONTROL), left, |ui| {
                    ui.set_min_width(width);
                    ui.label(label).id
                });
                let signed = egui::DragValue::new(n).speed(0.1).custom_formatter(|n, _| format!("{n:+.0}")).custom_parser(|s| s.trim().parse::<i64>().ok().map(|n| n as f64));
                ui.add_enabled_ui(enabled, |ui| ui.add_sized([56., style::CONTROL], signed).labelled_by(label.inner));
            }
        });
    }
}

/// What a workaround does, for those the manager knows.
fn workaround_text(name: &str) -> Option<String> {
    match name {
        "Hide Clearinghouse" => Some(t!("clearinghouse-workaround-hide-clearinghouse")),
        "Fix Color Canvas" => Some(t!("clearinghouse-workaround-fix-color-canvas")),
        CLOCK_OFFSET => Some(t!("clearinghouse-workaround-clock-offset")),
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
        tabs.push(frame::Tab::new(About::Members, t!("clearinghouse-members-title")).count(m.len()));
    }
    let counted = |tab: frame::Tab<About>, n: Option<usize>| match n {
        Some(n) => tab.count(n),
        None => tab,
    };
    tabs.push(counted(frame::Tab::new(About::Access, t!("clearinghouse-access-title")), reach.as_ref().map(|r| r.drawers.len())));
    tabs.push(counted(frame::Tab::new(About::MemberOf, t!("clearinghouse-member-of-title")), reach.as_ref().map(|r| r.groups.len())));
    tabs.push(frame::Tab::new(About::Properties, t!("clearinghouse-properties-title")));
    let shown = st.about;
    let chosen = st.member.clone();
    if frame::tabs_over(ui, &tabs, &mut st.about, |ui| {
        if shown != About::Properties {
            kit::filter(ui, &mut st.about_filter, &t!("clearinghouse-filter"), 130.);
        }
        if shown == About::Members {
            ui.add_enabled_ui(chosen.is_some(), |ui| {
                if here.button(ui, "chs.member.delete", &t!("clearinghouse-remove-button")) {
                    if let Some(m) = &chosen {
                        leave(here, m, &o.name);
                        st.reread = true;
                    }
                }
            });
            if here.button(ui, "chs.member.add", &t!("clearinghouse-add-member-button")) {
                st.dialog = Dialog::Member { property: 3, member: String::new() };
            }
        }
        if shown == About::MemberOf {
            ui.add_enabled_ui(chosen.is_some(), |ui| {
                if here.button(ui, "chs.member.delete", &t!("clearinghouse-remove-button")) {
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
            names_grid(ui, "chs-members", t!("clearinghouse-list-column-name"), &rows, &mut st.member);
        }
        About::MemberOf => {
            let Some(r) = st.reach.show(ui) else { return };
            let rows: Vec<&String> = r.groups.iter().map(|m| &m.group).filter(|g| kit::matches(&filter, g)).collect();
            names_grid(ui, "chs-member-of", t!("clearinghouse-group-label"), &rows, &mut st.member);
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
    here.change(t!("clearinghouse-removed-member", member = member, group = group), "chs.member.delete", json!({"name": group, "property": 3, "member": member}));
}

/// Full names in their three parts, one of them chosen.
fn names_grid(ui: &mut egui::Ui, id: &str, title: String, rows: &[&String], chosen: &mut Option<String>) {
    let columns = [Col::rest(title), Col::new(t!("clearinghouse-list-column-domain"), 110.), Col::new(t!("clearinghouse-list-column-organization"), 110.)];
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
        frame::padded(ui, |ui| ui.label(widgets::strong(ui, t!("clearinghouse-access-administrator"))));
    }
    let rows: Vec<_> = r.drawers.iter().filter(|d| kit::matches(filter, &format!("{} {}", d.volume, d.drawer))).collect();
    let columns = [Col::rest(t!("clearinghouse-column-drawer")), Col::new(t!("clearinghouse-column-volume"), 100.), Col::new(t!("clearinghouse-column-rights"), 130.), Col::rest(t!("clearinghouse-column-through"))];
    Grid::new("chs-access", &columns).show(ui, rows.len(), |n, c, ui| {
        let Some(d) = rows.get(n) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &d.drawer))),
            1 => drop(ui.label(short(&d.volume))),
            2 => {
                let rights = if d.owner { Rights(d.rights.0 | 4) } else { d.rights };
                ui.label(rights.text());
            }
            _ => drop(ui.label(d.through.join(&t!("shared-list-separator")))),
        }
    });
}

/// Every property as stored, for what the fields above don't cover.
fn raw_properties(ui: &mut egui::Ui, here: &mut Here, st: &mut State, name: &str, o: &ChObject) {
    for p in &o.properties {
        widgets::divider(ui, 4.);
        ui.horizontal(|ui| {
            ui.label(widgets::strong(ui, property_name(p.number())));
            widgets::quiet(ui, RichText::new(match p { Property::Item { .. } => t!("clearinghouse-property-item", number = p.number()), Property::Group { .. } => t!("clearinghouse-property-group", number = p.number()) }).small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if here.button(ui, "chs.property.delete", &t!("clearinghouse-delete-button")) {
                    here.confirm(
                        &t!("clearinghouse-delete-property-title"),
                        t!("clearinghouse-delete-property-text", property = property_name(p.number()), name = name),
                        &t!("clearinghouse-delete-button"),
                        true,
                        t!("clearinghouse-deleted-property", property = property_name(p.number()), name = name),
                        vec![("chs.property.delete", json!({"name": name, "property": p.number()}))],
                    );
                }
                match p {
                    Property::Item { property, text, .. } => {
                        if here.button(ui, "chs.item.set", &t!("clearinghouse-edit-button")) {
                            st.dialog = Dialog::Item { property: *property, text: text.clone() };
                        }
                    }
                    Property::Group { property, .. } => {
                        if here.button(ui, "chs.member.add", &t!("clearinghouse-add-member-button")) {
                            st.dialog = Dialog::Member { property: *property, member: String::new() };
                        }
                    }
                }
            });
        });
        match p {
            Property::Item { property, text, words } => {
                let shown = if *property == 6 || *property == 20101 {
                    t!("clearinghouse-hidden")
                } else if text.chars().all(|c| !c.is_control()) && !text.is_empty() {
                    text.clone()
                } else {
                    t!("clearinghouse-property-words", count = words.len(), words = words.iter().take(12).map(|w| format!("{w:04x}")).collect::<Vec<_>>().join(" "))
                };
                ui.add(egui::Label::new(RichText::new(shown).monospace()).wrap());
            }
            Property::Group { members, .. } => {
                for m in members {
                    ui.label(m);
                }
                if members.is_empty() {
                    widgets::quiet(ui, t!("clearinghouse-no-members"));
                }
            }
        }
    }
    ui.add_space(6.);
    if here.button(ui, "chs.item.set", &t!("clearinghouse-add-property-button")) {
        st.dialog = Dialog::Item { property: 10003, text: String::new() };
    }
}

fn property_picker(ui: &mut egui::Ui, property: &mut u32) {
    egui::ComboBox::from_id_salt("prop-pick").selected_text(property_name(*property)).width(240.).show_ui(ui, |ui| {
        for (p, id) in PROPERTIES {
            ui.selectable_value(property, *p, t!("clearinghouse-property-choice", name = crate::i18n::text(id, None), number = *p));
        }
    });
    ui.add(egui::DragValue::new(property).range(0..=u32::MAX));
}

/// Add Object: the kind first, then the fields the Executive asks for it.
fn add_form(ui: &mut egui::Ui, here: &mut Here, f: &mut AddForm, domains: &[(String, String)]) {
    widgets::form(ui, "add-obj", |ui| {
        widgets::row(ui, &t!("clearinghouse-kind-label"), |ui| {
            egui::ComboBox::from_id_salt("add-kind").selected_text(f.kind.text()).width(260.).height(400.).show_ui(ui, |ui| {
                for k in Kind::ALL {
                    ui.selectable_value(&mut f.kind, k, k.text());
                }
            });
        });
        let plain = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
            widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).hint_text(hint).desired_width(260.)));
        };
        let secret = |ui: &mut egui::Ui, label: &str, text: &mut String| {
            widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).password(true).desired_width(260.)));
        };
        if !matches!(f.kind, Kind::Domain | Kind::Alias | Kind::Member) {
            widgets::row(ui, &t!("clearinghouse-domain-label"), |ui| frame::choice(ui, "add-domain", 260., &mut f.domain, domains));
        }
        match f.kind {
            Kind::User => {
                plain(ui, &t!("clearinghouse-first-names-label"), &mut f.first, "");
                plain(ui, &t!("clearinghouse-last-name-label"), &mut f.last, "");
                secret(ui, &t!("clearinghouse-password-label"), &mut f.password);
                secret(ui, &t!("clearinghouse-again-label"), &mut f.again);
                plain(ui, &t!("clearinghouse-description-label"), &mut f.description, "");
                widgets::row(ui, &t!("clearinghouse-home-label"), |ui| field(ui, here, &mut f.home, 260., Takes::One(Tab::Volumes)));
                plain(ui, &t!("clearinghouse-aliases-label"), &mut f.aliases, &t!("clearinghouse-aliases-hint"));
            }
            Kind::Group => {
                plain(ui, &t!("clearinghouse-name-label"), &mut f.name, "");
                plain(ui, &t!("clearinghouse-description-label"), &mut f.description, "");
            }
            Kind::Workstation => {
                plain(ui, &t!("clearinghouse-name-label"), &mut f.name, "");
                plain(ui, &t!("clearinghouse-processor-label"), &mut f.processor, "");
                plain(ui, &t!("clearinghouse-description-label"), &mut f.description, "");
            }
            Kind::Alias => {
                widgets::row(ui, &t!("clearinghouse-alias-for-label"), |ui| field(ui, here, &mut f.target, 260., Takes::One(Tab::All)));
                plain(ui, &t!("clearinghouse-new-alias-label"), &mut f.name, "");
            }
            Kind::Member => {
                widgets::row(ui, &t!("clearinghouse-group-label"), |ui| field(ui, here, &mut f.target, 260., Takes::One(Tab::Groups)));
                widgets::row(ui, &t!("clearinghouse-member-label"), |ui| field(ui, here, &mut f.name, 260., Takes::Member));
            }
            Kind::Domain => {
                plain(ui, &t!("clearinghouse-domain-label"), &mut f.name, "");
                let current = f.current_organization.clone();
                plain(ui, &t!("clearinghouse-organization-label"), &mut f.organization, &current);
            }
            Kind::Other => plain(ui, &t!("clearinghouse-name-label"), &mut f.name, ""),
        }
    });
}

/// The aliases of an object, to see, add to and remove from; `alias` is the
/// one being typed.  True when a change was asked for.
pub(super) fn aliases_dialog(ctx: &egui::Context, here: &mut Here, open: &mut bool, name: &str, object: &Fetch<ChObject>, alias: &mut String) -> bool {
    let mut changed = false;
    widgets::dialog(&t!("clearinghouse-aliases-title", name = short(name)), open).default_width(420.).show(ctx, |ui| {
        let Some(o) = object.show(ui) else { return };
        for a in &o.aliases {
            ui.horizontal(|ui| {
                ui.label(widgets::strong(ui, a));
                frame::right(ui, |ui| {
                    if here.button(ui, "chs.alias.delete", &t!("clearinghouse-remove-button")) {
                        here.change(t!("clearinghouse-deleted-alias", alias = a), "chs.alias.delete", json!({"alias": a}));
                        changed = true;
                    }
                });
            });
        }
        ui.add_space(4.);
        let full = qualified(alias, domain_part(name));
        ui.horizontal(|ui| {
            ui.add(widgets::text_edit(alias).desired_width(280.));
            ui.add_enabled_ui(!full.is_empty(), |ui| {
                if here.button(ui, "chs.alias.add", &t!("clearinghouse-add-button")) {
                    here.change(t!("clearinghouse-added-alias", alias = full), "chs.alias.add", json!({"alias": full, "name": name}));
                    alias.clear();
                    changed = true;
                }
            });
        });
        if o.kind.as_deref().is_some_and(|k| Tab::Volumes.kinds().contains(&k)) {
            ui.add_space(4.);
            widgets::hint(ui, &t!("clearinghouse-aliases-installation-hint"));
        }
    });
    changed
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let name = st.selected.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let domain = domain_part(&name).to_string();
    let qualify = |n: &str| qualified(n, &domain);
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
            f.current_organization = st.browser.wanted.scope.parts().0.to_string();
            let domains: Vec<(String, String)> = here.snap.domains.iter().flatten().map(|d| format!("{}:{}", d.domain, d.organization)).map(|d| (d.clone(), d)).collect();
            let within = f.domain.clone();
            let request = f.request(&|n| qualified(n, &within));
            let method = f.kind.method();
            let mut send = None;
            widgets::dialog(&t!("clearinghouse-add-object-title"), &mut open).default_width(480.).show(ctx, |ui| {
                add_form(ui, here, f, &domains);
                ui.add_space(4.);
                if let Err(Some(why)) = &request {
                    widgets::warning(ui, why);
                }
                ui.add_space(8.);
                let allowed = here.may(method);
                match widgets::dialog_buttons(ui, &t!("clearinghouse-add-button"), request.is_ok() && allowed, false) {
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
                    here.change(t!("clearinghouse-added-mailbox", name = shown), "mail.mailbox.add", json!({"name": name}));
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
                &t!("clearinghouse-set-password-title"),
                &t!("clearinghouse-set-confirm"),
                ok,
                &mut |ui, _| {
                    widgets::row(ui, &t!("clearinghouse-password-label"), |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, &t!("clearinghouse-again-label"), |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                },
                &mut || vec![(t!("clearinghouse-set-password-done", name = name), "chs.password.set", json!({"name": name, "password": p}))],
            );
        }
        Dialog::Network { name, password } => {
            let send = json!({"name": name.trim(), "password": password});
            simple(
                here,
                "network",
                &t!("clearinghouse-join-network-title"),
                &t!("clearinghouse-join-network-confirm"),
                !name.trim().is_empty() && !password.is_empty(),
                &mut |ui, _| {
                    widgets::row(ui, &t!("clearinghouse-join-administrator-label"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, &t!("clearinghouse-password-label"), |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                },
                &mut || vec![(t!("clearinghouse-joined-network"), "chs.join", send.clone())],
            );
        }
        Dialog::Aliases { alias } => st.reread |= aliases_dialog(ctx, here, &mut open, &name, &st.object, alias),
        Dialog::Join { names, group } => {
            let full = qualify(group);
            let send = names.clone();
            simple(here, "join", &t!("clearinghouse-add-to-group-title"), &t!("clearinghouse-add-button"), !full.is_empty(), &mut |ui, here| widgets::row(ui, &t!("clearinghouse-group-label"), |ui| field(ui, here, group, 260., Takes::One(Tab::Groups))), &mut || {
                send.iter().map(|n| (t!("clearinghouse-added-member", member = n, group = full), "chs.member.add", json!({"name": full, "property": 3, "member": n}))).collect()
            });
        }
        Dialog::Home { names, home } => {
            let full = qualify(home);
            let send = names.clone();
            simple(here, "home", &t!("clearinghouse-set-home-title"), &t!("clearinghouse-set-confirm"), !full.is_empty(), &mut |ui, here| widgets::row(ui, &t!("clearinghouse-home-label"), |ui| field(ui, here, home, 260., Takes::One(Tab::Volumes))), &mut || {
                send.iter().map(|n| (t!("clearinghouse-changed-home", name = n), "chs.home.set", json!({"name": n, "fileService": full}))).collect()
            });
        }
        Dialog::Item { property, text } => {
            let (p, t) = (*property, text.clone());
            simple(
                here,
                "property",
                &t!("clearinghouse-set-property-title"),
                &t!("clearinghouse-set-confirm"),
                true,
                &mut |ui, _| {
                    widgets::row(ui, &t!("clearinghouse-property-label"), |ui| property_picker(ui, property));
                    widgets::row(ui, &t!("clearinghouse-text-label"), |ui| ui.add(widgets::text_edit(text).desired_width(300.)));
                },
                &mut || vec![(t!("clearinghouse-set-property-done", property = property_name(p), name = name), "chs.item.set", json!({"name": name, "property": p, "text": t}))],
            );
        }
        Dialog::Member { property, member } => {
            let (p, full) = (*property, qualify(member));
            simple(
                here,
                "member",
                &t!("clearinghouse-add-member-title"),
                &t!("clearinghouse-add-button"),
                !full.is_empty(),
                &mut |ui, here| widgets::row(ui, &t!("clearinghouse-member-label"), |ui| field(ui, here, member, 260., Takes::Member)),
                &mut || vec![(t!("clearinghouse-added-member", member = full, group = name), "chs.member.add", json!({"name": name, "property": p, "member": full}))],
            );
        }
        Dialog::Save { name } => {
            let wanted = &st.browser.wanted;
            let mut keep = false;
            widgets::dialog(&t!("clearinghouse-save-search-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "save-search", |ui| widgets::row(ui, &t!("clearinghouse-name-label"), |ui| ui.add(widgets::text_edit(name).desired_width(240.))));
                match widgets::dialog_buttons(ui, &t!("shared-save"), !name.trim().is_empty(), false) {
                    Some(true) => keep = true,
                    Some(false) => close = true,
                    None => {}
                }
            });
            if keep {
                let (organization, domain) = wanted.scope.parts();
                let search = Search { name: name.trim().to_string(), text: wanted.text.trim().to_string(), tab: wanted.tab, organization: organization.into(), domain: domain.into() };
                here.kept.searches.retain(|s| s.name != search.name);
                here.kept.searches.push(search);
                close = true;
            }
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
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
        assert_eq!(f.request(&qualify), Err(Some(t!("clearinghouse-error-passwords-differ"))));
    }

    #[test]
    fn each_kind_of_object_is_added_by_its_own_change() {
        let f = |kind, name: &str, target: &str| AddForm { kind, name: name.into(), target: target.into(), organization: "Chaos".into(), ..AddForm::default() };
        let cases = [
            (Kind::Group, "Staff", "", json!({"name": "Staff:Home:Chaos", "description": ""})),
            (Kind::Workstation, "Lab", "", json!({"name": "Lab:Home:Chaos", "description": "", "processor": ""})),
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
    fn a_machine_registered_from_another_page_opens_add_object_as_a_workstation_with_its_number() {
        let mut st = State::default();
        st.add_workstation("00-00-AA-00-15-2D".into(), "Home:Chaos".into());
        let Dialog::Add(f) = &mut st.dialog else { panic!("Add Object is not open") };
        let in_domain = f.domain.clone();
        let request = |f: &AddForm| f.request(&|n| qualified(n, &in_domain));
        assert_eq!(request(f), Err(None), "only the name is left to type");
        f.name = "Lab".into();
        assert_eq!(request(f).map(|(_, p)| p), Ok(json!({"name": "Lab:Home:Chaos", "description": "", "processor": "00-00-AA-00-15-2D"})));
        f.processor = "the lab's".into();
        assert_eq!(request(f), Err(Some(t!("clearinghouse-error-processor"))));
        f.kind = Kind::Group;
        assert_eq!(request(f).map(|(_, p)| p), Ok(json!({"name": "Lab:Home:Chaos", "description": ""})), "a group has no machine");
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

    #[test]
    fn a_clock_offset_is_sent_while_its_workaround_is_ticked() {
        let o: ChObject = serde_json::from_value(json!({"name": "Star", "aliases": [], "properties": [], "password": false})).unwrap();
        let m = Workstation { processor: Some("00-00-AA-00-15-2D".into()), workarounds: vec![CLOCK_OFFSET.into()], clock_offset: Some("-28y +3d".into()) };
        let was = Edit::of(&o, Some(&m));
        assert_eq!(was.offset().map(|o| (o.years, o.days)), Some((-28, 3)));
        let mut e = was.clone();
        assert_eq!(e.machine(&was, "Star"), None);
        e.clock.hours = -1;
        assert_eq!(e.machine(&was, "Star").unwrap()["clockOffset"], "-28y +3d -1h");
        e.workarounds.clear();
        assert_eq!(e.machine(&was, "Star"), Some(json!({"name": "Star", "processor": "00-00-AA-00-15-2D", "workarounds": []})));
        // Unticked, a changed box is no change; ticked first, it is 28 years.
        let was = Edit::of(&o, Some(&Workstation::default()));
        let mut e = was.clone();
        e.clock.days = 1;
        assert_eq!(e.machine(&was, "Star"), None);
        assert_eq!(was.clock, ClockOffset::Y2K);
    }

    #[test]
    fn a_clock_offset_is_six_signed_boxes() {
        fn texts(s: &egui::Shape, out: &mut Vec<String>) {
            if let egui::Shape::Text(t) = s {
                out.push(t.galley.text().to_string());
            } else if let egui::Shape::Vec(v) = s {
                v.iter().for_each(|s| texts(s, out));
            }
        }
        let ctx = egui::Context::default();
        let mut o = ClockOffset { days: 3, ..ClockOffset::Y2K };
        let mut shown = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| widgets::form(ui, "form", |ui| clock_offset(ui, &mut o, true)));
            out.textures_delta.clear();
            shown.clear();
            out.shapes.iter().for_each(|s| texts(&s.shape, &mut shown));
            shown.retain(|t| !t.is_empty());
        }
        assert_eq!(shown, ["Years", "-28", "Months", "+0", "Days", "+3", "Hours", "+0", "Minutes", "+0", "Seconds", "+0"]);
    }

    #[test]
    fn a_domain_shows_every_server_that_keeps_it_and_which_are_down() {
        let keeper = |name: &str, up| Keeper { name: format!("{name}:CHServers:CHServers"), up };
        let d = Domain { organization: "Xerox".into(), domain: "PARC".into(), objects: 3, servers: vec![keeper("One", true), keeper("Two", false)] };
        assert_eq!(served_by(&d), "Served by One, Two (down)");
    }
}
