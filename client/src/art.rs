//! The icons and the server's pictures, as textures.
//!
//! The Xerox icons were drawn anew after the pictures in ViewPoint's icon
//! files; they stand for files only.  Everything else has the client's own
//! icons: one shape in two tones of the accent on a tile.  Both are SVG
//! files in `icons/`, drawn for the size they are shown at.

use crate::link::{Ask, BrandPicture, Call, Link};
use crate::model::{PagePicture, Place};
use crate::theme::{mix, Look};
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, Vec2};
use resvg::{tiny_skia, usvg};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The client's own icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum App {
    Files,
    Mail,
    Print,
    Desktop,
    Settings,
}

impl App {
    fn svg(self) -> &'static str {
        match self {
            App::Files => include_str!("../icons/app-files.svg"),
            App::Mail => include_str!("../icons/app-mail.svg"),
            App::Print => include_str!("../icons/app-print.svg"),
            App::Desktop => include_str!("../icons/app-desktop.svg"),
            App::Settings => include_str!("../icons/app-settings.svg"),
        }
    }
}

/// The Xerox icons, by what they stand for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Xerox {
    Folder,
    Document,
    Spreadsheet,
    RecordFile,
    Book,
    SharedBook,
    Canvas,
    Interpress,
    MailNote,
    Text,
    Dictionary,
    Drawer,
}

impl Xerox {
    /// The icon of a file by its type (`drongo_manager::file_types`).
    pub fn of(file_type: u32, folder: bool) -> Xerox {
        match file_type {
            4098 => Xerox::Drawer,
            4353 => Xerox::Document,
            4365 | 4388 => Xerox::RecordFile,
            4381 => Xerox::Spreadsheet,
            4428 => Xerox::Canvas,
            4444 => Xerox::Book,
            5640 => Xerox::SharedBook,
            4361 => Xerox::Interpress,
            5 | 4418 => Xerox::MailNote,
            2 | 4226 => Xerox::Text,
            4383 | 4456 | 4465 => Xerox::Dictionary,
            _ if folder => Xerox::Folder,
            _ => Xerox::Document,
        }
    }

    fn svg(self) -> &'static str {
        match self {
            Xerox::Folder => include_str!("../icons/folder.svg"),
            Xerox::Document => include_str!("../icons/file.svg"),
            Xerox::Spreadsheet => include_str!("../icons/sheet.svg"),
            Xerox::RecordFile => include_str!("../icons/table.svg"),
            Xerox::Book => include_str!("../icons/book.svg"),
            Xerox::SharedBook => include_str!("../icons/shared.svg"),
            Xerox::Canvas => include_str!("../icons/canvas.svg"),
            Xerox::Interpress => include_str!("../icons/print.svg"),
            Xerox::MailNote => include_str!("../icons/note.svg"),
            Xerox::Text => include_str!("../icons/text.svg"),
            Xerox::Dictionary => include_str!("../icons/dict.svg"),
            Xerox::Drawer => include_str!("../icons/drawer.svg"),
        }
    }

    /// The same shape simplified for a row of a list.
    fn small(self) -> &'static str {
        match self {
            Xerox::Folder => include_str!("../icons/small-folder.svg"),
            Xerox::Document => include_str!("../icons/small-file.svg"),
            Xerox::Spreadsheet => include_str!("../icons/small-sheet.svg"),
            Xerox::RecordFile => include_str!("../icons/small-table.svg"),
            Xerox::Book => include_str!("../icons/small-book.svg"),
            Xerox::SharedBook => include_str!("../icons/small-shared.svg"),
            Xerox::Canvas => include_str!("../icons/small-canvas.svg"),
            Xerox::Interpress => include_str!("../icons/small-print.svg"),
            Xerox::MailNote => include_str!("../icons/small-note.svg"),
            Xerox::Text | Xerox::Dictionary => include_str!("../icons/small-text.svg"),
            Xerox::Drawer => include_str!("../icons/small-drawer.svg"),
        }
    }

    /// Where the name goes, on the icon's field of 64 units.
    fn name_box(self) -> Rect {
        let (x, y, w, h) = match self {
            Xerox::Document => (11., 20., 47., 40.),
            Xerox::Interpress | Xerox::MailNote => (11., 24., 47., 36.),
            Xerox::Folder | Xerox::RecordFile => (5., 23., 54., 37.),
            Xerox::Spreadsheet => (15.5, 22., 43., 38.),
            Xerox::Book => (12., 24., 43., 37.),
            Xerox::SharedBook => (12., 29., 43., 32.),
            Xerox::Canvas => (5., 30., 54., 31.),
            Xerox::Text => (5., 32., 54., 29.),
            Xerox::Dictionary => (5., 24., 54., 36.),
            Xerox::Drawer => (9., 29., 46., 28.),
        };
        Rect::from_min_size(egui::pos2(x, y - 1.), egui::vec2(w, h))
    }
}

/// How a Xerox icon stands: at rest, chosen (inverted, as on the
/// workstation, and with no box round it), or out of the person's reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Resting,
    Chosen,
    Faint,
}

const INK: &str = "#15181C";
const PAPER: &str = "#FFFFFF";

/// The file, the side in pixels and the colors put in.
type IconKey = (&'static str, u32, Vec<Color32>);

/// An icon at `rect`, each color of the file's replaced as told.
fn paint_svg(ui: &egui::Ui, svg: &'static str, rect: Rect, replace: &[(&str, Color32)]) {
    let scale = ui.ctx().pixels_per_point();
    let side = (rect.width() * scale).round().clamp(1., 1024.) as u32;
    let key: IconKey = (svg, side, replace.iter().map(|(_, c)| *c).collect());
    let id = egui::Id::unique("drongo-client-icons");
    let kept = ui.ctx().data(|d| d.get_temp::<HashMap<IconKey, TextureHandle>>(id).and_then(|m| m.get(&key).cloned()));
    let texture = kept.unwrap_or_else(|| {
        let t = ui.ctx().load_texture("icon", rasterize(svg, side, replace), egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<HashMap<IconKey, TextureHandle>>(id).insert(key, t.clone()));
        t
    });
    // On whole pixels, so that its lines stay sharp.
    let snap = |v: f32| (v * scale).round() / scale;
    let at = Rect::from_min_size(egui::pos2(snap(rect.left()), snap(rect.top())), Vec2::splat(side as f32 / scale));
    ui.painter().image(texture.id(), at, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
}

fn rasterize(svg: &str, side: u32, replace: &[(&str, Color32)]) -> egui::ColorImage {
    let mut text = svg.to_string();
    for (n, (from, _)) in replace.iter().enumerate() {
        text = text.replace(from, &format!("@{n}@"));
    }
    for (n, (_, c)) in replace.iter().enumerate() {
        text = text.replace(&format!("@{n}@"), &format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
    }
    let empty = || egui::ColorImage::filled([1, 1], Color32::TRANSPARENT);
    let (Ok(tree), Some(mut map)) = (usvg::Tree::from_str(&text, &usvg::Options::default(), &usvg::Resolvers::default()), tiny_skia::Pixmap::new(side, side)) else { return empty() };
    let scale = side as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    egui::ColorImage::from_rgba_premultiplied([side as usize, side as usize], map.data())
}

/// One of the client's own icons.
pub fn app(ui: &egui::Ui, look: &Look, icon: App, rect: Rect) {
    let (a, white, black) = (look.accent, Color32::WHITE, Color32::BLACK);
    paint_svg(ui, icon.svg(), rect, &[("#1A56A8", a), ("#91AED5", mix(a, white, 0.52)), ("#123C76", mix(a, black, 0.3)), (PAPER, look.tile)]);
}

/// The shape a file has in a list.
pub fn small(ui: &egui::Ui, icon: Xerox, center: Pos2, size: f32, color: Color32, paper: Color32) {
    paint_svg(ui, icon.small(), Rect::from_center_size(center, Vec2::splat(size)), &[(INK, color), (PAPER, paper)]);
}

/// A Xerox icon with its name in it, as the desktop shows it.
pub fn xerox(ui: &egui::Ui, look: &Look, icon: Xerox, name: &str, rect: Rect, state: State) {
    let ink = Color32::from_rgb(0x15, 0x18, 0x1C);
    let (line, paper, text) = match state {
        State::Resting => (ink, look.paper, ink),
        State::Chosen => (Color32::WHITE, ink, Color32::WHITE),
        State::Faint => (Color32::from_rgb(0x8F, 0x91, 0x96), look.paper, Color32::from_rgb(0x6B, 0x72, 0x80)),
    };
    paint_svg(ui, icon.svg(), rect, &[(INK, line), (PAPER, paper)]);
    let k = rect.width() / 64.;
    let field = icon.name_box();
    let field = Rect::from_min_size(rect.min + field.min.to_vec2() * k, field.size() * k).shrink2(egui::vec2(1., 0.));
    let font = drongo_manager::ui::style::strong_font(ui);
    let mut job = egui::text::LayoutJob::simple(name.to_string(), font, text, field.width());
    job.halign = egui::Align::Center;
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(17.));
    let galley = ui.painter().layout_job(job);
    ui.painter().with_clip_rect(field.intersect(ui.clip_rect())).galley(field.center_top(), galley, text);
}

/// Which of the server's pictures.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sent {
    /// A page of a document in a printer's queue or history.
    Printed { id: i64, page: usize },
    /// A page of a file: which, and one pixel in how many.
    Page { place: Place, version: u16, page: usize, small: bool },
    /// A page of something attached to a letter.
    Attached { letter: u32, part: usize, page: usize, small: bool },
    /// The brand's, by its stamp.
    Brand(BrandPicture, String),
}

/// A picture as it stands.
#[derive(Clone)]
pub enum Shown {
    Waiting,
    /// There is none.
    None(crate::link::Problem),
    Here { texture: TextureHandle, pages: usize },
}

impl Shown {
    fn pixels(&self) -> usize {
        match self {
            Shown::Here { texture, .. } => texture.size().iter().product(),
            Shown::Waiting | Shown::None(_) => 0,
        }
    }
}

/// The pictures fetched lately.
#[derive(Default)]
pub struct Gallery {
    all: HashMap<Sent, (Ask<Value>, Shown, u64)>,
    frame: u64,
}

/// The most memory the pictures kept take, in pixels.
const KEPT: usize = 40 << 20;
/// The most asked for at once: pages scrolled past quickly wait their turn.
const AT_ONCE: usize = 4;

impl Gallery {
    /// Take the pictures that came; call at the start of a frame.
    pub fn collect(&mut self, ctx: &egui::Context, link: &mut Link) {
        self.frame += 1;
        for (which, (ask, shown, _)) in &mut self.all {
            if !ask.poll(link) {
                continue;
            }
            *shown = match &ask.value {
                Some(Ok(v)) => decoded(ctx, which, v).unwrap_or(Shown::None(crate::link::Problem::NotUnderstood)),
                Some(Err(p)) => Shown::None(p.clone()),
                None => Shown::Waiting,
            };
            // The bytes are in the texture now.
            ask.value = None;
        }
        let mut sizes: Vec<(u64, usize)> = self.all.values().map(|(_, shown, used)| (*used, shown.pixels())).collect();
        sizes.sort_unstable_by_key(|(used, _)| std::cmp::Reverse(*used));
        let mut room = KEPT;
        let last = sizes.into_iter().find(|(_, size)| {
            let full = *size > room;
            room = room.saturating_sub(*size);
            full
        });
        if let Some((used, _)) = last {
            // What is on the page now stays whatever it takes.
            let oldest = used.min(self.frame.saturating_sub(2));
            self.all.retain(|_, (_, _, used)| *used > oldest);
        }
    }

    /// A picture, asked for if it is not here.
    pub fn get(&mut self, link: &mut Link, which: &Sent) -> Shown {
        if let Some((_, shown, used)) = self.all.get_mut(which) {
            *used = self.frame;
            return shown.clone();
        }
        if self.all.values().filter(|(a, _, _)| a.waiting()).count() < AT_ONCE {
            let mut ask = Ask::default();
            ask.send(link, which.call());
            self.all.insert(which.clone(), (ask, Shown::Waiting, self.frame));
        }
        Shown::Waiting
    }

    /// Ask again for what `stale` says at its next use.
    pub fn drop_if(&mut self, stale: impl Fn(&Sent) -> bool) {
        self.all.retain(|k, _| !stale(k));
    }
}

impl Sent {
    fn call(&self) -> Call {
        match self {
            Sent::Printed { id, page } => Call::Method("print.preview", json!({"id": id, "page": page})),
            Sent::Page { place, page, small, .. } => Call::Method("document.page", json!({"place": place, "page": page, "small": small})),
            Sent::Attached { letter, part, page, small } => Call::Method("document.page", json!({"index": letter, "part": part, "page": page, "small": small})),
            Sent::Brand(which, _) => Call::Picture(*which),
        }
    }
}

fn decoded(ctx: &egui::Context, which: &Sent, v: &Value) -> Option<Shown> {
    let (data, pages) = match which {
        Sent::Brand(..) => (v.as_str()?.to_string(), 1),
        Sent::Printed { .. } | Sent::Page { .. } | Sent::Attached { .. } => {
            let p: PagePicture = serde_json::from_value(v.clone()).ok()?;
            (p.png, p.pages)
        }
    };
    let mut image = pixels(&drongo_manager::base64::decode(&data)?)?;
    if matches!(which, Sent::Page { small: false, .. } | Sent::Attached { small: false, .. }) {
        image = doubled(image);
    }
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    Some(Shown::Here { texture: ctx.load_texture("picture", image, options), pages })
}

/// Each pixel as four: a page is the workstation's own pixels, which stay
/// sharp when it is shown larger, and are themselves again at its own size.
fn doubled(image: egui::ColorImage) -> egui::ColorImage {
    let [w, h] = image.size;
    if w == 0 || w.max(h) > MAX_SIDE / 4 {
        return image;
    }
    let mut out = Vec::with_capacity(4 * w * h);
    for row in image.pixels.chunks_exact(w) {
        for _ in 0..2 {
            out.extend(row.iter().flat_map(|p| [*p, *p]));
        }
    }
    egui::ColorImage::new([2 * w, 2 * h], out)
}

/// The longest side of a picture taken.
const MAX_SIDE: usize = 8192;

/// The pixels of a PNG or a JPEG.
pub fn pixels(bytes: &[u8]) -> Option<egui::ColorImage> {
    let fits = |w: usize, h: usize| (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h);
    let (size, rgba) = if bytes.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().ok()?;
        let (w, h) = (r.info().width as usize, r.info().height as usize);
        if !fits(w, h) {
            return None;
        }
        let mut buf = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut buf).ok()?;
        buf.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|[g, a]| [*g, *g, *g, *a]).collect(),
            png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
            png::ColorType::Grayscale => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
            png::ColorType::Indexed => return None,
        };
        ([w, h], rgba)
    } else {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        d.read_info().ok()?;
        let info = d.info()?;
        let (w, h) = (usize::from(info.width), usize::from(info.height));
        if !fits(w, h) {
            return None;
        }
        let buf = d.decode().ok()?;
        let rgba = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
            jpeg_decoder::PixelFormat::L8 => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
            jpeg_decoder::PixelFormat::L16 | jpeg_decoder::PixelFormat::CMYK32 => return None,
        };
        ([w, h], rgba)
    };
    (rgba.len() == size.iter().product::<usize>() * 4).then(|| egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_and_takes_the_colors_given() {
        use Xerox as X;
        let files = [X::Folder, X::Document, X::Spreadsheet, X::RecordFile, X::Book, X::SharedBook, X::Canvas, X::Interpress, X::MailNote, X::Text, X::Dictionary, X::Drawer];
        let apps = [App::Files, App::Mail, App::Print, App::Desktop, App::Settings];
        let red = Color32::from_rgb(200, 10, 20);
        for (svg, from) in files.iter().flat_map(|x| [(x.svg(), INK), (x.small(), INK)]).chain(apps.iter().map(|a| (a.svg(), "#1A56A8"))) {
            let image = rasterize(svg, 64, &[(from, red)]);
            assert_eq!(image.size, [64, 64]);
            assert!(image.pixels.contains(&red), "{svg}");
        }
    }

    #[test]
    fn a_picture_that_is_none_or_far_too_large_is_refused() {
        assert!(pixels(b"<svg onload=alert(1)>").is_none());
        assert!(pixels(b"\x89PNG\r\n\x1a\nnothing more").is_none());
        let mut bytes = Vec::new();
        let mut e = png::Encoder::new(&mut bytes, 2, 1);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&[255, 0, 0, 0, 0, 255]).unwrap();
        assert_eq!(pixels(&bytes).unwrap().pixels, [Color32::from_rgb(255, 0, 0), Color32::from_rgb(0, 0, 255)]);
    }
}
