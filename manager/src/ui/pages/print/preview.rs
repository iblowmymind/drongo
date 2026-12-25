//! The Preview beside a printer's documents and files: a picture of the
//! one chosen, drawn by the server and always whole in the pane.

use super::super::super::kit::{Fetch, Here};
use super::super::super::{frame, style};
use crate::model::Picture;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;
use crate::host::Instant;

/// What is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    Document(i64),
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
    /// The sheet asked for, and the pane's since when if it is another.
    sheet: Option<Sheet>,
    resized: Option<(Sheet, Instant)>,
    fetch: Fetch<Picture>,
    shown: Option<Result<egui::TextureHandle, String>>,
}

/// How long a pane keeps its size before a font is laid out for it anew.
const SETTLED: Duration = Duration::from_millis(200);
const MARGIN: f32 = 12.;

impl Preview {
    /// Draw again what is chosen: it may have changed.
    pub fn forget(&mut self) {
        *self = Preview::default();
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
                self.keep(ui, here, room.size(), self.page != was);
                self.draw(ui, room);
            }
        });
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
                let picture = answer?;
                self.pages = picture.pages;
                let image = image(&picture.png).ok_or_else(|| t!("print-preview-unreadable"))?;
                let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                Ok(ui.ctx().load_texture("print-preview", image, options))
            });
        }
    }

    fn draw(&self, ui: &mut egui::Ui, room: egui::Rect) {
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
                ui.painter().rect_stroke(page, 0., style::line(ui.visuals()), egui::StrokeKind::Outside);
                if self.fetch.loading() {
                    ui.put(egui::Rect::from_center_size(page.center(), egui::Vec2::splat(24.)), egui::Spinner::new());
                }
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
        Subject::File { .. } | Subject::Document(_) => None,
    }
}

fn request(subject: &Subject, page: usize, sheet: Option<Sheet>) -> (&'static str, Value) {
    let page = page + 1;
    match (subject, sheet) {
        (Subject::Document(id), _) => ("print.document.preview", json!({"id": id, "page": page})),
        (Subject::File { printer, folder, name }, None) => ("print.file.preview", json!({"printer": printer, "folder": folder, "name": name, "page": page})),
        (Subject::File { printer, folder, name }, Some((width, height))) => ("print.file.preview", json!({"printer": printer, "folder": folder, "name": name, "width": width, "height": height})),
    }
}

/// The largest picture taken from a server.
const MOST_BYTES: usize = 64 << 20;

/// The dots of a PNG in base64.
fn image(png: &str) -> Option<egui::ColorImage> {
    let bytes = crate::base64::decode(png)?;
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: MOST_BYTES });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut dots = vec![0; reader.output_buffer_size().filter(|n| *n <= MOST_BYTES)?];
    let info = reader.next_frame(&mut dots).ok()?;
    let size = [usize::try_from(info.width).ok()?, usize::try_from(info.height).ok()?];
    let dots = dots.get(..info.buffer_size())?;
    match info.color_type {
        png::ColorType::Grayscale => Some(egui::ColorImage::from_gray(size, dots)),
        png::ColorType::Rgb => Some(egui::ColorImage::from_rgb(size, dots)),
        png::ColorType::Rgba => Some(egui::ColorImage::from_rgba_unmultiplied(size, dots)),
        png::ColorType::Indexed | png::ColorType::GrayscaleAlpha => None,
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
        assert_eq!((sheet_for(&file("LGO"), room), sheet_for(&Subject::Document(1), room)), (None, None));
        assert_eq!(request(&Subject::Document(4), 2, None).1, json!({"id": 4, "page": 3}));
    }

    #[test]
    fn what_is_not_a_picture_is_refused() {
        assert!(image("").is_none() && image("not base64!").is_none() && image("aGVsbG8=").is_none());
    }
}
