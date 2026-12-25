//! A document of the Print Manager opened in the reader, over the page.

use crate::art::{Gallery, Sent, Shown};
use crate::link::{Ask, Link};
use crate::ui::{paint, Here};
use drongo_manager::model::Texts;
use drongo_manager::ui::viewer::text::Said;
use drongo_manager::ui::viewer::{self, Kind, Sheets, Viewer};
use eframe::egui::{self, Rect};
use serde_json::json;

pub struct Reading {
    id: i64,
    name: String,
    /// The page it was opened at, from 0.
    from: usize,
    /// The text from the page asked for on; the first answer says how large
    /// the pages are.
    texts: Ask<Texts>,
    /// None until the sizes are known.
    viewer: Option<Viewer>,
}

fn ask(texts: &mut Ask<Texts>, link: &mut Link, id: i64, page: usize) {
    texts.method(link, "print.text", json!({"id": id, "page": page + 1}));
}

impl Reading {
    pub fn new(link: &mut Link, id: i64, name: &str, from: usize) -> Reading {
        let mut texts = Ask::default();
        ask(&mut texts, link, id, 0);
        Reading { id, name: name.to_string(), from, texts, viewer: None }
    }

    /// Whether its pages are not there yet.
    pub fn opening(&self) -> bool {
        self.viewer.is_none()
    }
}

/// The reader, while something is open in it; the page it was left at, from
/// 0, once it is closed.
pub fn show(ctx: &egui::Context, here: &mut Here, reading: &mut Option<Reading>) -> Option<usize> {
    let r = reading.as_mut()?;
    r.texts.poll(here.link);
    if r.viewer.is_none() {
        match &r.texts.value {
            Some(Ok(t)) => r.viewer = Some(Viewer::at(Kind::Pages, t.pages.iter().copied(), r.from)),
            Some(Err(why)) => {
                here.failed(why.words());
                *reading = None;
                return None;
            }
            None => {}
        }
    }
    let viewer = r.viewer.as_mut()?;
    let mut sheets = Printed { link: here.link, gallery: here.gallery, id: r.id, texts: &mut r.texts };
    if viewer::reader(ctx, &r.name, viewer, &mut sheets) {
        return None;
    }
    let left = viewer.current();
    *reading = None;
    Some(left)
}

struct Printed<'a> {
    link: &'a mut Link,
    gallery: &'a mut Gallery,
    id: i64,
    texts: &'a mut Ask<Texts>,
}

impl Sheets for Printed<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, _small: bool, rect: Rect) -> Option<String> {
        let page = |fine| Sent::Printed { id: self.id, page: n + 1, fine };
        match paint::sheet(ui, self.link, self.gallery, &page(false), rect) {
            Shown::Here { texture, .. } if viewer::is_coarse(ui, &texture, rect) => {
                if let Shown::Here { texture, .. } = self.gallery.get(self.link, &page(true)) {
                    paint::contain(ui, &texture, rect);
                }
                None
            }
            Shown::None(p) => Some(p.words()),
            Shown::Waiting | Shown::Here { .. } => None,
        }
    }

    fn text(&mut self, n: usize) -> Said {
        match self.texts.value.take() {
            Some(Ok(t)) => Said::Pages(t.texts),
            Some(Err(_)) => Said::Pages(Vec::new()),
            None => {
                if !self.texts.waiting() {
                    ask(self.texts, self.link, self.id, n);
                }
                Said::Waiting
            }
        }
    }
}
