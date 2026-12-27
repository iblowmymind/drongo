//! The Interactive Terminal Service: the sessions on it, and below them
//! the name it is registered by, how many users it takes, the file pages
//! each has, and where terminals call it.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here};
use super::super::{addresses::Addresses, frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{RunState, Terminal, TerminalSession};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// What each user may have, as edited; no file pages is no limit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Resources {
    users: String,
    pages: String,
}

impl Resources {
    fn of(s: &Terminal) -> Resources {
        Resources { users: s.max_users.to_string(), pages: if s.pages_per_user == 0 { String::new() } else { s.pages_per_user.to_string() } }
    }

    /// The users and pages to set, when the service takes them.
    fn read(&self, s: &Terminal) -> Option<(u32, u32)> {
        let users: u32 = self.users.trim().parse().ok().filter(|n| (1..=s.users_limit).contains(n))?;
        let pages = match self.pages.trim() {
            "" => 0,
            text => text.parse().ok().filter(|n| *n <= s.pages_limit / users)?,
        };
        Some((users, pages))
    }
}

#[derive(Default)]
pub struct State {
    status: Fetch<Terminal>,
    resources: kit::Draft<Resources>,
    rename: Option<(String, String)>,
    addresses: Addresses,
    /// A change was sent, whose result is read when it is answered.
    changed: bool,
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "ITS", &t!("interactive-terminal-title"), |_, _| {});
    if std::mem::replace(&mut st.changed, !here.settled()) && here.settled() {
        st.addresses.expire();
    }
    st.addresses.follow(here, "ITS");
    let allowed = here.allowed("its.status");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.status.request(here.conn, "its.status", json!({}));
        st.stale = false;
    }
    st.status.keep_fresh(here.conn, "its.status", json!({}), Duration::from_secs(5));
    let Some(s) = st.status.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.status.show(ui);
        });
        return;
    };
    let on = s.sessions.iter().filter(|x| x.user.is_some()).count();
    here.status.push(t!("interactive-terminal-status", count = s.sessions.len()));
    frame::facts(ui, &[(t!("interactive-terminal-logged-on"), t!("interactive-terminal-users-of", on = on, max = s.max_users))], |_| {});
    frame::pane(ui, frame::At::Bottom, "its-settings", 220., |ui| {
        settings(ui, here, st, &s);
        addresses(ui, here, &mut st.addresses);
    });
    let now = here.snap.info.now;
    let columns = [Col::new(t!("interactive-terminal-col-session"), 74.).right(), Col::rest(t!("interactive-terminal-col-user")), Col::new(t!("interactive-terminal-col-since"), 90.).right(), Col::new(t!("interactive-terminal-col-time-on"), 110.).right(), Col::new(t!("interactive-terminal-col-state"), 140.)];
    Grid::new("its-sessions", &columns).show(ui, s.sessions.len(), |r, col, ui| {
        let Some(x) = s.sessions.get(r) else { return };
        match col {
            0 => drop(ui.label(x.session.to_string())),
            1 => drop(ui.label(widgets::strong(ui, x.user.as_deref().unwrap_or_default()))),
            2 => drop(ui.label(kit::when(x.since)).on_hover_text(kit::stamp(x.since))),
            3 => drop(ui.label(kit::duration((now - x.since).max(0)))),
            _ => state_cell(ui, x),
        }
    });
    rename(ui.ctx(), here, st);
}

fn state_cell(ui: &mut egui::Ui, x: &TerminalSession) {
    let (on, waiting) = (style::ok(ui.visuals()), style::amber(ui.visuals()));
    if x.ending {
        kit::state(ui, Some(waiting), &t!("interactive-terminal-state-ending"));
    } else if x.user.is_some() {
        kit::state(ui, Some(on), &t!("interactive-terminal-state-on"));
    } else {
        kit::state(ui, Some(waiting), &t!("interactive-terminal-state-logging-on"));
    }
}

fn settings(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &Terminal) {
    st.resources.follow("its", Resources::of(s));
    let started = here.snap.service("ITS").is_some_and(|s| s.state == RunState::Started);
    let may = here.may("its.resources.set");
    let wanted = st.resources.now.read(s);
    let (save, rename) = frame::band(ui, &t!("interactive-terminal-settings"), |ui| {
        frame::right(ui, |ui| {
            let save = st.resources.buttons(ui, may && wanted.is_some());
            let rename = here.button_when(ui, started, "its.rename", &t!("interactive-terminal-rename"));
            (save, rename)
        })
    });
    if rename {
        st.rename = Some((s.name.split(':').next().unwrap_or_default().to_string(), s.description.clone()));
    }
    if let Some((users, pages)) = wanted.filter(|_| save) {
        here.change(t!("interactive-terminal-saved-resources", users = users), "its.resources.set", json!({"users": users, "pages": pages}));
        st.stale = true;
    }
    frame::padded(ui, |ui| {
        frame::row_of(ui, 2, |ui, n| match n {
            0 => widgets::form(ui, "its-service", |ui| {
                widgets::row(ui, &t!("interactive-terminal-row-name"), |ui| ui.label(&s.name));
                widgets::row(ui, &t!("interactive-terminal-row-description"), |ui| ui.label(&s.description));
            }),
            _ => widgets::form(ui, "its-resources", |ui| {
                let r = &mut st.resources.now;
                widgets::row(ui, &t!("interactive-terminal-row-users"), |ui| ui.add_enabled(may, widgets::text_edit(&mut r.users).desired_width(90.)));
                widgets::row(ui, &t!("interactive-terminal-row-pages"), |ui| ui.add_enabled(may, widgets::text_edit(&mut r.pages).hint_text(t!("interactive-terminal-pages-most")).desired_width(90.)));
            }),
        });
    });
}

/// Where terminals call, and Save.
fn addresses(ui: &mut egui::Ui, here: &mut Here, at: &mut Addresses) {
    frame::band(ui, &t!("interactive-terminal-addresses"), |ui| {
        frame::right(ui, |ui| {
            if let Some(all) = at.buttons(ui, here) {
                here.change(t!("interactive-terminal-moved"), "services.addresses.set", json!({"service": "ITS", "addresses": all}));
            }
        });
    });
    at.show(ui, here);
}

fn rename(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some((name, description)) = &mut st.rename else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("interactive-terminal-rename-title"), &mut open).default_width(420.).show(ctx, |ui| {
        widgets::form(ui, "its-rename", |ui| {
            widgets::row(ui, &t!("interactive-terminal-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
            widgets::row(ui, &t!("interactive-terminal-row-description"), |ui| ui.add(widgets::text_edit(description).desired_width(240.)));
        });
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("interactive-terminal-rename-button"), !name.trim().is_empty(), false) {
            Some(true) => {
                here.change(t!("interactive-terminal-renamed", name = name.trim()), "its.rename", json!({"name": name.trim(), "description": description.trim()}));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_are_taken_only_within_what_the_service_allows() {
        let s: Terminal = serde_json::from_value(json!({"name": "T:D:O", "maxUsers": 4, "pagesPerUser": 0, "usersLimit": 8, "pagesLimit": 10_000, "sessions": []})).unwrap();
        let mut r = Resources::of(&s);
        assert_eq!(r.read(&s), Some((4, 0)));
        r.users = "9".into();
        assert_eq!(r.read(&s), None);
        r = Resources { users: "8".into(), pages: "1250".into() };
        assert_eq!(r.read(&s), Some((8, 1250)));
        r.pages = "1251".into();
        assert_eq!(r.read(&s), None);
    }
}
