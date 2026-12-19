//! The Services Executive, through the management API: type commands as
//! at the server's console and see what it shows.  Each command runs in
//! a fresh, enabled Executive under the token's name.

use super::super::kit::{self, Here};
use super::super::{style, widgets};
use crate::fleet::Purpose;
use eframe::egui::{self, RichText};
use serde_json::json;

#[derive(Default)]
pub struct State {
    input: String,
    transcript: String,
    waiting: Option<u64>,
    history: Vec<String>,
    back: usize,
}

/// Commands worth a button, as the Executive spells them.
const COMMON: &[&str] = &["List Services", "Show Profile", "Show Network", "Show Time", "List Executives", "List Stations", "Show Server Log", "List Software Options", "?"];

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if let Some(id) = st.waiting {
        if let Some(r) = here.conn.answer(id) {
            st.waiting = None;
            match r {
                Ok(v) => st.transcript.push_str(v.get("output").and_then(|o| o.as_str()).unwrap_or("")),
                Err(e) => st.transcript.push_str(&format!("\n[{e}]\n")),
            }
            st.transcript.push('\n');
            // Keep the transcript bounded.
            if st.transcript.len() > 512 * 1024 {
                let cut = st.transcript.len() - 256 * 1024;
                let cut = (cut..st.transcript.len()).find(|i| st.transcript.is_char_boundary(*i)).unwrap_or(0);
                st.transcript.drain(..cut);
            }
        }
    }
    kit::header(ui, "Executive", "Drongo Services Executive", |ui| {
        if ui.button("Clear").clicked() {
            st.transcript.clear();
        }
        if ui.button("Copy Transcript").clicked() {
            ui.ctx().copy_text(st.transcript.clone());
        }
    });
    let may = here.may("executive.run");
    if !may {
        kit::unavailable(ui, "the Executive", here.allowed("executive.run"));
        widgets::hint(ui, "You can also reach it with drongo-executive host:port, or telnet to the server's Executive Address.");
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for c in COMMON {
            if ui.small_button(*c).clicked() {
                st.input = (*c).to_string();
            }
        }
    });
    ui.add_space(6.);
    let h = ui.available_height() - 44.;
    egui::Frame::new().fill(style::field_fill(ui.visuals())).stroke(style::field_stroke(ui.visuals())).corner_radius(style::RADIUS).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().stick_to_bottom(true).max_height(h).auto_shrink([false, false]).show(ui, |ui| {
            let text = if st.transcript.is_empty() { "Type a command below. Each runs as an enabled Executive (Admin scope), as you would after Logon and Enable.".to_string() } else { st.transcript.clone() };
            ui.add(egui::Label::new(RichText::new(text).monospace()).selectable(true));
        });
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(">").monospace());
        let r = ui.add(widgets::text_edit(&mut st.input).font(egui::TextStyle::Monospace).desired_width(ui.available_width() - 90.).hint_text("Show Status"));
        let (enter, up, down) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        if r.has_focus() && up && st.back < st.history.len() {
            st.back += 1;
            st.input = st.history.get(st.history.len() - st.back).cloned().unwrap_or_default();
        }
        if r.has_focus() && down && st.back > 0 {
            st.back -= 1;
            st.input = if st.back == 0 { String::new() } else { st.history.get(st.history.len() - st.back).cloned().unwrap_or_default() };
        }
        let send = ui.add_enabled(st.waiting.is_none() && !st.input.trim().is_empty(), egui::Button::new("Run")).clicked() || (r.lost_focus() && enter);
        if send && st.waiting.is_none() && !st.input.trim().is_empty() {
            let cmd = st.input.trim().to_string();
            // Commands that change things are changes: they show in Activity.
            st.waiting = Some(here.conn.ask("executive.run", json!({"input": format!("{cmd}\n")}), Purpose::Change));
            st.history.push(cmd);
            st.back = 0;
            st.input.clear();
            r.request_focus();
        }
        if st.waiting.is_some() {
            ui.spinner();
        }
    });
}
