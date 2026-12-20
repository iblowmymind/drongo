//! The Clearinghouse: domains, the objects in each, and an inspector for
//! one object's aliases, items, groups and password, with the changes
//! the Executive's Clearinghouse commands make.

use super::super::kit::{self, Fetch, Here, Side, Sort};
use super::super::{style, widgets};
use crate::model::{ChObject, Domain, Property};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

/// The well-known property numbers, by name.
pub const PROPERTIES: &[(u32, &str)] = &[
    (3, "Members"),
    (4, "Address List"),
    (6, "Authentication Keys"),
    (8, "Authentication Level"),
    (31, "Mailboxes"),
    (10000, "File Service"),
    (10001, "Print Service"),
    (10002, "Internetwork Routing Service"),
    (10003, "User"),
    (10004, "Mail Service"),
    (10005, "Workstation"),
    (10006, "External Communication Service"),
    (10007, "RS-232-C Port"),
    (10008, "Interactive Terminal Service"),
    (10009, "Gateway Service"),
    (10010, "IBM 3270 Host"),
    (10011, "Mail Gateway"),
    (10016, "Authentication Service"),
    (10017, "Remote Batch Service"),
    (10018, "Network"),
    (10020, "Communications Interface Unit"),
    (10021, "Clearinghouse Service"),
    (10022, "User Group"),
    (10025, "Boot Service"),
    (20000, "User Data"),
    (20001, "RS-232-C Data"),
    (20101, "User Password"),
    (30005, "Associated Workstation"),
];

pub fn property_name(n: u32) -> String {
    PROPERTIES.iter().find(|(p, _)| *p == n).map_or_else(|| format!("Property {n}"), |(_, t)| (*t).to_string())
}

/// The kinds of object the list can be narrowed to: a property each has.
const KINDS: &[(u32, &str)] = &[(0, "All objects"), (10003, "Users"), (10022, "User groups"), (10005, "Workstations"), (10000, "File services"), (10001, "Print services"), (10004, "Mail services"), (10007, "RS-232-C ports"), (10021, "Clearinghouse services")];

/// What Add Object adds, in the order the menu offers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    User,
    Group,
    Workstation,
    Alias,
    Member,
    PrintService,
    Domain,
    Other,
}

impl Kind {
    const ALL: [Kind; 8] = [Kind::User, Kind::Group, Kind::Workstation, Kind::Alias, Kind::Member, Kind::PrintService, Kind::Domain, Kind::Other];

    fn text(self) -> &'static str {
        match self {
            Kind::User => "User",
            Kind::Group => "Group",
            Kind::Workstation => "Workstation",
            Kind::Alias => "Alias",
            Kind::Member => "Member of a group",
            Kind::PrintService => "Print Service (one that can't register itself)",
            Kind::Domain => "Domain",
            Kind::Other => "Other object",
        }
    }

    fn method(self) -> &'static str {
        match self {
            Kind::User => "chs.user.add",
            Kind::Group => "chs.group.add",
            Kind::Workstation => "chs.workstation.add",
            Kind::Alias => "chs.alias.add",
            Kind::Member => "chs.member.add",
            Kind::PrintService => "chs.printService.add",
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
    network: String,
    processor: String,
    organization: String,
}

impl AddForm {
    /// The change to send, with what to say when it is done, or why it
    /// can't be sent yet. `qualify` completes a name in the domain shown.
    fn request(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), &'static str> {
        let given = |s: &str| !s.trim().is_empty();
        let name = || qualify(&self.name);
        let description = self.description.trim();
        match self.kind {
            Kind::User => {
                let full = [self.first.trim(), self.last.trim()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
                if full.is_empty() {
                    return Err("Type the user's name.");
                }
                if full.len() > 40 {
                    return Err("First, middle and last names together must be 40 characters or fewer.");
                }
                if self.password.is_empty() {
                    return Err("Type a password.");
                }
                if self.password != self.again {
                    return Err("The passwords differ.");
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
                Ok((format!("Added user {full}"), Value::Object(p)))
            }
            Kind::Group | Kind::Workstation => {
                if !given(&self.name) {
                    return Err("Type a name.");
                }
                let what = if self.kind == Kind::Group { "group" } else { "workstation" };
                Ok((format!("Added {what} {}", name()), json!({"name": name(), "description": description})))
            }
            Kind::Alias => {
                if !given(&self.target) || !given(&self.name) {
                    return Err("Type the name and its new alias.");
                }
                let alias = name();
                Ok((format!("Added alias {alias}"), json!({"alias": alias, "name": qualify(&self.target)})))
            }
            Kind::Member => {
                if !given(&self.target) || !given(&self.name) {
                    return Err("Type the group and its new member.");
                }
                let (group, member) = (qualify(&self.target), qualify(&self.name));
                Ok((format!("Added {member} to {group}"), json!({"name": group, "property": 3, "member": member})))
            }
            Kind::PrintService => {
                if !given(&self.name) || !given(&self.network) || !given(&self.processor) {
                    return Err("Type the name, network number and processor number.");
                }
                Ok((format!("Added print service {}", name()), json!({"name": name(), "description": description, "network": self.network.trim(), "processor": self.processor.trim()})))
            }
            Kind::Domain => {
                let (d, o) = (self.name.trim(), self.organization.trim());
                if d.is_empty() || o.is_empty() || d.contains(':') || o.contains(':') {
                    return Err("Type a domain and its organization.");
                }
                Ok((format!("Added domain {d}:{o}"), json!({"domain": format!("{d}:{o}")})))
            }
            Kind::Other => {
                if !given(&self.name) {
                    return Err("Type a name.");
                }
                Ok((format!("Created {}", name()), json!({"name": name()})))
            }
        }
    }
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Add(Box<AddForm>),
    Password { password: String, again: String },
    Description { text: String },
    Home { file_service: String },
    Alias { alias: String },
    Join { group: String },
    Item { property: u32, text: String },
    Member { property: u32, member: String },
}

#[derive(Default)]
pub struct State {
    domain: Option<Domain>,
    kind: u32,
    filter: String,
    objects: Fetch<Vec<String>>,
    asked: Option<(Option<Domain>, u32)>,
    selected: Option<String>,
    object: Fetch<ChObject>,
    /// The groups of the domain shown, offered by Add to Group.
    groups: Fetch<Vec<String>>,
    sort: Sort,
    dialog: Dialog,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let domains = here.snap.domains.clone().unwrap_or_default();
    if st.domain.is_none() {
        st.domain = domains.iter().find(|d| d.organization != "CHServers").or(domains.first()).cloned();
    }
    let key = (st.domain.clone(), st.kind);
    if st.asked.as_ref() != Some(&key) {
        st.objects = Fetch::default();
        st.asked = Some(key);
    }
    let pattern = st.domain.as_ref().map_or_else(|| "*".to_string(), |d| format!("*:{}:{}", d.domain, d.organization));
    st.objects.keep_fresh(here.conn, "chs.objects", json!({"pattern": pattern, "property": st.kind}), Duration::from_secs(5));
    if let Some(name) = st.selected.clone() {
        st.object.keep_fresh(here.conn, "chs.object", json!({"name": name}), Duration::from_secs(10));
    }
    if let Some(d) = &st.domain {
        let pattern = format!("*:{}:{}", d.domain, d.organization);
        st.groups.keep_fresh(here.conn, "chs.objects", json!({"pattern": pattern, "property": 10022}), Duration::from_secs(10));
    }
    kit::header(ui, "Clearinghouse", "", |ui| {
        if here.primary(ui, "chs.create", "Add Object…", false) {
            st.dialog = Dialog::Add(Box::default());
        }
    });
    kit::split(ui, 0.2, |ui, side| match side {
        Side::Left => {
            widgets::card(ui, "Domains", |ui| {
                let mut org = "";
                for d in &domains {
                    if d.organization != org {
                        org = &d.organization;
                        widgets::caption(ui, org);
                    }
                    let sel = st.domain.as_ref() == Some(d);
                    if ui.add(egui::Button::selectable(sel, &d.domain).min_size(egui::vec2(ui.available_width(), 24.))).clicked() {
                        st.domain = Some(d.clone());
                        st.selected = None;
                    }
                }
                widgets::divider(ui, 6.);
                ui.horizontal_wrapped(|ui| {
                    if here.button(ui, "chs.domain.add", "Add…") {
                        let organization = st.domain.as_ref().map(|d| d.organization.clone()).unwrap_or_default();
                        st.dialog = Dialog::Add(Box::new(AddForm { kind: Kind::Domain, organization, ..AddForm::default() }));
                    }
                    if let Some(d) = st.domain.clone() {
                        if here.button(ui, "chs.domain.delete", "Delete…") {
                            let full = format!("{}:{}", d.domain, d.organization);
                            here.confirm(
                                "Delete Domain",
                                format!("Delete the domain {full} and every object in it, users included? This cannot be undone."),
                                "Delete",
                                true,
                                format!("Deleted domain {full}"),
                                vec![("chs.domain.delete", json!({"domain": full}))],
                            );
                            st.domain = None;
                            st.selected = None;
                        }
                    }
                });
            });
        }
        Side::Right => kit::split(ui, 0.5, |ui, side| match side {
            Side::Left => list(ui, st),
            Side::Right => inspector(ui, here, st),
        }),
    });
    dialogs(ui.ctx(), here, st);
}

fn list(ui: &mut egui::Ui, st: &mut State) {
    widgets::card(ui, "", |ui| {
        ui.horizontal(|ui| {
            kit::filter(ui, &mut st.filter, "Filter names", 180.);
            egui::ComboBox::from_id_salt("ch-kind").selected_text(KINDS.iter().find(|(p, _)| *p == st.kind).map_or("All objects", |(_, t)| *t)).show_ui(ui, |ui| {
                for (p, t) in KINDS {
                    ui.selectable_value(&mut st.kind, *p, *t);
                }
            });
        });
        ui.add_space(4.);
        let Some(all) = st.objects.show(ui) else { return };
        let mut names: Vec<&String> = all.iter().filter(|n| kit::matches(&st.filter, n)).collect();
        st.sort.apply(&mut names, |n, _| kit::text_key(n));
        let selected = names.iter().position(|n| st.selected.as_deref() == Some(n.as_str()));
        let h = (ui.available_height() - 30.).max(200.);
        let clicked = kit::table(ui, "ch-objects", &["Name"], Some(&mut st.sort), names.len(), selected, h, |r, _, ui| {
            if let Some(n) = names.get(r) {
                ui.label(n.split(':').next().unwrap_or(n));
            }
        });
        if let Some(n) = clicked.and_then(|r| names.get(r)) {
            st.selected = Some((*n).clone());
            st.object = Fetch::default();
        }
        widgets::quiet(ui, RichText::new(format!("{} of {}", names.len(), all.len())).small());
    });
}

fn inspector(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    widgets::card(ui, "", |ui| {
        let Some(name) = st.selected.clone() else {
            widgets::hint(ui, "Choose an object to see it.");
            return;
        };
        widgets::title_label(ui, short(&name));
        let Some(o) = st.object.show(ui).cloned() else { return };
        let user = o.kind.as_deref() == Some("User");
        let group = o.properties.iter().find_map(|p| match p {
            Property::Group { property: 3, members } => Some(members.clone()),
            Property::Item { .. } | Property::Group { .. } => None,
        });
        ui.add_space(4.);
        widgets::form(ui, "ch-obj", |ui| {
            widgets::row(ui, "Full name", |ui| ui.label(&name));
            widgets::row(ui, "Kind", |ui| ui.label(o.kind.as_deref().unwrap_or("Other object")));
            if o.kind.is_some() {
                widgets::row(ui, "Description", |ui| {
                    ui.label(o.description.as_deref().filter(|d| !d.is_empty()).unwrap_or("None"));
                    if here.button(ui, "chs.description.set", "Change…") {
                        st.dialog = Dialog::Description { text: o.description.clone().unwrap_or_default() };
                    }
                });
            }
            if user {
                widgets::row(ui, "Home File Service", |ui| {
                    ui.label(o.home.as_deref().unwrap_or("None"));
                    if here.button(ui, "chs.home.set", "Change…") {
                        st.dialog = Dialog::Home { file_service: o.home.clone().unwrap_or_default() };
                    }
                });
            }
            if user || o.password {
                widgets::row(ui, "Password", |ui| {
                    let (c, t) = if o.password { (style::ok(ui.visuals()), "Set") } else { (style::secondary(ui.visuals()), "None") };
                    ui.label(RichText::new(t).color(c));
                    if here.button(ui, "chs.password.set", if o.password { "Change…" } else { "Set…" }) {
                        st.dialog = Dialog::Password { password: String::new(), again: String::new() };
                    }
                });
            }
        });
        ui.add_space(6.);
        names_section(ui, here, "Aliases", &o.aliases, "No aliases", "chs.alias.delete", |a| (format!("Deleted alias {a}"), "chs.alias.delete", json!({"alias": a})));
        if here.button(ui, "chs.alias.add", "Add Alias…") {
            st.dialog = Dialog::Alias { alias: String::new() };
        }
        if let Some(members) = &group {
            names_section(ui, here, "Members", members, "No members", "chs.member.delete", |m| (format!("Removed {m} from {name}"), "chs.member.delete", json!({"name": name, "property": 3, "member": m})));
            if here.button(ui, "chs.member.add", "Add Member…") {
                st.dialog = Dialog::Member { property: 3, member: String::new() };
            }
        } else {
            names_section(ui, here, "Member of", &o.member_of, "No groups", "chs.member.delete", |g| (format!("Removed {name} from {g}"), "chs.member.delete", json!({"name": g, "property": 3, "member": name})));
            if here.button(ui, "chs.member.add", "Add to Group…") {
                st.dialog = Dialog::Join { group: String::new() };
            }
        }
        ui.add_space(8.);
        egui::CollapsingHeader::new("All properties").id_salt(("ch-raw", &name)).show(ui, |ui| raw_properties(ui, here, st, &name, &o));
        ui.add_space(8.);
        if here.primary(ui, "chs.delete", "Delete Object", true) {
            here.confirm("Delete Object", format!("Delete {name} and everything it holds? Its aliases are deleted too. This cannot be undone."), "Delete", true, format!("Deleted {name}"), vec![("chs.delete", json!({"name": name}))]);
            st.selected = None;
        }
    });
}

/// A name without its domain and organization.
fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// A titled list of names, each with a Remove button that makes `remove`'s change.
fn names_section(ui: &mut egui::Ui, here: &mut Here, title: &str, names: &[String], none: &str, method: &str, remove: impl Fn(&str) -> (String, &'static str, Value)) {
    widgets::divider(ui, 4.);
    ui.label(widgets::strong(ui, title));
    for n in names {
        ui.horizontal(|ui| {
            ui.label(n);
            if here.may(method) && ui.small_button("Remove").clicked() {
                let (done, m, p) = remove(n);
                here.change(done, m, p);
            }
        });
    }
    if names.is_empty() {
        widgets::quiet(ui, none);
    }
}

/// Every property as stored, for what the fields above don't cover.
fn raw_properties(ui: &mut egui::Ui, here: &mut Here, st: &mut State, name: &str, o: &ChObject) {
    for p in &o.properties {
        widgets::divider(ui, 4.);
        ui.horizontal(|ui| {
            ui.label(widgets::strong(ui, property_name(p.number())));
            widgets::quiet(ui, RichText::new(format!("{} · {}", p.number(), match p { Property::Item { .. } => "item", Property::Group { .. } => "group" })).small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if here.button(ui, "chs.property.delete", "Delete") {
                    here.confirm(
                        "Delete Property",
                        format!("Delete {} from {name}?", property_name(p.number())),
                        "Delete",
                        true,
                        format!("Deleted {} from {name}", property_name(p.number())),
                        vec![("chs.property.delete", json!({"name": name, "property": p.number()}))],
                    );
                }
                match p {
                    Property::Item { property, text, .. } => {
                        if here.button(ui, "chs.item.set", "Edit…") {
                            st.dialog = Dialog::Item { property: *property, text: text.clone() };
                        }
                    }
                    Property::Group { property, .. } => {
                        if here.button(ui, "chs.member.add", "Add Member…") {
                            st.dialog = Dialog::Member { property: *property, member: String::new() };
                        }
                    }
                }
            });
        });
        match p {
            Property::Item { property, text, words } => {
                let shown = if *property == 6 || *property == 20101 { "(hidden)".to_string() } else if text.chars().all(|c| !c.is_control()) && !text.is_empty() { text.clone() } else { format!("{} words: {}", words.len(), words.iter().take(12).map(|w| format!("{w:04x}")).collect::<Vec<_>>().join(" ")) };
                ui.add(egui::Label::new(RichText::new(shown).monospace()).wrap());
            }
            Property::Group { members, .. } => {
                for m in members {
                    ui.label(m);
                }
                if members.is_empty() {
                    widgets::quiet(ui, "No members");
                }
            }
        }
    }
    ui.add_space(6.);
    if here.button(ui, "chs.item.set", "Add Property…") {
        st.dialog = Dialog::Item { property: 10003, text: String::new() };
    }
}

fn property_picker(ui: &mut egui::Ui, property: &mut u32) {
    egui::ComboBox::from_id_salt("prop-pick").selected_text(property_name(*property)).width(240.).show_ui(ui, |ui| {
        for (p, t) in PROPERTIES {
            ui.selectable_value(property, *p, format!("{t} ({p})"));
        }
    });
    ui.add(egui::DragValue::new(property).range(0..=u32::MAX));
}

/// A text field, and a menu beside it that fills it from `choices`.
fn name_field(ui: &mut egui::Ui, id: &str, text: &mut String, hint: &str, choices: &[String]) {
    ui.add(widgets::text_edit(text).hint_text(hint).desired_width(220.));
    if !choices.is_empty() {
        egui::ComboBox::from_id_salt(id).selected_text("").width(24.).show_ui(ui, |ui| {
            for c in choices {
                if ui.selectable_label(text == c, short(c)).clicked() {
                    text.clone_from(c);
                }
            }
        });
    }
}

/// Add Object: the kind first, then the fields the Executive asks for it.
fn add_form(ui: &mut egui::Ui, f: &mut AddForm, groups: &[String], objects: &[String]) {
    widgets::form(ui, "add-obj", |ui| {
        widgets::row(ui, "Kind", |ui| {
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
        match f.kind {
            Kind::User => {
                field(ui, "First and middle names", &mut f.first, "");
                field(ui, "Last name", &mut f.last, "");
                secret(ui, "Password", &mut f.password);
                secret(ui, "Again", &mut f.again);
                field(ui, "Description", &mut f.description, "");
                field(ui, "Home File Service", &mut f.home, "none");
                field(ui, "Aliases", &mut f.aliases, "separated by commas");
            }
            Kind::Group | Kind::Workstation => {
                field(ui, "Name", &mut f.name, "");
                field(ui, "Description", &mut f.description, "");
            }
            Kind::Alias => {
                widgets::row(ui, "Alias for", |ui| name_field(ui, "add-target", &mut f.target, "an object's name", objects));
                field(ui, "New alias", &mut f.name, "");
            }
            Kind::Member => {
                widgets::row(ui, "Group", |ui| name_field(ui, "add-group", &mut f.target, "a group's name", groups));
                widgets::row(ui, "Member", |ui| name_field(ui, "add-member", &mut f.name, "a name, or *:domain:organization", objects));
            }
            Kind::PrintService => {
                field(ui, "Name", &mut f.name, "");
                field(ui, "Description", &mut f.description, "");
                field(ui, "Network number", &mut f.network, "the printer's network");
                field(ui, "Processor number", &mut f.processor, "the printer's processor number");
            }
            Kind::Domain => {
                field(ui, "Domain", &mut f.name, "Engineering");
                field(ui, "Organization", &mut f.organization, "Xerox");
            }
            Kind::Other => field(ui, "Name", &mut f.name, ""),
        }
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let name = st.selected.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let domain = st.domain.as_ref().map(|d| format!(":{}:{}", d.domain, d.organization)).unwrap_or_default();
    let qualify = |n: &str| if n.contains(':') { n.trim().to_string() } else { format!("{}{domain}", n.trim()) };
    let groups: Vec<String> = st.groups.value.as_ref().and_then(|v| v.as_ref().ok()).map(|g| g.iter().map(|n| qualify(n)).collect()).unwrap_or_default();
    let objects: Vec<String> = st.objects.value.as_ref().and_then(|v| v.as_ref().ok()).cloned().unwrap_or_default();
    // A simple dialog: one form, one button; `send` gives the change when confirmed.
    let mut simple = |title: &str, confirm: &str, ok: bool, fields: &mut dyn FnMut(&mut egui::Ui), send: &mut dyn FnMut() -> (String, &'static str, Value)| {
        widgets::dialog(title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::form(ui, title, |ui| fields(ui));
            ui.add_space(8.);
            match widgets::dialog_buttons(ui, confirm, ok, false) {
                Some(true) => {
                    let (done, method, params) = send();
                    here.change(done, method, params);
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
            let request = f.request(&qualify);
            let method = f.kind.method();
            let mut send = None;
            widgets::dialog("Add Object", &mut open).default_width(480.).show(ctx, |ui| {
                add_form(ui, f, &groups, &objects);
                ui.add_space(4.);
                let typed = !(f.first.is_empty() && f.last.is_empty() && f.name.is_empty() && f.target.is_empty());
                match &request {
                    Err(why) if typed => widgets::quiet(ui, *why),
                    Ok((_, p)) if f.kind != Kind::Domain => widgets::quiet(ui, format!("Full name: {}", p.get("alias").or(p.get("name")).and_then(Value::as_str).unwrap_or(""))),
                    _ => ui.label(""),
                };
                ui.add_space(8.);
                let allowed = here.may(method);
                match widgets::dialog_buttons(ui, "Add", request.is_ok() && allowed, false) {
                    Some(true) => send = request.clone().ok(),
                    Some(false) => close = true,
                    None => {}
                }
            });
            if let Some((done, params)) = send {
                here.change(done, method, params);
                close = true;
            }
        }
        Dialog::Password { password, again } => {
            let ok = !password.is_empty() && password == again;
            let p = password.clone();
            simple(
                "Set Password",
                "Set",
                ok,
                &mut |ui| {
                    widgets::row(ui, "Password", |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, "Again", |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                },
                &mut || (format!("Set the password of {name}"), "chs.password.set", json!({"name": name, "password": p})),
            );
        }
        Dialog::Description { text } => {
            let t = text.trim().to_string();
            simple("Change Description", "Change", true, &mut |ui| { widgets::row(ui, "Description", |ui| ui.add(widgets::text_edit(text).desired_width(300.))); }, &mut || {
                (format!("Changed the description of {name}"), "chs.description.set", json!({"name": name, "description": t}))
            });
        }
        Dialog::Home { file_service } => {
            let fs = file_service.trim().to_string();
            let fs = if fs.is_empty() { fs } else { qualify(&fs) };
            simple("Change Home File Service", "Change", true, &mut |ui| { widgets::row(ui, "Home File Service", |ui| ui.add(widgets::text_edit(file_service).hint_text("none").desired_width(260.))); }, &mut || {
                (format!("Changed the home File Service of {name}"), "chs.home.set", json!({"name": name, "fileService": fs}))
            });
        }
        Dialog::Alias { alias } => {
            let full = qualify(alias);
            let ok = !alias.trim().is_empty();
            simple("Add Alias", "Add", ok, &mut |ui| { widgets::row(ui, "Alias", |ui| ui.add(widgets::text_edit(alias).desired_width(240.))); }, &mut || (format!("Added alias {full}"), "chs.alias.add", json!({"alias": full, "name": name})));
        }
        Dialog::Join { group } => {
            let full = qualify(group);
            let ok = !group.trim().is_empty();
            simple("Add to Group", "Add", ok, &mut |ui| widgets::row(ui, "Group", |ui| name_field(ui, "join-group", group, "a group's name", &groups)), &mut || {
                (format!("Added {name} to {full}"), "chs.member.add", json!({"name": full, "property": 3, "member": name}))
            });
        }
        Dialog::Item { property, text } => {
            let (p, t) = (*property, text.clone());
            simple(
                "Set Property",
                "Set",
                true,
                &mut |ui| {
                    widgets::row(ui, "Property", |ui| property_picker(ui, property));
                    widgets::row(ui, "Text", |ui| ui.add(widgets::text_edit(text).desired_width(300.)));
                },
                &mut || (format!("Set {} of {name}", property_name(p)), "chs.item.set", json!({"name": name, "property": p, "text": t})),
            );
        }
        Dialog::Member { property, member } => {
            let (p, full) = (*property, qualify(member));
            let ok = !member.trim().is_empty();
            simple(
                "Add Member",
                "Add",
                ok,
                &mut |ui| {
                    widgets::row(ui, "Group", |ui| ui.label(property_name(p)));
                    widgets::row(ui, "Member", |ui| name_field(ui, "member-pick", member, "a name, or *:domain:organization", &objects));
                },
                &mut || (format!("Added {full} to {name}"), "chs.member.add", json!({"name": name, "property": p, "member": full})),
            );
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
        st.object = Fetch::default();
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
        assert_eq!(f.request(&qualify), Err("The passwords differ."));
    }

    #[test]
    fn each_kind_of_object_is_added_by_its_own_change() {
        let f = |kind, name: &str, target: &str| AddForm { kind, name: name.into(), target: target.into(), network: "1".into(), processor: "2".into(), organization: "Chaos".into(), ..AddForm::default() };
        let cases = [
            (Kind::Group, "Staff", "", json!({"name": "Staff:Home:Chaos", "description": ""})),
            (Kind::Workstation, "Lab", "", json!({"name": "Lab:Home:Chaos", "description": ""})),
            (Kind::Alias, "AA", "Alice Ames", json!({"alias": "AA:Home:Chaos", "name": "Alice Ames:Home:Chaos"})),
            (Kind::Member, "Alice Ames", "Staff", json!({"name": "Staff:Home:Chaos", "property": 3, "member": "Alice Ames:Home:Chaos"})),
            (Kind::PrintService, "Dover", "", json!({"name": "Dover:Home:Chaos", "description": "", "network": "1", "processor": "2"})),
            (Kind::Domain, "Sales", "", json!({"domain": "Sales:Chaos"})),
            (Kind::Other, "Thing", "", json!({"name": "Thing:Home:Chaos"})),
        ];
        for (kind, name, target, want) in cases {
            assert_eq!(f(kind, name, target).request(&qualify).map(|(_, p)| p), Ok(want), "{kind:?}");
        }
        assert!(f(Kind::Member, "Alice", "").request(&qualify).is_err());
    }
}
