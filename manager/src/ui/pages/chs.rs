//! The Clearinghouse: domains, the objects in each, and an inspector for
//! one object's aliases, items, groups and password, with the changes
//! the Executive's Clearinghouse commands make.

use super::super::kit::{self, Fetch, Here, Side, Sort};
use super::super::{style, widgets};
use crate::model::{ChObject, Domain, Property};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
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
];

pub fn property_name(n: u32) -> String {
    PROPERTIES.iter().find(|(p, _)| *p == n).map_or_else(|| t!("chs-property-unknown", number = n), |(_, id)| crate::i18n::text(id, None))
}

/// The kinds of object the list can be narrowed to: a property each has.
const KINDS: &[(u32, &str)] = &[
    (0, t_id!("chs-filter-all-objects")),
    (10003, t_id!("chs-filter-users")),
    (10022, t_id!("chs-filter-user-groups")),
    (10005, t_id!("chs-filter-workstations")),
    (10000, t_id!("chs-filter-file-services")),
    (10001, t_id!("chs-filter-print-services")),
    (10004, t_id!("chs-filter-mail-services")),
    (10007, t_id!("chs-filter-rs232c-ports")),
    (10021, t_id!("chs-filter-clearinghouse-services")),
];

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
    /// The organization shown: a domain's when its own is left blank.
    current_organization: String,
}

impl AddForm {
    /// The change to send, with what to say when it is done, or why it
    /// can't be sent yet. `qualify` completes a name in the domain shown.
    fn request(&self, qualify: &dyn Fn(&str) -> String) -> Result<(String, Value), String> {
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

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Add(Box<AddForm>),
    Password { password: String, again: String },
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
    /// The text being typed in the inspector's Description and Home File
    /// Service fields, with the object it is for; None shows the server's.
    description: Option<(String, String)>,
    home: Option<(String, String)>,
}

/// A field in the inspector edited in place: shows `current` until
/// typed in, and returns the new text, trimmed, when the field is left
/// (Return or a click elsewhere) changed; Escape puts it back.
fn inline_field(ui: &mut egui::Ui, enabled: bool, object: &str, current: &str, hint: &str, draft: &mut Option<(String, String)>) -> Option<String> {
    let mut text = match draft {
        Some((o, t)) if o == object => t.clone(),
        Some(_) | None => current.to_string(),
    };
    let r = ui.add_enabled(enabled, widgets::text_edit(&mut text).hint_text(hint).desired_width(ui.available_width().min(320.)));
    if r.has_focus() {
        *draft = Some((object.to_string(), text.clone()));
    }
    if r.lost_focus() {
        *draft = None;
        let typed = text.trim();
        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && typed != current {
            return Some(typed.to_string());
        }
    }
    None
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
    super::services::header(ui, here, "CHS", &t!("chs-title"), "", |ui, here| {
        if here.primary(ui, "chs.create", &t!("chs-add-object-button"), false) {
            st.dialog = Dialog::Add(Box::default());
        }
    });
    kit::split(ui, 0.2, |ui, side| match side {
        Side::Left => {
            widgets::card(ui, &t!("chs-domains-title"), |ui| {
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
                    if here.button(ui, "chs.domain.add", &t!("chs-add-domain-button")) {
                        st.dialog = Dialog::Add(Box::new(AddForm { kind: Kind::Domain, ..AddForm::default() }));
                    }
                    if let Some(d) = st.domain.clone() {
                        if here.button(ui, "chs.domain.delete", &t!("chs-delete-domain-button")) {
                            let full = format!("{}:{}", d.domain, d.organization);
                            here.confirm(
                                &t!("chs-delete-domain-title"),
                                t!("chs-delete-domain-text", domain = full),
                                &t!("chs-delete-button"),
                                true,
                                t!("chs-deleted-domain", domain = full),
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
            kit::filter(ui, &mut st.filter, &t!("chs-filter-names"), 180.);
            egui::ComboBox::from_id_salt("ch-kind").selected_text(KINDS.iter().find(|(p, _)| *p == st.kind).map_or_else(|| t!("chs-filter-all-objects"), |(_, id)| crate::i18n::text(id, None))).show_ui(ui, |ui| {
                for (p, id) in KINDS {
                    ui.selectable_value(&mut st.kind, *p, crate::i18n::text(id, None));
                }
            });
        });
        ui.add_space(4.);
        let Some(all) = st.objects.show(ui) else { return };
        let mut names: Vec<&String> = all.iter().filter(|n| kit::matches(&st.filter, n)).collect();
        st.sort.apply(&mut names, |n, _| kit::text_key(n));
        let selected = names.iter().position(|n| st.selected.as_deref() == Some(n.as_str()));
        let h = (ui.available_height() - 30.).max(200.);
        let clicked = kit::table(ui, "ch-objects", &[&t!("chs-name-header")], Some(&mut st.sort), names.len(), selected, h, |r, _, ui| {
            if let Some(n) = names.get(r) {
                ui.label(n.split(':').next().unwrap_or(n));
            }
        });
        if let Some(n) = clicked.and_then(|r| names.get(r)) {
            st.selected = Some((*n).clone());
            st.object = Fetch::default();
        }
        widgets::quiet(ui, RichText::new(t!("chs-list-count", shown = names.len(), total = all.len())).small());
    });
}

fn inspector(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    widgets::card(ui, "", |ui| {
        let Some(name) = st.selected.clone() else {
            widgets::hint(ui, &t!("chs-choose-object"));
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
            widgets::row(ui, &t!("chs-full-name-label"), |ui| ui.label(&name));
            widgets::row(ui, &t!("chs-kind-label"), |ui| ui.label(o.kind.clone().unwrap_or_else(|| t!("chs-kind-other"))));
            let mut changed = false;
            if o.kind.is_some() {
                widgets::row(ui, &t!("chs-description-label"), |ui| {
                    let current = o.description.clone().unwrap_or_default();
                    if let Some(text) = inline_field(ui, here.may("chs.description.set"), &name, &current, &t!("chs-description-none"), &mut st.description) {
                        here.change(t!("chs-changed-description", name = name), "chs.description.set", json!({"name": name, "description": text}));
                        changed = true;
                    }
                });
            }
            if user {
                widgets::row(ui, &t!("chs-home-label"), |ui| {
                    let current = o.home.clone().unwrap_or_default();
                    if let Some(text) = inline_field(ui, here.may("chs.home.set"), &name, &current, &t!("chs-home-none"), &mut st.home) {
                        // A File Service named without its domain is in the
                        // domain shown, as the Add dialog takes it.
                        let fs = match &st.domain {
                            Some(d) if !text.is_empty() && !text.contains(':') => format!("{text}:{}:{}", d.domain, d.organization),
                            Some(_) | None => text,
                        };
                        if fs != current {
                            here.change(t!("chs-changed-home", name = name), "chs.home.set", json!({"name": name, "fileService": fs}));
                            changed = true;
                        }
                    }
                });
            }
            if changed {
                st.object = Fetch::default();
            }
            if user || o.password {
                widgets::row(ui, &t!("chs-password-label"), |ui| {
                    let (c, t) = if o.password { (style::ok(ui.visuals()), t!("chs-password-is-set")) } else { (style::secondary(ui.visuals()), t!("chs-password-none")) };
                    ui.label(RichText::new(t).color(c));
                    if here.button(ui, "chs.password.set", &if o.password { t!("chs-change-button") } else { t!("chs-set-button") }) {
                        st.dialog = Dialog::Password { password: String::new(), again: String::new() };
                    }
                });
            }
        });
        ui.add_space(6.);
        names_section(ui, here, &t!("chs-aliases-title"), &o.aliases, &t!("chs-no-aliases"), "chs.alias.delete", |a| (t!("chs-deleted-alias", alias = a), "chs.alias.delete", json!({"alias": a})));
        if here.button(ui, "chs.alias.add", &t!("chs-add-alias-button")) {
            st.dialog = Dialog::Alias { alias: String::new() };
        }
        if let Some(members) = &group {
            names_section(ui, here, &t!("chs-members-title"), members, &t!("chs-no-members"), "chs.member.delete", |m| (t!("chs-removed-member", member = m, group = name), "chs.member.delete", json!({"name": name, "property": 3, "member": m})));
            if here.button(ui, "chs.member.add", &t!("chs-add-member-button")) {
                st.dialog = Dialog::Member { property: 3, member: String::new() };
            }
        } else {
            names_section(ui, here, &t!("chs-member-of-title"), &o.member_of, &t!("chs-no-groups"), "chs.member.delete", |g| (t!("chs-removed-member", member = name, group = g), "chs.member.delete", json!({"name": g, "property": 3, "member": name})));
            if here.button(ui, "chs.member.add", &t!("chs-add-to-group-button")) {
                st.dialog = Dialog::Join { group: String::new() };
            }
        }
        ui.add_space(8.);
        egui::CollapsingHeader::new(t!("chs-all-properties")).id_salt(("ch-raw", &name)).show(ui, |ui| raw_properties(ui, here, st, &name, &o));
        ui.add_space(8.);
        if here.primary(ui, "chs.delete", &t!("chs-delete-object-button"), true) {
            here.confirm(&t!("chs-delete-object-title"), t!("chs-delete-object-text", name = name), &t!("chs-delete-button"), true, t!("chs-deleted-object", name = name), vec![("chs.delete", json!({"name": name}))]);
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
            if here.may(method) && ui.small_button(t!("chs-remove-button")).clicked() {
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
        match f.kind {
            Kind::User => {
                field(ui, &t!("chs-first-names-label"), &mut f.first, "");
                field(ui, &t!("chs-last-name-label"), &mut f.last, "");
                secret(ui, &t!("chs-password-label"), &mut f.password);
                secret(ui, &t!("chs-again-label"), &mut f.again);
                field(ui, &t!("chs-description-label"), &mut f.description, "");
                field(ui, &t!("chs-home-label"), &mut f.home, &t!("chs-home-hint"));
                field(ui, &t!("chs-aliases-label"), &mut f.aliases, &t!("chs-aliases-hint"));
            }
            Kind::Group | Kind::Workstation => {
                field(ui, &t!("chs-name-label"), &mut f.name, "");
                field(ui, &t!("chs-description-label"), &mut f.description, "");
            }
            Kind::Alias => {
                widgets::row(ui, &t!("chs-alias-for-label"), |ui| name_field(ui, "add-target", &mut f.target, &t!("chs-object-name-hint"), objects));
                field(ui, &t!("chs-new-alias-label"), &mut f.name, "");
            }
            Kind::Member => {
                widgets::row(ui, &t!("chs-group-label"), |ui| name_field(ui, "add-group", &mut f.target, &t!("chs-group-name-hint"), groups));
                widgets::row(ui, &t!("chs-member-label"), |ui| name_field(ui, "add-member", &mut f.name, &t!("chs-member-hint"), objects));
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
    let domain = st.domain.as_ref().map(|d| format!(":{}:{}", d.domain, d.organization)).unwrap_or_default();
    let qualify = |n: &str| if n.contains(':') { n.trim().to_string() } else { format!("{}{domain}", n.trim()) };
    let groups: Vec<String> = st.groups.value.as_ref().and_then(|v| v.as_ref().ok()).map(|g| g.iter().map(|n| qualify(n)).collect()).unwrap_or_default();
    let objects: Vec<String> = st.objects.value.as_ref().and_then(|v| v.as_ref().ok()).cloned().unwrap_or_default();
    // A simple dialog: one form (`form` is its id), one button; `send`
    // gives the change when confirmed.
    let mut simple = |form: &str, title: &str, confirm: &str, ok: bool, fields: &mut dyn FnMut(&mut egui::Ui), send: &mut dyn FnMut() -> (String, &'static str, Value)| {
        widgets::dialog(title, &mut open).default_width(420.).show(ctx, |ui| {
            widgets::form(ui, form, |ui| fields(ui));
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
            f.current_organization = st.domain.as_ref().map(|d| d.organization.clone()).unwrap_or_default();
            let request = f.request(&qualify);
            let method = f.kind.method();
            let mut send = None;
            widgets::dialog(&t!("chs-add-object-title"), &mut open).default_width(480.).show(ctx, |ui| {
                add_form(ui, f, &groups, &objects);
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
                "Set Password",
                &t!("chs-set-password-title"),
                &t!("chs-set-confirm"),
                ok,
                &mut |ui| {
                    widgets::row(ui, &t!("chs-password-label"), |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, &t!("chs-again-label"), |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                },
                &mut || (t!("chs-set-password-done", name = name), "chs.password.set", json!({"name": name, "password": p})),
            );
        }
        Dialog::Alias { alias } => {
            let full = qualify(alias);
            let ok = !alias.trim().is_empty();
            simple("Add Alias", &t!("chs-add-alias-title"), &t!("chs-add-button"), ok, &mut |ui| { widgets::row(ui, &t!("chs-alias-label"), |ui| ui.add(widgets::text_edit(alias).desired_width(240.))); }, &mut || (t!("chs-added-alias", alias = full), "chs.alias.add", json!({"alias": full, "name": name})));
        }
        Dialog::Join { group } => {
            let full = qualify(group);
            let ok = !group.trim().is_empty();
            simple("Add to Group", &t!("chs-add-to-group-title"), &t!("chs-add-button"), ok, &mut |ui| widgets::row(ui, &t!("chs-group-label"), |ui| name_field(ui, "join-group", group, &t!("chs-group-name-hint"), &groups)), &mut || {
                (t!("chs-added-member", member = name, group = full), "chs.member.add", json!({"name": full, "property": 3, "member": name}))
            });
        }
        Dialog::Item { property, text } => {
            let (p, t) = (*property, text.clone());
            simple(
                "Set Property",
                &t!("chs-set-property-title"),
                &t!("chs-set-confirm"),
                true,
                &mut |ui| {
                    widgets::row(ui, &t!("chs-property-label"), |ui| property_picker(ui, property));
                    widgets::row(ui, &t!("chs-text-label"), |ui| ui.add(widgets::text_edit(text).desired_width(300.)));
                },
                &mut || (t!("chs-set-property-done", property = property_name(p), name = name), "chs.item.set", json!({"name": name, "property": p, "text": t})),
            );
        }
        Dialog::Member { property, member } => {
            let (p, full) = (*property, qualify(member));
            let ok = !member.trim().is_empty();
            simple(
                "Add Member",
                &t!("chs-add-member-title"),
                &t!("chs-add-button"),
                ok,
                &mut |ui| {
                    widgets::row(ui, &t!("chs-group-label"), |ui| ui.label(property_name(p)));
                    widgets::row(ui, &t!("chs-member-label"), |ui| name_field(ui, "member-pick", member, &t!("chs-member-hint"), &objects));
                },
                &mut || (t!("chs-added-member", member = full, group = name), "chs.member.add", json!({"name": name, "property": p, "member": full})),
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
}
