//! The Services Executive, as at the server's terminal: one Executive
//! stays open while the manager runs, logged on and enabled under the
//! token's name, and every key typed here goes to it.  It echoes and
//! edits itself, so a command's questions, "?" help and passwords (shown
//! as stars) work as over Telnet.

use super::super::kit::Here;
use super::super::{style, widgets};
use crate::fleet::Purpose;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// How often an open Executive is asked for what it has shown.
const POLL: Duration = Duration::from_millis(200);
/// Lines kept to scroll back through.
const MAX_LINES: usize = 5000;

/// Commands worth a button, as the Executive spells them (its command
/// language, typed as they are, so not translated).
const COMMON: &[&str] = &["List Services", "Show Profile", "Show Network", "Show Time", "List Executives", "List Stations", "Show Server Log", "?"];

/// What the terminal shows: lines of text and where the next character
/// goes on the last one.  The Executive moves back with BACKSPACE to
/// erase, as on a real terminal.
#[derive(Debug)]
pub struct Screen {
    lines: Vec<String>,
    col: usize,
}

impl Default for Screen {
    fn default() -> Screen {
        Screen { lines: vec![String::new()], col: 0 }
    }
}

impl Screen {
    /// Show what the Executive sent.
    pub fn put(&mut self, text: &str) {
        for ch in text.chars() {
            match ch {
                '\n' => {
                    self.lines.push(String::new());
                    self.col = 0;
                }
                '\r' => self.col = 0,
                '\u{8}' => self.col = self.col.saturating_sub(1),
                // Tab stops every eight columns.
                '\t' => self.put(&" ".repeat(8 - self.col % 8)),
                c if c.is_control() => {}
                c => {
                    let line = self.lines.last_mut();
                    if let Some(line) = line {
                        let mut chars: Vec<char> = line.chars().collect();
                        match chars.get_mut(self.col) {
                            Some(at) => *at = c,
                            None => {
                                chars.resize(self.col, ' ');
                                chars.push(c);
                            }
                        }
                        *line = chars.into_iter().collect();
                    }
                    self.col += 1;
                }
            }
        }
        if self.lines.len() > MAX_LINES {
            self.lines.drain(..self.lines.len() - MAX_LINES);
        }
    }

    /// Everything shown, line by line, trailing blanks dropped.
    pub fn text(&self) -> String {
        self.lines.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n")
    }

    /// The line and column of the cursor.
    fn cursor(&self) -> (usize, usize) {
        (self.lines.len().saturating_sub(1), self.col)
    }
}

/// Keys held with Ctrl (not ⌘ on a Mac) that are control characters.
const CTRL_KEYS: &[(egui::Key, &str)] = &[(egui::Key::C, "\u{3}"), (egui::Key::W, "\u{17}"), (egui::Key::X, "\u{18}"), (egui::Key::U, "\u{18}"), (egui::Key::H, "\u{8}")];
/// Keys that are not text.
const KEYS: &[(egui::Key, &str)] = &[(egui::Key::Enter, "\r"), (egui::Key::Backspace, "\u{8}"), (egui::Key::Delete, "\u{8}"), (egui::Key::Escape, "\u{1b}")];

/// What a key typed in the window sends to the Executive, if anything.
pub fn key_bytes(key: egui::Key, m: egui::Modifiers) -> Option<&'static str> {
    let table = if m.ctrl && !m.mac_cmd { CTRL_KEYS } else { KEYS };
    table.iter().find(|(k, _)| *k == key).map(|(_, b)| *b)
}

/// Text pasted or typed: lines end with RETURN, and only what a terminal
/// could send is kept.
pub fn typed(text: &str) -> String {
    text.replace("\r\n", "\r").chars().map(|c| if c == '\n' { '\r' } else { c }).filter(|c| *c == '\r' || *c == '\t' || (c.is_ascii() && !c.is_ascii_control())).collect()
}

/// Where the open Executive stands.
#[derive(Debug, Default)]
enum Link {
    /// None open yet (or the last one ended and another was not asked
    /// for).
    #[default]
    Closed,
    /// `executive.open` asked, answer not in.
    Opening(u64),
    Open { id: u64, call: Option<u64>, last: Option<Instant> },
    /// It ended (Logoff, or the server stopped).
    Ended,
}

#[derive(Default)]
pub struct State {
    screen: Screen,
    link: Link,
    /// Keys typed while a call is out, sent with the next.
    keys: String,
}

impl State {
    fn ended(&mut self, why: Option<String>) {
        self.screen.put(match &why {
            Some(e) => format!("\n[{e}]\n"),
            None => format!("\n[{}]\n", t!("executive-ended")),
        }.as_str());
        self.link = Link::Ended;
    }

    /// Take answers in, and send keys or ask for output when nothing is
    /// out.
    fn talk(&mut self, here: &mut Here) {
        match self.link {
            Link::Closed => self.link = Link::Opening(here.conn.ask("executive.open", json!({}), Purpose::Query)),
            Link::Opening(call) => match here.conn.answer(call) {
                None => {}
                Some(Ok(v)) => {
                    let id = v.get("id").and_then(Value::as_u64);
                    self.screen.put(v.get("output").and_then(Value::as_str).unwrap_or(""));
                    match id {
                        Some(id) => self.link = Link::Open { id, call: None, last: Some(Instant::now()) },
                        None => self.ended(Some(t!("executive-not-opened"))),
                    }
                }
                Some(Err(e)) => self.ended(Some(e.to_string())),
            },
            Link::Open { id, call, last } => {
                if let Some(c) = call {
                    match here.conn.answer(c) {
                        None => return,
                        Some(Ok(v)) => {
                            self.screen.put(v.get("output").and_then(Value::as_str).unwrap_or(""));
                            if v.get("open").and_then(Value::as_bool) == Some(false) {
                                self.ended(None);
                                return;
                            }
                            self.link = Link::Open { id, call: None, last: Some(Instant::now()) };
                        }
                        Some(Err(e)) => {
                            self.ended(Some(e.to_string()));
                            return;
                        }
                    }
                }
                if !self.keys.is_empty() {
                    let keys = std::mem::take(&mut self.keys);
                    let ends_line = keys.contains('\r');
                    let c = here.conn.ask("executive.send", json!({"id": id, "keys": keys, "wait": 100}), Purpose::Query);
                    self.link = Link::Open { id, call: Some(c), last: None };
                    // A command may have changed what the other pages show.
                    if ends_line {
                        here.conn.refresh();
                    }
                } else if call.is_none() && last.is_none_or(|t| t.elapsed() >= POLL) {
                    let c = here.conn.ask("executive.read", json!({"id": id, "wait": 0}), Purpose::Query);
                    self.link = Link::Open { id, call: Some(c), last: None };
                }
            }
            Link::Ended => {}
        }
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let mut reopen = false;
    super::super::kit::header(ui, &t!("executive-title"), "", |ui| {
        if ui.button(t!("executive-copy-transcript")).clicked() {
            ui.ctx().copy_text(st.screen.text());
        }
        if ui.button(t!("executive-clear")).clicked() {
            st.screen = Screen::default();
        }
        reopen = matches!(st.link, Link::Ended) && ui.button(t!("executive-open-again")).clicked();
    });
    if !here.may("executive.open") {
        super::super::kit::unavailable(ui, super::super::kit::Subject::Executive, here.allowed("executive.open"));
        return;
    }
    if reopen {
        st.link = Link::Closed;
    }
    st.talk(here);
    let open = matches!(st.link, Link::Open { .. });
    ui.horizontal_wrapped(|ui| {
        for c in COMMON {
            if ui.add_enabled(open, egui::Button::new(*c).small()).on_hover_text(t!("executive-type-command", command = *c)).clicked() {
                st.keys.push_str(c);
                st.keys.push('\r');
            }
        }
    });
    ui.add_space(6.);
    terminal(ui, st, open);
    ui.ctx().request_repaint_after(POLL);
}

/// The terminal: the Executive's screen, taking keys while it has focus.
fn terminal(ui: &mut egui::Ui, st: &mut State, open: bool) {
    let id = ui.make_persistent_id("executive terminal");
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = if focused { ui.visuals().selection.stroke } else { style::field_stroke(ui.visuals()) };
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let frame = egui::Frame::new().fill(style::field_fill(ui.visuals())).stroke(stroke).corner_radius(style::RADIUS).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let h = ui.available_height() - 16.;
        egui::ScrollArea::both().stick_to_bottom(true).max_height(h).auto_shrink([false, false]).show(ui, |ui| {
            let text = st.screen.text();
            let r = ui.add(egui::Label::new(RichText::new(text).font(font.clone())).extend().selectable(true));
            if focused && open {
                let (line, col) = st.screen.cursor();
                let (w, h) = ui.fonts_mut(|f| (f.glyph_width(&font, ' '), f.row_height(&font)));
                let at = r.rect.left_top() + egui::vec2(w * col as f32, h * line as f32);
                let blink = (ui.input(|i| i.time) * 2.) as i64 % 2 == 0;
                if blink {
                    ui.painter().rect_filled(egui::Rect::from_min_size(at, egui::vec2(w, h)), 0., ui.visuals().text_color().gamma_multiply(0.7));
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        });
    });
    // The terminal takes focus as a widget does, so it must be one each
    // frame; sensing no clicks, it leaves the screen's text selectable.
    let _ = ui.interact(frame.response.rect, id, egui::Sense::focusable_noninteractive());
    if super::super::kit::clicked_in(ui, &frame.response) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    if !focused {
        if open {
            widgets::hint(ui, &t!("executive-click-to-type"));
        }
        return;
    }
    // Keep Tab, arrows and Escape for the Executive while it has focus.
    ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
    if !open {
        return;
    }
    let events = ui.input(|i| i.events.clone());
    for e in events {
        if let egui::Event::Text(t) | egui::Event::Paste(t) = &e {
            st.keys.push_str(&typed(t));
        } else if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
            st.keys.push_str(key_bytes(key, modifiers).unwrap_or(""));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The terminal drawn for one frame with `events`, as an open
    /// Executive.
    fn frame(ctx: &egui::Context, st: &mut State, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600., 400.))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| terminal(ui, st, true));
        out.textures_delta.clear();
    }

    #[test]
    fn a_click_on_the_terminal_lets_it_take_what_is_typed() {
        let ctx = egui::Context::default();
        let mut st = State::default();
        let at = egui::pos2(100., 100.);
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&ctx, &mut st, vec![]);
        frame(&ctx, &mut st, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut st, vec![button(true)]);
        frame(&ctx, &mut st, vec![button(false)]);
        frame(&ctx, &mut st, vec![]);
        frame(&ctx, &mut st, vec![egui::Event::Text("list services".into()), egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
        assert_eq!(st.keys, "list services\r");
    }

    #[test]
    fn the_executives_backspaces_erase_what_it_echoed() {
        let mut s = Screen::default();
        s.put("Enter choice number:  1");
        s.put("\u{8} \u{8}2\nStarting EXEC ... done.\n!");
        assert_eq!(s.text(), "Enter choice number:  2\nStarting EXEC ... done.\n!");
        assert_eq!(s.cursor(), (2, 1));
    }

    #[test]
    fn a_return_goes_to_the_start_of_the_line_tabs_stop_every_eight_and_bells_show_nothing() {
        let mut s = Screen::default();
        s.put("abc\rX\u{7}\n   1   COURIER\t-- Courier");
        assert_eq!(s.text(), "Xbc\n   1   COURIER  -- Courier");
        s.put("\nEXEC\t--");
        assert_eq!(s.text().lines().last(), Some("EXEC    --"));
    }

    #[test]
    fn keys_reach_the_executive_as_a_terminal_sends_them() {
        let none = egui::Modifiers::NONE;
        let ctrl = egui::Modifiers { ctrl: true, ..egui::Modifiers::NONE };
        assert_eq!(key_bytes(egui::Key::Enter, none), Some("\r"));
        assert_eq!(key_bytes(egui::Key::Backspace, none), Some("\u{8}"));
        assert_eq!(key_bytes(egui::Key::C, ctrl), Some("\u{3}"), "Ctrl-C cancels a command");
        assert_eq!(key_bytes(egui::Key::A, none), None, "letters come as text");
        assert_eq!(typed("list services\nshow time\r\n"), "list services\rshow time\r");
        assert_eq!(typed("é\u{1}x"), "x");
    }
}
