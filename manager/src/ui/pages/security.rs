//! Security: management tokens (who may call the API and with which
//! scope), the token in use, and what each scope allows.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::model::{Scope, Token};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Create { name: String, scope: Option<Scope> },
    Secret { name: String, secret: String },
}

#[derive(Default)]
pub struct State {
    tokens: Fetch<Vec<Token>>,
    created: Option<u64>,
    sort: Sort,
    dialog: Dialog,
    filter: String,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if let Some(id) = st.created {
        if let Some(r) = here.conn.answer(id) {
            st.created = None;
            if let Ok(v) = r {
                let field = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                st.dialog = Dialog::Secret { name: field("name"), secret: field("secret") };
            }
            st.tokens = Fetch::default();
        }
    }
    let who = here.snap.whoami.clone();
    kit::header(ui, "Security", "Management tokens and scopes", |ui| {
        if here.primary(ui, "tokens.create", "New Token…", false) {
            st.dialog = Dialog::Create { name: String::new(), scope: Some(Scope::Read) };
        }
    });
    widgets::page(ui, |ui| {
        widgets::card(ui, "This connection", |ui| {
            widgets::form(ui, "whoami", |ui| {
                widgets::row(ui, "Token", |ui| ui.label(who.as_ref().map_or("—", |w| w.name.as_str())));
                widgets::row(ui, "Scope", |ui| ui.label(who.as_ref().map_or("—", |w| w.scope.name())));
                widgets::row(ui, "Address", |ui| ui.label(&here.conn.endpoint.address));
            });
            if !here.conn.endpoint.address.starts_with("localhost") && !here.conn.endpoint.address.starts_with("127.") && !here.conn.endpoint.address.starts_with("[::1]") {
                ui.label(RichText::new("The management API speaks plain HTTP: this token crosses the network unencrypted. Reach remote servers through a TLS proxy or an SSH tunnel.").color(style::warn(ui.visuals())));
            }
        });
        widgets::card(ui, "Tokens", |ui| {
            if !here.may("tokens.list") {
                kit::unavailable(ui, "tokens", here.allowed("tokens.list"));
                return;
            }
            st.tokens.keep_fresh(here.conn, "tokens.list", json!({}), Duration::from_secs(15));
            kit::filter(ui, &mut st.filter, "Filter tokens", 220.);
            let Some(list) = st.tokens.show(ui).cloned() else { return };
            let mut rows: Vec<&Token> = list.iter().filter(|t| kit::matches(&st.filter, &t.name)).collect();
            st.sort.apply(&mut rows, |t, c| match c {
                0 => kit::text_key(&t.name),
                1 => kit::SortKey::Number(t.scope as u8 as f64),
                2 => kit::SortKey::Number(t.created as f64),
                _ => kit::SortKey::Number(t.last_used.unwrap_or(0) as f64),
            });
            let now = here.snap.info.now;
            let me = who.as_ref().map(|w| w.name.clone()).unwrap_or_default();
            let mut delete = None;
            kit::table(ui, "tokens", &["Name", "Scope", "Made", "Last used", ""], Some(&mut st.sort), rows.len(), None, 300., |r, c, ui| {
                let Some(t) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(if t.name == me { format!("{} (this one)", t.name) } else { t.name.clone() })),
                    1 => drop(ui.label(t.scope.name())),
                    2 => drop(ui.label(kit::stamp(t.created))),
                    3 => drop(ui.label(t.last_used.map_or_else(|| "Never".into(), |u| kit::ago(u, now)))),
                    _ => {
                        if t.name != me && ui.small_button("Revoke").clicked() {
                            delete = Some(t.name.clone());
                        }
                    }
                }
            });
            if let Some(name) = delete {
                here.confirm("Revoke Token", format!("Revoke the token {name}? Anything using it is refused from now on."), "Revoke", true, format!("Revoked token {name}"), vec![("tokens.delete", json!({"name": name}))]);
                st.tokens = Fetch::default();
            }
        });
        widgets::card(ui, "What each scope may do", |ui| {
            let methods = here.conn.methods().unwrap_or_default();
            for s in Scope::ALL {
                ui.horizontal(|ui| {
                    ui.label(widgets::strong(ui, s.name()));
                    widgets::quiet(ui, s.describe());
                });
                let names: Vec<&str> = methods.iter().filter(|m| m.scope == s).map(|m| m.name.as_str()).collect();
                ui.add(egui::Label::new(RichText::new(names.join("  ")).monospace().small()).wrap());
                ui.add_space(6.);
            }
        });
    });
    dialogs(ui.ctx(), here, st);
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Create { name, scope } => {
            widgets::dialog("New Token", &mut open).show(ctx, |ui| {
                widgets::form(ui, "tok", |ui| {
                    widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(name).hint_text("what or who uses it").desired_width(240.)));
                    widgets::row(ui, "Scope", |ui| {
                        ui.vertical(|ui| {
                            for s in Scope::ALL {
                                ui.radio_value(scope, Some(s), format!("{} · {}", s.name(), s.describe()));
                            }
                        })
                    });
                });
                match widgets::dialog_buttons(ui, "Make Token", !name.trim().is_empty() && scope.is_some(), false) {
                    Some(true) => {
                        if let Some(s) = scope {
                            st.created = Some(here.conn.ask("tokens.create", json!({"name": name.trim(), "scope": s.name()}), crate::fleet::Purpose::Change));
                        }
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Secret { name, secret } => {
            widgets::dialog("Token Made", &mut open).default_width(460.).show(ctx, |ui| {
                ui.label(format!("The secret of {name} is shown only now. Copy it to where it is used; the server keeps only its hash."));
                widgets::command(ui, secret);
                if widgets::dialog_buttons(ui, "Done", true, false).is_some() {
                    close = true;
                }
            });
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
    }
}
