//! The API Console: any method on any server, with the parameters typed
//! as JSON, and the answer shown as the server sent it.  For what no page
//! covers yet, and for scripting by hand.

use super::super::kit::{self, Side};
use super::super::{style, widgets, Managed};
use crate::model::Scope;
use eframe::egui::{self, RichText};
use serde_json::Value;

#[derive(Default)]
pub struct State {
    server: usize,
    method: String,
    params: String,
    filter: String,
    waiting: Option<(String, u64)>,
    answer: Option<Result<String, String>>,
    history: Vec<(String, String, String)>,
}

pub fn show(ui: &mut egui::Ui, servers: &mut [Managed], g: &mut super::Global) {
    let s = &mut g.console;
    kit::header(ui, &t!("console-title"), "", |_| {});
    if servers.is_empty() {
        widgets::hint(ui, &t!("console-no-servers"));
        return;
    }
    s.server = s.server.min(servers.len() - 1);
    if let Some((label, id)) = &s.waiting {
        if let Some(m) = servers.iter().find(|m| &m.conn.label == label) {
            if let Some(r) = m.conn.answer(*id) {
                s.answer = Some(r.map(|v| serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string()));
                s.waiting = None;
            }
        }
    }
    // The method list fills the page's height: the split gives its sides
    // no height of their own, so the list measures down to the page's foot.
    let foot = ui.max_rect().bottom();
    kit::split(ui, 0.34, |ui, side| match side {
        Side::Left => {
            widgets::card(ui, &t!("console-methods"), |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("console-server").selected_text(servers.get(s.server).map_or("", |m| m.conn.label.as_str())).show_ui(ui, |ui| {
                        for (i, m) in servers.iter().enumerate() {
                            ui.selectable_value(&mut s.server, i, &m.conn.label);
                        }
                    });
                    kit::filter(ui, &mut s.filter, &t!("console-filter"), 140.);
                });
                ui.add_space(4.);
                let methods = servers.get(s.server).and_then(|m| m.conn.methods()).unwrap_or_default();
                egui::ScrollArea::vertical().max_height((foot - ui.cursor().top() - 2. * style::PAD).max(120.)).auto_shrink([false, false]).show(ui, |ui| {
                    for m in methods.iter().filter(|m| kit::matches(&s.filter, &format!("{} {}", m.name, m.summary))) {
                        let sel = s.method == m.name;
                        let r = ui.add(egui::Button::selectable(sel, RichText::new(&m.name).monospace()).min_size(egui::vec2(ui.available_width(), 22.)));
                        let r = r.on_hover_text(t!("console-method-hover", summary = &m.summary, scope = m.scope.name()));
                        if r.clicked() {
                            s.method = m.name.clone();
                            s.params = template(&m.summary);
                        }
                    }
                });
            });
        }
        Side::Right => {
            let methods = servers.get(s.server).and_then(|m| m.conn.methods()).unwrap_or_default();
            let info = methods.iter().find(|m| m.name == s.method).cloned();
            widgets::card(ui, &t!("console-call"), |ui| {
                widgets::form(ui, "console-call", |ui| {
                    widgets::row(ui, &t!("console-method"), |ui| ui.add(widgets::text_edit(&mut s.method).font(egui::TextStyle::Monospace).desired_width(320.)));
                });
                if let Some(m) = &info {
                    widgets::hint(ui, &t!("console-method-summary", summary = &m.summary, scope = m.scope.name()));
                    if m.scope > Scope::Read {
                        ui.label(RichText::new(t!("console-changes-server")).color(style::warn(ui.visuals())));
                    }
                }
                ui.add_space(4.);
                widgets::quiet(ui, t!("console-parameters"));
                ui.add(egui::TextEdit::multiline(&mut s.params).font(egui::TextStyle::Monospace).desired_rows(6).desired_width(f32::INFINITY));
                let parsed: Result<Value, String> = if s.params.trim().is_empty() { Ok(Value::Object(Default::default())) } else { serde_json::from_str(&s.params).map_err(|e| e.to_string()) };
                if let Err(e) = &parsed {
                    widgets::warning(ui, &t!("console-not-json", error = e));
                }
                ui.horizontal(|ui| {
                    let can = parsed.is_ok() && !s.method.trim().is_empty() && s.waiting.is_none();
                    if ui.add_enabled(can, widgets::primary_button(ui, &t!("console-call-button"), false)).clicked() {
                        if let (Ok(p), Some(m)) = (parsed.clone(), servers.get_mut(s.server)) {
                            let changes = info.as_ref().is_none_or(|i| i.scope > Scope::Read);
                            let id = if changes { m.conn.change(t!("console-called", method = s.method.trim()), s.method.trim(), p) } else { m.conn.ask(s.method.trim(), p) };
                            s.waiting = Some((m.conn.label.clone(), id));
                            s.history.push((m.conn.label.clone(), s.method.trim().to_string(), s.params.clone()));
                        }
                    }
                    if s.waiting.is_some() {
                        ui.spinner();
                    }
                });
            });
            widgets::card(ui, &t!("console-answer"), |ui| match &s.answer {
                None => {}
                Some(Ok(text)) => {
                    if ui.small_button(t!("console-copy")).clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                    egui::ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(text).monospace()).selectable(true));
                    });
                }
                Some(Err(e)) => widgets::warning(ui, e),
            });
            if !s.history.is_empty() {
                widgets::card(ui, &t!("console-recent"), |ui| {
                    let mut again = None;
                    for (i, (srv, m, p)) in s.history.iter().enumerate().rev().take(8) {
                        if ui.link(t!("console-recent-call", server = srv, method = m, params = p.replace('\n', " "))).clicked() {
                            again = Some(i);
                        }
                    }
                    if let Some((_, m, p)) = again.and_then(|i| s.history.get(i)).cloned() {
                        s.method = m;
                        s.params = p;
                    }
                });
            }
        }
    });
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
