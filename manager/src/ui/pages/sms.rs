//! The Server Monitor Service: the servers it polls, how each has been
//! this monitoring session, the users told when one goes up or down, and
//! the event recipients this server's own Event Site Registration keeps.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::{EsrEntity, Health, Monitored, Monitoring, RunState, Verified};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// The longest sampling rate the Server Monitor takes, in minutes.
const MAX_RATE: u32 = 1440;

enum Dialog {
    Add { name: String, rate: u32 },
    Rate { server: String, rate: u32 },
    User { server: String, user: String, immediate: bool, workstation: String },
    /// Asked here and sent by the page, so that what the Executive says
    /// when unregistering fails is shown.
    Remove { server: String },
}

#[derive(Default)]
pub struct State {
    servers: Fetch<Vec<Monitored>>,
    recipients: Fetch<Vec<EsrEntity>>,
    sort: Sort,
    selected: Option<String>,
    user: Option<String>,
    dialog: Option<Dialog>,
    /// Changes whose answer the page shows (what the Executive would have
    /// said), and those lines once they come.
    added: Fetch<Monitoring>,
    removed: Fetch<Monitoring>,
    verified: Fetch<Vec<Verified>>,
    said: Vec<(bool, String)>,
    /// The server the last add or remove was for.
    asked: String,
    /// The selected server's two cards, as tall as the taller.
    heights: (f32, f32),
    /// A change was made: read again once it is answered.
    stale: bool,
}

/// A health's lamp.
fn lamp(v: &egui::Visuals, h: Health) -> Option<egui::Color32> {
    match h {
        Health::Responding => Some(style::ok(v)),
        Health::NotSure => Some(style::amber(v)),
        Health::NotResponding => Some(style::error(v)),
        Health::Unknown => None,
    }
}

fn when(t: Option<i64>, now: i64) -> String {
    t.map_or_else(|| t!("sms-never"), |t| kit::ago(t, now))
}

/// Take the answers of the changes the page shows itself.
fn take_answers(here: &Here, st: &mut State) {
    if st.added.poll(here.conn) {
        match st.added.value.take() {
            Some(Ok(m)) => {
                st.said.push((true, t!("sms-added-server", name = st.asked.as_str())));
                st.said.extend(m.warning.map(|w| (false, w)));
            }
            Some(Err(e)) => st.said.push((false, e)),
            None => {}
        }
        st.stale = true;
    }
    if st.removed.poll(here.conn) {
        match st.removed.value.take() {
            Some(Ok(m)) => {
                st.said.push((true, t!("sms-removed-server", name = st.asked.as_str())));
                st.said.extend(m.warning.map(|w| (false, w)));
            }
            Some(Err(e)) => st.said.push((false, e)),
            None => {}
        }
        st.stale = true;
    }
    if st.verified.poll(here.conn) {
        match st.verified.value.take() {
            Some(Ok(v)) => st.said.extend(v.into_iter().map(|v| (v.result.starts_with("Verified") || v.result == "Server is already verified.", v.result))),
            Some(Err(e)) => st.said.push((false, e)),
            None => {}
        }
        st.stale = true;
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let allowed = here.allowed("sms.servers");
    if allowed != Allowed::Yes {
        super::services::header(ui, here, "SMS", &t!("sms-title"), "", |_, _| {});
        kit::unavailable(ui, kit::Subject::MonitoredServers, allowed);
        return;
    }
    take_answers(here, st);
    if st.stale && !here.busy() && !st.added.loading() && !st.removed.loading() && !st.verified.loading() {
        st.servers.request(here.conn, "sms.servers", json!({}));
        st.recipients.request(here.conn, "esr.recipients", json!({}));
        st.stale = false;
    }
    st.servers.keep_fresh(here.conn, "sms.servers", json!({}), Duration::from_secs(5));
    if here.may("esr.recipients") {
        st.recipients.keep_fresh(here.conn, "esr.recipients", json!({}), Duration::from_secs(15));
    }
    let started = here.snap.service("SMS").is_some_and(|s| s.state == RunState::Started);
    let servers = st.servers.ok().cloned().unwrap_or_default();
    let down = servers.iter().filter(|w| w.health == Health::NotResponding).count();
    let working = st.added.loading() || st.removed.loading() || st.verified.loading();
    super::services::header(ui, here, "SMS", &t!("sms-title"), &if down > 0 { t!("sms-header-down", count = down) } else { String::new() }, |ui, here| {
        if here.button(ui, "sms.server.add", &t!("sms-add-server")) {
            st.dialog = Some(Dialog::Add { name: String::new(), rate: 5 });
        }
        let r = ui.add_enabled(started && !working && !servers.is_empty() && here.may("sms.server.verify"), egui::Button::new(t!("sms-verify-all")));
        if r.on_disabled_hover_text(if started { kit::why_not(here.allowed("sms.server.verify")).unwrap_or_default() } else { t!("sms-start-first") }).clicked() {
            st.verified.change(here.conn, t!("sms-verified-all"), "sms.server.verify", json!({}));
        }
        if working {
            ui.spinner();
        }
    });
    widgets::page(ui, |ui| {
        if !st.said.is_empty() {
            let mut clear = false;
            widgets::card(ui, &t!("sms-results"), |ui| {
                for (ok, line) in &st.said {
                    if *ok {
                        ui.label(line);
                    } else {
                        widgets::warning(ui, line);
                    }
                }
                clear = ui.button(t!("sms-clear-results")).clicked();
            });
            if clear {
                st.said.clear();
            }
        }
        let responding = servers.iter().filter(|w| w.health == Health::Responding).count();
        let changes: u64 = servers.iter().map(|w| u64::from(w.up_down_count)).sum();
        let tiles = [
            kit::Figure::new(t!("sms-tile-servers"), kit::count(servers.len() as f64)),
            kit::Figure::new(t!("sms-tile-responding"), kit::count(responding as f64)).color((responding > 0).then_some(style::ok(ui.visuals()))),
            kit::Figure::new(t!("sms-tile-not-responding"), kit::count(down as f64)).color((down > 0).then_some(style::error(ui.visuals()))),
            kit::Figure::new(t!("sms-tile-changes"), kit::count(changes as f64)),
        ];
        kit::figures(ui, &tiles);
        let now = here.snap.info.now;
        widgets::card(ui, &t!("sms-servers"), |ui| {
            if st.servers.ok().is_none() {
                st.servers.show(ui);
                return;
            }
            let mut rows: Vec<&Monitored> = servers.iter().collect();
            st.sort.apply(&mut rows, |w, col| match col {
                0 => kit::text_key(&w.name),
                1 => kit::text_key(&w.health.text()),
                2 => kit::SortKey::Number(f64::from(w.rate)),
                3 => kit::SortKey::Number(w.last_checked.unwrap_or(0) as f64),
                4 => kit::SortKey::Number(w.last_response.unwrap_or(0) as f64),
                _ => kit::SortKey::Number(f64::from(w.up_down_count)),
            });
            if rows.is_empty() {
                widgets::hint(ui, &t!("sms-no-servers"));
                return;
            }
            let selected = rows.iter().position(|w| Some(&w.name) == st.selected.as_ref());
            let headers = [t!("sms-col-server"), t!("sms-col-state"), t!("sms-col-rate"), t!("sms-col-checked"), t!("sms-col-response"), t!("sms-col-changes")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let clicked = kit::table(ui, "sms-servers", &headers, Some(&mut st.sort), rows.len(), selected, 220., |r, col, ui| {
                let Some(w) = rows.get(r) else { return };
                match col {
                    0 => drop(ui.label(&w.name)),
                    1 => kit::state(ui, lamp(ui.visuals(), w.health), &w.health.text()),
                    2 => drop(ui.label(t!("sms-every", minutes = w.rate))),
                    3 => drop(ui.label(when(w.last_checked, now))),
                    4 => drop(ui.label(when(w.last_response, now))),
                    _ => drop(ui.label(w.up_down_count.to_string())),
                }
            });
            if let Some(w) = clicked.and_then(|r| rows.get(r)) {
                if st.selected.as_ref() != Some(&w.name) {
                    st.user = None;
                }
                st.selected = Some(w.name.clone());
            }
        });
        if let Some(w) = servers.iter().find(|w| Some(&w.name) == st.selected.as_ref()) {
            let tallest = st.heights.0.max(st.heights.1);
            let mut needed = (0., 0.);
            kit::split(ui, 0.5, |ui, side| match side {
                kit::Side::Left => needed.0 = widgets::card_at_least(ui, &w.name, tallest, |ui| server_detail(ui, here, st, w, started, working)).1,
                kit::Side::Right => needed.1 = widgets::card_at_least(ui, &t!("sms-users"), tallest, |ui| users(ui, here, st, w)).1,
            });
            if needed != st.heights {
                st.heights = needed;
                ui.ctx().request_repaint();
            }
        }
        if here.may("esr.recipients") {
            widgets::card(ui, &t!("sms-recipients"), |ui| recipients(ui, &st.recipients));
        }
    });
    dialog(ui.ctx(), here, st);
}

fn server_detail(ui: &mut egui::Ui, here: &mut Here, st: &mut State, w: &Monitored, started: bool, working: bool) {
    let never = t!("sms-never");
    let at = |t: Option<i64>| t.map_or_else(|| never.clone(), kit::stamp);
    widgets::form(ui, "sms-server", |ui| {
        widgets::row(ui, &t!("sms-row-network"), |ui| ui.label(t!("sms-network-number", number = kit::xerox_number(u64::from(w.network)))));
        widgets::row(ui, &t!("sms-row-processor"), |ui| ui.label(&w.processor));
        widgets::row(ui, &t!("sms-row-rate"), |ui| ui.label(t!("sms-every", minutes = w.rate)));
        widgets::row(ui, &t!("sms-row-state"), |ui| kit::state(ui, lamp(ui.visuals(), w.health), &w.health.text()));
        widgets::row(ui, &t!("sms-row-session"), |ui| ui.label(kit::stamp(w.session_start)));
        widgets::row(ui, &t!("sms-row-up"), |ui| ui.label(kit::duration(w.up_time)));
        widgets::row(ui, &t!("sms-row-down"), |ui| ui.label(kit::duration(w.down_time)));
        widgets::row(ui, &t!("sms-row-checked"), |ui| ui.label(at(w.last_checked)));
        widgets::row(ui, &t!("sms-row-response"), |ui| ui.label(at(w.last_response)));
        widgets::row(ui, &t!("sms-row-restart"), |ui| ui.label(at(w.last_restart)));
    });
    ui.add_space(8.);
    ui.horizontal(|ui| {
        let r = ui.add_enabled(started && !working && here.may("sms.server.verify"), egui::Button::new(t!("sms-verify")));
        if r.on_disabled_hover_text(if started { kit::why_not(here.allowed("sms.server.verify")).unwrap_or_default() } else { t!("sms-start-first") }).clicked() {
            st.verified.change(here.conn, t!("sms-verified", name = &w.name), "sms.server.verify", json!({"name": w.name}));
        }
        if here.button(ui, "sms.server.rate", &t!("sms-change-rate")) {
            st.dialog = Some(Dialog::Rate { server: w.name.clone(), rate: w.rate });
        }
        if here.primary(ui, "sms.server.remove", &t!("sms-remove-server"), true) {
            st.dialog = Some(Dialog::Remove { server: w.name.clone() });
        }
    });
}

fn users(ui: &mut egui::Ui, here: &mut Here, st: &mut State, w: &Monitored) {
    let list = &w.notifications;
    if list.is_empty() {
        widgets::hint(ui, &t!("sms-no-users"));
    } else {
        let selected = list.iter().position(|n| Some(&n.user) == st.user.as_ref());
        let headers = [t!("sms-col-user"), t!("sms-col-workstation")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "sms-users", &headers, None, list.len(), selected, 180., |r, col, ui| {
            let Some(n) = list.get(r) else { return };
            match col {
                0 => drop(ui.label(&n.user)),
                _ => drop(ui.label(if n.workstation.is_empty() { t!("sms-mail-only") } else { n.workstation.clone() })),
            }
        });
        if let Some(n) = clicked.and_then(|r| list.get(r)) {
            st.user = Some(n.user.clone());
        }
    }
    ui.add_space(4.);
    ui.horizontal(|ui| {
        if here.button(ui, "sms.notification.add", &t!("sms-add-user")) {
            st.dialog = Some(Dialog::User { server: w.name.clone(), user: String::new(), immediate: false, workstation: String::new() });
        }
        let chosen = st.user.clone().filter(|u| list.iter().any(|n| &n.user == u));
        let r = ui.add_enabled(chosen.is_some() && here.may("sms.notification.remove"), egui::Button::new(t!("sms-remove-user")));
        let r = match kit::why_not(here.allowed("sms.notification.remove")) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r,
        };
        if let (true, Some(user)) = (r.clicked(), chosen) {
            here.change(t!("sms-removed-user", user = user, server = w.name), "sms.notification.remove", json!({"server": w.name, "user": user}));
            st.user = None;
            st.stale = true;
        }
    });
}

fn recipients(ui: &mut egui::Ui, f: &Fetch<Vec<EsrEntity>>) {
    let Some(all) = f.show(ui) else { return };
    let rows: Vec<(u16, &crate::model::EsrRecipient)> = all.iter().flat_map(|e| e.recipients.iter().map(move |r| (e.entity, r))).collect();
    if rows.is_empty() {
        widgets::hint(ui, &t!("sms-no-recipients"));
        return;
    }
    let headers = [t!("sms-col-entity"), t!("sms-col-recipient"), t!("sms-col-registered-by"), t!("sms-col-address"), t!("sms-col-privileged")];
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    kit::table(ui, "sms-recipients", &headers, None, rows.len(), None, 160., |r, col, ui| {
        let Some((entity, x)) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(entity.to_string())),
            1 => drop(ui.label(&x.name)),
            2 => drop(ui.label(&x.server)),
            3 => drop(ui.label(t!("sms-address", network = kit::xerox_number(u64::from(x.network)), processor = x.processor.as_str()))),
            _ => drop(ui.label(if x.privileged { t!("sms-yes") } else { t!("sms-no") })),
        }
    });
}

fn dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(d) = &mut st.dialog else { return };
    let mut open = true;
    let mut close = false;
    let title = match d {
        Dialog::Add { .. } => t!("sms-add-title"),
        Dialog::Rate { .. } => t!("sms-rate-title"),
        Dialog::User { .. } => t!("sms-user-title"),
        Dialog::Remove { .. } => t!("sms-remove-title"),
    };
    widgets::dialog(&title, &mut open).default_width(420.).show(ctx, |ui| {
        let ready = match d {
            Dialog::Add { name, rate } => {
                widgets::form(ui, "sms-add", |ui| {
                    widgets::row(ui, &t!("sms-row-server-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, &t!("sms-row-rate"), |ui| {
                        ui.add(egui::DragValue::new(rate).range(1..=MAX_RATE));
                        ui.label(t!("sms-minutes"))
                    });
                });
                !name.trim().is_empty()
            }
            Dialog::Rate { server, rate } => {
                widgets::form(ui, "sms-rate", |ui| {
                    widgets::row(ui, &t!("sms-row-server"), |ui| ui.label(server.as_str()));
                    widgets::row(ui, &t!("sms-row-rate"), |ui| {
                        ui.add(egui::DragValue::new(rate).range(1..=MAX_RATE));
                        ui.label(t!("sms-minutes"))
                    });
                });
                true
            }
            Dialog::User { server, user, immediate, workstation } => {
                widgets::form(ui, "sms-user", |ui| {
                    widgets::row(ui, &t!("sms-row-server"), |ui| ui.label(server.as_str()));
                    widgets::row(ui, &t!("sms-row-user"), |ui| ui.add(widgets::text_edit(user).desired_width(240.)));
                    widgets::row(ui, "", |ui| ui.checkbox(immediate, t!("sms-immediate")));
                    if *immediate {
                        widgets::row(ui, &t!("sms-row-workstation"), |ui| ui.add(widgets::text_edit(workstation).desired_width(240.)));
                    }
                });
                !user.trim().is_empty() && (!*immediate || !workstation.trim().is_empty())
            }
            Dialog::Remove { server } => {
                ui.set_max_width(400.);
                ui.add(egui::Label::new(t!("sms-remove-text", name = server.as_str())).wrap());
                true
            }
        };
        ui.add_space(8.);
        let (button, destructive) = match d {
            Dialog::Add { .. } | Dialog::User { .. } => (t!("sms-add-button"), false),
            Dialog::Rate { .. } => (t!("sms-save-button"), false),
            Dialog::Remove { .. } => (t!("sms-remove-button"), true),
        };
        match widgets::dialog_buttons(ui, &button, ready, destructive) {
            Some(true) => {
                match d {
                    Dialog::Add { name, rate } => {
                        st.asked = name.trim().to_string();
                        st.added.change(here.conn, t!("sms-added-server", name = name.trim()), "sms.server.add", json!({"name": name.trim(), "rate": *rate}));
                    }
                    Dialog::Rate { server, rate } => {
                        here.change(t!("sms-changed-rate", name = server.as_str(), minutes = *rate), "sms.server.rate", json!({"name": server, "rate": *rate}));
                        st.stale = true;
                    }
                    Dialog::User { server, user, immediate, workstation } => {
                        let workstation = if *immediate { workstation.trim() } else { "" };
                        here.change(t!("sms-added-user", user = user.trim(), server = server.as_str()), "sms.notification.add", json!({"server": server, "user": user.trim(), "workstation": workstation}));
                        st.stale = true;
                    }
                    Dialog::Remove { server } => {
                        st.asked = server.clone();
                        st.removed.change(here.conn, t!("sms-removed-server", name = server.as_str()), "sms.server.remove", json!({"name": server}));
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
