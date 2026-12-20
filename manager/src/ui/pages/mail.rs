//! The Mail Service: mailboxes, how much each holds, and the messages in
//! one when the server can list them.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::fleet::Allowed;
use crate::model::{Envelope, Mailbox};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    filter: String,
    sort: Sort,
    selected: Option<String>,
    adding: Option<String>,
    messages: Fetch<Vec<Envelope>>,
    asked: Option<String>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(boxes) = here.snap.mailboxes.clone() else {
        super::services::header(ui, here, "MS", &t!("mail-title"), "", |_, _| {});
        kit::unavailable(ui, &t!("mail-unavailable-mailboxes"), here.allowed("mail.mailboxes"));
        return;
    };
    let new: u64 = boxes.iter().map(|b| b.new).sum();
    super::services::header(ui, here, "MS", &t!("mail-title"), &if new > 0 { t!("mail-unread", count = new, shown = kit::count(new as f64)) } else { String::new() }, |ui, here| {
        if here.button(ui, "mail.mailbox.add", &t!("mail-add-mailbox-button")) {
            st.adding = Some(String::new());
        }
    });
    kit::split(ui, 0.5, |ui, side| match side {
        kit::Side::Left => widgets::card(ui, &t!("mail-mailboxes-title"), |ui| {
            kit::filter(ui, &mut st.filter, &t!("mail-filter-mailboxes"), 240.);
            ui.add_space(4.);
            let mut rows: Vec<&Mailbox> = boxes.iter().filter(|b| kit::matches(&st.filter, &b.name)).collect();
            st.sort.apply(&mut rows, |b, c| match c {
                0 => kit::text_key(&b.name),
                1 => kit::SortKey::Number(b.messages as f64),
                _ => kit::SortKey::Number(b.new as f64),
            });
            if rows.is_empty() {
                widgets::hint(ui, &t!("mail-no-mailboxes"));
                return;
            }
            let selected = rows.iter().position(|b| Some(&b.name) == st.selected.as_ref());
            let clicked = kit::table(ui, "mailboxes", &[&t!("mail-mailbox-header"), &t!("mail-messages-header"), &t!("mail-unread-header")], Some(&mut st.sort), rows.len(), selected, ui.available_height() - 40., |r, c, ui| {
                let Some(b) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(&b.name)),
                    1 => drop(ui.label(kit::count(b.messages as f64))),
                    _ => drop(ui.label(kit::count(b.new as f64))),
                }
            });
            if let Some(b) = clicked.and_then(|r| rows.get(r)) {
                st.selected = Some(b.name.clone());
            }
        }),
        kit::Side::Right => widgets::card(ui, "", |ui| {
            let Some(name) = st.selected.clone() else {
                widgets::hint(ui, &t!("mail-choose-mailbox"));
                return;
            };
            ui.horizontal(|ui| {
                widgets::title_label(ui, &name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if here.primary(ui, "mail.mailbox.delete", &t!("mail-delete-mailbox-button"), true) {
                        here.confirm(&t!("mail-delete-mailbox-title"), t!("mail-delete-mailbox-text", name = name), &t!("mail-delete-button"), true, t!("mail-deleted-mailbox", name = name), vec![("mail.mailbox.delete", json!({"name": name}))]);
                        st.selected = None;
                    }
                });
            });
            match here.allowed("mail.messages") {
                Allowed::Yes => {
                    if st.asked.as_ref() != Some(&name) {
                        st.messages = Fetch::default();
                        st.asked = Some(name.clone());
                    }
                    st.messages.keep_fresh(here.conn, "mail.messages", json!({"mailbox": name}), Duration::from_secs(10));
                    let Some(list) = st.messages.show(ui) else { return };
                    let now = here.snap.info.now;
                    kit::table(ui, "messages", &[&t!("mail-number-header"), &t!("mail-from-header"), &t!("mail-posted-header"), &t!("mail-size-header"), &t!("mail-status-header")], None, list.len(), None, 300., |r, c, ui| {
                        let Some(m) = list.get(r) else { return };
                        let text = match c {
                            0 => m.index.to_string(),
                            1 => m.originator.clone(),
                            2 => kit::ago(m.posted, now),
                            3 => kit::bytes(m.bytes as f64),
                            _ => if m.known { t!("mail-status-read") } else { t!("mail-status-new") },
                        };
                        ui.label(text);
                    });
                }
                other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => kit::unavailable(ui, &t!("mail-unavailable-messages"), other),
            }
        }),
    });
    if let Some(name) = &mut st.adding {
        let mut open = true;
        let mut close = false;
        widgets::dialog(&t!("mail-add-mailbox-title"), &mut open).show(ui.ctx(), |ui| {
            widgets::form(ui, "mbox", |ui| widgets::row(ui, &t!("mail-user-label"), |ui| ui.add(widgets::text_edit(name).desired_width(260.))));
            match widgets::dialog_buttons(ui, &t!("mail-add-button"), !name.trim().is_empty(), false) {
                Some(true) => {
                    here.change(t!("mail-added-mailbox", name = name.trim()), "mail.mailbox.add", json!({"name": name.trim()}));
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
        });
        if close || !open {
            st.adding = None;
        }
    }
}
