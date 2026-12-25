//! Writing a message: to whom, the subject and the text, on the sheet a
//! letter is read on.

use super::files::question;
use super::mail::SHEET;
use super::Here;
use crate::link::Ask;
use crate::model::{Attachment, Letter, Me};
use drongo_manager::ui::icons::Icon;
use drongo_manager::ui::{frame, kit, style, widgets};
use eframe::egui::{self, Key, Modifiers, Sense};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Reply,
    ReplyAll,
    Forward,
}

/// The two fields of names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    To,
    Copies,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Words {
    to: String,
    copies: String,
    subject: String,
    text: String,
}

#[derive(Default)]
pub struct Compose {
    words: Words,
    /// As it was before anything was typed.
    began: Words,
    /// The letter sent on, and those of its files that go with it.
    forwarded: Option<(u32, Vec<Attachment>)>,
    sent: Ask<Value>,
    names: Names,
    leaving: bool,
    /// The first field has had the caret.
    begun: bool,
}

/// The names offered while one is typed.
#[derive(Default)]
struct Names {
    field: Option<Field>,
    asked: String,
    found: Ask<Vec<String>>,
    on: usize,
}

/// Whether anyone but the sender and this person has the letter too.
pub fn others(me: &Me, l: &Letter) -> bool {
    !copied(me, l).is_empty()
}

fn answered(l: &Letter) -> Vec<String> {
    if l.reply_to.is_empty() { vec![l.summary.from.clone()] } else { l.reply_to.clone() }
}

/// Who else an answer to all goes to.
fn copied(me: &Me, l: &Letter) -> Vec<String> {
    let mut to = answered(l);
    to.push(me.full());
    let mut all: Vec<String> = Vec::new();
    for name in l.to.iter().chain(&l.copies) {
        if !to.iter().chain(&all).any(|n| n.eq_ignore_ascii_case(name)) {
            all.push(name.clone());
        }
    }
    all
}

fn joined(me: &Me, names: &[String]) -> String {
    names.iter().map(|n| me.familiar(n)).collect::<Vec<_>>().join(", ")
}

/// `subject` with `mark` before it, once.
fn marked(mark: &str, subject: &str) -> String {
    let has = subject.get(..mark.len()).is_some_and(|s| s.eq_ignore_ascii_case(mark));
    if has { subject.to_string() } else { format!("{mark} {subject}").trim_end().to_string() }
}

fn names(field: &str) -> Vec<&str> {
    field.split([',', ';', '\n']).map(str::trim).filter(|n| !n.is_empty()).collect()
}

/// `field` with the name being typed at its end replaced by `name`.
fn completed(field: &str, name: &str) -> String {
    let before = field.rfind([',', ';']).and_then(|at| field.get(..=at));
    before.map_or_else(|| format!("{name}, "), |b| format!("{b} {name}, "))
}

/// The name being typed at the end of `field`.
fn typing(field: &str) -> &str {
    field.rsplit([',', ';']).next().unwrap_or_default().trim()
}

impl Compose {
    pub fn from(me: &Me, l: &Letter, kind: Kind) -> Compose {
        let subject = &l.summary.subject;
        let words = match kind {
            Kind::Reply | Kind::ReplyAll => Words {
                to: joined(me, &answered(l)),
                copies: if kind == Kind::ReplyAll { joined(me, &copied(me, l)) } else { String::new() },
                subject: marked("Re:", subject),
                text: String::new(),
            },
            Kind::Forward => {
                let mut head = format!("\n\n----- {} -----\n{}: {}\n{}: {}\n{}: {}\n", t!("mail-forwarded"), t!("mail-date"), kit::stamp(l.summary.posted), t!("mail-from"), l.summary.from, t!("mail-to"), l.to.join(", "));
                if !l.copies.is_empty() {
                    head.push_str(&format!("{}: {}\n", t!("mail-copies"), l.copies.join(", ")));
                }
                Words { subject: marked("Fwd:", subject), text: format!("{head}{}: {subject}\n\n{}", t!("mail-subject"), l.note), ..Words::default() }
            }
        };
        let files: Vec<Attachment> = l.attachments.iter().filter(|a| kind == Kind::Forward && a.name.is_some()).cloned().collect();
        let forwarded = (!files.is_empty()).then_some((l.summary.index, files));
        Compose { began: words.clone(), words, forwarded, ..Compose::default() }
    }

    /// What the list says of it.
    pub fn subject(&self) -> &str {
        if self.words.subject.trim().is_empty() { &self.words.to } else { &self.words.subject }
    }

    fn call(&self) -> Value {
        let forwarded = self.forwarded.as_ref().filter(|(_, files)| !files.is_empty());
        let forwarded = forwarded.map(|(index, files)| json!({"index": index, "parts": files.iter().map(|f| f.part).collect::<Vec<_>>()}));
        json!({"to": names(&self.words.to), "copies": names(&self.words.copies), "subject": self.words.subject.trim(), "note": self.words.text.trim_end(), "forwarded": forwarded})
    }
}

/// Draw the message being written; true when it is sent or given up.
pub fn show(ui: &mut egui::Ui, here: &mut Here, c: &mut Compose, phone: bool) -> bool {
    if c.sent.poll(here.link) {
        match c.sent.problem() {
            None => {
                here.done(t!("mail-sent"));
                here.feeds.inbox.expire();
                return true;
            }
            Some(p) => here.failed(p.words()),
        }
    }
    let mut send = false;
    let mut leave = false;
    let ready = !c.sent.waiting() && !names(&c.words.to).is_empty();
    let row = |ui: &mut egui::Ui| {
        if phone && widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked() {
            leave = true;
        }
        frame::right(ui, |ui| {
            send = ui.add_enabled(ready, widgets::primary_button(ui, &t!("mail-send"), false)).clicked();
            if !phone && ui.button(t!("mail-discard")).clicked() {
                leave = true;
            }
        });
    };
    if phone {
        frame::bar(ui, row);
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0., style::page_fill(ui.visuals()));
    } else {
        frame::band(ui, "", row);
    }
    ui.spacing_mut().item_spacing.y = 0.;
    egui::ScrollArea::vertical().id_salt("compose").auto_shrink(false).show(ui, |ui| {
        if phone {
            egui::Frame::new().inner_margin(14.).show(ui, |ui| form(ui, here, c));
            // The keyboard stands over this much.
            ui.add_space(320.);
            return;
        }
        ui.add_space(26.);
        ui.vertical_centered(|ui| {
            let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: egui::Color32::from_black_alpha(76) };
            let wide = SHEET.min(ui.available_width() - 40.);
            egui::Frame::new().fill(style::page_fill(ui.visuals())).shadow(shadow).inner_margin(30.).show(ui, |ui| {
                ui.set_width(wide - 60.);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| form(ui, here, c));
            });
        });
        ui.add_space(26.);
    });
    if send {
        c.names = Names::default();
        c.sent.method(here.link, "mail.send", c.call());
    }
    if leave {
        if c.words == c.began {
            return true;
        }
        c.leaving = true;
    } else if c.leaving {
        match question(ui.ctx(), &t!("mail-discard-title"), &t!("mail-discard-words"), &t!("mail-discard"), true) {
            Some(true) => return true,
            Some(false) => c.leaving = false,
            None => {}
        }
    }
    false
}

fn labeled<R>(ui: &mut egui::Ui, name: &str, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(56., style::CONTROL), Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, style::text_font(style::BODY, false), style::secondary(ui.visuals()));
        content(ui)
    });
    ui.add_space(8.);
    r.inner
}

fn form(ui: &mut egui::Ui, here: &mut Here, c: &mut Compose) {
    let forwarding = c.words.to.is_empty();
    let (n, w) = (&mut c.names, &mut c.words);
    n.found.poll(here.link);
    let to = labeled(ui, &t!("mail-to"), |ui| people(ui, here, n, Field::To, &t!("mail-to"), &mut w.to));
    labeled(ui, &t!("mail-copies"), |ui| people(ui, here, n, Field::Copies, &t!("mail-copies"), &mut w.copies));
    labeled(ui, &t!("mail-subject"), |ui| {
        let r = ui.add(widgets::text_edit(&mut w.subject).id(egui::Id::unique("mail subject")).desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("mail-subject")));
    });
    if let Some((_, files)) = c.forwarded.as_mut().filter(|(_, files)| !files.is_empty()) {
        let mut out = None;
        labeled(ui, &t!("mail-files"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for f in files.iter() {
                    let name = f.name.as_deref().unwrap_or_default();
                    let r = widgets::icon_text_button(ui, Icon::Cross, name, true, false).on_hover_text(t!("mail-leave-out", name = name));
                    if r.clicked() {
                        out = Some(f.part);
                    }
                }
            });
        });
        files.retain(|f| Some(f.part) != out);
    }
    ui.add_space(6.);
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, style::line(ui.visuals()));
    ui.add_space(10.);
    let text = egui::TextEdit::multiline(&mut c.words.text).id(egui::Id::unique("mail text")).font(style::text_font(15., false)).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(16);
    let text = ui.add(text);
    text.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("mail-text")));
    if !c.begun {
        c.begun = true;
        if forwarding { to.request_focus() } else { text.request_focus() }
    }
}

/// A field of names, with those that fit what is typed under it.
fn people(ui: &mut egui::Ui, here: &mut Here, n: &mut Names, field: Field, name: &str, value: &mut String) -> egui::Response {
    let id = egui::Id::unique(("mail people", name.to_string()));
    let mine = n.field == Some(field);
    let found: Vec<String> = if mine { n.found.ok().cloned().unwrap_or_default() } else { Vec::new() };
    let mut chosen = None;
    if !found.is_empty() && ui.memory(|m| m.has_focus(id)) {
        let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if key(Key::ArrowDown) {
            n.on = (n.on + 1) % found.len();
        }
        if key(Key::ArrowUp) {
            n.on = (n.on + found.len() - 1) % found.len();
        }
        if key(Key::Enter) {
            chosen = found.get(n.on).cloned();
        }
        // Tab takes the name too, and goes on to the next field.
        if ui.input(|i| i.key_pressed(Key::Tab)) {
            if let Some(full) = found.get(n.on) {
                *value = completed(value, here.me.familiar(full));
            }
            *n = Names::default();
        }
        if key(Key::Escape) {
            *n = Names::default();
        }
    }
    let r = ui.add(widgets::text_edit(value).id(id).desired_width(f32::INFINITY));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
    if r.changed() {
        let part = typing(value);
        if part.is_empty() {
            *n = Names::default();
        } else if part != n.asked || !mine {
            if !mine {
                *n = Names::default();
            }
            n.field = Some(field);
            n.asked = part.to_string();
            n.on = 0;
            n.found.method(here.link, "mail.names", json!({"part": part}));
        }
    }
    let mine = n.field == Some(field);
    if mine && !found.is_empty() {
        let shown = egui::Popup::from_response(&r).id(id.with("found")).open(true).close_behavior(egui::PopupCloseBehavior::IgnoreClicks).width(r.rect.width()).show(|ui| {
            for (at, full) in found.iter().enumerate() {
                let line = ui.add_sized(egui::vec2(ui.available_width(), 26.), egui::Button::selectable(at == n.on, here.me.familiar(full)).truncate());
                if line.clicked() {
                    chosen = Some(full.clone());
                }
            }
        });
        let inside = shown.is_some_and(|s| s.response.contains_pointer()) || r.contains_pointer();
        if chosen.is_none() && !inside && ui.input(|i| i.pointer.any_pressed()) {
            *n = Names::default();
        }
    }
    if let Some(full) = chosen {
        *value = completed(value, here.me.familiar(&full));
        *n = Names::default();
        r.request_focus();
        let end = egui::text::CCursor::new(value.chars().count());
        let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ui.ctx(), id);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Summary;

    fn me() -> Me {
        Me { name: "Tom".into(), domain: "Drongo".into(), organization: "Xerox".into(), ..Me::default() }
    }

    fn letter() -> Letter {
        let list = |l: &[&str]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        Letter {
            summary: Summary { index: 4, from: "Becky:Drongo:Xerox".into(), subject: "Lunch".into(), ..Summary::default() },
            to: list(&["tom:drongo:xerox", "Huck:Drongo:Xerox"]),
            copies: list(&["Ann:PARC:Xerox", "Becky:Drongo:Xerox"]),
            reply_to: Vec::new(),
            note: "At noon?".into(),
            size: 512,
            attachments: vec![Attachment { part: 2, name: Some("Menu".into()), file_type: 0, size: 1, folder: false }, Attachment { part: 3, name: None, file_type: 0, size: 0, folder: false }],
        }
    }

    #[test]
    fn a_reply_goes_to_the_sender_and_one_to_all_to_everyone_but_this_person() {
        let c = Compose::from(&me(), &letter(), Kind::ReplyAll);
        assert_eq!((c.words.to.as_str(), c.words.copies.as_str(), c.words.subject.as_str()), ("Becky", "Huck, Ann:PARC:Xerox", "Re: Lunch"));
        let mut again = letter();
        again.summary.subject = "RE: Lunch".into();
        again.reply_to = vec!["Huck:Drongo:Xerox".into()];
        let c = Compose::from(&me(), &again, Kind::Reply);
        assert_eq!((c.words.to.as_str(), c.words.copies.as_str(), c.words.subject.as_str()), ("Huck", "", "RE: Lunch"));
        assert_eq!(c.call()["forwarded"], Value::Null);
    }

    #[test]
    fn a_forwarded_letter_quotes_it_and_takes_the_files_that_are_not_damaged() {
        let c = Compose::from(&me(), &letter(), Kind::Forward);
        assert_eq!((c.words.to.as_str(), c.words.subject.as_str()), ("", "Fwd: Lunch"));
        assert!(c.words.text.ends_with("Lunch\n\nAt noon?"));
        assert_eq!(c.call()["forwarded"], json!({"index": 4, "parts": [2]}));
    }

    #[test]
    fn a_chosen_name_takes_the_place_of_what_was_typed() {
        assert_eq!(completed("Hu", "Huck"), "Huck, ");
        assert_eq!(completed("Becky, hu", "Huck"), "Becky, Huck, ");
        assert_eq!((typing("Becky, hu"), typing("Becky, ")), ("hu", ""));
        assert_eq!(names(" Becky, ; Huck,"), ["Becky", "Huck"]);
    }
}
