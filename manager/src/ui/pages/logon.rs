//! The log on, in place of a server's pages while nobody is logged on to
//! it.  A server that is not set up yet has printed a user and password
//! for it on its console.

use super::super::{style, widgets};
use crate::fleet::{Connection, Link, LogOn};
use eframe::egui;

#[derive(Default)]
pub struct State {
    name: String,
    password: String,
    /// The field to type in first has had the focus.
    placed: bool,
}

impl State {
    /// For whoever logged on last.
    pub fn of(name: String) -> State {
        State { name, ..State::default() }
    }
}

const WIDTH: f32 = 340.;

/// The name typed, when it is sent.
pub fn show(ui: &mut egui::Ui, conn: &Connection, st: &mut State) -> Option<String> {
    let state = conn.log_on_state();
    let waiting = state == LogOn::Waiting;
    let mut sent = false;
    let room = ui.available_rect_before_wrap();
    let at = egui::Rect::from_min_size(egui::pos2(room.center().x - WIDTH / 2., room.top() + room.height() * 0.28), egui::vec2(WIDTH, room.height() * 0.72));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
        ui.label(widgets::strong(ui, conn.name().unwrap_or_else(|| conn.label.clone())).heading());
        ui.add_space(12.);
        if conn.link() == Link::LoggedOff(String::new()) {
            ui.label(t!("logon-not-set-up"));
            ui.add_space(12.);
        }
        let width = ui.available_width();
        ui.add_enabled_ui(!waiting, |ui| {
            ui.label(t!("logon-name"));
            let name = ui.add(widgets::text_edit(&mut st.name).desired_width(width));
            ui.add_space(8.);
            ui.label(t!("logon-password"));
            let password = ui.add(widgets::text_edit(&mut st.password).password(true).desired_width(width));
            if !std::mem::replace(&mut st.placed, true) {
                if st.name.is_empty() { name.request_focus() } else { password.request_focus() }
            }
            let ready = !st.name.trim().is_empty() && !st.password.is_empty();
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if entered && name.lost_focus() && !ready {
                password.request_focus();
            }
            ui.add_space(14.);
            let pressed = ui.add_enabled(ready, widgets::primary_button(ui, &t!("logon-button"), false)).clicked();
            sent = ready && (pressed || entered && (name.lost_focus() || password.lost_focus()));
        });
        if let LogOn::Refused(why) = &state {
            ui.add_space(10.);
            ui.colored_label(style::error(ui.visuals()), why);
        }
    });
    if !sent {
        return None;
    }
    st.placed = false;
    conn.log_on(st.name.trim(), &std::mem::take(&mut st.password));
    Some(st.name.trim().to_string())
}
