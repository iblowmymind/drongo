//! The Preview beside a printer's documents and files: a picture of the
//! one chosen, drawn by the server and always whole in the pane.  A click on
//! it opens it in the reader.

use super::super::super::kit::{Fetch, Here};
use super::super::super::viewer::text::Said;
use super::super::super::viewer::{self, Detail, Kind, Served, ServedNow, Sheets, Viewer};
use super::super::super::{frame, picture, style};
use crate::model::{Picture, Texts};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;
use crate::host::Instant;

/// What is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    Document { id: i64, name: String },
    File { printer: String, folder: String, name: String },
}

/// A font's sheet, in points: its characters are laid out to fill the pane.
type Sheet = (u64, u64);

#[derive(Default)]
pub(super) struct Preview {
    subject: Option<Subject>,
    /// The page shown, counted from 0, and how many there are.
    page: usize,
    pages: usize,
    /// Another page is to be shown.
    turned: bool,
    /// The sheet asked for, and the pane's since when if it is another.
    sheet: Option<Sheet>,
    resized: Option<(Sheet, Instant)>,
    fetch: Fetch<Picture>,
    shown: Option<Result<egui::TextureHandle, String>>,
    reading: Option<Reading>,
}

/// What is open in the reader.
struct Reading {
    subject: Subject,
    /// The page it was opened at.
    from: usize,
    /// The text of a document, from the page asked for on; the first answer
    /// says how large its pages are.
    texts: Fetch<Texts>,
    /// None until the sizes are known.
    viewer: Option<Viewer>,
    pictures: Served,
}

/// How long a pane keeps its size before a font is laid out for it anew.
const SETTLED: Duration = Duration::from_millis(200);
const MARGIN: f32 = 12.;
/// The points of a dot of the pictures, and the sheet a font is read on.
const DOT: f32 = 72. / 150.;
const LETTER: Sheet = (612, 792);

impl Subject {
    fn name(&self) -> &str {
        match self {
            Subject::Document { name, .. } | Subject::File { name, .. } => name,
        }
    }
}

impl Preview {
    /// Draw again what is chosen: it may have changed.
    pub fn forget(&mut self) {
        *self = Preview { reading: self.reading.take(), ..Preview::default() };
    }

    /// The pane, at the right of the list it belongs to.
    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here, subject: Option<Subject>) {
        frame::pane(ui, frame::At::Right, "print-preview", 285., |ui| {
            if self.subject != subject {
                self.forget();
                self.subject = subject;
            }
            let was = self.page;
            frame::band(ui, &t!("print-preview"), |ui| {
                if self.pages > 1 {
                    frame::right(ui, |ui| frame::pager(ui, &mut self.page, 1, self.pages, 1));
                }
            });
            let room = ui.available_rect_before_wrap().shrink(MARGIN);
            if room.is_positive() {
                let turned = std::mem::take(&mut self.turned) || self.page != was;
                self.keep(ui, here, room.size(), turned);
                self.draw(ui, here, room);
            }
        });
        self.read(ui.ctx(), here);
    }

    /// Ask for the picture when something else is to be shown, and take it
    /// when it comes.
    fn keep(&mut self, ui: &egui::Ui, here: &mut Here, room: egui::Vec2, turned: bool) {
        let Some(subject) = &self.subject else { return };
        let sheet = sheet_for(subject, room);
        let resized = sheet.is_some() && self.sheet.is_some() && sheet != self.sheet;
        let settled = match (resized, sheet, self.resized) {
            (true, Some(now), Some((then, since))) if now == then => since.elapsed() >= SETTLED,
            (true, Some(now), _) => {
                self.resized = Some((now, Instant::now()));
                false
            }
            (true, None, _) | (false, _, _) => {
                self.resized = None;
                false
            }
        };
        if resized && !settled {
            ui.ctx().request_repaint_after(SETTLED);
        }
        let first = self.shown.is_none() && !self.fetch.loading();
        if first || turned || (settled && !self.fetch.loading()) {
            let (method, params) = request(subject, self.page, sheet);
            if !here.may(method) {
                self.shown = Some(Err(t!("print-preview-unavailable")));
                return;
            }
            self.sheet = sheet;
            self.resized = None;
            self.fetch.request(here.conn, method, params);
        }
        if self.fetch.poll(here.conn) {
            self.shown = self.fetch.value.take().map(|answer| {
                let answer = answer?;
                self.pages = answer.pages;
                let image = crate::base64::decode(&answer.png).and_then(|b| picture::pixels(&b)).ok_or_else(|| t!("print-preview-unreadable"))?;
                let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                Ok(ui.ctx().load_texture("print-preview", image, options))
            });
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, here: &mut Here, room: egui::Rect) {
        let quiet = |ui: &mut egui::Ui, text: &str| {
            let text = RichText::new(text).color(style::secondary(ui.visuals()));
            ui.put(room, egui::Label::new(text).wrap());
        };
        match &self.shown {
            _ if self.subject.is_none() => quiet(ui, &t!("print-preview-none")),
            None => drop(ui.put(room, egui::Spinner::new())),
            Some(Err(why)) => quiet(ui, why),
            Some(Ok(texture)) => {
                let page = egui::Rect::from_center_size(room.center(), fitted(texture.size_vec2(), room.size()));
                let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
                ui.painter().image(texture.id(), page, whole, egui::Color32::WHITE);
                let r = ui.interact(page, ui.scope_id().with("page"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomIn);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("print-preview-open")));
                let line = if r.hovered() { egui::Stroke::new(2.0_f32, style::accent(ui.visuals())) } else { style::line(ui.visuals()) };
                ui.painter().rect_stroke(page, 0., line, egui::StrokeKind::Outside);
                let opening = self.reading.as_ref().is_some_and(|r| r.viewer.is_none());
                if let Some(subject) = self.subject.clone().filter(|_| r.clicked() && !opening) {
                    self.reading = Some(Reading::new(here, subject, self.page, self.pages, texture.size_vec2()));
                }
                if self.fetch.loading() || opening {
                    ui.put(egui::Rect::from_center_size(page.center(), egui::Vec2::splat(24.)), egui::Spinner::new());
                }
            }
        }
    }
}

impl Preview {
    /// The reader over the page, while something is open in it.
    fn read(&mut self, ctx: &egui::Context, here: &mut Here) {
        let Some(mut r) = self.reading.take() else { return };
        r.texts.poll(here.conn);
        if r.viewer.is_none() {
            match &r.texts.value {
                Some(Ok(t)) => r.viewer = Some(Viewer::at(Kind::Pages, t.pages.iter().copied(), r.from)),
                Some(Err(why)) => {
                    here.notes.push(Err(why.clone()));
                    return;
                }
                None => {}
            }
        }
        let Some(viewer) = &mut r.viewer else {
            self.reading = Some(r);
            return;
        };
        let call = |n: usize, detail: Detail| asked(&r.subject, n, detail);
        let mut sheets = Sent { pages: r.pictures.by(ctx, here.conn, &call), subject: &r.subject, texts: &mut r.texts };
        if viewer::reader(ctx, r.subject.name(), viewer, &mut sheets) {
            self.reading = Some(r);
        } else if self.subject.as_ref() == Some(&r.subject) && self.page != viewer.current() {
            // The pane goes on where the reader was left.
            self.page = viewer.current();
            self.turned = true;
        }
    }
}

impl Reading {
    /// `pages` and the `picture` of the one shown are the pane's.
    fn new(here: &mut Here, subject: Subject, from: usize, pages: usize, picture: egui::Vec2) -> Reading {
        let mut texts = Fetch::default();
        let viewer = match &subject {
            Subject::Document { id, .. } => {
                texts.request(here.conn, "print.document.text", json!({"id": id, "page": 1}));
                None
            }
            Subject::File { folder, .. } if folder == "FNT" => Some(Viewer::new(Kind::Pages, [(LETTER.0 as f32, LETTER.1 as f32)])),
            Subject::File { .. } => Some(Viewer::at(Kind::Pages, vec![(picture * DOT).into(); pages.max(1)], from)),
        };
        Reading { subject, from, texts, viewer, pictures: Served::default() }
    }
}

/// The pages of what is open, as the server sends them.
struct Sent<'a> {
    pages: ServedNow<'a>,
    subject: &'a Subject,
    texts: &'a mut Fetch<Texts>,
}

impl Sheets for Sent<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: egui::Rect) -> Option<String> {
        self.pages.sheet(ui, n, small, rect)
    }

    fn text(&mut self, n: usize) -> Said {
        let Subject::Document { id, .. } = self.subject else { return Said::Never };
        match self.texts.value.take() {
            Some(Ok(t)) => Said::Pages(t.texts),
            Some(Err(_)) => Said::Pages(Vec::new()),
            None => {
                if !self.texts.loading() {
                    self.texts.request(self.pages.conn, "print.document.text", json!({"id": id, "page": n + 1}));
                }
                Said::Waiting
            }
        }
    }
}

/// The largest size of a picture's shape that is whole in `room`.
fn fitted(picture: egui::Vec2, room: egui::Vec2) -> egui::Vec2 {
    if picture.x <= 0. || picture.y <= 0. {
        return egui::Vec2::ZERO;
    }
    picture * (room.x / picture.x).min(room.y / picture.y)
}

/// The sheet a font is laid out on; anything else has its own.
fn sheet_for(subject: &Subject, room: egui::Vec2) -> Option<Sheet> {
    let side = |points: f32| points.clamp(72., 1440.) as u64;
    match subject {
        Subject::File { folder, .. } if folder == "FNT" => Some((side(room.x), side(room.y))),
        Subject::File { .. } | Subject::Document { .. } => None,
    }
}

/// What asks for a page's picture in the reader.
fn asked(subject: &Subject, page: usize, detail: Detail) -> Option<(&'static str, Value)> {
    match (subject, detail) {
        (_, Detail::Small) | (Subject::File { .. }, Detail::Fine) => None,
        (Subject::File { .. }, Detail::Page) => Some(request(subject, page, sheet_for(subject, egui::vec2(LETTER.0 as f32, LETTER.1 as f32)))),
        (Subject::Document { id, .. }, _) => Some(("print.document.preview", json!({"id": id, "page": page + 1, "fine": detail == Detail::Fine}))),
    }
}

fn request(subject: &Subject, page: usize, sheet: Option<Sheet>) -> (&'static str, Value) {
    let page = page + 1;
    match (subject, sheet) {
        (Subject::Document { id, .. }, _) => ("print.document.preview", json!({"id": id, "page": page})),
        (Subject::File { printer, folder, name }, None) => ("print.file.preview", json!({"printer": printer, "folder": folder, "name": name, "page": page})),
        (Subject::File { printer, folder, name }, Some((width, height))) => ("print.file.preview", json!({"printer": printer, "folder": folder, "name": name, "width": width, "height": height})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_whole_in_a_pane_of_any_shape() {
        let letter = egui::vec2(850., 1100.);
        assert_eq!(fitted(letter, egui::vec2(425., 2000.)), egui::vec2(425., 550.));
        assert_eq!(fitted(letter, egui::vec2(2000., 550.)), egui::vec2(425., 550.));
        assert_eq!(fitted(egui::Vec2::ZERO, letter), egui::Vec2::ZERO);
    }

    #[test]
    fn only_a_font_is_laid_out_for_the_pane() {
        let file = |folder: &str| Subject::File { printer: "P".into(), folder: folder.into(), name: "N".into() };
        let room = egui::vec2(260.7, 20.);
        assert_eq!(sheet_for(&file("FNT"), room), Some((260, 72)));
        let document = Subject::Document { id: 4, name: "D".into() };
        assert_eq!((sheet_for(&file("LGO"), room), sheet_for(&document, room)), (None, None));
        assert_eq!(request(&document, 2, None).1, json!({"id": 4, "page": 3}));
    }
}
