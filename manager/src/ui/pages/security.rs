//! Security: management tokens (who may call the API and with which
//! scope), the token in use, and what each scope allows.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::grid::{Col, Grid};
use super::super::{frame, style, widgets};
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
    scope: Option<Scope>,
    selected: Option<String>,
    /// Read the tokens again once the change asked for is made.
    reread: bool,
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
    frame::title(ui, &t!("security-title"), |ui| {
        frame::right(ui, |ui| {
            if here.button(ui, "tokens.create", &t!("security-new-token-button")) {
                st.dialog = Dialog::Create { name: String::new(), scope: None };
            }
        });
    });
    let mut facts: Vec<(String, String)> = who.iter().map(|w| (t!("security-signed-in-as"), t!("security-signed-in-as-value", name = &w.name, scope = w.scope.name()))).collect();
    facts.push((t!("security-address-label"), here.conn.endpoint.address.clone()));
    frame::facts(ui, &facts, |ui| {
        if !here.conn.endpoint.is_here() {
            let amber = style::warn(ui.visuals());
            ui.label(widgets::strong(ui, t!("security-unencrypted")).color(amber)).on_hover_text(t!("security-unencrypted-hint"));
            kit::lamp(ui, Some(style::amber(ui.visuals())));
        }
    });
    tokens(ui, here, st, &who.map(|w| w.name).unwrap_or_default());
    dialogs(ui.ctx(), here, st);
}

/// The tokens there are; `me` is the one this connection uses.
fn tokens(ui: &mut egui::Ui, here: &mut Here, st: &mut State, me: &str) {
    if !here.may("tokens.list") {
        return frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Tokens, here.allowed("tokens.list")));
    }
    if st.reread && here.settled() {
        st.reread = false;
        st.tokens.expire();
    }
    st.tokens.keep_fresh(here.conn, "tokens.list", json!({}), Duration::from_secs(15));
    let chosen = st.selected.clone().filter(|n| n != me && st.tokens.ok().is_some_and(|l| l.iter().any(|t| t.name == *n)));
    frame::bar(ui, |ui| {
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            let pressed = here.button(ui, "tokens.delete", &t!("security-revoke-button"));
            if let Some(name) = chosen.as_ref().filter(|_| pressed) {
                here.confirm(&t!("security-revoke-title"), t!("security-revoke-text", name = name), &t!("security-revoke-confirm"), true, t!("security-revoked", name = name), vec![("tokens.delete", json!({"name": name}))]);
                st.reread = true;
            }
        });
        frame::right(ui, |ui| {
            let mut scopes = vec![(None, t!("security-all-scopes"))];
            scopes.extend(Scope::ALL.map(|s| (Some(s), s.name().to_string())));
            frame::choice(ui, "scope", 100., &mut st.scope, &scopes);
            kit::filter(ui, &mut st.filter, &t!("security-token-label"), 200.);
        });
    });
    let Some(list) = st.tokens.show(ui) else { return };
    here.status.push(t!("security-status", count = list.len()));
    let mut rows: Vec<&Token> = list.iter().filter(|t| st.scope.is_none_or(|s| s == t.scope) && kit::matches(&st.filter, &t.name)).collect();
    st.sort.apply(&mut rows, |t, c| match c {
        0 => kit::text_key(&t.name),
        1 => kit::SortKey::Number(f64::from(t.scope as u8)),
        2 => kit::SortKey::Number(t.created as f64),
        _ => kit::SortKey::Number(t.last_used.unwrap_or(0) as f64),
    });
    let columns = [
        Col::rest(t!("security-token-label")),
        Col::new(t!("security-scope-label"), 120.),
        Col::new(t!("security-created-header"), 140.).right(),
        Col::new(t!("security-last-used-header"), 140.).right(),
        Col::new("", 150.),
    ];
    let selected = rows.iter().position(|t| Some(&t.name) == st.selected.as_ref());
    let clicked = Grid::new("tokens", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(t) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &t.name))),
            1 if t.scope == Scope::Admin => drop(ui.label(widgets::strong(ui, t.scope.name()))),
            1 => drop(ui.label(t.scope.name())),
            2 => drop(ui.label(kit::moment(t.created))),
            3 => match t.last_used {
                Some(at) => drop(ui.label(kit::moment(at))),
                None => drop(ui.label(RichText::new(t!("security-never-used")).color(style::warn(ui.visuals())))),
            },
            _ if t.name == me => drop(widgets::quiet(ui, t!("security-this-connection"))),
            _ => {}
        }
    });
    if let Some(t) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(t.name.clone());
    }
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Create { name, scope } => {
            widgets::dialog(&t!("security-new-token-title"), &mut open).show(ctx, |ui| {
                widgets::form(ui, "tok", |ui| {
                    widgets::row(ui, &t!("security-name-label"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, &t!("security-scope-label"), |ui| {
                        ui.vertical(|ui| {
                            for s in Scope::ALL {
                                ui.radio_value(scope, Some(s), t!("security-scope-choice", scope = s.name(), description = s.describe()));
                            }
                        })
                    });
                });
                match widgets::dialog_buttons(ui, &t!("security-make-token-button"), !name.trim().is_empty() && scope.is_some(), false) {
                    Some(true) => {
                        if let Some(s) = scope {
                            st.created = Some(here.conn.change(t!("security-made-token", name = name.trim()), "tokens.create", json!({"name": name.trim(), "scope": s.api()})));
                        }
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Secret { name, secret } => {
            widgets::dialog(&t!("security-token-made-title"), &mut open).default_width(460.).show(ctx, |ui| {
                ui.label(t!("security-token-made-text", name = name.as_str()));
                widgets::command(ui, secret);
                if widgets::dialog_buttons(ui, &t!("security-done-button"), true, false).is_some() {
                    close = true;
                }
            });
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
    }
}
