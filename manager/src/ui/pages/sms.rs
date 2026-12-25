//! The Server Monitor Service: the servers it polls and how each has been
//! this monitoring session, the users told when the chosen one goes up or
//! down, and the event recipients this server's own Event Site
//! Registration keeps.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{EsrEntity, EsrRecipient, Health, Monitored, Monitoring, RunState, Verified};
use crate::saved::Tab as Entries;
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// The sampling rates the Server Monitor takes, in minutes, and the one it
/// offers.
const RATES: std::ops::RangeInclusive<u32> = 15..=32_767;
const USUAL_RATE: u32 = 15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Servers,
    Recipients,
}

enum Dialog {
    Add { name: String, rate: String },
    Rate { server: String, rate: String },
    User { server: String, user: String, immediate: bool, workstation: String },
    /// Asked here and sent by the page, so that what the Executive says
    /// when unregistering fails is shown.
    Remove { server: String },
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    servers: Fetch<Vec<Monitored>>,
    recipients: Fetch<Vec<EsrEntity>>,
    sort: Sort,
    filter: String,
    selected: Option<String>,
    user: Option<String>,
    dialog: Option<Dialog>,
    /// Changes answered with what the Executive would have said.
    added: Fetch<Monitoring>,
    removed: Fetch<Monitoring>,
    verified: Fetch<Vec<Verified>>,
    /// The server the last add or remove was for.
    asked: String,
    /// A change was made: read again once it is answered.
    stale: bool,
}

/// Take the answers of the changes that say something.
fn take_answers(here: &mut Here, st: &mut State) {
    if st.added.poll(here.conn) {
        said(here, st.added.value.take(), t!("server-monitor-added-server", name = st.asked.as_str()));
        st.stale = true;
    }
    if st.removed.poll(here.conn) {
        said(here, st.removed.value.take(), t!("server-monitor-removed-server", name = st.asked.as_str()));
        st.stale = true;
    }
    if st.verified.poll(here.conn) {
        match st.verified.value.take() {
            Some(Ok(all)) => here.notes.extend(all.into_iter().map(|v| if v.result.starts_with("Verified") || v.result == "Server is already verified." { Ok(v.result) } else { Err(v.result) })),
            Some(Err(e)) => here.notes.push(Err(e)),
            None => {}
        }
        st.stale = true;
    }
}

/// A server was added or removed, perhaps with a warning.
fn said(here: &mut Here, answer: Option<Result<Monitoring, String>>, done: String) {
    match answer {
        Some(Ok(m)) => {
            here.notes.push(Ok(done));
            here.notes.extend(m.warning.map(Err));
        }
        Some(Err(e)) => here.notes.push(Err(e)),
        None => {}
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let allowed = here.allowed("sms.servers");
    take_answers(here, st);
    let working = st.added.loading() || st.removed.loading() || st.verified.loading();
    if allowed == Allowed::Yes {
        if st.stale && here.settled() && !working {
            st.servers.request(here.conn, "sms.servers", json!({}));
            st.recipients.request(here.conn, "esr.recipients", json!({}));
            st.stale = false;
        }
        st.servers.keep_fresh(here.conn, "sms.servers", json!({}), Duration::from_secs(5));
        if here.may("esr.recipients") {
            st.recipients.keep_fresh(here.conn, "esr.recipients", json!({}), Duration::from_secs(15));
        }
    }
    let started = here.snap.service("SMS").is_some_and(|s| s.state == RunState::Started);
    let servers = st.servers.ok().cloned().unwrap_or_default();
    super::services::title(ui, here, "SMS", &t!("server-monitor-title"), |ui, here| {
        if here.button(ui, "sms.server.add", &t!("server-monitor-add-server")) {
            st.dialog = Some(Dialog::Add { name: String::new(), rate: USUAL_RATE.to_string() });
        }
        let verify = here.button_when(ui, started && !working && !servers.is_empty(), "sms.server.verify", &t!("server-monitor-verify-all"));
        if verify {
            st.verified.change(here.conn, t!("server-monitor-verified-all"), "sms.server.verify", json!({}));
        }
        if working {
            ui.spinner();
        }
    });
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    let down = servers.iter().filter(|w| w.health == Health::NotResponding).count();
    here.status.push(t!("server-monitor-status", count = servers.len(), down = down));
    let recipients: Vec<(u16, EsrRecipient)> = st.recipients.ok().into_iter().flatten().flat_map(|e| e.recipients.iter().map(|r| (e.entity, r.clone()))).collect();
    let mut tabs = vec![frame::Tab::new(Tab::Servers, t!("server-monitor-servers")).count(servers.len())];
    if here.may("esr.recipients") {
        tabs.push(frame::Tab::new(Tab::Recipients, t!("server-monitor-recipients")).count(recipients.len()));
    } else {
        st.tab = Tab::Servers;
    }
    frame::tabs(ui, &tabs, &mut st.tab);
    match st.tab {
        Tab::Servers if st.servers.ok().is_none() => {
            frame::padded(ui, |ui| {
                st.servers.show(ui);
            });
        }
        Tab::Servers => server_list(ui, here, st, &servers, started && !working),
        Tab::Recipients => recipient_list(ui, &recipients),
    }
    dialog(ui.ctx(), here, st);
}

/// How a server answers: its mark, and its name when it doesn't.
fn health_cell(ui: &mut egui::Ui, h: Health) {
    let v = ui.visuals();
    let lit = match h {
        Health::Responding => Some(style::ok(v)),
        Health::NotSure => Some(style::amber(v)),
        Health::NotResponding => {
            let red = style::error(v);
            kit::lamp(ui, Some(red));
            ui.label(widgets::strong(ui, h.text()).color(red));
            return;
        }
        Health::Unknown => None,
    };
    kit::state(ui, lit, &h.text());
}

fn server_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, servers: &[Monitored], can_verify: bool) {
    let mut rows: Vec<&Monitored> = servers.iter().filter(|w| kit::matches(&st.filter, &w.name)).collect();
    st.sort.apply(&mut rows, |w, col| match col {
        // What needs a look first.
        0 => kit::SortKey::Number(match w.health {
            Health::NotResponding => 0.,
            Health::NotSure => 1.,
            Health::Unknown => 2.,
            Health::Responding => 3.,
        }),
        1 => kit::text_key(&w.name),
        2 => kit::SortKey::Number(f64::from(w.network)),
        3 => kit::SortKey::Number(f64::from(w.rate)),
        4 => kit::SortKey::Number(w.last_checked.unwrap_or(0) as f64),
        5 => kit::SortKey::Number(w.last_response.unwrap_or(0) as f64),
        6 => kit::SortKey::Number(w.up_time as f64),
        7 => kit::SortKey::Number(w.down_time as f64),
        _ => kit::SortKey::Number(f64::from(w.up_down_count)),
    });
    if st.selected.as_ref().is_none_or(|n| !servers.iter().any(|w| w.name == *n)) {
        st.selected = rows.first().map(|w| w.name.clone());
    }
    let selected = rows.iter().position(|w| Some(&w.name) == st.selected.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    frame::bar(ui, |ui| {
        let verify = here.button_when(ui, chosen.is_some() && can_verify, "sms.server.verify", &t!("server-monitor-verify"));
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            let rate = here.button(ui, "sms.server.rate", &t!("server-monitor-change-rate"));
            let remove = here.button(ui, "sms.server.remove", &t!("server-monitor-remove-server"));
            let Some(w) = chosen else { return };
            if verify {
                st.verified.change(here.conn, t!("server-monitor-verified", name = &w.name), "sms.server.verify", json!({"name": w.name}));
            }
            if rate {
                st.dialog = Some(Dialog::Rate { server: w.name.clone(), rate: w.rate.to_string() });
            }
            if remove {
                st.dialog = Some(Dialog::Remove { server: w.name.clone() });
            }
        });
        frame::right(ui, |ui| kit::filter(ui, &mut st.filter, &t!("server-monitor-col-server"), 200.));
    });
    if let Some(w) = chosen {
        frame::pane(ui, frame::At::Bottom, "monitored", 220., |ui| user_list(ui, here, st, w));
    }
    let columns = [
        Col::new(t!("server-monitor-col-state"), 124.),
        Col::rest(t!("server-monitor-col-server")),
        Col::new(t!("server-monitor-col-network"), 76.).right(),
        Col::new(t!("server-monitor-col-rate"), 70.).right(),
        Col::new(t!("server-monitor-col-checked"), 74.).right(),
        Col::new(t!("server-monitor-col-answered"), 80.).right(),
        Col::new(t!("server-monitor-col-up"), 86.).right(),
        Col::new(t!("server-monitor-col-down"), 86.).right(),
        Col::new(t!("server-monitor-col-changes"), 108.).right(),
    ];
    let clicked = Grid::new("sms-servers", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some(w) = rows.get(r) else { return };
        let missed = w.health == Health::NotResponding;
        match col {
            0 => health_cell(ui, w.health),
            1 => drop(ui.label(widgets::strong(ui, &w.name)).on_hover_text(&w.name)),
            2 => drop(ui.label(kit::xerox_number(u64::from(w.network)))),
            3 => drop(ui.label(t!("server-monitor-minutes-short", minutes = w.rate))),
            4 => moment(ui, w.last_checked, false),
            5 => moment(ui, w.last_response, missed),
            6 => {
                let up = ui.label(kit::duration(w.up_time));
                if let Some(at) = w.session_start {
                    up.on_hover_text(t!("server-monitor-since", time = kit::stamp(at)));
                }
            }
            7 => drop(ui.label(kit::duration(w.down_time))),
            _ if w.up_down_count > 0 => drop(ui.label(widgets::strong(ui, w.up_down_count.to_string()))),
            _ => drop(ui.label("0")),
        }
    });
    if let Some(w) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(w.name.clone());
    }
}

/// When something last was, red when it should have been since.
fn moment(ui: &mut egui::Ui, t: Option<i64>, late: bool) {
    let Some(t) = t else { return };
    let text = if late { widgets::strong(ui, kit::when(t)).color(style::error(ui.visuals())) } else { egui::RichText::new(kit::when(t)) };
    ui.label(text).on_hover_text(kit::stamp(t));
}

/// The users told when the chosen server goes up or down.
fn user_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, w: &Monitored) {
    let list = &w.notifications;
    let selected = list.iter().position(|n| Some(&n.user) == st.user.as_ref());
    frame::band(ui, &w.name, |_| {});
    frame::tabs_over(ui, &[frame::Tab::new((), t!("server-monitor-users")).count(list.len())], &mut (), |ui| {
        let remove = here.button_when(ui, selected.is_some(), "sms.notification.remove", &t!("server-monitor-remove-user"));
        if let Some(n) = selected.and_then(|i| list.get(i)).filter(|_| remove) {
            here.change(t!("server-monitor-removed-user", user = &n.user, server = &w.name), "sms.notification.remove", json!({"server": w.name, "user": n.user}));
            st.stale = true;
        }
        if here.button(ui, "sms.notification.add", &t!("server-monitor-add-user")) {
            st.dialog = Some(Dialog::User { server: w.name.clone(), user: String::new(), immediate: false, workstation: String::new() });
        }
    });
    let columns = [Col::new(t!("server-monitor-col-user"), 330.), Col::rest(t!("server-monitor-col-notified-by"))];
    let clicked = Grid::new("sms-users", &columns).selected(selected).show(ui, list.len(), |r, col, ui| {
        let Some(n) = list.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, &n.user)).on_hover_text(&n.user)),
            _ if n.workstation.is_empty() => drop(ui.label(t!("server-monitor-by-mail"))),
            _ => drop(ui.label(t!("server-monitor-by-workstation", name = &n.workstation))),
        }
    });
    if let Some(n) = clicked.row.and_then(|r| list.get(r)) {
        st.user = Some(n.user.clone());
    }
}

fn recipient_list(ui: &mut egui::Ui, rows: &[(u16, EsrRecipient)]) {
    let columns = [
        Col::rest(t!("server-monitor-col-recipient")),
        Col::new(t!("server-monitor-col-registered-by"), 300.),
        Col::new(t!("server-monitor-col-network"), 90.).right(),
        Col::new(t!("server-monitor-col-entity"), 80.).right(),
        Col::new(t!("server-monitor-col-privileged"), 90.),
    ];
    Grid::new("sms-recipients", &columns).show(ui, rows.len(), |r, col, ui| {
        let Some((entity, x)) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, &x.name)).on_hover_text(&x.name)),
            1 => drop(ui.label(&x.server).on_hover_text(&x.server)),
            2 => drop(ui.label(kit::xerox_number(u64::from(x.network)))),
            3 => drop(ui.label(entity.to_string())),
            _ => drop(ui.label(if x.privileged { t!("server-monitor-yes") } else { t!("server-monitor-no") })),
        }
    });
}

/// A sampling rate as typed, in minutes.
fn rate(text: &str) -> Option<u32> {
    text.trim().parse().ok().filter(|n| RATES.contains(n))
}

fn dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(d) = &mut st.dialog else { return };
    let mut open = true;
    let mut close = false;
    let title = match d {
        Dialog::Add { .. } => t!("server-monitor-add-title"),
        Dialog::Rate { .. } => t!("server-monitor-rate-title"),
        Dialog::User { .. } => t!("server-monitor-user-title"),
        Dialog::Remove { .. } => t!("server-monitor-remove-title"),
    };
    widgets::dialog(&title, &mut open).default_width(420.).show(ctx, |ui| {
        let ready = match d {
            Dialog::Add { name, rate } => {
                widgets::form(ui, "sms-add", |ui| {
                    widgets::row(ui, &t!("server-monitor-row-server-name"), |ui| entries::field(ui, here, name, 240., Takes::One(Entries::Servers)));
                    widgets::row(ui, &t!("server-monitor-row-rate"), |ui| {
                        ui.add(widgets::text_edit(rate).desired_width(60.));
                        ui.label(t!("server-monitor-minutes"))
                    });
                });
                !name.trim().is_empty() && self::rate(rate).is_some()
            }
            Dialog::Rate { server, rate } => {
                widgets::form(ui, "sms-rate", |ui| {
                    widgets::row(ui, &t!("server-monitor-row-server"), |ui| ui.label(server.as_str()));
                    widgets::row(ui, &t!("server-monitor-row-rate"), |ui| {
                        ui.add(widgets::text_edit(rate).desired_width(60.));
                        ui.label(t!("server-monitor-minutes"))
                    });
                });
                self::rate(rate).is_some()
            }
            Dialog::User { server, user, immediate, workstation } => {
                widgets::form(ui, "sms-user", |ui| {
                    widgets::row(ui, &t!("server-monitor-row-server"), |ui| ui.label(server.as_str()));
                    widgets::row(ui, &t!("server-monitor-row-user"), |ui| entries::field(ui, here, user, 240., Takes::One(Entries::Users)));
                    widgets::row(ui, "", |ui| ui.checkbox(immediate, t!("server-monitor-immediate")));
                    if *immediate {
                        widgets::row(ui, &t!("server-monitor-row-workstation"), |ui| entries::field(ui, here, workstation, 240., Takes::One(Entries::Workstations)));
                    }
                });
                !user.trim().is_empty() && (!*immediate || !workstation.trim().is_empty())
            }
            Dialog::Remove { server } => {
                ui.set_max_width(400.);
                ui.add(egui::Label::new(t!("server-monitor-remove-text", name = server.as_str())).wrap());
                true
            }
        };
        ui.add_space(8.);
        let (button, destructive) = match d {
            Dialog::Add { .. } | Dialog::User { .. } => (t!("server-monitor-add-button"), false),
            Dialog::Rate { .. } => (t!("server-monitor-save-button"), false),
            Dialog::Remove { .. } => (t!("server-monitor-remove-button"), true),
        };
        match widgets::dialog_buttons(ui, &button, ready, destructive) {
            Some(true) => {
                match d {
                    Dialog::Add { name, rate } => {
                        st.asked = name.trim().to_string();
                        st.added.change(here.conn, t!("server-monitor-added-server", name = name.trim()), "sms.server.add", json!({"name": name.trim(), "rate": self::rate(rate)}));
                    }
                    Dialog::Rate { server, rate } => {
                        here.change(t!("server-monitor-changed-rate", name = server.as_str(), minutes = self::rate(rate).unwrap_or(0)), "sms.server.rate", json!({"name": server, "rate": self::rate(rate)}));
                        st.stale = true;
                    }
                    Dialog::User { server, user, immediate, workstation } => {
                        let workstation = if *immediate { workstation.trim() } else { "" };
                        here.change(t!("server-monitor-added-user", user = user.trim(), server = server.as_str()), "sms.notification.add", json!({"server": server, "user": user.trim(), "workstation": workstation}));
                        st.stale = true;
                    }
                    Dialog::Remove { server } => {
                        st.asked = server.clone();
                        st.removed.change(here.conn, t!("server-monitor-removed-server", name = server.as_str()), "sms.server.remove", json!({"name": server}));
                        st.selected = None;
                    }
                }
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.dialog = None;
    }
}
