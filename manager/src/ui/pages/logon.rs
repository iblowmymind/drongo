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
            let ready = !st.name.trim().is_empty() && !st.password.is_empty();
            // Enter takes the focus from the field it is typed in.
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter)) && (name.lost_focus() || password.lost_focus());
            if !waiting && ui.memory(|m| m.focused().is_none()) {
                if st.name.is_empty() { name.request_focus() } else { password.request_focus() }
            }
            ui.add_space(14.);
            let pressed = ui.horizontal(|ui| ui.add_enabled(ready, widgets::primary_button(ui, &t!("logon-button"), false)).clicked()).inner;
            sent = ready && (pressed || entered);
        });
        if let LogOn::Refused(why) = &state {
            ui.add_space(10.);
            ui.colored_label(style::error(ui.visuals()), why);
        }
    });
    if !sent {
        return None;
    }
    conn.log_on(st.name.trim(), &std::mem::take(&mut st.password));
    Some(st.name.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Endpoint;
    use std::time::Duration;

    /// Rule: whoever comes to the log on can type at once, and Enter sends
    /// it from either field.
    #[test]
    fn the_first_empty_field_takes_the_typing_and_enter_goes_on_or_sends() {
        let ctx = egui::Context::default();
        let conn = Connection::open("A".into(), Endpoint::new("127.0.0.1:1"), Duration::from_secs(60), std::sync::Arc::new(|| {}));
        let mut st = State::default();
        let frame = |st: &mut State, events: Vec<egui::Event>| {
            let mut sent = None;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.));
            ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| sent = show(ui, &conn, st)).textures_delta.clear();
            sent
        };
        let enter = || vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
        let text = |t: &str| vec![egui::Event::Text(t.into())];
        frame(&mut st, vec![]);
        frame(&mut st, text("Alice Ames"));
        assert_eq!(frame(&mut st, enter()), None);
        assert_eq!(st.name, "Alice Ames");
        frame(&mut st, text("secret"));
        assert_eq!(st.password, "secret");
        assert_eq!(frame(&mut st, enter()), Some("Alice Ames".into()));
        assert_eq!(st.password, "", "the password is not kept");
    }
}
