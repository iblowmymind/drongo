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
        kit::header(ui, "Mail Service", "", |_| {});
        kit::unavailable(ui, "mailboxes", here.allowed("mail.mailboxes"));
        return;
    };
    let total: u64 = boxes.iter().map(|b| b.messages).sum();
    let new: u64 = boxes.iter().map(|b| b.new).sum();
    kit::header(ui, "Mail Service", &format!("{} mailbox{} · {} messages, {} unread", boxes.len(), if boxes.len() == 1 { "" } else { "es" }, kit::count(total as f64), kit::count(new as f64)), |ui| {
        if here.button(ui, "mail.mailbox.add", "Add Mailbox…") {
            st.adding = Some(String::new());
        }
    });
    kit::split(ui, 0.5, |ui, side| match side {
        kit::Side::Left => widgets::card(ui, "Mailboxes", |ui| {
            kit::filter(ui, &mut st.filter, "Filter mailboxes", 240.);
            ui.add_space(4.);
            let mut rows: Vec<&Mailbox> = boxes.iter().filter(|b| kit::matches(&st.filter, &b.name)).collect();
            st.sort.apply(&mut rows, |b, c| match c {
                0 => kit::text_key(&b.name),
                1 => kit::SortKey::Number(b.messages as f64),
                _ => kit::SortKey::Number(b.new as f64),
            });
            if rows.is_empty() {
                widgets::hint(ui, "No mailboxes. Users get one with Add Mailbox, or when added with a mail service.");
                return;
            }
            let selected = rows.iter().position(|b| Some(&b.name) == st.selected.as_ref());
            let clicked = kit::table(ui, "mailboxes", &["Mailbox", "Messages", "Unread"], Some(&mut st.sort), rows.len(), selected, ui.available_height() - 40., |r, c, ui| {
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
                widgets::hint(ui, "Choose a mailbox.");
                return;
            };
            ui.horizontal(|ui| {
                widgets::title_label(ui, &name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if here.primary(ui, "mail.mailbox.delete", "Delete Mailbox", true) {
                        here.confirm("Delete Mailbox", format!("Delete the mailbox of {name} and every message in it? This cannot be undone."), "Delete", true, format!("Deleted the mailbox of {name}"), vec![("mail.mailbox.delete", json!({"name": name}))]);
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
                    if list.is_empty() {
                        widgets::hint(ui, "The mailbox is empty.");
                    }
                    let now = here.snap.info.now;
                    kit::table(ui, "messages", &["#", "From", "Posted", "Size", "Status"], None, list.len(), None, 300., |r, c, ui| {
                        let Some(m) = list.get(r) else { return };
                        let text = match c {
                            0 => m.index.to_string(),
                            1 => m.originator.clone(),
                            2 => kit::ago(m.posted, now),
                            3 => kit::bytes(m.bytes as f64),
                            _ => (if m.known { "Read" } else { "New" }).to_string(),
                        };
                        ui.label(text);
                    });
                }
                other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => kit::unavailable(ui, "messages", other),
            }
        }),
    });
    if let Some(name) = &mut st.adding {
        let mut open = true;
        let mut close = false;
        widgets::dialog("Add Mailbox", &mut open).show(ui.ctx(), |ui| {
            widgets::form(ui, "mbox", |ui| widgets::row(ui, "User", |ui| ui.add(widgets::text_edit(name).desired_width(260.))));
            match widgets::dialog_buttons(ui, "Add", !name.trim().is_empty(), false) {
                Some(true) => {
                    here.change(format!("Added a mailbox for {}", name.trim()), "mail.mailbox.add", json!({"name": name.trim()}));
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
