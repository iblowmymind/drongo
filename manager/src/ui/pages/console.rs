//! The API Console: any method on any server, with the parameters typed
//! as JSON, and the answer shown as the server sent it.  For what no page
//! covers yet, and for scripting by hand.

use super::super::grid::{Col, Grid};
use super::super::{frame, kit, style, widgets, Managed};
use crate::model::{MethodInfo, Scope};
use eframe::egui::{self, RichText};
use serde_json::Value;
use crate::host::Instant;

/// The calls kept to make again.
const RECENT: usize = 50;

struct Call {
    time: i64,
    server: String,
    method: String,
    params: String,
}

struct Waiting {
    server: String,
    id: u64,
    since: Instant,
}

#[derive(Default)]
pub struct State {
    /// The server's label.
    server: String,
    method: String,
    params: String,
    filter: String,
    waiting: Option<Waiting>,
    answer: Option<Result<String, String>>,
    /// How long the answer took, in milliseconds.
    took: u128,
    recent: Vec<Call>,
}

pub fn show(ui: &mut egui::Ui, servers: &mut [Managed], g: &mut super::Global) {
    let s = &mut g.console;
    frame::title(ui, &t!("page-names-console"), |_| {});
    let line = style::line(ui.visuals());
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), line);
    if !servers.iter().any(|m| m.conn.label == s.server) {
        let Some(m) = servers.first() else { return };
        s.server.clone_from(&m.conn.label);
    }
    if let Some(w) = &s.waiting {
        if let Some(r) = servers.iter().find(|m| m.conn.label == w.server).and_then(|m| m.conn.answer(w.id)) {
            s.answer = Some(r.map(|v| serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string()));
            s.took = w.since.elapsed().as_millis();
            s.waiting = None;
        }
    }
    let methods = servers.iter().find(|m| m.conn.label == s.server).and_then(|m| m.conn.methods()).unwrap_or_default();
    frame::pane(ui, frame::At::Left, "console-methods", 330., |ui| method_list(ui, s, &methods));
    let names: Vec<_> = servers.iter().map(|m| (m.conn.label.clone(), m.conn.name().unwrap_or_else(|| m.conn.label.clone()))).collect();
    let info = methods.iter().find(|m| m.name == s.method);
    let params: Result<Value, String> = if s.params.trim().is_empty() { Ok(Value::Object(Default::default())) } else { serde_json::from_str(&s.params).map_err(|e| e.to_string()) };
    let mut call = false;
    frame::bar(ui, |ui| {
        frame::choice(ui, "console-server", 220., &mut s.server, &names);
        ui.label(RichText::new(&s.method).monospace());
        if let Some(m) = info.filter(|m| m.scope > Scope::Read) {
            ui.label(RichText::new(m.scope.name()).color(style::warn(ui.visuals())));
        }
        frame::right(ui, |ui| {
            let can = params.is_ok() && !s.method.is_empty() && s.waiting.is_none();
            call = ui.add_enabled(can, egui::Button::new(t!("api-console-call-button"))).clicked();
            if s.waiting.is_some() {
                ui.spinner();
            }
        });
    });
    if let (true, Ok(p), Some(m)) = (call, params.clone(), servers.iter_mut().find(|m| m.conn.label == s.server)) {
        let reads = info.is_some_and(|i| i.scope == Scope::Read);
        let id = if reads { m.conn.ask(&s.method, p) } else { m.conn.change(t!("api-console-called", method = &s.method), &s.method, p) };
        s.waiting = Some(Waiting { server: s.server.clone(), id, since: Instant::now() });
        s.recent.insert(0, Call { time: crate::fleet::now_unix(), server: s.server.clone(), method: s.method.clone(), params: s.params.clone() });
        s.recent.truncate(RECENT);
    }
    if !s.recent.is_empty() {
        frame::pane(ui, frame::At::Bottom, "console-recent", 150., |ui| recent(ui, s, &names));
    }
    frame::band(ui, &t!("api-console-parameters"), |ui| {
        if let Some(m) = info {
            ui.add(egui::Label::new(RichText::new(&m.summary).color(style::secondary(ui.visuals()))).truncate()).on_hover_text(&m.summary);
        }
    });
    frame::padded(ui, |ui| {
        ui.add(egui::TextEdit::multiline(&mut s.params).font(egui::TextStyle::Monospace).desired_rows(5).desired_width(f32::INFINITY));
        if let Err(e) = &params {
            widgets::warning(ui, &t!("api-console-not-json", error = e));
        }
    });
    frame::band(ui, &t!("api-console-answer"), |ui| {
        if s.answer.is_some() {
            widgets::quiet(ui, t!("api-console-took", ms = s.took.to_string()));
        }
        frame::right(ui, |ui| {
            let text = s.answer.as_ref().and_then(|a| a.as_ref().ok());
            if ui.add_enabled(text.is_some(), egui::Button::new(t!("api-console-copy"))).clicked() {
                ui.ctx().copy_text(text.cloned().unwrap_or_default());
            }
        });
    });
    match &s.answer {
        None => {}
        Some(Ok(text)) => super::rbs::report(ui, "console-answer", text),
        Some(Err(e)) => frame::padded(ui, |ui| widgets::warning(ui, e)),
    }
}

fn method_list(ui: &mut egui::Ui, s: &mut State, methods: &[MethodInfo]) {
    frame::bar(ui, |ui| {
        let width = ui.available_width();
        kit::filter(ui, &mut s.filter, &t!("api-console-col-method"), width);
    });
    let rows: Vec<&MethodInfo> = methods.iter().filter(|m| kit::matches(&s.filter, &m.name) || kit::matches(&s.filter, &m.summary)).collect();
    let selected = rows.iter().position(|m| m.name == s.method);
    let columns = [Col::rest(t!("api-console-col-method")), Col::new(t!("api-console-col-scope"), 74.)];
    let clicked = Grid::new("console-methods", &columns).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(m) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(RichText::new(&m.name).monospace()).on_hover_text(&m.summary)),
            _ if m.scope == Scope::Read => drop(widgets::quiet(ui, m.scope.name())),
            _ => drop(ui.label(m.scope.name())),
        }
    });
    if let Some(m) = clicked.row.and_then(|r| rows.get(r)) {
        s.method.clone_from(&m.name);
        s.params = template(&m.summary);
    }
}

/// The calls made, the last first; one clicked is filled in again.
fn recent(ui: &mut egui::Ui, s: &mut State, names: &[(String, String)]) {
    frame::band(ui, &t!("api-console-recent"), |_| {});
    let columns = [Col::new(t!("api-console-col-time"), 80.), Col::new(t!("api-console-col-server"), 210.), Col::new(t!("api-console-col-method"), 200.), Col::rest(t!("api-console-parameters"))];
    let clicked = Grid::new("console-recent", &columns).show(ui, s.recent.len(), |r, c, ui| {
        let Some(x) = s.recent.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::clock(x.time))),
            1 => drop(ui.label(names.iter().find(|(l, _)| *l == x.server).map_or(&x.server, |(_, n)| n))),
            2 => drop(ui.label(RichText::new(&x.method).monospace())),
            _ => drop(ui.label(RichText::new(x.params.split_whitespace().collect::<Vec<_>>().join(" ")).monospace())),
        }
    });
    if let Some(x) = clicked.row.and_then(|r| s.recent.get(r)) {
        s.server.clone_from(&x.server);
        s.method.clone_from(&x.method);
        s.params.clone_from(&x.params);
    }
}

/// A starting point for a method's parameters, from the `{a, b?}` its
/// summary lists.
fn template(summary: &str) -> String {
    let Some(inner) = summary.split_once('{').and_then(|(_, r)| r.split_once('}')).map(|(i, _)| i) else { return "{}".into() };
    let fields: Vec<String> = inner.split(',').map(str::trim).filter(|f| !f.is_empty() && !f.contains(['|', ':'])).filter(|f| !f.ends_with('?')).map(|f| format!("  \"{f}\": \"\"")).collect();
    if fields.is_empty() { "{}".into() } else { format!("{{\n{}\n}}", fields.join(",\n")) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_template_lists_the_required_parameters() {
        assert_eq!(super::template("Add a drawer {volume, name, owner, pageLimit?}."), "{\n  \"volume\": \"\",\n  \"name\": \"\",\n  \"owner\": \"\"\n}");
        assert_eq!(super::template("Every service."), "{}");
    }
}
