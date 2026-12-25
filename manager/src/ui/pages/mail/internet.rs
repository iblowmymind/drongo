//! Internet mail: whether users may link accounts, those that are linked,
//! and what is wrong with them.

use crate::fleet::Allowed;
use crate::model::InternetMail;
use crate::saved::Tab;
use crate::ui::entries::{self, Takes};
use crate::ui::grid::{Col, Grid};
use crate::ui::kit::{self, Fetch, Here};
use crate::ui::{frame, style, widgets};
use drongo::mail::internet::provider;
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// An account as it is typed in.
#[derive(Default)]
struct Link {
    mailbox: String,
    address: String,
    login: String,
    password: String,
    read: String,
    send: String,
    days: u32,
}

impl Link {
    /// The servers can stay empty for a provider that is known.
    fn complete(&self) -> bool {
        let typed = |s: &str| !s.trim().is_empty();
        typed(&self.mailbox) && typed(&self.address) && !self.password.is_empty() && (provider(self.address.trim()).is_some() || (typed(&self.read) && typed(&self.send)))
    }
}

#[derive(Default)]
pub struct State {
    mail: Fetch<InternetMail>,
    stale: bool,
    selected: Option<String>,
    linking: Option<Link>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let allowed = here.allowed("mail.internet");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.mail.expire();
        st.stale = false;
    }
    st.mail.keep_fresh(here.conn, "mail.internet", json!({}), Duration::from_secs(5));
    let Some(mail) = st.mail.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.mail.show(ui);
        });
        return;
    };
    here.status.push(t!("mail-internet-status", count = mail.accounts.len()));
    here.status.push(t!("mail-internet-waiting", count = mail.waiting));
    let selected = mail.accounts.iter().position(|a| Some(&a.mailbox) == st.selected.as_ref());
    frame::bar(ui, |ui| {
        let r = kit::switch(ui, mail.allowed, here.may("mail.internet.allow"));
        if r.clicked() {
            let done = if mail.allowed { t!("mail-internet-turned-off") } else { t!("mail-internet-turned-on") };
            here.change(done, "mail.internet.allow", json!({"allowed": !mail.allowed}));
            st.stale = true;
        }
        ui.label(t!("mail-internet-allow"));
        frame::right(ui, |ui| {
            if here.button_when(ui, mail.allowed, "mail.internet.link", &t!("mail-internet-link-button")) {
                st.linking = Some(Link::default());
            }
            let pressed = here.button_when(ui, selected.is_some(), "mail.internet.unlink", &t!("mail-internet-unlink-button"));
            if let Some(a) = selected.and_then(|i| mail.accounts.get(i)).filter(|_| pressed) {
                let text = t!("mail-internet-unlink-text", address = a.address.as_str(), name = a.mailbox.as_str());
                here.confirm(&t!("mail-internet-unlink-title"), text, &t!("mail-internet-unlink"), true, t!("mail-internet-unlinked", address = a.address.as_str()), vec![("mail.internet.unlink", json!({"mailbox": a.mailbox}))]);
                st.stale = true;
            }
        });
    });
    let columns = [
        Col::new(t!("mail-mailbox-header"), 220.),
        Col::new(t!("mail-internet-address-header"), 220.),
        Col::new(t!("mail-internet-read-header"), 170.),
        Col::new(t!("mail-internet-send-header"), 170.),
        Col::new(t!("mail-internet-checked-header"), 90.).right(),
        Col::rest(t!("mail-status-header")),
    ];
    let clicked = Grid::new("internet-accounts", &columns).selected(selected).show(ui, mail.accounts.len(), |r, c, ui| {
        let Some(a) = mail.accounts.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, a.mailbox.as_str()))),
            1 => drop(ui.label(a.address.as_str())),
            2 => drop(ui.label(a.read.as_str())),
            3 => drop(ui.label(a.send.as_str())),
            4 => {
                if let Some(t) = a.checked {
                    ui.label(kit::when(t)).on_hover_text(kit::stamp(t));
                }
            }
            _ => match &a.failure {
                Some(why) => drop(ui.add(egui::Label::new(egui::RichText::new(why).color(style::error(ui.visuals()))).truncate()).on_hover_text(why)),
                None if a.checked.is_some() => drop(ui.label(t!("mail-internet-fine"))),
                None => {}
            },
        }
    });
    if let Some(a) = clicked.row.and_then(|r| mail.accounts.get(r)) {
        st.selected = Some(a.mailbox.clone());
    }
    link_dialog(ui.ctx(), here, st);
}

fn link_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(l) = &mut st.linking else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("mail-internet-link-title"), &mut open).show(ctx, |ui| {
        let known = provider(l.address.trim());
        let (read, send) = known.map(|p| (p.read.to_string(), p.send.to_string())).unwrap_or_default();
        let address = l.address.trim().to_string();
        widgets::form(ui, "internet-link", |ui| {
            widgets::row(ui, &t!("mail-user-label"), |ui| entries::field(ui, here, &mut l.mailbox, 260., Takes::One(Tab::Users)));
            let text = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| widgets::row(ui, label, |ui| ui.add(widgets::text_edit(text).hint_text(hint).desired_width(260.)));
            text(ui, &t!("mail-internet-address-label"), &mut l.address, "");
            text(ui, &t!("mail-internet-login-label"), &mut l.login, &address);
            widgets::row(ui, &t!("mail-internet-password-label"), |ui| ui.add(widgets::text_edit(&mut l.password).password(true).desired_width(260.)));
            text(ui, &t!("mail-internet-read-label"), &mut l.read, &read);
            text(ui, &t!("mail-internet-send-label"), &mut l.send, &send);
            widgets::row(ui, &t!("mail-internet-days-label"), |ui| ui.add(egui::DragValue::new(&mut l.days).range(0..=drongo::mail::internet::MAX_DAYS)));
        });
        match widgets::dialog_buttons(ui, &t!("mail-internet-link"), l.complete(), false) {
            Some(true) => {
                here.change(
                    t!("mail-internet-linked", address = l.address.trim()),
                    "mail.internet.link",
                    json!({"mailbox": l.mailbox.trim(), "address": l.address.trim(), "login": l.login.trim(), "password": l.password, "read": l.read.trim(), "send": l.send.trim(), "days": l.days}),
                );
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.linking = None;
        st.stale = true;
    }
}
