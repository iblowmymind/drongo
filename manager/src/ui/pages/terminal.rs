//! The Interactive Terminal Service: the name it is registered by, where
//! terminals call it, how many users it takes and the file pages each
//! has, and the sessions on it.

use super::super::kit::{self, Fetch, Here};
use super::super::widgets;
use crate::fleet::Allowed;
use crate::model::{RunState, Terminal};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    status: Fetch<Terminal>,
    /// Users allowed and file pages per user as being edited; None shows
    /// the server's.
    resources: Option<(u32, u32)>,
    rename: Option<(String, String)>,
    /// The two cards side by side, as tall as the taller.
    heights: (f32, f32),
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let allowed = here.allowed("its.status");
    if allowed != Allowed::Yes {
        super::services::header(ui, here, "ITS", &t!("its-title"), "", |_, _| {});
        kit::unavailable(ui, kit::Subject::Terminal, allowed);
        return;
    }
    if st.stale && !here.busy() {
        st.status.request(here.conn, "its.status", json!({}));
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "its.status", json!({}), Duration::from_secs(5));
    let started = here.snap.service("ITS").is_some_and(|s| s.state == RunState::Started);
    let status = st.status.ok().cloned();
    let on = status.as_ref().map_or(0, |s| s.sessions.iter().filter(|x| x.user.is_some()).count());
    super::services::header(ui, here, "ITS", &t!("its-title"), &if on > 0 { t!("its-header-on", count = on) } else { String::new() }, |ui, here| {
        let r = ui.add_enabled(started && status.is_some() && here.may("its.rename"), egui::Button::new(t!("its-rename")));
        if r.on_disabled_hover_text(if started { kit::why_not(here.allowed("its.rename")).unwrap_or_default() } else { t!("its-start-first") }).clicked() {
            if let Some(s) = &status {
                let object = s.name.split(':').next().unwrap_or_default().to_string();
                st.rename = Some((object, s.description.clone()));
            }
        }
    });
    let Some(s) = status else {
        st.status.show(ui);
        return;
    };
    widgets::page(ui, |ui| {
        let tiles = [
            (t!("its-tile-users-on"), t!("its-users-of", on = on, max = s.max_users)),
            (t!("its-tile-sessions"), kit::count(s.sessions.len() as f64)),
            (t!("its-tile-pages"), if s.pages_per_user == 0 { t!("its-pages-most") } else { kit::count(f64::from(s.pages_per_user)) }),
        ];
        ui.columns(3, |c| {
            for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                kit::tile(ui, &l, &n, "", None);
            }
        });
        ui.add_space(8.);
        let tallest = st.heights.0.max(st.heights.1);
        let mut needed = (0., 0.);
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                let ((), h) = widgets::card_at_least(ui, &t!("its-service"), tallest, |ui| {
                    widgets::form(ui, "its-service", |ui| {
                        widgets::row(ui, &t!("its-row-name"), |ui| ui.label(&s.name));
                        widgets::row(ui, &t!("its-row-description"), |ui| ui.label(&s.description));
                        widgets::row(ui, &t!("its-row-address"), |ui| ui.label(&s.address));
                    });
                });
                needed.0 = h;
            }
            kit::Side::Right => {
                let ((), h) = widgets::card_at_least(ui, &t!("its-resources"), tallest, |ui| resources(ui, here, st, &s));
                needed.1 = h;
            }
        });
        if needed != st.heights {
            st.heights = needed;
            ui.ctx().request_repaint();
        }
        widgets::card(ui, &t!("its-sessions"), |ui| {
            if s.sessions.is_empty() {
                widgets::hint(ui, &t!("its-no-sessions"));
                return;
            }
            let headers = [t!("its-col-session"), t!("its-col-user"), t!("its-col-since"), t!("its-col-state")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            kit::table(ui, "its-sessions", &headers, None, s.sessions.len(), None, 220., |r, col, ui| {
                let Some(x) = s.sessions.get(r) else { return };
                match col {
                    0 => drop(ui.label(x.session.to_string())),
                    1 => drop(ui.label(x.user.clone().unwrap_or_default())),
                    2 => drop(ui.label(kit::stamp(x.since))),
                    _ => drop(ui.label(if x.ending {
                        t!("its-state-ending")
                    } else if x.user.is_some() {
                        t!("its-state-on")
                    } else {
                        t!("its-state-logging-on")
                    })),
                }
            });
        });
    });
    rename(ui.ctx(), here, st);
}

fn resources(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &Terminal) {
    let (mut users, mut pages) = st.resources.unwrap_or((s.max_users, s.pages_per_user));
    let may = here.may("its.resources.set");
    widgets::form(ui, "its-resources", |ui| {
        widgets::row(ui, &t!("its-row-users"), |ui| ui.add_enabled(may, egui::DragValue::new(&mut users).range(1..=s.users_limit.max(1))));
        widgets::row(ui, &t!("its-row-pages"), |ui| ui.add_enabled(may, egui::DragValue::new(&mut pages).range(0..=s.pages_limit)));
    });
    let changed = (users, pages) != (s.max_users, s.pages_per_user);
    st.resources = changed.then_some((users, pages));
    ui.add_space(4.);
    ui.horizontal(|ui| {
        let r = ui.add_enabled(changed && may, widgets::primary_button(ui, &t!("its-save"), false));
        let r = match kit::why_not(here.allowed("its.resources.set")) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r,
        };
        if r.clicked() {
            here.change(t!("its-saved-resources", users = users, pages = pages), "its.resources.set", json!({"users": users, "pages": pages}));
            st.resources = None;
            st.stale = true;
        }
        if changed && ui.button(t!("its-revert")).clicked() {
            st.resources = None;
        }
    });
}

fn rename(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some((name, description)) = &mut st.rename else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("its-rename-title"), &mut open).default_width(420.).show(ctx, |ui| {
        widgets::form(ui, "its-rename", |ui| {
            widgets::row(ui, &t!("its-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
            widgets::row(ui, &t!("its-row-description"), |ui| ui.add(widgets::text_edit(description).desired_width(240.)));
        });
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("its-rename-button"), !name.trim().is_empty(), false) {
            Some(true) => {
                here.change(t!("its-renamed", name = name.trim()), "its.rename", json!({"name": name.trim(), "description": description.trim()}));
                st.stale = true;
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.rename = None;
    }
}
