//! The Clearinghouse: domains, the objects in each, and an inspector for
//! one object's aliases, items, groups and password, with the changes
//! the Executive's Clearinghouse commands make.

use super::super::kit::{self, Fetch, Here, Side, Sort};
use super::super::{style, widgets};
use crate::model::{ChObject, Domain, Property};
use eframe::egui::{self, RichText};
use serde_json::json;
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

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    AddUser { name: String, password: String, again: String, file_service: String, description: String },
    NewObject { name: String },
    Password { password: String, again: String },
    Alias { alias: String },
    Item { property: u32, text: String },
    Member { property: u32, member: String },
    Domain { domain: String, organization: String },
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
    let n = st.objects.ok().map_or(0, Vec::len);
    kit::header(ui, "Clearinghouse", &format!("{} domain{} · {n} object{} here", domains.len(), kit::plural(domains.len()), kit::plural(n)), |ui| {
        if here.button(ui, "chs.create", "New Object…") {
            st.dialog = Dialog::NewObject { name: String::new() };
        }
        if here.primary(ui, "chs.user.add", "Add User…", false) {
            let fs = here.snap.info.name.clone();
            st.dialog = Dialog::AddUser { name: String::new(), password: String::new(), again: String::new(), file_service: fs, description: String::new() };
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
                        st.dialog = Dialog::Domain { domain: String::new(), organization };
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
            widgets::hint(ui, "Choose an object to see its properties.");
            return;
        };
        widgets::title_label(ui, &name);
        let Some(o) = st.object.show(ui).cloned() else { return };
        ui.add_space(4.);
        widgets::form(ui, "ch-obj", |ui| {
            widgets::row(ui, "Aliases", |ui| {
                ui.label(if o.aliases.is_empty() { "None".to_string() } else { o.aliases.join(", ") });
            });
            widgets::row(ui, "Password", |ui| {
                let (c, t) = if o.password { (style::ok(ui.visuals()), "Simple and strong keys set") } else { (style::secondary(ui.visuals()), "None") };
                ui.label(RichText::new(t).color(c));
            });
        });
        ui.add_space(6.);
        widgets::quiet(ui, "Properties");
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
                Property::Group { property, members } => {
                    for m in members {
                        ui.horizontal(|ui| {
                            ui.label(m);
                            if here.may("chs.member.delete") && ui.small_button("Remove").clicked() {
                                here.change(format!("Removed {m} from {name}"), "chs.member.delete", json!({"name": name, "property": property, "member": m}));
                            }
                        });
                    }
                    if members.is_empty() {
                        widgets::quiet(ui, "No members");
                    }
                }
            }
        }
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if here.button(ui, "chs.password.set", "Set Password…") {
                st.dialog = Dialog::Password { password: String::new(), again: String::new() };
            }
            if here.button(ui, "chs.alias.add", "Add Alias…") {
                st.dialog = Dialog::Alias { alias: String::new() };
            }
            if here.button(ui, "chs.item.set", "Add Property…") {
                st.dialog = Dialog::Item { property: 10003, text: String::new() };
            }
            for a in &o.aliases {
                if here.may("chs.alias.delete") && ui.button(format!("Delete Alias {}", a.split(':').next().unwrap_or(a))).clicked() {
                    here.change(format!("Deleted alias {a}"), "chs.alias.delete", json!({"alias": a}));
                }
            }
            if here.primary(ui, "chs.delete", "Delete Object", true) {
                here.confirm("Delete Object", format!("Delete {name} and every property it has? Aliases to it are deleted too. This cannot be undone."), "Delete", true, format!("Deleted {name}"), vec![("chs.delete", json!({"name": name}))]);
                st.selected = None;
            }
        });
    });
}

fn property_picker(ui: &mut egui::Ui, property: &mut u32) {
    egui::ComboBox::from_id_salt("prop-pick").selected_text(property_name(*property)).width(240.).show_ui(ui, |ui| {
        for (p, t) in PROPERTIES {
            ui.selectable_value(property, *p, format!("{t} ({p})"));
        }
    });
    ui.add(egui::DragValue::new(property).range(0..=u32::MAX));
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let name = st.selected.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    let domain = st.domain.as_ref().map(|d| format!(":{}:{}", d.domain, d.organization)).unwrap_or_default();
    let qualify = |n: &str| if n.contains(':') { n.trim().to_string() } else { format!("{}{domain}", n.trim()) };
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::AddUser { name: user, password, again, file_service, description } => {
            widgets::dialog("Add User", &mut open).default_width(420.).show(ctx, |ui| {
                widgets::hint(ui, "As the Executive's Add User does: the object, its User and User Data properties, authentication level and both keys.");
                widgets::form(ui, "add-user", |ui| {
                    widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(user).hint_text("Alice Ames").desired_width(240.)));
                    widgets::row(ui, "Description", |ui| ui.add(widgets::text_edit(description).hint_text("the user's full name").desired_width(240.)));
                    widgets::row(ui, "Password", |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, "Again", |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                    widgets::row(ui, "File service", |ui| ui.add(widgets::text_edit(file_service).hint_text("none").desired_width(240.)));
                });
                widgets::quiet(ui, format!("Full name: {}", qualify(user)));
                let mismatch = !again.is_empty() && password != again;
                if mismatch {
                    widgets::warning(ui, "The passwords differ.");
                }
                ui.add_space(8.);
                match widgets::dialog_buttons(ui, "Add User", !user.trim().is_empty() && !password.is_empty() && password == again, false) {
                    Some(true) => {
                        let full = qualify(user);
                        let mut p = json!({"name": full, "password": password});
                        if let Some(o) = p.as_object_mut() {
                            if !file_service.trim().is_empty() {
                                o.insert("fileService".into(), json!(file_service.trim()));
                            }
                            if !description.trim().is_empty() {
                                o.insert("description".into(), json!(description.trim()));
                            }
                        }
                        here.change(format!("Added user {full}"), "chs.user.add", p);
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::NewObject { name: obj } => {
            widgets::dialog("New Object", &mut open).show(ctx, |ui| {
                widgets::form(ui, "new-obj", |ui| widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(obj).desired_width(260.))));
                widgets::quiet(ui, format!("Full name: {}", qualify(obj)));
                match widgets::dialog_buttons(ui, "Create", !obj.trim().is_empty(), false) {
                    Some(true) => {
                        let full = qualify(obj);
                        here.change(format!("Created {full}"), "chs.create", json!({"name": full}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Password { password, again } => {
            widgets::dialog("Set Password", &mut open).show(ctx, |ui| {
                widgets::hint(ui, &format!("Sets both the simple and the strong key of {name}."));
                widgets::form(ui, "pw", |ui| {
                    widgets::row(ui, "Password", |ui| ui.add(widgets::text_edit(password).password(true).desired_width(240.)));
                    widgets::row(ui, "Again", |ui| ui.add(widgets::text_edit(again).password(true).desired_width(240.)));
                });
                match widgets::dialog_buttons(ui, "Set", !password.is_empty() && password == again, false) {
                    Some(true) => {
                        here.change(format!("Set the password of {name}"), "chs.password.set", json!({"name": name, "password": password}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Alias { alias } => {
            widgets::dialog("Add Alias", &mut open).show(ctx, |ui| {
                widgets::form(ui, "alias", |ui| widgets::row(ui, "Alias", |ui| ui.add(widgets::text_edit(alias).desired_width(240.))));
                widgets::quiet(ui, format!("{} → {name}", qualify(alias)));
                match widgets::dialog_buttons(ui, "Add", !alias.trim().is_empty(), false) {
                    Some(true) => {
                        let full = qualify(alias);
                        here.change(format!("Added alias {full}"), "chs.alias.add", json!({"alias": full, "name": name}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Item { property, text } => {
            widgets::dialog("Set Property", &mut open).default_width(460.).show(ctx, |ui| {
                widgets::form(ui, "item", |ui| {
                    widgets::row(ui, "Property", |ui| property_picker(ui, property));
                    widgets::row(ui, "Text", |ui| ui.add(widgets::text_edit(text).desired_width(300.)));
                });
                widgets::hint(ui, "Sets an item property to a string, as Change Item does at the Executive.");
                match widgets::dialog_buttons(ui, "Set", true, false) {
                    Some(true) => {
                        here.change(format!("Set {} of {name}", property_name(*property)), "chs.item.set", json!({"name": name, "property": property, "text": text}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Member { property, member } => {
            widgets::dialog("Add Member", &mut open).show(ctx, |ui| {
                widgets::form(ui, "member", |ui| {
                    widgets::row(ui, "Group", |ui| ui.label(property_name(*property)));
                    widgets::row(ui, "Member", |ui| ui.add(widgets::text_edit(member).hint_text("name, or *:domain:org").desired_width(260.)));
                });
                match widgets::dialog_buttons(ui, "Add", !member.trim().is_empty(), false) {
                    Some(true) => {
                        let full = qualify(member);
                        here.change(format!("Added {full} to {name}"), "chs.member.add", json!({"name": name, "property": property, "member": full}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Domain { domain, organization } => {
            widgets::dialog("Add Domain", &mut open).show(ctx, |ui| {
                widgets::form(ui, "domain", |ui| {
                    widgets::row(ui, "Domain", |ui| ui.add(widgets::text_edit(domain).hint_text("Engineering").desired_width(240.)));
                    widgets::row(ui, "Organization", |ui| ui.add(widgets::text_edit(organization).hint_text("Xerox").desired_width(240.)));
                });
                let ok = !domain.trim().is_empty() && !organization.trim().is_empty() && !domain.contains(':') && !organization.contains(':');
                match widgets::dialog_buttons(ui, "Add", ok, false) {
                    Some(true) => {
                        let full = format!("{}:{}", domain.trim(), organization.trim());
                        here.change(format!("Added domain {full}"), "chs.domain.add", json!({"domain": full}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
        st.object = Fetch::default();
    }
}
